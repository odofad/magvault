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

/// A mag's active link with what its name is made of (PLAN.md D2).
#[derive(Debug, Clone)]
pub struct NamedLink {
    pub mag_id: String,
    pub project_id: String,
    pub mag_number: i64,
    pub shoot_date: String,
    pub camera_profile_id: Option<String>,
    pub mixed_cameras: bool,
}

impl FromRow for NamedLink {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(NamedLink {
            mag_id: r.text("mag_id")?,
            project_id: r.text("project_id")?,
            mag_number: r.int("mag_number")?,
            shoot_date: r.text("shoot_date")?,
            camera_profile_id: r.opt_text("camera_profile_id")?.filter(|s| !s.is_empty()),
            mixed_cameras: r.int("mixed_cameras")? == 1,
        })
    }
}

/// Every active link, each mag's in the order it joined its projects.
///
/// # Errors
/// A database error.
pub fn named_links(db: &Db) -> Result<Vec<NamedLink>> {
    db.query_as(
        "SELECT l.mag_id, l.project_id, l.mag_number, m.shoot_date, m.camera_profile_id, m.mixed_cameras
           FROM mag_projects l JOIN mags m ON m.id = l.mag_id
          WHERE l.removed_at IS NULL ORDER BY l.mag_id, l.added_at, l.rowid",
        &[],
    )
}

/// One of a mag's projects, with the mag's number there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagProject {
    pub project_id: String,
    pub project_name: String,
    pub mag_number: i64,
}

impl FromRow for MagProject {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagProject {
            project_id: r.text("project_id")?,
            project_name: r.text("name")?,
            mag_number: r.int("mag_number")?,
        })
    }
}

/// `mag`'s projects, in the order it joined them (the first is [`FIRST_PROJECT`]).
///
/// # Errors
/// A database error.
pub fn projects_of(db: &Db, mag: &str) -> Result<Vec<MagProject>> {
    db.query_as(
        "SELECT l.project_id, p.name, l.mag_number FROM mag_projects l JOIN projects p ON p.id = l.project_id
          WHERE l.mag_id = ?1 AND l.removed_at IS NULL ORDER BY l.added_at, l.rowid",
        &[mag.into()],
    )
}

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

/// Link `mag` to `project` with the number its card has there (a restore). A number another
/// mag has by now, or none on the card, gives the project's next one, as [`link_mag`] does.
///
/// # Errors
/// A database error.
pub fn restore_link(db: &Db, mag: &str, project: &str, number: Option<i64>, at: &str, by: &str) -> Result<()> {
    if let Some(n) = number {
        let added = db.execute(
            "INSERT OR IGNORE INTO mag_projects(mag_id, project_id, mag_number, added_at, added_by) VALUES (?1, ?2, ?3, ?4, ?5)",
            &[mag.into(), project.into(), n.into(), at.into(), by.into()],
        )?;
        if added > 0 {
            return crate::projects::store::number_taken(db, project, n);
        }
    }
    link_mag(db, mag, project, at, by).map(drop)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_links_are_each_mags_active_links_in_the_order_it_joined() {
        let s = crate::testkit::server("links-named");
        let (a, b) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000a2");
        crate::testkit::project(&s.db, a, "Field", crate::projects::Kind::Real, Some(25));
        crate::testkit::project(&s.db, b, "Night", crate::projects::Kind::Real, Some(25));
        let m = "cce28b9f-0000-4000-8000-0000000000c1";
        crate::testkit::mag(&s.db, m, a, &[]);
        link_mag(&s.db, m, b, "2026-12-02T10:00:00Z", "op").unwrap();
        let joined = |db: &Db| -> Vec<(String, i64)> {
            named_links(db).unwrap().into_iter().map(|l| (l.project_id, l.mag_number)).collect()
        };
        assert_eq!(joined(&s.db), [(a.to_string(), 1), (b.to_string(), 1)]);
        unlink_mag(&s.db, m, a, "2026-12-03T10:00:00Z", "op").unwrap();
        assert_eq!(joined(&s.db), [(b.to_string(), 1)], "a removed link is not listed");
        let l = &named_links(&s.db).unwrap()[0];
        assert_eq!(
            (l.shoot_date.as_str(), l.camera_profile_id.as_deref(), l.mixed_cameras),
            ("2026-12-01", Some("sony-pxw-fs5"), false)
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
