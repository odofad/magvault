//! Bringing back a lost or damaged database (PLAN.md D15, D62): the newest good copy
//! (`db::backups`, or one on a mounted zmag), or an empty database when there is none, and
//! then every mag card written after it. The cards are read, never written.
//!
//! It is all done in a new file beside the database, which takes the database's name only at
//! the end; the old file is set aside, never deleted. An error on the way leaves everything
//! as it was.

mod cards;
mod placements;
pub mod steps;

use crate::config::Config;
use crate::db::{self, backups, Db};
use crate::error::{Context, Result};
use crate::gate::ServeState;
use crate::log::Log;
use crate::time;
use crate::zmag::zfs::Pool;
use std::path::{Path, PathBuf};

/// What a restore did.
#[derive(Debug, Default)]
pub struct Restored {
    /// The copy it started from; `None`: there was none, all is from the mag cards.
    pub from: Option<backups::Copy>,
    /// Where the old database file is now, when there was one.
    pub aside: Option<PathBuf>,
    /// Mags that were not in the copy, from their cards.
    pub adopted: Vec<String>,
    /// Mags whose card was newer than the copy: the card won.
    pub updated: Vec<String>,
    /// What a person must know: a copy that is no good, a mag that could not be read.
    pub problems: Vec<String>,
}

/// Every copy there is, newest first: beside the database, and on each mounted zmag.
pub fn copies(cfg: &Config, zmags: &[Pool], problems: &mut Vec<String>) -> Vec<backups::Copy> {
    let local = cfg.paths.db_dir.join(backups::DIR);
    let dirs = std::iter::once(local)
        .chain(zmags.iter().filter_map(|z| z.mountpoint.as_ref()).map(|m| m.join(crate::zmag::dbcopy::DIR)));
    let mut all = Vec::new();
    for dir in dirs {
        match backups::list(&dir) {
            Ok(found) => all.extend(found),
            Err(e) => problems.push(e.into_msg()),
        }
    }
    // Of two copies of one time the daily one is first, and beside the database before a zmag's.
    all.sort_by_key(|c| (std::cmp::Reverse(c.taken), c.why != backups::Why::Daily));
    all
}

/// The zmags that are mounted now. ZFS that cannot be read is said; a server without ZFS has none.
pub fn mounted(problems: &mut Vec<String>) -> Vec<Pool> {
    match crate::zmag::zfs::pools() {
        Ok(p) => p.zmags.into_iter().filter(|z| z.mountpoint.is_some()).collect(),
        Err(e) if e.kind() == crate::error::ErrorKind::ToolMissing => Vec::new(),
        Err(e) => {
            problems.push(format!("the zmags were not looked at: {}", e.msg()));
            Vec::new()
        }
    }
}

/// Restore the database, from `from` when it is given.
///
/// # Errors
/// serve is running, `from` is no good, or the new database cannot be made. The database is
/// then as it was.
pub fn run(cfg: &Config, from: Option<&Path>, log: &Log) -> Result<Restored> {
    let mut done = Restored::default();
    let zmags = mounted(&mut done.problems);
    let out = restore(cfg, from, &zmags, done);
    match &out {
        Ok(r) => {
            let from = r.from.as_ref().map_or("the mag cards alone".to_string(), |c| c.path.display().to_string());
            log.warn(
                "database",
                &format!(
                    "restored from {from}: {} mags added, {} updated from their cards",
                    r.adopted.len(),
                    r.updated.len()
                ),
            );
            r.problems.iter().for_each(|p| log.warn("database", &format!("restore: {p}")));
        }
        Err(e) => log.error("database", &format!("not restored: {}", e.msg()), &[]),
    }
    out
}

fn restore(cfg: &Config, from: Option<&Path>, zmags: &[Pool], mut done: Restored) -> Result<Restored> {
    match crate::gate::serve_state(&crate::layout::client_answers_now(cfg)) {
        ServeState::Down(_) | ServeState::Stopped(_) => {}
        ServeState::Alive => crate::bail!(
            "serve is running; stop it first (sudo systemctl stop magvault-serve), so nothing writes to the database"
        ),
        ServeState::Unknown(why) => crate::bail!(
            "it is not known whether serve is running ({why}); nothing may write to the database during a restore"
        ),
    }
    let file = cfg.paths.db_file();
    let new = crate::textfile::temp_name(&file)?;
    let made = (|| {
        done.from = start(cfg, from, zmags, &new, &mut done.problems)?;
        let db = Db::open(&new)?;
        db::ensure_schema_of_copy(&db)?;
        let since = done.from.as_ref().and_then(|c| c.taken).min(cards::newest_change(&db)?);
        let read = cards::read_all(cfg, &db, zmags, since, &mut done)?;
        if done.from.is_none() && read == 0 {
            crate::bail!("there is no good copy and no mag card to restore from; is everything mounted?");
        }
        placements::read_all(&db, zmags, &mut done)?;
        drop(db);
        backups::check(&new)?;
        put_in_place(&new, &file)
    })();
    if made.is_err() {
        // Ours alone; the next restore or copy does not look at it.
        let _ = std::fs::remove_file(&new);
    }
    done.aside = made?;
    Ok(done)
}

/// Put the copy to start from at `new`: the one named, or the newest that is good. None: no
/// file is made, so an empty database will be.
fn start(
    cfg: &Config,
    from: Option<&Path>,
    zmags: &[Pool],
    new: &Path,
    problems: &mut Vec<String>,
) -> Result<Option<backups::Copy>> {
    let take = |c: backups::Copy| {
        std::fs::copy(&c.path, new).ctx(format!("cannot copy {}", c.path.display()))?;
        Ok(Some(c))
    };
    if let Some(path) = from {
        backups::check(path)?;
        return take(backups::Copy::named(path));
    }
    newest_good(cfg, zmags, problems).map_or(Ok(None), take)
}

/// The newest copy that is whole, read through; the newer ones that are not are problems.
fn newest_good(cfg: &Config, zmags: &[Pool], problems: &mut Vec<String>) -> Option<backups::Copy> {
    copies(cfg, zmags, problems).into_iter().find(|c| match backups::check(&c.path) {
        Ok(()) => true,
        Err(e) => {
            problems.push(format!("a copy was passed over: {}", e.msg()));
            false
        }
    })
}

/// Set the old database aside and give the new one its name; where the old one is now. Its
/// journal goes with it: left there, SQLite would play it back into the new file.
fn put_in_place(new: &Path, file: &Path) -> Result<Option<PathBuf>> {
    use std::os::unix::fs::{chown, MetadataExt, PermissionsExt};
    let dir = file.parent().unwrap_or(Path::new("."));
    let old = match std::fs::metadata(file) {
        Ok(m) => Some(m),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).ctx(format!("cannot look at {}", file.display())),
    };
    let mode = old.as_ref().map_or(crate::layout::SHARED_FILE, |m| m.permissions().mode() & 0o777);
    std::fs::set_permissions(new, std::fs::Permissions::from_mode(mode))?;
    if crate::sys::is_root() {
        // Run with sudo: serve's account owns the folder and must be able to write the file.
        let owner = std::fs::metadata(dir)?;
        chown(new, Some(owner.uid()), Some(owner.gid())).ctx("cannot give the database to serve's account")?;
    }
    std::fs::File::open(new)?.sync_all()?;
    let aside = file.with_file_name(format!("magvault-{}-before-restore.sqlite", time::backup_stamp(time::now_secs())));
    let with = |p: &Path, end: &str| PathBuf::from(format!("{}{end}", p.display()));
    let ends = ["-journal", "-wal", "-shm", ""];
    let moved = || -> Result<()> {
        for end in ends {
            if !with(file, end).try_exists().ctx(format!("cannot look at {}", with(file, end).display()))? {
                continue;
            }
            std::fs::rename(with(file, end), with(&aside, end))
                .ctx(format!("cannot set {} aside", with(file, end).display()))?;
        }
        std::fs::rename(new, file).ctx("cannot put the new database in place")
    };
    if let Err(e) = moved() {
        for end in ends.iter().filter(|e| with(&aside, e).exists()) {
            // Back to how it was; the first error is the one reported.
            let _ = std::fs::rename(with(&aside, end), with(file, end));
        }
        return Err(e);
    }
    crate::textfile::sync_dir(dir);
    Ok(old.map(|_| aside))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{card_from_record, load_record};
    use crate::cliplog::{ClipType, Lists, Movement, Note, Size, SlowMotion, Value};
    use crate::db::backups::Why;
    use crate::mag::store as mags;
    use crate::projects::{store as projects, Kind};
    use crate::testkit::{self, Server};
    use crate::zmag::store::{self as zstore, PlacementStatus};
    use crate::zmag::Role;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const Q: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    const A: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const B: &str = "cce28b9f-0000-4000-8000-0000000000a2";
    const C: &str = "cce28b9f-0000-4000-8000-0000000000a3";
    const FILES: &[(&str, &[u8])] = &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>"), ("A/C2.MP4", b"two")];

    /// After the fixtures' cards were written (testkit::NOW) and before anything a test does.
    fn copied_at() -> i64 {
        time::parse_iso("2026-12-10T03:00:00Z").unwrap()
    }

    /// Two projects, and mags A and B on disk in the first.
    fn install(name: &str) -> Server {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Field", Kind::Real, Some(25));
        testkit::project(&s.db, Q, "Lions", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, A, P, FILES);
        testkit::mag_on_disk(&s, B, P, FILES);
        s
    }

    fn copy(s: &Server) -> PathBuf {
        backups::make(&s.db, &s.cfg.paths.db_dir.join(backups::DIR), Why::Daily, copied_at()).unwrap()
    }

    /// A mag as the database has it, as its card would say it, without the card's date.
    fn as_card(s: &Server, db: &Db, mag: &str) -> String {
        let rec = load_record(db, &Lists::load(&s.cfg).unwrap(), mag).unwrap().unwrap();
        let text = card_from_record(&rec, None).render().unwrap();
        text.lines().filter(|l| !l.starts_with("updated_at:")).map(|l| format!("{l}\n")).collect()
    }

    /// Write the mag's card anew from the database, as every change does.
    fn write_card(s: &Server, mag: &str) {
        let rec = load_record(&s.db, &Lists::load(&s.cfg).unwrap(), mag).unwrap().unwrap();
        crate::reconcile::rewrite_from_db(&s.cfg, &s.cfg.paths.mags.join(&rec.folder), &rec).unwrap();
    }

    /// Log a clip fully, add notes, and put the mag in the second project.
    fn work_on(s: &Server, mag: &str) {
        let lion = testkit::animal(&testkit::lists(), "Lion");
        let clip = &mags::clips_of(&s.db, mag).unwrap()[0].id;
        let values = [
            Value::Type(Some(ClipType::Wildlife)),
            Value::Size(Some(Size::Tight)),
            Value::Movements(vec![Movement::Zoom, Movement::Pan]),
            Value::People(vec![testkit::JOHN.into(), testkit::ANA.into()]),
            Value::Animals(vec![lion]),
            Value::Location("Mana-Pools".into()),
            Value::Description("the pride at the water; dusk".into()),
            Value::Rating(Some(4)),
            Value::SlowMotion(SlowMotion::Yes),
        ];
        mags::save_values(&s.db, clip, &values, "op", "t").unwrap();
        let note = |text: &str| Note { at: "2026-12-11T08:00:00Z".into(), by: "op".into(), text: text.into() };
        mags::add_note(&s.db, mag, Some(clip), &note("who is this ranger?")).unwrap();
        mags::add_note(&s.db, mag, None, &note("wind all day")).unwrap();
        mags::set_operator(&s.db, mag, testkit::ANA, "t").unwrap();
        mags::link_mag(&s.db, mag, Q, "2026-12-11T08:00:00Z", "op").unwrap();
        write_card(s, mag);
    }

    fn restored(s: &Server, zmags: &[Pool]) -> (Restored, Db) {
        let r = restore(&s.cfg, None, zmags, Restored::default()).unwrap();
        let db = Db::open_existing(&s.cfg.paths.db_file()).unwrap();
        (r, db)
    }

    fn zmag(s: &Server, name: &str) -> Pool {
        let mount = s.root.join("zmags").join(name);
        std::fs::create_dir_all(&mount).unwrap();
        Pool {
            name: name.into(),
            guid: format!("g-{name}"),
            size: 1 << 30,
            alloc: 0,
            health: "ONLINE".into(),
            role: Some(Role::Primary),
            mountpoint: Some(mount),
        }
    }

    #[test]
    fn a_lost_database_comes_back_with_everything_done_since_its_copy() {
        let s = install("restore-copy");
        let b_before = as_card(&s, &s.db, B);
        copy(&s);
        work_on(&s, A);
        projects::rename(&s.db, P, "Field 2026", "t").unwrap();
        testkit::mag_on_disk(&s, C, P, FILES);
        [A, B, C].iter().for_each(|m| write_card(&s, m));
        let want: Vec<String> = [A, B, C].iter().map(|m| as_card(&s, &s.db, m)).collect();
        std::fs::remove_file(s.cfg.paths.db_file()).unwrap();
        let (r, db) = restored(&s, &[]);
        assert_eq!(r.problems, Vec::<String>::new());
        assert_eq!((r.adopted.clone(), r.aside), (vec![testkit::folder(C)], None));
        assert_eq!(r.from.unwrap().taken, Some(copied_at()));
        let got: Vec<String> = [A, B, C].iter().map(|m| as_card(&s, &db, m)).collect();
        assert_eq!(got, want);
        assert_ne!(got[1], b_before, "the project's new name");
        let p = projects::by_id(&db, P).unwrap().unwrap();
        assert_eq!((p.name.as_str(), p.requirements.fps), ("Field 2026", Some(25)), "the copy has the requirements");
    }

    /// A restore had left a copy with its own time in the name and what an
    /// older copy held in it. The next restore took it, and every newer card was passed over.
    #[test]
    fn a_copy_older_than_its_name_does_not_hide_newer_cards() {
        let s = install("restore-misdated");
        let dir = s.cfg.paths.db_dir.join(backups::DIR);
        backups::make(&s.db, &dir, Why::Upgrade(16), time::now_secs() + 86_400).unwrap();
        work_on(&s, A);
        let want = as_card(&s, &s.db, A);
        let (r, db) = restored(&s, &[]);
        assert_eq!((r.problems, as_card(&s, &db, A)), (vec![], want));
        assert_eq!(backups::list(&dir).unwrap().len(), 1, "a restore makes no copy");
    }

    /// A file copied by hand is as new as the copying, not as what is in it.
    #[test]
    fn a_copy_under_another_name_lets_every_card_win() {
        let s = install("restore-renamed");
        copy(&s);
        let made = backups::list(&s.cfg.paths.db_dir.join(backups::DIR)).unwrap();
        let named = s.root.join("rescued.sqlite");
        std::fs::copy(&made[0].path, &named).unwrap();
        work_on(&s, A);
        write_card(&s, A);
        let want = as_card(&s, &s.db, A);
        let r = restore(&s.cfg, Some(&named), &[], Restored::default()).unwrap();
        assert_eq!((r.from.unwrap().taken, r.updated.len()), (None, 2));
        assert_eq!(as_card(&s, &Db::open(&s.cfg.paths.db_file()).unwrap(), A), want);
    }

    #[test]
    fn a_card_that_does_not_say_when_it_was_written_is_named() {
        let s = install("restore-undated");
        copy(&s);
        let card = s.cfg.paths.mags.join(testkit::folder(A)).join(crate::magcard::FILE_NAME);
        let text = std::fs::read_to_string(&card).unwrap();
        let undated = |l: &&str| !l.starts_with("updated_at:");
        std::fs::write(&card, text.lines().filter(undated).map(|l| format!("{l}\n")).collect::<String>()).unwrap();
        let (r, _) = restored(&s, &[]);
        assert!(!r.updated.contains(&testkit::folder(A)));
        assert!(r.problems.len() == 1 && r.problems[0].contains("does not say when"), "{:?}", r.problems);
    }

    #[test]
    fn a_mag_that_left_a_project_after_the_copy_is_not_put_back_in_it() {
        let s = install("restore-moved");
        mags::link_mag(&s.db, A, Q, "2026-12-02T08:00:00Z", "op").unwrap();
        copy(&s);
        mags::unlink_mag(&s.db, A, P, "2026-12-11T08:00:00Z", "op").unwrap();
        write_card(&s, A);
        let (_, db) = restored(&s, &[]);
        let of: Vec<String> = mags::projects_of(&db, A).unwrap().into_iter().map(|p| p.project_id).collect();
        assert_eq!(of, [Q]);
    }

    #[test]
    fn with_no_copy_the_cards_alone_give_the_mags_their_numbers_and_their_logging() {
        let s = install("restore-cards");
        // A gap in the numbers: 1, then 3.
        testkit::mag_on_disk(&s, C, P, FILES);
        std::fs::remove_dir_all(s.cfg.paths.mags.join(testkit::folder(B))).unwrap();
        work_on(&s, A);
        write_card(&s, C);
        let want: Vec<String> = [A, C].iter().map(|m| as_card(&s, &s.db, m)).collect();
        std::fs::write(s.cfg.paths.db_file(), b"not a database").unwrap();
        let (r, db) = restored(&s, &[]);
        assert_eq!(r.problems, Vec::<String>::new());
        assert!(r.from.is_none() && r.adopted.len() == 2);
        assert_eq!(std::fs::read(r.aside.unwrap()).unwrap(), b"not a database", "set aside, never deleted");
        let got: Vec<String> = [A, C].iter().map(|m| as_card(&s, &db, m)).collect();
        assert_eq!(got, want);
        assert_eq!(mags::mag_number(&db, C, P).unwrap(), Some(3));
        assert_eq!(projects::take_mag_number(&db, P).unwrap(), 4, "the next one is after the last");
        // Each clip has its number, and a proxy job, since no proxy file is there.
        let clips = mags::clips_of(&db, A).unwrap();
        assert_eq!(clips.iter().map(|c| c.number).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(crate::encoder::queue::count_queued(&db).unwrap(), 2);
    }

    #[test]
    fn a_proxy_that_is_there_is_used_and_not_made_again() {
        let s = install("restore-proxies");
        std::fs::remove_dir_all(s.cfg.paths.mags.join(testkit::folder(B))).unwrap();
        let dir = s.cfg.paths.proxies.join("db").join(testkit::folder(A)).join("A");
        std::fs::create_dir_all(&dir).unwrap();
        for c in ["C1.MP4.mp4", "C2.MP4.mp4"] {
            std::fs::write(dir.join(c), b"p").unwrap();
        }
        std::fs::remove_file(s.cfg.paths.db_file()).unwrap();
        let (_, db) = restored(&s, &[]);
        assert!(mags::clips_of(&db, A).unwrap().iter().all(|c| c.proxy_status == mags::ProxyStatus::Ready));
        assert_eq!(crate::encoder::queue::count_queued(&db).unwrap(), 0);
    }

    #[test]
    fn a_damaged_copy_is_passed_over_and_an_old_journal_does_not_reach_the_new_database() {
        let s = install("restore-damaged");
        copy(&s);
        let dir = s.cfg.paths.db_dir.join(backups::DIR);
        let newer = backups::make(&s.db, &dir, Why::Daily, copied_at() + 86_400).unwrap();
        std::fs::write(&newer, b"SQLite format 3\0 and then nothing").unwrap();
        let journal = s.cfg.paths.db_dir.join("magvault.sqlite-journal");
        std::fs::write(&journal, b"left by a crash").unwrap();
        let (r, db) = restored(&s, &[]);
        assert_eq!(r.from.unwrap().taken, Some(copied_at()));
        assert!(r.problems.len() == 1 && r.problems[0].contains("passed over"), "{:?}", r.problems);
        assert!(!journal.exists() && r.aside.unwrap().exists());
        assert_eq!(mags::all(&db).unwrap().len(), 2);
    }

    #[test]
    fn a_new_server_gets_its_database_and_its_cold_mags_from_a_zmag() {
        let s = install("restore-zmag");
        let z = zmag(&s, "zmag-01");
        let log = Log::new(&s.cfg.paths.logs);
        let pass = || crate::zmag::copy::tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z)).unwrap();
        copy(&s);
        // Auto-backup: each pass copies one mag.
        pass();
        pass();
        // The server's disks are lost: nothing but the zmag is left.
        std::fs::remove_dir_all(&s.cfg.paths.db_dir).unwrap();
        std::fs::create_dir(&s.cfg.paths.db_dir).unwrap();
        for m in [A, B] {
            std::fs::remove_dir_all(s.cfg.paths.mags.join(testkit::folder(m))).unwrap();
        }
        let (r, db) = restored(&s, std::slice::from_ref(&z));
        assert!(r.from.unwrap().path.starts_with(z.mountpoint.as_ref().unwrap()), "the zmag's copy of the database");
        assert!(r.problems.len() == 1 && r.problems[0].contains("is empty"), "{:?}", r.problems);
        assert_eq!(mags::with_status(&db, mags::MagStatus::Cold).unwrap().len(), 2);
        let placed = zstore::placements(&db).unwrap();
        assert!(placed.len() == 2 && placed.iter().all(|p| p.status == PlacementStatus::Complete), "{placed:?}");
        // And with no copy of the database either: the cards on the zmag and its manifest.
        drop(db);
        std::fs::remove_dir_all(z.mountpoint.as_ref().unwrap().join(crate::zmag::dbcopy::DIR)).unwrap();
        std::fs::remove_file(s.cfg.paths.db_file()).unwrap();
        let (r, db) = restored(&s, std::slice::from_ref(&z));
        assert_eq!((r.from.is_none(), r.adopted.len(), r.problems), (true, 2, vec![]));
        assert_eq!(zstore::complete_on(&db, "zmag-01").unwrap().len(), 2);
        assert_eq!(crate::encoder::queue::count_queued(&db).unwrap(), 0, "nothing to encode from on the server");
    }

    #[test]
    fn nothing_changes_while_serve_runs_or_when_there_is_nothing_to_restore_from() {
        let s = testkit::server("restore-refused");
        let before = std::fs::read(s.cfg.paths.db_file()).unwrap();
        let names = || {
            let mut n: Vec<_> =
                std::fs::read_dir(&s.cfg.paths.db_dir).unwrap().flatten().map(|e| e.file_name()).collect();
            n.sort();
            n
        };
        let there = names();
        let refused = |from: Option<&Path>| restore(&s.cfg, from, &[], Restored::default()).unwrap_err().into_msg();
        assert!(refused(None).contains("nothing") || refused(None).contains("no good copy"), "{}", refused(None));
        let junk = s.root.join("junk.sqlite");
        std::fs::write(&junk, b"junk").unwrap();
        refused(Some(&junk));
        // The mags' disk is not mounted at all.
        std::fs::rename(&s.cfg.paths.mags, s.root.join("mags-away")).unwrap();
        assert!(refused(None).contains("cannot list"), "{}", refused(None));
        std::fs::rename(s.root.join("mags-away"), &s.cfg.paths.mags).unwrap();
        let answers = crate::layout::client_answers_now(&s.cfg);
        std::fs::create_dir_all(&answers).unwrap();
        let alive = format!("alive {} 1 idle\n", time::now_secs());
        std::fs::write(answers.join(crate::layout::ALIVE_FILE), alive).unwrap();
        assert!(refused(None).contains("serve is running"), "{}", refused(None));
        assert_eq!(std::fs::read(s.cfg.paths.db_file()).unwrap(), before);
        assert_eq!(names(), there);
    }

    #[test]
    fn a_folder_that_cannot_be_restored_is_said_and_the_others_are() {
        let s = install("restore-one-bad");
        std::fs::write(s.cfg.paths.mags.join(testkit::folder(B)).join(crate::magcard::FILE_NAME), b"torn").unwrap();
        std::fs::remove_file(s.cfg.paths.db_file()).unwrap();
        let (r, db) = restored(&s, &[]);
        assert_eq!((r.adopted, mags::all(&db).unwrap().len()), (vec![testkit::folder(A)], 1));
        assert!(r.problems.len() == 1 && r.problems[0].contains(&testkit::folder(B)), "{:?}", r.problems);
    }
}
