//! The state of the clips' 320p proxies.

use super::{s, ProxyStatus};
use crate::db::Db;
use crate::error::Result;

/// One clip's 320p proxy state.
///
/// # Errors
/// A database error.
pub fn set_proxy_status(db: &Db, clip: &str, status: ProxyStatus, now: &str) -> Result<()> {
    db.execute(
        "UPDATE clips SET proxy_status = ?2, updated_at = ?3 WHERE id = ?1",
        &[clip.into(), s(status), now.into()],
    )
    .map(drop)
}

/// The 320p proxy state of these clips.
///
/// # Errors
/// A database error.
pub fn set_proxy_statuses(db: &Db, clips: &[String], status: ProxyStatus, now: &str) -> Result<()> {
    for c in clips {
        set_proxy_status(db, c, status, now)?;
    }
    Ok(())
}

/// These clips' 320p proxies are to be made (again): pending, but for those that are ready.
///
/// # Errors
/// A database error.
pub fn proxies_wanted(db: &Db, clips: &[String], now: &str) -> Result<()> {
    for c in clips {
        db.execute(
            "UPDATE clips SET proxy_status = ?2, updated_at = ?3 WHERE id = ?1 AND proxy_status <> ?4",
            &[c.into(), s(ProxyStatus::Pending), now.into(), s(ProxyStatus::Ready)],
        )?;
    }
    Ok(())
}

/// The 320p proxy state of every clip of a mag.
///
/// # Errors
/// A database error.
pub fn set_mag_proxy_status(db: &Db, mag: &str, status: ProxyStatus, now: &str) -> Result<()> {
    db.execute(
        "UPDATE clips SET proxy_status = ?2, updated_at = ?3 WHERE mag_id = ?1",
        &[mag.into(), s(status), now.into()],
    )
    .map(drop)
}
