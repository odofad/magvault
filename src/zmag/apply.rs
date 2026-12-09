//! serve's side of the Zmag manager's requests (admin only): `zmag-copy` queues a whole-mag
//! copy to a zmag, `zmag-auto` turns auto-backup on or off. The copy itself runs in serve's
//! zmag worker (`copy`).

use super::store::{self, PlacementStatus};
use super::{set_auto_backup, Auto};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::mag::store::MagStatus;
use crate::projects::{Request, RequestAction};

/// Why a Zmag manager change from another account is refused.
pub const NOT_ADMIN: &str =
    "zmags are the admin's (the account serve runs as); this account cannot copy or change them";

/// # Errors
/// The request cannot be applied (the reason is the answer).
pub fn apply_tx(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<String> {
    if r.action == RequestAction::ZmagAuto {
        let a = Auto::parse_word(&r.name).unwrap_or_default();
        set_auto_backup(&cfg.dir, a)?;
        return Ok(match a {
            Auto::On => "auto-backup on: each mounted zmag receives the mags its role still needs".into(),
            Auto::Off => "auto-backup off: copies only when asked (c)".into(),
        });
    }
    queue_copy(cfg, db, &r.mag, &r.name, by, now)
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
        crate::bail!("{} is not online on the server ({}); only online mags are copied", m.folder, m.status);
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

#[cfg(test)]
mod tests {
    use super::super::Role;
    use super::*;
    use crate::ingest::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    const N: &str = "cce28b9f-0000-4000-8000-0000000000b3";

    fn req(action: RequestAction, mag: &str, name: &str) -> Request {
        let mut r = Request::new(action).unwrap();
        (r.mag, r.name) = (mag.into(), name.into());
        r
    }

    #[test]
    fn a_copy_is_queued_once_for_an_online_mag_and_a_local_zmag() {
        let s = testkit::server("zmag-apply");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        testkit::mag(&s.db, N, P, &[("A/C1.MP4", b"one")]);
        let ap = |r: &Request| apply_tx(&s.cfg, &s.db, r, "magvault", "t1").map_err(|e| e.into_msg());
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
        assert_eq!(super::super::auto_backup(&s.cfg.dir), Auto::On);
        assert!(ap(&req(RequestAction::ZmagAuto, "", "off")).unwrap().starts_with("auto-backup off"));
        assert_eq!(super::super::auto_backup(&s.cfg.dir), Auto::Off);
        // The request file checks the fields.
        let bad = Request::parse(&req(RequestAction::ZmagCopy, M, "tank").render()).unwrap_err().into_msg();
        assert!(bad.contains("is not a zmag name"), "{bad}");
        let bad = Request::parse(&req(RequestAction::ZmagAuto, "", "maybe").render()).unwrap_err().into_msg();
        assert!(bad.contains("takes on or off"), "{bad}");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
