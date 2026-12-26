//! Clips whose stored frame rate is an interlaced half rate (`25/2i`, shown 12.5i): probed
//! before the probe took `r_frame_rate` for such an average (PLAN.md D57). Read and fixed
//! here, as the store owns `clips`.

use crate::db::{Db, FromRow, NamedRow};
use crate::error::Result;

/// A clip with an interlaced frame rate below 20 a second, and its mag's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HalfRate {
    pub clip_id: String,
    pub folder: String,
    pub rel: String,
    pub fps: String,
}

impl FromRow for HalfRate {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(HalfRate {
            clip_id: r.text("id")?,
            folder: r.text("folder")?,
            rel: r.text("relative_path")?,
            fps: r.text("fps")?,
        })
    }
}

/// Every clip whose stored rate is interlaced and below 20 frames a second, by folder and path.
///
/// # Errors
/// A database error.
pub fn half_rates(db: &Db) -> Result<Vec<HalfRate>> {
    let all: Vec<HalfRate> = db.query_as(
        "SELECT c.id, m.folder, c.relative_path, c.fps FROM clips c JOIN mags m ON m.id = c.mag_id
          WHERE c.fps LIKE '%i' ORDER BY m.folder, c.relative_path",
        &[],
    )?;
    let low = |f: &str| crate::probe::fraction(f.trim_end_matches('i')).is_some_and(|r| r < 20.0);
    Ok(all.into_iter().filter(|c| low(&c.fps)).collect())
}

/// A clip's frame rate, read again from its file; whether it is slow motion follows it.
///
/// # Errors
/// A database error.
pub fn set_fps(db: &Db, clip: &str, fps: &str, now: &str) -> Result<()> {
    db.execute("UPDATE clips SET fps = ?2, updated_at = ?3 WHERE id = ?1", &[clip.into(), fps.into(), now.into()])?;
    super::logging::follow_rates(db, clip)
}
