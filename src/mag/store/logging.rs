//! A clip's logging in the database: its tags and people (`clip_tags`, `clip_people`). Part
//! of [`super`], which owns the `mags` and `clips` tables (rulebook §15).

use super::{s, PersonRole};
use crate::db::{Db, FromRow, NamedRow};
use crate::error::Result;

struct Name {
    name: String,
}

impl FromRow for Name {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Name { name: r.text("name")? })
    }
}

/// A clip's tags, by name (letter case ignored).
///
/// # Errors
/// A database error.
pub fn tags_of(db: &Db, clip: &str) -> Result<Vec<String>> {
    let rows: Vec<Name> = db
        .query_as("SELECT tag AS name FROM clip_tags WHERE clip_id = ?1 ORDER BY tag COLLATE NOCASE", &[clip.into()])?;
    Ok(rows.into_iter().map(|n| n.name).collect())
}

/// A clip's people in a role, by name (letter case ignored).
///
/// # Errors
/// A database error.
pub fn people_of(db: &Db, clip: &str, role: PersonRole) -> Result<Vec<String>> {
    let rows: Vec<Name> = db.query_as(
        "SELECT name FROM clip_people WHERE clip_id = ?1 AND role = ?2 ORDER BY name COLLATE NOCASE",
        &[clip.into(), s(role)],
    )?;
    Ok(rows.into_iter().map(|n| n.name).collect())
}
