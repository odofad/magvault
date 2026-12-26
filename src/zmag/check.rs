//! Checking the copies on a zmag again, when the admin asks (`zmag-check`): the zmag worker
//! reads every file of a copy and compares it with the SHA-256 stored at ingest, as it did
//! when the copy was made. One mag a pass, after the copies and pulls. A copy that is wrong or
//! cannot be read is marked suspect: it no longer counts, and copying the mag there again
//! puts it right.

use super::store::{self, PlacementStatus};
use super::zfs::Pool;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, ErrorKind, Result};
use crate::log::Log;
use crate::mag::store::MagSize;
use crate::time;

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
    Ok(format!("check of {n} copy(ies) on {zmag} queued: every file's hash, one mag at a time"))
}

/// `zmag-check-stop`: the checks still to come are dropped (one that runs ends by itself).
///
/// # Errors
/// None is asked for, or a database error.
pub fn stop(db: &Db, zmag: &str) -> Result<String> {
    match store::drop_checks(db, zmag)? {
        0 => crate::bail!("no check of {zmag} is asked for"),
        n => Ok(format!("checks of {zmag} stopped: {n} copy(ies) not checked")),
    }
}

/// Check the next copy asked for on a zmag mounted here.
pub fn tick(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) {
    if let Err(e) = next(cfg, db, log, pools) {
        log.error("zmag", &format!("the checks asked for wait: {}", e.msg()), &[]);
    }
}

fn next(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) -> Result<()> {
    let asked = store::placements(db)?.into_iter().filter(|p| p.check_asked && p.status == PlacementStatus::Complete);
    let found = asked.into_iter().find_map(|p| super::copy::mounted(pools, &p.zmag_id).map(|pool| (p.mag_id, pool)));
    let Some((mag, pool)) = found else { return Ok(()) };
    let Some(m) = crate::mag::store::sizes(db)?.into_iter().find(|m| m.id == mag) else { return Ok(()) };
    log.info("zmag", &format!("{}: checking its copy of {}: every file's hash", pool.name, m.folder));
    let Err(e) = reread(cfg, db, &m, pool) else {
        store::set_checked(db, &m.id, &pool.name, &time::iso_utc(time::now_secs()))?;
        log.info("zmag", &format!("{}: its copy of {} is checked: every hash is right", pool.name, m.folder));
        return Ok(());
    };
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
pub(super) fn reread(cfg: &Config, db: &Db, m: &MagSize, pool: &Pool) -> Result<()> {
    let Some(mount) = &pool.mountpoint else { crate::bail!("{} is not mounted", pool.name) };
    let src = super::onzmag::folder(mount, Some(&m.folder))?;
    let stored = crate::mag::store::files_of(db, &m.id)?;
    let want: Vec<(&str, u64, &str)> = stored.iter().map(|f| (f.rel.as_str(), f.size, f.sha256.as_str())).collect();
    let ui = super::copy::Progress::new(&cfg.paths.db_file(), None);
    crate::ingest::verify_tree(&src, &want, "verifying", &ui)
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
        assert!(ask(&s.db, "zmag-01", &[]).unwrap().starts_with("check of 2 copy(ies) on zmag-01 queued"));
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
    fn a_check_is_asked_of_named_mags_all_or_none_and_stopped() {
        let (s, _) = install("zmag-check-ask");
        let err = |r: Result<String>| r.unwrap_err().into_msg();
        assert_eq!(err(ask(&s.db, "zmag-09", &[])), "no zmag zmag-09");
        store::suspect(&s.db, "zmag-01", Some(N), "x").unwrap();
        assert!(err(ask(&s.db, "zmag-01", &[M.into(), N.into()])).ends_with("nothing is checked"));
        assert!(!on(&s, M).check_asked, "the first neither");
        assert!(err(stop(&s.db, "zmag-01")).contains("no check"));
        ask(&s.db, "zmag-01", &[M.into()]).unwrap();
        assert!(stop(&s.db, "zmag-01").unwrap().ends_with("1 copy(ies) not checked"));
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
