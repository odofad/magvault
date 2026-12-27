//! While a mag is damaged its good files may be only in a snapshot, so none of the mags'
//! snapshots is destroyed: neither the nightly run nor Free snapshot space does it. A file in
//! `mags/` says so ([`NEEDED`]); the root helper decides by it.

use super::store::{self, Kind, State, Step};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::log::Log;
use crate::shared::snapshot_rules::NEEDED;

/// Write the file or take it away, as the damaged mags are now.
pub fn follow(cfg: &Config, db: &Db, log: &Log) {
    let file = cfg.paths.mags.join(NEEDED);
    let done = needed(db).and_then(|needed| match (needed, file.exists()) {
        (true, false) => {
            log.info("zmag", "a mag may be damaged: the snapshots of the mags stay until it is mended");
            Ok(std::fs::write(&file, "A damaged mag may need a snapshot: none is destroyed (Magvault).\n")?)
        }
        (false, true) => Ok(std::fs::remove_file(&file)?),
        _ => Ok(()),
    });
    if let Err(e) = done {
        log.error("zmag", &format!("{}: {}", file.display(), e.msg()), &[]);
    }
}

/// A mag still to be compared, or one with damaged files that are good in a snapshot. Damage
/// that no snapshot can mend keeps none.
fn needed(db: &Db) -> Result<bool> {
    for d in store::all(db)? {
        let good = |c: &store::MagCopy| c.kind == Kind::Snapshot && matches!(c.state, State::Good | State::Partly);
        let yes = match d.step {
            Step::Mended => false,
            Step::Look | Step::Put => true,
            Step::Looked => !d.error.is_empty() || store::copies(db, &d.mag_id)?.iter().any(good),
        };
        if yes {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::Bench;
    use super::*;

    #[test]
    fn the_snapshots_stay_from_the_first_look_until_the_mag_is_mended() {
        let b = Bench::new("mend-keep");
        b.at_hand(b.copy(Kind::Snapshot, "auto-a"));
        let kept = || b.s.cfg.paths.mags.join(NEEDED).exists();
        let pass = || {
            b.pass();
            follow(&b.s.cfg, &b.s.db, &b.s.log);
        };
        pass();
        assert!(!kept());
        b.damage("A/C1.MP4", b"0ne");
        b.found();
        pass();
        assert!(kept(), "its good file is in the snapshot only");
        b.ask("auto-a").unwrap();
        pass();
        assert!(b.whole() && !kept());
    }

    #[test]
    fn damage_that_no_snapshot_can_mend_keeps_none() {
        let b = Bench::new("mend-keep-none");
        b.damage("A/C1.MP4", b"0ne");
        b.at_hand(b.copy(Kind::Snapshot, "auto-a"));
        b.found();
        b.pass();
        follow(&b.s.cfg, &b.s.db, &b.s.log);
        assert_eq!(b.copies()[0].1, State::Bad);
        assert!(!b.s.cfg.paths.mags.join(NEEDED).exists());
    }
}
