//! Copies of the database (PLAN.md D62, gap 2): whole SQLite files in `backups/` beside it,
//! one a day and one before every upgrade of the schema, each checked before it counts. The
//! newest daily ones are also put on every mounted zmag (`zmag::dbcopy`), so a lost server
//! disk does not take them all. `magvault database restore` brings one back.

use super::Db;
use crate::error::{Context, Result};
use crate::time;
use std::path::{Path, PathBuf};

/// The folder beside the database that holds its copies, and its mode.
pub const DIR: &str = "backups";
const DIR_MODE: u32 = 0o750;
const DAY: i64 = 86_400;
/// Copies kept beside the database: two weeks of days, and the last upgrades.
const KEEP_DAILY: usize = 14;
const KEEP_UPGRADE: usize = 5;
/// How long after a failed copy the next try is.
const AGAIN_SECS: i64 = 3600;

/// Why a copy was made; part of its file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Daily,
    /// Before the upgrade from this schema version.
    Upgrade(i64),
}

impl Why {
    fn word(self) -> String {
        match self {
            Why::Daily => "day".into(),
            Why::Upgrade(v) => format!("schema{v}"),
        }
    }

    fn parse(w: &str) -> Option<Why> {
        match w.strip_prefix("schema") {
            Some(v) => v.parse().ok().map(Why::Upgrade),
            None => (w == "day").then_some(Why::Daily),
        }
    }

    fn keep(self) -> usize {
        match self {
            Why::Daily => KEEP_DAILY,
            Why::Upgrade(_) => KEEP_UPGRADE,
        }
    }

    fn same_kind(self, other: Why) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// One copy, as its file name says: `magvault-20261226-031500-day.sqlite` (UTC).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub path: PathBuf,
    /// Seconds since 1970; `None` for a file whose name does not say. The file's own time
    /// is no answer: copying a file changes it.
    pub taken: Option<i64>,
    pub why: Why,
}

impl Copy {
    fn parse(path: PathBuf) -> Option<Copy> {
        let name = path.file_name()?.to_str()?;
        let (stamp, why) = name.strip_prefix("magvault-")?.strip_suffix(".sqlite")?.rsplit_once('-')?;
        let (taken, why) = (Some(time::parse_backup_stamp(stamp)?), Why::parse(why)?);
        Some(Copy { path, taken, why })
    }

    /// The file someone named.
    pub fn named(path: &Path) -> Copy {
        let path = path.to_path_buf();
        Copy::parse(path.clone()).unwrap_or(Copy { path, taken: None, why: Why::Daily })
    }

    pub fn name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

fn name(why: Why, now: i64) -> String {
    format!("magvault-{}-{}.sqlite", time::backup_stamp(now), why.word())
}

/// The copies in `dir`, newest first; none when the folder is not there.
///
/// # Errors
/// The folder cannot be read.
pub fn list(dir: &Path) -> Result<Vec<Copy>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).ctx(format!("cannot read {}", dir.display())),
    };
    // A real file only: a zmag's folder is untrusted, and a link there is not a copy.
    let files = entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file()));
    let mut copies: Vec<Copy> = files.filter_map(|e| Copy::parse(e.path())).collect();
    copies.sort_by(|a, b| (b.taken, &b.path).cmp(&(a.taken, &a.path)));
    Ok(copies)
}

/// Remove all but the newest copies of this kind; one that stays is tried again next time.
pub fn prune(dir: &Path, why: Why, keep: usize) -> Result<()> {
    for old in list(dir)?.into_iter().filter(|c| c.why.same_kind(why)).skip(keep) {
        std::fs::remove_file(&old.path).ctx(format!("cannot remove the old copy {}", old.path.display()))?;
    }
    Ok(())
}

/// Copy the open database into `dir`: written under a temp name, synced, read back whole and
/// only then given its name. Older copies of its kind go once it is there.
///
/// # Errors
/// The copy cannot be made or does not check out; nothing is left of it, and no older copy
/// is removed.
pub fn make(db: &Db, dir: &Path, why: Why, now: i64) -> Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(DIR_MODE)
        .create(dir)
        .ctx(format!("cannot make {}", dir.display()))?;
    crate::textfile::sweep_temps(dir);
    let path = dir.join(name(why, now));
    let tmp = crate::textfile::temp_name(&path)?;
    let made = (|| {
        db.execute("VACUUM INTO ?1", &[tmp.to_string_lossy().into_owned().into()])?;
        let f = std::fs::File::open(&tmp)?;
        f.set_permissions(std::fs::Permissions::from_mode(crate::layout::SHARED_FILE))?;
        f.sync_all()?;
        crate::sys::forget_cached(&f);
        check(&tmp)?;
        std::fs::rename(&tmp, &path).map_err(crate::error::Error::from)
    })();
    if made.is_err() {
        // Ours alone; the next copy sweeps what could not be removed.
        let _ = std::fs::remove_file(&tmp);
    }
    made.ctx(format!("cannot copy the database to {}", path.display()))?;
    crate::textfile::sync_dir(dir);
    prune(dir, why, why.keep())?;
    Ok(path)
}

/// Read a database file whole: SQLite's own check, and a schema this build knows.
///
/// # Errors
/// It cannot be opened, is damaged, or was written by a newer Magvault.
pub fn check(path: &Path) -> Result<()> {
    let db = Db::open_readonly(path)?;
    let said: Vec<String> = db.query("PRAGMA integrity_check(3)", &[])?.iter().flatten().map(super::Value::s).collect();
    if said != ["ok"] {
        crate::bail!("{} is damaged: {}", path.display(), said.join("; "));
    }
    match db.schema_version()? {
        v if (1..=super::SCHEMA_VERSION).contains(&v) => Ok(()),
        v => crate::bail!("{} has schema {v}; this Magvault knows 1 to {}", path.display(), super::SCHEMA_VERSION),
    }
}

/// The copy before an upgrade, beside the database's own file; none for one in memory.
///
/// # Errors
/// As [`make`]: without its copy a database is not upgraded.
pub(super) fn before_upgrade(db: &Db) -> Result<()> {
    let made = db.query_one("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta'", &[])?.is_some();
    let from = if made { db.schema_version()? } else { 0 };
    if !(1..super::SCHEMA_VERSION).contains(&from) {
        return Ok(());
    }
    let Some(file) = db.file()? else { return Ok(()) };
    let dir = file.parent().unwrap_or(Path::new(".")).join(DIR);
    make(db, &dir, Why::Upgrade(from), time::now_secs())
        .map(drop)
        .ctx(format!("the database is not upgraded from schema {from}, because it could not be copied first"))
}

/// serve's daily copy, and what it remembers between passes.
#[derive(Default)]
pub struct Daily {
    /// When to look next (seconds since 1970); 0: at once.
    next: i64,
}

impl Daily {
    /// Make today's copy when the newest is a day old (or none is there).
    pub fn look(&mut self, db: &Db, db_dir: &Path, log: &crate::log::Log) {
        self.look_at(db, db_dir, log, time::now_secs());
    }

    fn look_at(&mut self, db: &Db, db_dir: &Path, log: &crate::log::Log, now: i64) {
        // A clock set back does not stop the copies: a next look too far ahead is made now.
        if now < self.next && self.next - now <= DAY {
            return;
        }
        let dir = db_dir.join(DIR);
        let made = newest_daily(&dir).and_then(|last| match last.and_then(|c| c.taken) {
            Some(t) if (0..DAY).contains(&(now - t)) => Ok((t, None)),
            _ => make(db, &dir, Why::Daily, now).map(|p| (now, Some(p))),
        });
        self.next = match made {
            Ok((taken, path)) => {
                if let Some(p) = path {
                    log.info("database", &format!("copied to {}", p.display()));
                }
                taken + DAY
            }
            Err(e) => {
                log.error("database", &format!("the daily copy was not made: {}", e.msg()), &[]);
                now + AGAIN_SECS
            }
        };
    }
}

/// # Errors
/// The folder cannot be read.
pub fn newest_daily(dir: &Path) -> Result<Option<Copy>> {
    Ok(list(dir)?.into_iter().find(|c| c.why == Why::Daily))
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_798_243_200;

    fn count(db: &Db) -> usize {
        db.query("SELECT id FROM projects", &[]).unwrap().len()
    }

    #[test]
    fn a_copy_is_made_every_day_and_two_weeks_are_kept() {
        let s = crate::testkit::server("db-daily");
        let dir = s.cfg.paths.db_dir.join(DIR);
        let mut daily = Daily::default();
        crate::testkit::project(&s.db, "p1", "Field", crate::projects::Kind::Real, None);
        daily.look_at(&s.db, &s.cfg.paths.db_dir, &s.log, T0);
        daily.look_at(&s.db, &s.cfg.paths.db_dir, &s.log, T0 + DAY - 1);
        assert_eq!(list(&dir).unwrap().len(), 1, "one a day");
        // A restart of serve does not copy again before the day is over.
        Daily::default().look_at(&s.db, &s.cfg.paths.db_dir, &s.log, T0 + 60);
        let one = list(&dir).unwrap();
        assert_eq!((one.len(), one[0].taken, one[0].why), (1, Some(T0), Why::Daily));
        assert_eq!(count(&Db::open_readonly(&one[0].path).unwrap()), count(&s.db));
        for d in 1..=20 {
            daily.look_at(&s.db, &s.cfg.paths.db_dir, &s.log, T0 + d * DAY);
        }
        let kept = list(&dir).unwrap();
        assert_eq!((kept.len(), kept[0].taken, kept[13].taken), (14, Some(T0 + 20 * DAY), Some(T0 + 7 * DAY)));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 14, "no temp file is left");
    }

    #[test]
    fn a_failed_copy_removes_no_good_one_and_leaves_nothing() {
        let s = crate::testkit::server("db-daily-fail");
        let dir = s.cfg.paths.db_dir.join(DIR);
        make(&s.db, &dir, Why::Daily, T0).unwrap();
        // A folder in the way of the next copy's name.
        std::fs::create_dir(dir.join(name(Why::Daily, T0 + DAY))).unwrap();
        let mut daily = Daily::default();
        daily.look_at(&s.db, &s.cfg.paths.db_dir, &s.log, T0 + DAY);
        assert_eq!(daily.next, T0 + DAY + AGAIN_SECS, "tried again in an hour");
        assert_eq!(list(&dir).unwrap().len(), 1);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "the copy and the folder in the way");
    }

    #[test]
    fn an_upgrade_copies_the_database_first_and_does_not_run_without_the_copy() {
        let dir = crate::testkit::scratch("db-upgrade-copy");
        let file = dir.join("t.sqlite");
        let db = Db::open(&file).unwrap();
        super::super::ensure_schema(&db).unwrap();
        assert!(list(&dir.join(DIR)).unwrap().is_empty(), "a new database has nothing to copy");
        db.exec("UPDATE meta SET value = '16' WHERE key = 'schema_version'").unwrap();
        // A file where the folder must be: no copy, so no upgrade.
        std::fs::write(dir.join(DIR), b"").unwrap();
        let e = super::super::ensure_schema(&db).unwrap_err();
        assert!(e.msg().contains("not upgraded from schema 16"), "{}", e.msg());
        assert_eq!(db.schema_version().unwrap(), 16);
        std::fs::remove_file(dir.join(DIR)).unwrap();
        super::super::ensure_schema(&db).unwrap();
        let copies = list(&dir.join(DIR)).unwrap();
        assert_eq!((copies.len(), copies[0].why), (1, Why::Upgrade(16)));
        assert_eq!(Db::open_readonly(&copies[0].path).unwrap().schema_version().unwrap(), 16, "as it was");
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_or_newer_copy_does_not_check_out() {
        let s = crate::testkit::server("db-check");
        let dir = s.cfg.paths.db_dir.join(DIR);
        let good = make(&s.db, &dir, Why::Daily, T0).unwrap();
        check(&good).unwrap();
        let bytes = std::fs::read(&good).unwrap();
        std::fs::write(&good, &bytes[..bytes.len() / 2]).unwrap();
        assert!(check(&good).is_err(), "cut short");
        std::fs::write(&good, &bytes).unwrap();
        Db::open(&good).unwrap().exec("UPDATE meta SET value = '99' WHERE key = 'schema_version'").unwrap();
        assert!(check(&good).unwrap_err().msg().contains("schema 99"));
    }
}
