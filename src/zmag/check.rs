//! Checking the copies on a zmag again, when the admin asks (`zmag-check`): the zmag worker
//! reads every file of a copy and compares it with the SHA-256 stored at ingest, as it did
//! when the copy was made. One mag a pass, after the copies and pulls. A copy that is wrong or
//! cannot be read is marked suspect: it no longer counts, and copying the mag there again
//! puts it right.
//!
//! Two checks nobody has to ask for: of the copies on a zmag that is docked and were last
//! found right half a year ago or longer ([`Docked`]), and of every copy after a drive of
//! the zmag was replaced (`helper::run_logged` asks). They wait while the pool rebuilds.

use super::store::{self, PlacementStatus};
use super::zfs::Pool;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, ErrorKind, Result};
use crate::log::Log;
use crate::mag::store::MagSize;
use crate::time;
use crate::ui::Ui;
use std::collections::BTreeSet;

/// `zmag-check`: ask for a check of these mags' copies on `zmag`, or of all of them. A zmag
/// not plugged in is checked when it is.
///
/// # Errors
/// No such zmag here, a named mag without a complete copy on it (then none is asked for), or
/// nothing on it to check.
pub fn ask(db: &Db, zmag: &str, mags: &[String]) -> Result<String> {
    let Some(z) = store::zmags(db)?.into_iter().find(|z| z.id == zmag) else { crate::bail!("no zmag {zmag}") };
    if z.is_forgotten() {
        crate::bail!("{zmag} is forgotten: its copies do not count");
    }
    if !z.is_local() {
        crate::bail!("{zmag} is on the remote station {}; remote zmags are status only here", z.station);
    }
    let on = store::complete_on(db, zmag)?;
    if let Some(m) = mags.iter().find(|m| !on.contains(m)) {
        let all = crate::mag::store::sizes(db)?;
        let name = all.iter().find(|x| x.id == *m).map_or(m.as_str(), |x| x.folder.as_str());
        crate::bail!("{name} has no complete copy on {zmag}; nothing is checked");
    }
    let n = store::ask_check(db, zmag, mags)?;
    if n == 0 {
        crate::bail!("no complete copy on {zmag}: nothing to check");
    }
    Ok(format!("check of {} on {zmag} queued: every file's hash, one mag at a time", crate::util::count(n, "copy")))
}

/// `zmag-check-stop`: the checks still to come are dropped (one that runs ends by itself).
///
/// # Errors
/// None is asked for, or a database error.
pub fn stop(db: &Db, zmag: &str) -> Result<String> {
    match store::drop_checks(db, zmag)? {
        0 => crate::bail!("no check of {zmag} is asked for"),
        n => Ok(format!("checks of {zmag} stopped: {} not checked", crate::util::count(n, "copy"))),
    }
}

/// A copy last found right longer ago than this is checked when its zmag is docked.
const OLD_SECS: i64 = 183 * 86_400;

/// The zmags mounted at the last look, so a zmag that comes is told from one that stays: a
/// check that was stopped is not asked for again while the zmag stays.
#[derive(Default)]
pub struct Docked(BTreeSet<String>);

impl Docked {
    /// Ask for the check of the old copies on each zmag that was docked since the last look
    /// (at serve's start: on every zmag here).
    pub fn ask_for_the_old(&mut self, db: &Db, log: &Log, pools: &[Pool]) {
        let here = pools.iter().filter(|p| p.mountpoint.is_some()).map(|p| p.name.clone()).collect::<BTreeSet<_>>();
        for zmag in here.difference(&self.0) {
            match ask_old(db, zmag, time::now_secs()) {
                Ok(0) => {}
                Ok(n) => {
                    log.info("zmag", &format!("{zmag}: {n} of its copies not checked for half a year; checked now"))
                }
                Err(e) => log.error("zmag", &format!("{zmag}: its old copies not found: {}", e.msg()), &[]),
            }
        }
        self.0 = here;
    }
}

/// Ask for a check of the copies on `zmag` that are old at `now`; how many.
fn ask_old(db: &Db, zmag: &str, now: i64) -> Result<usize> {
    let since = time::iso_utc(now - OLD_SECS);
    let old: Vec<String> = store::placements(db)?
        .into_iter()
        .filter(|p| p.zmag_id == zmag && p.status == PlacementStatus::Complete && !p.check_asked)
        .filter(|p| p.verified_at < since)
        .map(|p| p.mag_id)
        .collect();
    // None named would be all of them.
    if old.is_empty() {
        return Ok(0);
    }
    store::ask_check(db, zmag, &old)
}

/// Whether the pool rebuilds a drive now: its copies are read once that is over.
fn rebuilds(pool: &Pool) -> bool {
    match super::zfs::status(&pool.name) {
        Ok(s) => s.rebuilds(),
        Err(e) => {
            crate::log::dbg("zmag", &format!("{}: its state is not read: {}", pool.name, e.msg()));
            false
        }
    }
}

/// Check the next copy asked for on a zmag mounted here.
pub fn tick(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) {
    if let Err(e) = next(cfg, db, log, pools) {
        log.error("zmag", &format!("the checks asked for wait: {}", e.msg()), &[]);
    }
}

fn next(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) -> Result<()> {
    let mut asked = store::placements(db)?;
    asked.retain(|p| p.check_asked && p.status == PlacementStatus::Complete);
    let mut here = pools.iter().filter(|p| p.mountpoint.is_some()).filter_map(|pool| {
        let first = asked.iter().find(|p| p.zmag_id == pool.name)?;
        Some((first.mag_id.clone(), pool))
    });
    let Some((mag, pool)) = here.find(|(_, pool)| !rebuilds(pool)) else { return Ok(()) };
    let Some(m) = crate::mag::store::sizes(db)?.into_iter().find(|m| m.id == mag) else { return Ok(()) };
    log.info("zmag", &format!("{}: checking its copy of {}: every file's hash", pool.name, m.folder));
    let ui = super::copy::Progress::of_check(&cfg.paths.db_file(), &m.id, &pool.name);
    let Err(e) = reread(db, &m, pool, &ui) else {
        store::set_checked(db, &m.id, &pool.name, &time::iso_utc(time::now_secs()))?;
        log.info("zmag", &format!("{}: its copy of {} is checked: every hash is right", pool.name, m.folder));
        return Ok(());
    };
    if ui.stopped() {
        log.info("zmag", &format!("{}: the check of {} was stopped", pool.name, m.folder));
        return Ok(());
    }
    let Some(why) = fault(pool, &m, &e) else {
        log.info("zmag", &format!("{}: the check of {} was cut short; it starts over", pool.name, m.folder));
        return Ok(());
    };
    store::suspect(db, &pool.name, Some(&m.id), &format!("{why} (check)"))?;
    let what = format!("{}: its copy of {} {why} and no longer counts", pool.name, m.folder);
    // The files it is about, one a line.
    let files: Vec<String> = e.msg().lines().skip(1).map(|l| l.trim().to_string()).collect();
    log.error("zmag", &what, &if files.is_empty() { vec![e.msg().to_string()] } else { files });
    Ok(())
}

/// What [`reread`]'s error says of the copy; `None` when it says nothing: serve stops, or the
/// zmag went away meanwhile.
pub(super) fn fault(pool: &Pool, m: &MagSize, e: &Error) -> Option<&'static str> {
    let there = pool.mountpoint.as_ref().is_some_and(|d| super::onzmag::folder(d, Some(&m.folder)).is_ok());
    if crate::interrupt::requested() || !there {
        return None;
    }
    Some(if e.kind() == ErrorKind::Integrity { "does not match the stored SHA-256" } else { "cannot be read" })
}

/// Read every file of the copy on the zmag itself and compare it with its stored hash.
///
/// # Errors
/// [`ErrorKind::Integrity`]: a file is missing, more than there should be, or different; any
/// other: it could not be read.
pub(super) fn reread(db: &Db, m: &MagSize, pool: &Pool, ui: &dyn Ui) -> Result<()> {
    let Some(mount) = &pool.mountpoint else { crate::bail!("{} is not mounted", pool.name) };
    let src = super::onzmag::folder(mount, Some(&m.folder))?;
    let stored = crate::mag::store::files_of(db, &m.id)?;
    let want: Vec<(&str, u64, &str)> = stored.iter().map(|f| (f.rel.as_str(), f.size, f.sha256.as_str())).collect();
    crate::ingest::verify_tree(&src, &want, "verifying", ui)
}

#[cfg(test)]
mod tests {
    use super::super::Role;
    use super::*;
    use crate::projects::{Kind, Request};
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000f1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000f2";
    const N: &str = "cce28b9f-0000-4000-8000-0000000000f3";

    /// Two mags with a copy each on a mounted zmag-01.
    fn install(name: &str) -> (testkit::Server, Pool) {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let mount = s.root.join("zmags/zmag-01");
        store::seen(&s.db, "zmag-01", Role::Primary, "g1", 100, "t0").unwrap();
        for (id, bytes) in [(M, b"one"), (N, b"two")] {
            testkit::mag(&s.db, id, P, &[("A/C1.MP4", bytes)]);
            let held = mount.join("mags").join(testkit::folder(id)).join("A");
            std::fs::create_dir_all(&held).unwrap();
            std::fs::write(held.join("C1.MP4"), bytes).unwrap();
            store::placement_copying(&s.db, id, id, "zmag-01").unwrap();
            store::placement_complete(&s.db, id, "zmag-01", "t0").unwrap();
        }
        let pool = Pool {
            name: "zmag-01".into(),
            guid: "g1".into(),
            size: 1 << 30,
            alloc: 0,
            health: "ONLINE".into(),
            role: Some(Role::Primary),
            mountpoint: Some(mount),
        };
        (s, pool)
    }

    fn on(s: &testkit::Server, mag: &str) -> store::Placement {
        store::placements(&s.db).unwrap().into_iter().find(|p| p.mag_id == mag).unwrap()
    }

    #[test]
    fn every_copy_is_checked_one_a_pass_and_a_damaged_one_no_longer_counts() {
        let (s, pool) = install("zmag-check");
        let log = Log::new(&s.cfg.paths.logs);
        let pass = || tick(&s.cfg, &s.db, &log, std::slice::from_ref(&pool));
        // Same size, other bytes.
        let file = pool.mountpoint.as_ref().unwrap().join("mags").join(testkit::folder(N)).join("A/C1.MP4");
        std::fs::write(&file, b"tw0").unwrap();
        pass();
        assert_eq!(on(&s, N).status, PlacementStatus::Complete, "nothing is read unasked");
        assert!(ask(&s.db, "zmag-01", &[]).unwrap().starts_with("check of 2 copies on zmag-01 queued"));
        // Not plugged in: it waits.
        tick(&s.cfg, &s.db, &log, &[]);
        assert!(on(&s, M).check_asked && on(&s, N).check_asked);
        pass();
        assert!(!on(&s, M).check_asked && on(&s, N).check_asked, "one a pass");
        assert_eq!(on(&s, M).status, PlacementStatus::Complete);
        assert_ne!(on(&s, M).verified_at, "t0", "checked now");
        pass();
        let bad = on(&s, N);
        assert_eq!((bad.status, bad.check_asked), (PlacementStatus::Suspect, false));
        assert_eq!(bad.error, "does not match the stored SHA-256 (check)");
        let text = testkit::log_text(&s.cfg.paths.logs);
        assert!(text.contains("SHA-256 mismatch: A/C1.MP4"), "the file is named: {text}");
        assert!(text.contains("is checked: every hash is right"), "{text}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn old_copies_are_checked_once_when_their_zmag_is_docked() {
        let (s, pool) = install("zmag-check-old");
        let log = Log::new(&s.cfg.paths.logs);
        store::set_checked(&s.db, M, "zmag-01", "2026-01-01T00:00:00Z").unwrap();
        store::set_checked(&s.db, N, "zmag-01", &time::iso_utc(time::now_secs())).unwrap();
        let mut docked = Docked::default();
        let mut look = |pools: &[Pool]| {
            docked.ask_for_the_old(&s.db, &log, pools);
            (on(&s, M).check_asked, on(&s, N).check_asked)
        };
        let here = std::slice::from_ref(&pool);
        assert_eq!(look(here), (true, false), "only the old one");
        stop(&s.db, "zmag-01").unwrap();
        assert_eq!(look(here), (false, false), "stopped, and not asked for again while it stays");
        look(&[]);
        assert_eq!(look(here), (true, false), "docked again");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_check_that_is_stopped_ends_and_the_copy_still_counts() {
        let (s, pool) = install("zmag-check-stopped");
        ask(&s.db, "zmag-01", &[M.into()]).unwrap();
        let size = crate::mag::store::sizes(&s.db).unwrap().into_iter().find(|m| m.id == M).unwrap();
        let ui = super::super::copy::Progress::of_check(&s.cfg.paths.db_file(), M, "zmag-01");
        ui.progress("verifying", 0, 1);
        assert!(!ui.stopped());
        stop(&s.db, "zmag-01").unwrap();
        let ui = super::super::copy::Progress::of_check(&s.cfg.paths.db_file(), M, "zmag-01");
        ui.progress("verifying", 0, 1);
        assert!(ui.stopped());
        let e = reread(&s.db, &size, &pool, &ui).unwrap_err();
        assert!(e.msg().contains("stopped"), "{}", e.msg());
        assert_eq!(on(&s, M).status, PlacementStatus::Complete);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_check_is_asked_of_named_mags_all_or_none_and_stopped() {
        let (s, _) = install("zmag-check-ask");
        let err = |r: Result<String>| r.unwrap_err().into_msg();
        assert_eq!(err(ask(&s.db, "zmag-09", &[])), "no zmag zmag-09");
        store::suspect(&s.db, "zmag-01", Some(N), "x").unwrap();
        assert!(err(ask(&s.db, "zmag-01", &[M.into(), N.into()])).ends_with("nothing is checked"));
        assert!(!on(&s, M).check_asked, "the first neither");
        assert!(err(stop(&s.db, "zmag-01")).contains("no check"));
        ask(&s.db, "zmag-01", &[M.into()]).unwrap();
        assert!(stop(&s.db, "zmag-01").unwrap().ends_with("1 copy not checked"));
        assert!(!on(&s, M).check_asked);
        // A forgotten zmag's copies do not count: nothing to check, and none stays asked for.
        ask(&s.db, "zmag-01", &[M.into()]).unwrap();
        store::forget(&s.db, "zmag-01").unwrap();
        assert!(!on(&s, M).check_asked);
        assert!(err(ask(&s.db, "zmag-01", &[])).contains("forgotten"));
        // Only the admin's requests get here, with a zmag's name.
        assert!(Request::zmag_check("zmag-01", &[]).unwrap().action.is_admin_only());
        assert!(Request::parse(&Request::zmag_check("tank", &[]).unwrap().render()).is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
