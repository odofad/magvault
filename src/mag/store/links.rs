//! The `mag_projects` table: which projects a mag is in and its number in each (schema 7,
//! PLAN.md D3). A link is never deleted, only marked removed, so a mag that rejoins a project
//! gets its old number back. Only this module writes it; the mag store's reads join it.

use crate::db::{Db, FromRow, NamedRow};
use crate::error::Result;

/// A mag's first project, the one it joined earliest (PLAN.md D1: the project a mag is named
/// in when none is in context), as a column of a query on `mags m`.
pub const FIRST_PROJECT: &str = "(SELECT l.project_id FROM mag_projects l WHERE l.mag_id = m.id \
     AND l.removed_at IS NULL ORDER BY l.added_at, l.rowid LIMIT 1) AS project_id";

/// The condition that mag `m` is in the project bound as `?1`.
pub const IN_PROJECT: &str =
    "EXISTS (SELECT 1 FROM mag_projects l WHERE l.mag_id = m.id AND l.project_id = ?1 AND l.removed_at IS NULL)";

/// A mag's link to one project.
struct Link {
    number: i64,
    removed: bool,
}

impl FromRow for Link {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Link { number: r.int("mag_number")?, removed: r.opt_text("removed_at")?.is_some() })
    }
}

/// Link `mag` to `project` (PLAN.md D3) and return its number there. A mag already linked
/// keeps its number; one that left and rejoins gets its old number back; a new one gets the
/// project's next number ([`crate::projects::store::take_mag_number`]).
///
/// # Errors
/// A database error (a mag or project that is not there among them).
pub fn link_mag(db: &Db, mag: &str, project: &str, at: &str, by: &str) -> Result<i64> {
    let link: Option<Link> = db.query_one_as(
        "SELECT mag_number, removed_at FROM mag_projects WHERE mag_id = ?1 AND project_id = ?2",
        &[mag.into(), project.into()],
    )?;
    match link {
        Some(Link { number, removed: false }) => Ok(number),
        Some(Link { number, removed: true }) => {
            db.execute(
                "UPDATE mag_projects SET removed_at = NULL, removed_by = NULL, added_at = ?3, added_by = ?4
                 WHERE mag_id = ?1 AND project_id = ?2",
                &[mag.into(), project.into(), at.into(), by.into()],
            )?;
            Ok(number)
        }
        None => {
            let n = crate::projects::store::take_mag_number(db, project)?;
            db.execute(
                "INSERT INTO mag_projects(mag_id, project_id, mag_number, added_at, added_by) VALUES (?1, ?2, ?3, ?4, ?5)",
                &[mag.into(), project.into(), n.into(), at.into(), by.into()],
            )?;
            Ok(n)
        }
    }
}

/// Mark `mag`'s link to `project` removed; the row and its number stay (PLAN.md D3).
///
/// # Errors
/// A database error.
pub fn unlink_mag(db: &Db, mag: &str, project: &str, at: &str, by: &str) -> Result<()> {
    db.execute(
        "UPDATE mag_projects SET removed_at = ?3, removed_by = ?4 WHERE mag_id = ?1 AND project_id = ?2 AND removed_at IS NULL",
        &[mag.into(), project.into(), at.into(), by.into()],
    )
    .map(drop)
}

/// `mag`'s number in `project`, while it is linked there.
///
/// # Errors
/// A database error.
pub fn mag_number(db: &Db, mag: &str, project: &str) -> Result<Option<i64>> {
    let link: Option<Link> = db.query_one_as(
        "SELECT mag_number, removed_at FROM mag_projects WHERE mag_id = ?1 AND project_id = ?2",
        &[mag.into(), project.into()],
    )?;
    Ok(link.filter(|l| !l.removed).map(|l| l.number))
}
