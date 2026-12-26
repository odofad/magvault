//! Which zmag has which mag, from each mounted zmag's own manifest: serve lists a mag there
//! once its copy was read back whole, so those copies count again after a restore.

use super::Restored;
use crate::db::Db;
use crate::error::{Context, Result};
use crate::mag::store::{self as mags, MagStatus};
use crate::time;
use crate::zmag::{store, zfs::Pool, MANIFEST};
use std::collections::BTreeSet;
use std::path::Path;

/// Record the zmags and the finished copies the database does not have; then say which cold
/// mags no zmag has whole.
pub(super) fn read_all(db: &Db, zmags: &[Pool], done: &mut Restored) -> Result<()> {
    for z in zmags {
        let (Some(role), Some(mount)) = (z.role, &z.mountpoint) else { continue };
        store::seen(db, &z.name, role, &z.guid, z.size, &time::iso_utc(time::now_secs()))?;
        if let Err(e) = read_one(db, &z.name, mount) {
            done.problems.push(format!("the copies on {} are not recorded: {}", z.name, e.msg()));
        }
    }
    let on: BTreeSet<String> = store::placements(db)?
        .into_iter()
        .filter(|p| p.status == store::PlacementStatus::Complete)
        .map(|p| p.mag_id)
        .collect();
    for m in mags::with_status(db, MagStatus::Cold)?.into_iter().filter(|m| !on.contains(&m.id)) {
        done.problems.push(format!("{} has no finished copy on the zmags that are here now", m.folder));
    }
    Ok(())
}

fn read_one(db: &Db, zmag: &str, mount: &Path) -> Result<()> {
    let path = mount.join(MANIFEST);
    let text = std::fs::read_to_string(&path).ctx(format!("cannot read {}", path.display()))?;
    // When serve last found a copy on it whole.
    let at = std::fs::metadata(&path)?.modified().map(time::system_time_secs)?;
    let known: BTreeSet<String> =
        store::placements(db)?.into_iter().filter(|p| p.zmag_id == zmag).map(|p| p.mag_id).collect();
    for id in crate::zmag::manifest_mags(&text)?.into_iter().filter(|id| !known.contains(id)) {
        let Some(m) = mags::get(db, &id)? else { continue };
        if crate::zmag::onzmag::folder(mount, Some(&m.folder)).is_err() {
            continue;
        }
        db.transaction(|db| {
            store::placement_copying(db, &crate::util::uuid_v4()?, &id, zmag)?;
            store::placement_complete(db, &id, zmag, &time::iso_utc(at)).map(drop)
        })?;
    }
    Ok(())
}
