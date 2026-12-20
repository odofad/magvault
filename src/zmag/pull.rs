//! Cold pull, inside serve's zmag worker (PLAN.md "Cold pull": driven by requests from the
//! Library; the wrangler docks the right zmag; the manager copies the mag back).
//!
//! Each pass looks at the open cold-pull requests, oldest first:
//! - the mag is online already: the request is complete;
//! - the mag is cold but still on the server (hot & cold): it goes back online at once;
//! - a mounted zmag holds a complete copy: the mag is copied back (one per pass);
//! - none is mounted: the request waits as "dock needed", naming the zmag holding it that
//!   was seen most recently.
//!
//! The copy: a free-space check, rsync of the zmag's whole mag folder into
//! `<incoming>/.pull-<folder>/`, every file checked against the SHA-256 stored at ingest,
//! then a rename into `mags/` and the magcard rewritten from the database with a backup
//! (PLAN.md "Conflict handling": a cold mag reappears). Last, the mag gets the mags folder's
//! group and group-writable modes, so the spool and producer groups reach it as before.
//! A failed check leaves the mag cold.

use super::store::{self, PlacementStatus};
use super::zfs::Pool;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::library::store::{OpenPull, PullStatus};
use crate::log::Log;
use crate::mag::store::{MagSize, MagStatus};
use crate::time;

/// What one pass does with a request.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// Online already, or back online without a copy.
    Done(String),
    /// Copy it back from this mounted zmag.
    Pull(String),
    /// No zmag that holds it is mounted; wait for this one (empty: none known).
    Dock(String),
}

/// Whether a mag's folder is in the server's mags folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Folder {
    OnServer,
    Gone,
}

/// What to do with a request for `m`: `folder` whether it is on the server, `zmags` the
/// zmags holding a complete copy, `mounted` the zmags mounted here.
fn step(m: &MagSize, folder: Folder, zmags: &[String], mounted: &[String]) -> Step {
    match m.status {
        MagStatus::Online => Step::Done(format!("{} is online already", m.folder)),
        _ if folder == Folder::OnServer => {
            Step::Done(format!("{} was still on the server; it is online again", m.folder))
        }
        _ => match zmags.iter().find(|z| mounted.contains(z)) {
            Some(z) => Step::Pull(z.clone()),
            None => Step::Dock(zmags.first().cloned().unwrap_or_default()),
        },
    }
}

/// One pass over the open requests (at most one copy).
pub fn tick(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) {
    if let Err(e) = pass(cfg, db, log, pools) {
        log.error("zmag", &format!("cold pull: {}", e.msg()), &[]);
    }
}

fn pass(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) -> Result<()> {
    let now = time::iso_utc(time::now_secs());
    let mags = crate::mag::store::sizes(db)?;
    let placed = store::placements(db)?;
    let mounted: Vec<String> = pools.iter().filter(|p| p.mountpoint.is_some()).map(|p| p.name.clone()).collect();
    // A request waits for the zmag seen most recently: the likeliest to still exist.
    let seen: Vec<(String, String)> = store::zmags(db)?.into_iter().map(|z| (z.id, z.last_seen_at)).collect();
    let last_seen = |z: &str| seen.iter().find(|(id, _)| id == z).map(|(_, t)| t.clone()).unwrap_or_default();
    for r in crate::library::store::open_pulls(db)?.into_iter().filter(|r| r.status != PullStatus::Pulling) {
        let Some(m) = mags.iter().find(|m| m.id == r.mag_id) else { continue };
        let mut zmags: Vec<String> = placed
            .iter()
            .filter(|p| p.mag_id == m.id && p.status == PlacementStatus::Complete)
            .map(|p| p.zmag_id.clone())
            .collect();
        zmags.sort_by_key(|z| std::cmp::Reverse(last_seen(z)));
        let folder = if cfg.paths.mags.join(&m.folder).is_dir() { Folder::OnServer } else { Folder::Gone };
        match step(m, folder, &zmags, &mounted) {
            Step::Done(why) => {
                if m.status != MagStatus::Online {
                    crate::mag::store::set_status(db, &m.id, MagStatus::Online, &now)?;
                }
                complete_all(db, &m.id, &now)?;
                log.info("zmag", &format!("cold pull of {}: {why}", m.folder));
            }
            Step::Dock(z) if r.status != PullStatus::DockNeeded || (!z.is_empty() && r.zmag_id != z) => {
                let zmag = (!z.is_empty()).then_some(z.as_str());
                crate::library::store::set_pull(db, &r.id, PullStatus::DockNeeded, zmag, None, &now)?;
                let what = if z.is_empty() { "no zmag holds a copy".to_string() } else { format!("dock {z}") };
                log.info("zmag", &format!("cold pull of {}: {what}", m.folder));
            }
            Step::Dock(_) => {}
            Step::Pull(z) => {
                if let Some(pool) = pools.iter().find(|p| p.name == z) {
                    run(cfg, db, log, &r, m, pool);
                }
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Pulls left running by a stopped serve wait again (their mag back to cold; a pull that
/// had already moved the folder in is finished by the next pass, which finds it on disk).
///
/// # Errors
/// A database error.
pub fn requeue_interrupted(db: &Db) -> Result<usize> {
    let now = time::iso_utc(time::now_secs());
    let stuck: Vec<OpenPull> =
        crate::library::store::open_pulls(db)?.into_iter().filter(|r| r.status == PullStatus::Pulling).collect();
    for r in &stuck {
        crate::library::store::set_pull(db, &r.id, PullStatus::Pending, None, None, &now)?;
        crate::mag::store::set_status(db, &r.mag_id, MagStatus::Cold, &now)?;
    }
    Ok(stuck.len())
}

/// Every open request for this mag is complete (several exports may have asked).
fn complete_all(db: &Db, mag: &str, now: &str) -> Result<()> {
    for r in crate::library::store::open_pulls(db)?.into_iter().filter(|r| r.mag_id == mag) {
        crate::library::store::set_pull(db, &r.id, PullStatus::Complete, None, None, now)?;
    }
    Ok(())
}

/// Copy the mag back from `pool` and record how it ended.
fn run(cfg: &Config, db: &Db, log: &Log, r: &OpenPull, m: &MagSize, pool: &Pool) {
    let now = || time::iso_utc(time::now_secs());
    let started = crate::library::store::set_pull(db, &r.id, PullStatus::Pulling, Some(&pool.name), None, &now())
        .and_then(|()| crate::mag::store::set_status(db, &m.id, MagStatus::Pulling, &now()));
    if let Err(e) = started {
        log.error("zmag", &format!("cold pull of {} not started: {}", m.folder, e.msg()), &[]);
        return;
    }
    log.info("zmag", &format!("cold pull of {} from {} started (rsync, whole mag)", m.folder, pool.name));
    let staging = cfg.paths.incoming.join(format!(".pull-{}", m.folder));
    let ended = copy_back(cfg, db, m, pool, &staging).and_then(|()| {
        crate::mag::store::set_status(db, &m.id, MagStatus::Online, &now())?;
        complete_all(db, &m.id, &now())
    });
    match ended {
        Ok(()) => log.info("zmag", &format!("{} pulled back from {} and verified; online", m.folder, pool.name)),
        Err(e) => {
            // The partial copy is not a mag; it is removed and the mag stays cold.
            let _ = std::fs::remove_dir_all(&staging);
            let interrupted = crate::interrupt::requested();
            let (status, msg) = if interrupted {
                (PullStatus::Pending, "serve stopped; pulled again next time".to_string())
            } else {
                (PullStatus::Failed, e.into_msg().replace('\n', " "))
            };
            let marked = crate::mag::store::set_status(db, &m.id, MagStatus::Cold, &now())
                .and_then(|()| crate::library::store::set_pull(db, &r.id, status, None, Some(&msg), &now()));
            log.error("zmag", &format!("cold pull of {} from {} failed: {msg}", m.folder, pool.name), &[]);
            if let Err(e) = marked {
                log.error("zmag", &format!("cannot record the failed pull: {}", e.msg()), &[]);
            }
        }
    }
}

/// rsync the zmag's copy into staging, check every file, move it into `mags/`, rewrite its
/// magcard from the database.
fn copy_back(cfg: &Config, db: &Db, m: &MagSize, pool: &Pool, staging: &std::path::Path) -> Result<()> {
    let Some(mount) = &pool.mountpoint else { crate::bail!("{} is not mounted", pool.name) };
    let dest = cfg.paths.mags.join(&m.folder);
    // A real folder on the zmag itself, never a link elsewhere (S4).
    let Ok(src) = super::onzmag::folder(mount, Some(&m.folder)) else {
        crate::bail!("{} has no folder for {} on the zmag itself (its copy is missing)", pool.name, m.folder);
    };
    if dest.exists() {
        crate::bail!("{} is already in the mags folder; nothing copied", m.folder);
    }
    if let Some(free) = free_bytes(&cfg.paths.incoming) {
        if free < m.size {
            crate::bail!("not enough space: {} needed, {} free", crate::util::human(m.size), crate::util::human(free));
        }
    }
    if staging.exists() {
        std::fs::remove_dir_all(staging)?;
    }
    std::fs::create_dir_all(staging)?;
    let files = crate::probe::walk(&src)?;
    let stored = crate::mag::store::files_of(db, &m.id)?;
    // The files the database does not hash (magcard, ASC MHL history, .magvault) are small;
    // a zmag that brings much more is refused before anything is copied (S8).
    let extra: u64 = files.iter().filter(|f| !stored.iter().any(|s| s.rel == f.rel)).map(|f| f.size).sum();
    if extra > SIDE_FILES_MAX {
        crate::bail!(
            "{} holds {} beside {}'s media (at most {}); nothing copied",
            pool.name,
            crate::util::human(extra),
            m.folder,
            crate::util::human(SIDE_FILES_MAX)
        );
    }
    let rels: Vec<&str> = files.iter().map(|f| f.rel.as_str()).collect();
    let list = cfg.paths.incoming.join(format!(".pull-{}.list", m.folder));
    let ui = super::copy::Progress::new(&cfg.paths.db_file(), None);
    let copied = crate::ingest::rsync_copy(&src, &rels, staging, &list, &ui);
    let _ = std::fs::remove_file(&list); // Only the file list; a leftover is rewritten next time.
    copied?;
    let expected: Vec<(&str, u64, &str)> = stored.iter().map(|f| (f.rel.as_str(), f.size, f.sha256.as_str())).collect();
    crate::ingest::verify_tree(staging, &expected, "verifying", &ui)?;
    std::fs::rename(staging, &dest)?;
    if let Some(rec) = crate::catalog::load_record(db, &m.id)? {
        crate::reconcile::rewrite_from_db(cfg, &dest, &rec)?;
    }
    share_with_group(&dest, &group_source(cfg))
}

/// The folder whose group a pulled-back mag gets: the client spool (`.incoming/.clients`,
/// group `magvault-spool`), where committed mags come from, so a pulled mag is reached as a
/// committed one is. The mags folder itself is the server user's (`magvault:magvault` on
/// elever); it is used only where there is no client spool.
fn group_source(cfg: &Config) -> std::path::PathBuf {
    let spool = crate::layout::CLIENT_SPOOL.at(cfg);
    if spool.is_dir() {
        spool
    } else {
        cfg.paths.mags.clone()
    }
}

/// Give a pulled-back mag the access a committed one has: `from`'s group, setgid
/// group-writable folders, group-writable files, nothing for others. rsync wrote it as
/// serve's user, with the zmag copy's modes.
fn share_with_group(dir: &std::path::Path, from: &std::path::Path) -> Result<()> {
    use crate::error::Context;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let gid = std::fs::metadata(from).ctx(format!("cannot read {}", from.display()))?.gid();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(path) = todo.pop() {
        let meta = std::fs::symlink_metadata(&path)?;
        if !meta.is_dir() && !meta.is_file() {
            continue;
        }
        // Through the open file, which is checked to be the one just looked at: a link put
        // in its place in between is never followed (security review 2026-12-12, S10).
        let f = std::fs::File::open(&path)?;
        let open = f.metadata()?;
        if (open.dev(), open.ino()) != (meta.dev(), meta.ino()) {
            crate::bail!("{} changed while its group was being set", path.display());
        }
        let mode = if meta.is_dir() { DIR_MODE } else { FILE_MODE };
        std::os::unix::fs::fchown(&f, None, Some(gid)).ctx(format!("cannot set the group of {}", path.display()))?;
        f.set_permissions(std::fs::Permissions::from_mode(mode))?;
        if meta.is_dir() {
            for entry in std::fs::read_dir(&path)? {
                todo.push(entry?.path());
            }
        }
    }
    Ok(())
}

/// The most a pulled mag may bring beside its hashed media: its magcard, ASC MHL history
/// and `.magvault` backups are a few megabytes even for a large mag.
const SIDE_FILES_MAX: u64 = 256 * 1024 * 1024;

/// A pulled-back mag's folders: setgid, the group may write, others nothing.
const DIR_MODE: u32 = 0o2770;
/// A pulled-back mag's files: the group may write, others nothing.
const FILE_MODE: u32 = 0o660;

/// The space left on the file system holding `path` (`df`), when it can be read.
fn free_bytes(path: &std::path::Path) -> Option<u64> {
    let out = crate::cmd::Cmd::new("df")
        .args(["-B1", "--output=avail"])
        .arg(path)
        .c_locale()
        .timeout(crate::cmd::QUICK)
        .run()
        .ok()?;
    parse_df(&out)
}

/// `df -B1 --output=avail`: a heading, then the bytes free.
fn parse_df(text: &str) -> Option<u64> {
    text.lines().nth(1)?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::super::Role;
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000f1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000f2";
    const E: &str = "cce28b9f-0000-4000-8000-0000000000f3";

    /// The export that asks for the mag.
    fn export(db: &Db) {
        let e = crate::library::store::Export {
            id: E.into(),
            name: "Cutaways".into(),
            project_id: P.into(),
            created_by: "magvault".into(),
            created_at: "t".into(),
            updated_at: "t".into(),
        };
        crate::library::store::create(db, &e).unwrap();
    }

    fn mag(status: MagStatus) -> MagSize {
        MagSize { id: M.into(), folder: "20261201_x".into(), project_id: P.into(), status, size: 3 }
    }

    #[test]
    fn what_a_pass_does_with_a_request() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(matches!(step(&mag(MagStatus::Online), Folder::Gone, &[], &[]), Step::Done(_)));
        assert_eq!(
            step(&mag(MagStatus::Cold), Folder::OnServer, &[], &[]),
            Step::Done("20261201_x was still on the server; it is online again".into())
        );
        let held = v(&["zmag-01", "zmag-02"]);
        assert_eq!(step(&mag(MagStatus::Cold), Folder::Gone, &held, &v(&["zmag-02"])), Step::Pull("zmag-02".into()));
        assert_eq!(step(&mag(MagStatus::Cold), Folder::Gone, &held, &[]), Step::Dock("zmag-01".into()));
        assert_eq!(step(&mag(MagStatus::Cold), Folder::Gone, &[], &[]), Step::Dock(String::new()));
        assert_eq!(parse_df("    Avail\n123456789\n"), Some(123456789));
        assert_eq!(parse_df("garbage"), None);
    }

    #[test]
    fn a_pulled_mag_takes_the_client_spools_group() {
        let s = testkit::server("zmag-pull-group");
        let spool = crate::layout::CLIENT_SPOOL.at(&s.cfg);
        // No client spool: the mags folder's group.
        if spool.is_dir() {
            std::fs::remove_dir_all(&spool).unwrap();
        }
        assert_eq!(group_source(&s.cfg), s.cfg.paths.mags);
        std::fs::create_dir_all(&spool).unwrap();
        assert_eq!(group_source(&s.cfg), spool);
    }

    #[test]
    fn a_cleared_mag_is_pulled_back_when_its_zmag_is_docked() {
        let s = testkit::server("zmag-pull");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        let log = Log::new(&s.cfg.paths.logs);
        // zmag-01 holds a verified copy (as serve's copy leaves it).
        let mount = s.root.join("zmags/zmag-01");
        let pool = Pool {
            name: "zmag-01".into(),
            guid: "g1".into(),
            size: 1 << 30,
            alloc: 0,
            health: "ONLINE".into(),
            role: Some(Role::Primary),
            mountpoint: Some(mount.clone()),
        };
        std::fs::create_dir_all(&mount).unwrap();
        super::super::copy::tick(&s.cfg, &s.db, &log, std::slice::from_ref(&pool)).unwrap();
        super::super::apply::queue_copy(&s.cfg, &s.db, M, "zmag-01", "magvault", "t1").unwrap();
        super::super::copy::tick(&s.cfg, &s.db, &log, std::slice::from_ref(&pool)).unwrap();
        // Evicted and cleared: cold, not on the server. An export asks for it.
        crate::mag::store::set_status(&s.db, M, MagStatus::Cold, "t2").unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        export(&s.db);
        crate::library::store::request_pull(&s.db, "r1", M, E, "magvault", "t3").unwrap();
        // An older copy on a zmag seen long ago (first by name): the request names zmag-01.
        store::seen(&s.db, "zmag-00", Role::Backup, "g0", 100, "2020-01-01T00:00:00Z").unwrap();
        store::placement_copying(&s.db, "p0", M, "zmag-00").unwrap();
        store::placement_complete(&s.db, M, "zmag-00", "2020-01-01T00:00:00Z").unwrap();
        // Not docked: dock needed, naming the zmag seen most recently.
        tick(&s.cfg, &s.db, &log, &[]);
        let r = &crate::library::store::open_pulls(&s.db).unwrap()[0];
        assert_eq!((r.status, r.zmag_id.as_str()), (PullStatus::DockNeeded, "zmag-01"));
        // Docked: copied back, checked, online; the request complete; the magcard rewritten.
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&pool));
        assert_eq!(std::fs::read(dir.join("A/C1.MP4")).unwrap(), b"one");
        assert!(dir.join(crate::magcard::FILE_NAME).is_file());
        // The group may read and write it again, like a committed mag: the spool's group.
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let gid = std::fs::metadata(group_source(&s.cfg)).unwrap().gid();
            for (p, mode) in [(dir.clone(), DIR_MODE), (dir.join("A/C1.MP4"), FILE_MODE)] {
                let meta = std::fs::metadata(&p).unwrap();
                assert_eq!((meta.permissions().mode() & 0o7777, meta.gid()), (mode, gid), "{}", p.display());
            }
            let card = std::fs::metadata(dir.join(crate::magcard::FILE_NAME)).unwrap();
            assert_eq!(card.permissions().mode() & 0o777, FILE_MODE);
        }
        assert_eq!(crate::mag::store::sizes(&s.db).unwrap()[0].status, MagStatus::Online);
        assert!(crate::library::store::open_pulls(&s.db).unwrap().is_empty());
        assert!(!s.cfg.paths.incoming.join(".pull-".to_string() + &testkit::folder(M)).exists(), "staging moved");
        let logged =
            std::fs::read_to_string(s.cfg.paths.logs.join(format!("{}.log", time::utc_date(time::now_secs()))));
        assert!(logged.unwrap().contains("pulled back from zmag-01 and verified; online"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_copy_that_fails_its_check_leaves_the_mag_cold() {
        let s = testkit::server("zmag-pull-bad");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        let log = Log::new(&s.cfg.paths.logs);
        let mount = s.root.join("zmags/zmag-01");
        // A damaged copy on the zmag (a file changed after it was copied).
        let held = mount.join("mags").join(testkit::folder(M));
        std::fs::create_dir_all(held.join("A")).unwrap();
        std::fs::write(held.join("A/C1.MP4"), b"0ne").unwrap();
        store::seen(&s.db, "zmag-01", Role::Primary, "g1", 100, "t0").unwrap();
        store::placement_copying(&s.db, "p1", M, "zmag-01").unwrap();
        store::placement_complete(&s.db, M, "zmag-01", "t0").unwrap();
        crate::mag::store::set_status(&s.db, M, MagStatus::Cold, "t2").unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        export(&s.db);
        crate::library::store::request_pull(&s.db, "r1", M, E, "magvault", "t3").unwrap();
        let pool = Pool {
            name: "zmag-01".into(),
            guid: "g1".into(),
            size: 1 << 30,
            alloc: 0,
            health: "ONLINE".into(),
            role: Some(Role::Primary),
            mountpoint: Some(mount),
        };
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&pool));
        assert_eq!(crate::mag::store::sizes(&s.db).unwrap()[0].status, MagStatus::Cold);
        assert!(!dir.exists(), "nothing half-copied in the mags folder");
        let r = crate::library::store::pulls_of(&s.db, E).unwrap();
        assert_eq!(r[0].status, PullStatus::Failed);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_zmag_that_brings_too_much_beside_the_media_is_refused_before_copying() {
        let s = testkit::server("zmag-pull-big");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        let log = Log::new(&s.cfg.paths.logs);
        let mount = s.root.join("zmags/zmag-01");
        let held = mount.join("mags").join(testkit::folder(M));
        std::fs::create_dir_all(held.join("A")).unwrap();
        std::fs::create_dir_all(held.join(".magvault")).unwrap();
        std::fs::write(held.join("A/C1.MP4"), b"one").unwrap();
        // A side file far bigger than any magcard history (sparse: no disk used).
        let big = std::fs::File::create(held.join(".magvault/filler")).unwrap();
        big.set_len(SIDE_FILES_MAX + 1).unwrap();
        store::seen(&s.db, "zmag-01", Role::Primary, "g1", 100, "t0").unwrap();
        store::placement_copying(&s.db, "p1", M, "zmag-01").unwrap();
        store::placement_complete(&s.db, M, "zmag-01", "t0").unwrap();
        crate::mag::store::set_status(&s.db, M, MagStatus::Cold, "t2").unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        export(&s.db);
        crate::library::store::request_pull(&s.db, "r1", M, E, "magvault", "t3").unwrap();
        let pool = Pool {
            name: "zmag-01".into(),
            guid: "g1".into(),
            size: 1 << 30,
            alloc: 0,
            health: "ONLINE".into(),
            role: Some(Role::Primary),
            mountpoint: Some(mount),
        };
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&pool));
        assert_eq!(crate::mag::store::sizes(&s.db).unwrap()[0].status, MagStatus::Cold);
        assert!(!dir.exists() && !s.cfg.paths.incoming.join(format!(".pull-{}", testkit::folder(M))).exists());
        let logged =
            std::fs::read_to_string(s.cfg.paths.logs.join(format!("{}.log", time::utc_date(time::now_secs()))));
        assert!(logged.unwrap().contains("beside"), "the reason is logged");
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
