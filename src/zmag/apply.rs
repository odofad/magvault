//! serve's side of the Zmag manager's requests (admin only): `zmag-copy` queues a whole-mag
//! copy to a zmag, `zmag-auto` turns auto-backup on or off. The copy itself runs in serve's
//! zmag worker (`copy`).
//!
//! Evict (PLAN.md "Becoming cold", decided 2026-12-10): `mag-evict` marks a mag cold once it
//! has complete, verified copies on two different zmags (no re-check: one may be offsite).
//! Its folder stays on the server ("hot & cold", the recycle bin) until `mag-purge` clears
//! it; `mag-unevict` puts a hot & cold mag back online.

use super::store::{self, PlacementStatus};
use super::{set_auto_backup, Auto};
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mag::store::MagStatus;
use crate::projects::{Applied, ApplyCtx, Request, RequestAction};

/// Why a Zmag manager change from another account is refused.
pub const NOT_ADMIN: &str =
    "zmags are the admin's (the account serve runs as); this account cannot copy or change them";

/// # Errors
/// The request cannot be applied (the reason is the answer).
pub fn apply_tx(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    apply(cx.cfg, cx.db, r, cx.by, cx.now).map(Applied::said)
}

fn apply(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<String> {
    let b = r.zmag()?;
    match r.action {
        RequestAction::MagEvict => return evict(cfg, db, &b.mag, now),
        RequestAction::MagUnevict => return unevict(cfg, db, &b.mag, now),
        RequestAction::MagPurge => return purge(cfg, db, &b.mag),
        RequestAction::MagPull => return super::asks::ask(cfg, db, &b.mag, &b.reason, by, now),
        RequestAction::PullCancel => return super::asks::cancel(db, &b.pull, by, now),
        RequestAction::ZmagForget => return forget(db, &b.zmag),
        RequestAction::ZmagCheck => {
            let mags: Vec<String> = std::iter::once(&b.mag).chain(&b.also).filter(|m| !m.is_empty()).cloned().collect();
            return super::check::ask(db, &b.zmag, &mags);
        }
        RequestAction::ZmagCheckStop => return super::check::stop(db, &b.zmag),
        RequestAction::DriveFailing => {
            store::mark_failing(db, &b.serial, &b.said, by, now)?;
            // For outside scripts (a message to whoever replaces drives), PLAN.md D29.
            let f = [
                ("kind", crate::events::Problem::DriveFailing.as_str().to_string()),
                ("what", format!("drive {} is failing (SMART): {}", b.serial, b.said)),
                ("serial", b.serial.clone()),
            ];
            crate::events::record(db, crate::events::Event::Problem, &f)?;
            return Ok(format!(
                "drive {} is remembered as SMART failing: red and skipped in the drive lists",
                b.serial
            ));
        }
        _ => {}
    }
    if r.action == RequestAction::ZmagAuto {
        let a = b.auto.unwrap_or_default();
        set_auto_backup(&cfg.dir, a)?;
        return Ok(match a {
            Auto::On => "auto-backup on: each mounted zmag receives the mags its role still needs".into(),
            Auto::Off => "auto-backup off: copies only when asked (c)".into(),
        });
    }
    if b.also.is_empty() {
        return queue_copy(cfg, db, &b.mag, &b.zmag, by, now);
    }
    // Several marked in the Library (PLAN.md D7): all queued, or none.
    let n = b.also.len() + 1;
    for m in std::iter::once(&b.mag).chain(&b.also) {
        queue_copy(cfg, db, m, &b.zmag, by, now)
            .map_err(|e| Error::with(e.kind(), format!("{}; none of the {n} copies was queued", e.msg())))?;
    }
    Ok(format!("copies of {n} mags to {} queued: rsync of each whole mag, then a hash check", b.zmag))
}

/// A whole-mag copy of `mag` to `zmag`, queued.
///
/// # Errors
/// The mag is not online on the server, the zmag is not a local one, the mag is already
/// there or on its way.
pub fn queue_copy(cfg: &Config, db: &Db, mag: &str, zmag: &str, by: &str, now: &str) -> Result<String> {
    let Some(m) = crate::mag::store::sizes(db)?.into_iter().find(|m| m.id == mag) else {
        crate::bail!("no mag {mag}");
    };
    if m.status != MagStatus::Online {
        crate::bail!("{} is not online on the server ({}); only online mags are copied", m.folder, state_of(cfg, &m));
    }
    if !cfg.paths.mags.join(&m.folder).is_dir() {
        crate::bail!("{} is not in the mags folder on the server; nothing to copy", m.folder);
    }
    let Some(z) = store::zmags(db)?.into_iter().find(|z| z.id == zmag) else {
        crate::bail!("{zmag} is not a zmag serve has seen; plug it in and wait for it to show");
    };
    if !z.is_local() {
        crate::bail!("{zmag} is on the remote station {}; remote zmags are status only here", z.station);
    }
    let on = store::placements(db)?.into_iter().find(|p| p.mag_id == mag && p.zmag_id == zmag);
    if let Some(p) = on.filter(|p| p.status == PlacementStatus::Complete) {
        crate::bail!("{} is already on {zmag} (copy {})", m.folder, p.copy_number.unwrap_or(0));
    }
    if store::has_open_job(db, mag, zmag)? {
        crate::bail!("a copy of {} to {zmag} is already queued", m.folder);
    }
    store::queue(db, &crate::util::uuid_v4()?, mag, zmag, m.size as i64, by, now)?;
    Ok(format!("copy of {} to {zmag} ({}) queued: rsync of the whole mag, then a hash check", m.folder, z.role))
}

/// The zmags holding a complete copy of `mag`, each once.
fn copies(db: &Db, mag: &str) -> Result<Vec<String>> {
    let mut z: Vec<String> = store::placements(db)?
        .into_iter()
        .filter(|p| p.mag_id == mag && p.status == PlacementStatus::Complete)
        .map(|p| p.zmag_id)
        .collect();
    z.dedup();
    Ok(z)
}

fn mag_of(db: &Db, mag: &str) -> Result<crate::mag::store::MagSize> {
    match crate::mag::store::sizes(db)?.into_iter().find(|m| m.id == mag) {
        Some(m) => Ok(m),
        None => crate::bail!("no mag {mag}"),
    }
}

/// Two complete copies on different zmags, or why not.
fn two_copies(db: &Db, m: &crate::mag::store::MagSize) -> Result<Vec<String>> {
    let z = copies(db, &m.id)?;
    if z.len() < 2 {
        crate::bail!(
            "{} has {} verified zmag copy(ies){}; evicting needs copies on two different zmags",
            m.folder,
            z.len(),
            if z.is_empty() { String::new() } else { format!(" ({})", z.join(", ")) }
        );
    }
    Ok(z)
}

/// The mag's state as the screens have it: an evicted one still on the server is `hot & cold`.
fn state_of(cfg: &Config, m: &crate::mag::store::MagSize) -> String {
    if m.status == MagStatus::Cold && cfg.paths.mags.join(&m.folder).is_dir() {
        return "hot & cold".into();
    }
    m.status.to_string()
}

/// `mag-evict`: online, on disk, two copies → cold (the folder stays).
fn evict(cfg: &Config, db: &Db, mag: &str, now: &str) -> Result<String> {
    let m = mag_of(db, mag)?;
    if m.status != MagStatus::Online || !cfg.paths.mags.join(&m.folder).is_dir() {
        crate::bail!("{} is not online on the server ({}); only an online mag is evicted", m.folder, state_of(cfg, &m));
    }
    let z = two_copies(db, &m)?;
    crate::mag::store::set_status(db, mag, MagStatus::Cold, now)?;
    Ok(format!(
        "{} is hot & cold (copies on {}): its folder stays on the server until it is cleared from the recycle bin",
        m.folder,
        z.join(", ")
    ))
}

/// `mag-unevict`: a cold mag still on disk goes back online (nothing is copied).
fn unevict(cfg: &Config, db: &Db, mag: &str, now: &str) -> Result<String> {
    let m = mag_of(db, mag)?;
    if m.status != MagStatus::Cold {
        crate::bail!("{} is not cold ({})", m.folder, m.status);
    }
    if !cfg.paths.mags.join(&m.folder).is_dir() {
        crate::bail!("{} is no longer on the server (cleared); it comes back by a cold pull", m.folder);
    }
    crate::mag::store::set_status(db, mag, MagStatus::Online, now)?;
    Ok(format!("{} is online again (it was still on the server)", m.folder))
}

/// Where a cleared mag's folder waits for the root helper (`zmag-clear`) to delete it.
pub fn clearing_name(folder: &str) -> String {
    format!("{}{folder}", crate::shared::zmag_rules::CLEARING)
}

/// `zmag-forget`: a zmag gone for good (not plugged in here): its copies stop counting.
fn forget(db: &Db, zmag: &str) -> Result<String> {
    let Some(z) = store::zmags(db)?.into_iter().find(|z| z.id == zmag) else {
        crate::bail!("no zmag {zmag}");
    };
    if z.is_forgotten() {
        crate::bail!("{zmag} is forgotten already");
    }
    let n = store::forget(db, zmag)?;
    Ok(format!("{zmag} forgotten: its {n} copy(ies) no longer count (they come back only by copying again)"))
}

/// `mag-purge`: clear a hot & cold mag's working copy. Checked against the database only
/// (cold, two complete copies still recorded, no copy or pull of it under way); the folder
/// name must be a mag folder name directly under the mags root. The folder is renamed in
/// one step to `.clearing-<folder>` (nothing is half-deleted; Magvault sees it gone), and
/// the root helper deletes it: the camera folders inside belong to the client account.
fn purge(cfg: &Config, db: &Db, mag: &str) -> Result<String> {
    let m = mag_of(db, mag)?;
    if m.status != MagStatus::Cold {
        crate::bail!("{} is not cold ({}); only an evicted mag is cleared", m.folder, m.status);
    }
    let z = two_copies(db, &m)?;
    if store::jobs(db, 0)?.iter().any(|j| j.mag_id == mag) {
        crate::bail!("a zmag copy of {} is queued or running; clear it after", m.folder);
    }
    if crate::library::store::open_pulls(db)?.iter().any(|p| p.mag_id == mag) {
        crate::bail!("{} has an open cold-pull request; it is about to come back online", m.folder);
    }
    if !crate::shared::zmag_rules::valid_mag_folder(&m.folder) {
        crate::bail!("{:?} is not a mag folder name; nothing is cleared", m.folder);
    }
    let dir = cfg.paths.mags.join(&m.folder);
    let waiting = cfg.paths.mags.join(clearing_name(&m.folder));
    if waiting.exists() {
        crate::bail!("an earlier clear of {} still waits to be deleted (recycle bin, x)", m.folder);
    }
    if !dir.is_dir() {
        crate::bail!("{} is not on the server (already cleared)", m.folder);
    }
    std::fs::rename(&dir, &waiting).map_err(|e| {
        crate::error::Error::with(
            crate::error::ErrorKind::Io,
            format!("{} not cleared (nothing deleted): {e}", dir.display()),
        )
    })?;
    // No reading program needs it any more (D36); the helper deletes it as root.
    if let Err(e) = std::fs::set_permissions(&waiting, std::os::unix::fs::PermissionsExt::from_mode(0o700)) {
        crate::log::dbg("zmag", &format!("{} not closed: {e}", waiting.display()));
    }
    Ok(format!(
        "{} cleared from the server; its {} are deleted next (sudo); its copies stay on {}",
        m.folder,
        crate::util::human(m.size),
        z.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::super::Role;
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    const N: &str = "cce28b9f-0000-4000-8000-0000000000b3";

    /// A request of `action` on `mag`, with `name` as the action means it (a zmag, on or off,
    /// or a serial).
    fn req(action: RequestAction, mag: &str, name: &str) -> Request {
        let mut r = Request::new(action).unwrap();
        let b = r.zmag_mut();
        b.mag = mag.into();
        match action {
            RequestAction::ZmagAuto => b.auto = Auto::parse_word(name),
            RequestAction::DriveFailing => b.serial = name.into(),
            _ => b.zmag = name.into(),
        }
        r
    }

    #[test]
    fn a_copy_is_queued_once_for_an_online_mag_and_a_local_zmag() {
        let s = testkit::server("zmag-apply");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        testkit::mag(&s.db, N, P, &[("A/C1.MP4", b"one")]);
        let ap = |r: &Request| apply(&s.cfg, &s.db, r, "magvault", "t1").map_err(|e| e.into_msg());
        let copy = req(RequestAction::ZmagCopy, M, "zmag-01");
        assert!(ap(&copy).unwrap_err().contains("not a zmag serve has seen"));
        store::seen(&s.db, "zmag-01", Role::Primary, "g1", 100, "t0").unwrap();
        let said = ap(&copy).unwrap();
        assert!(said.starts_with(&format!("copy of {} to zmag-01 (primary) queued", testkit::folder(M))), "{said}");
        assert!(ap(&copy).unwrap_err().contains("already queued"));
        let off = ap(&req(RequestAction::ZmagCopy, N, "zmag-01")).unwrap_err();
        assert!(off.contains("is not in the mags folder on the server"), "{off}");
        s.db.execute("UPDATE zmags SET station = 'elever-2' WHERE id = 'zmag-01'", &[]).unwrap();
        assert!(ap(&copy).unwrap_err().contains("remote zmags are status only here"));
        // Auto-backup on and off, in magvault.conf.
        assert!(ap(&req(RequestAction::ZmagAuto, "", "on")).unwrap().starts_with("auto-backup on"));
        assert_eq!(super::super::auto_backup(&s.cfg.dir).unwrap(), Auto::On);
        assert!(ap(&req(RequestAction::ZmagAuto, "", "off")).unwrap().starts_with("auto-backup off"));
        assert_eq!(super::super::auto_backup(&s.cfg.dir).unwrap(), Auto::Off);
        // The request file checks the fields.
        let bad = Request::parse(&req(RequestAction::ZmagCopy, M, "tank").render()).unwrap_err().into_msg();
        assert!(bad.contains("is not a zmag name"), "{bad}");
        let maybe = req(RequestAction::ZmagAuto, "", "on").render().replace("name: on", "name: maybe");
        let bad = Request::parse(&maybe).unwrap_err().into_msg();
        assert!(bad.contains("takes on or off"), "{bad}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn copies_of_several_mags_are_all_queued_or_none() {
        let s = testkit::server("zmag-apply-several");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        testkit::mag(&s.db, N, P, &[("A/C1.MP4", b"one")]);
        store::seen(&s.db, "zmag-01", Role::Primary, "g1", 100, "t0").unwrap();
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        let both = Request::zmag_copy(M, "zmag-01").unwrap().with_mags(&[N.into()]);
        let why = crate::projects::apply(&s.cfg, &s.db, &log, &both, "odofad").unwrap_err();
        assert!(why.msg().ends_with("nothing to copy; none of the 2 copies was queued"), "{}", why.msg());
        assert!(!store::has_open_job(&s.db, M, "zmag-01").unwrap(), "the first one neither");
        std::fs::create_dir_all(s.cfg.paths.mags.join(testkit::folder(N))).unwrap();
        let (said, _) = crate::projects::apply(&s.cfg, &s.db, &log, &both, "odofad").unwrap();
        assert!(said.starts_with("copies of 2 mags to zmag-01 queued"), "{said}");
        assert!([M, N].iter().all(|m| store::has_open_job(&s.db, m, "zmag-01").unwrap()));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn evict_needs_two_copies_keeps_the_folder_and_the_bin_clears_it() {
        let s = testkit::server("zmag-evict");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        let ap = |a: RequestAction| apply(&s.cfg, &s.db, &req(a, M, ""), "magvault", "t1").map_err(|e| e.into_msg());
        let status = || crate::mag::store::sizes(&s.db).unwrap()[0].status;
        for (z, role) in [("zmag-01", Role::Primary), ("zmag-02", Role::Backup)] {
            store::seen(&s.db, z, role, &format!("g-{z}"), 100, "t0").unwrap();
        }
        store::placement_copying(&s.db, "p1", M, "zmag-01").unwrap();
        store::placement_complete(&s.db, M, "zmag-01", "t0").unwrap();
        let one = ap(RequestAction::MagEvict).unwrap_err();
        assert!(
            one.contains("has 1 verified zmag copy(ies) (zmag-01); evicting needs copies on two different zmags"),
            "{one}"
        );
        store::placement_copying(&s.db, "p2", M, "zmag-02").unwrap();
        store::placement_complete(&s.db, M, "zmag-02", "t0").unwrap();
        let said = ap(RequestAction::MagEvict).unwrap();
        assert!(said.ends_with("is hot & cold (copies on zmag-01, zmag-02): its folder stays on the server until it is cleared from the recycle bin"), "{said}");
        assert_eq!(status(), MagStatus::Cold);
        assert!(dir.is_dir(), "hot & cold: still on disk");
        assert!(ap(RequestAction::MagEvict).unwrap_err().contains("is not online"));
        // Un-evict: back online with nothing copied; evict again.
        assert!(ap(RequestAction::MagUnevict).unwrap().ends_with("is online again (it was still on the server)"));
        assert_eq!(status(), MagStatus::Online);
        assert!(ap(RequestAction::MagPurge).unwrap_err().contains("only an evicted mag is cleared"));
        ap(RequestAction::MagEvict).unwrap();
        // A copy of it queued: not cleared yet.
        store::queue(&s.db, "j1", M, "zmag-02", 3, "magvault", "t2").unwrap();
        assert!(ap(RequestAction::MagPurge).unwrap_err().contains("is queued or running"));
        store::set_status(&s.db, "j1", store::CopyJobStatus::Cancelled, None, "t3").unwrap();
        let cleared = ap(RequestAction::MagPurge).unwrap();
        assert!(
            cleared.contains("cleared from the server") && cleared.ends_with("its copies stay on zmag-01, zmag-02"),
            "{cleared}"
        );
        assert!(!dir.exists());
        let waiting = s.cfg.paths.mags.join(clearing_name(&testkit::folder(M)));
        assert!(waiting.join("A/C1.MP4").is_file(), "renamed whole, for the helper to delete");
        assert_eq!(status(), MagStatus::Cold, "cold: placements stay for a cold pull");
        assert!(ap(RequestAction::MagUnevict).unwrap_err().contains("comes back by a cold pull"));
        assert!(ap(RequestAction::MagPurge).unwrap_err().contains("still waits to be deleted"));
        std::fs::remove_dir_all(&waiting).unwrap();
        assert!(ap(RequestAction::MagPurge).unwrap_err().contains("already cleared"));
        // Forgetting zmag-02: M's copy there stops counting.
        let f = req(RequestAction::ZmagForget, "", "zmag-02");
        let said = apply(&s.cfg, &s.db, &f, "magvault", "t4").unwrap();
        assert_eq!(said, "zmag-02 forgotten: its 1 copy(ies) no longer count (they come back only by copying again)");
        assert!(apply(&s.cfg, &s.db, &f, "magvault", "t4").unwrap_err().into_msg().contains("forgotten already"));
        assert_eq!(copies(&s.db, M).unwrap(), ["zmag-01"]);
        // A drive SMART calls failing is remembered by serial, once however often it is said.
        let mut d = req(RequestAction::DriveFailing, "", "Z1Z91EMK");
        d.zmag_mut().said = "dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used".into();
        assert!(apply(&s.cfg, &s.db, &d, "magvault", "t5").unwrap().contains("Z1Z91EMK is remembered"));
        apply(&s.cfg, &s.db, &d, "magvault", "t6").unwrap();
        assert_eq!(store::failing(&s.db).unwrap().into_iter().collect::<Vec<_>>(), ["Z1Z91EMK"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
