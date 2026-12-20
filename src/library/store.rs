//! The `exports`, `export_clips` and `cold_pull_requests` tables (rulebook §15: only this
//! module reads or writes them). The export card in the bins folder is the record; these
//! rows index it, so the TUI (read-only) can show an export and the Zmag manager can find
//! the pulls asked of it.

use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;
use crate::mag::store::MagStatus;

crate::text_enum! {
    /// `export_clips.copy_status`.
    pub enum CopyStatus {
        Pending = "pending",
        Copying = "copying",
        Done = "done",
        Failed = "failed",
    }
}

crate::text_enum! {
    /// `cold_pull_requests.status`.
    pub enum PullStatus {
        Pending = "pending",
        DockNeeded = "dock_needed",
        Pulling = "pulling",
        Complete = "complete",
        Failed = "failed",
        Cancelled = "cancelled",
    }
}

impl PullStatus {
    /// Still to be done by the Zmag manager.
    pub fn open(self) -> bool {
        matches!(self, PullStatus::Pending | PullStatus::DockNeeded | PullStatus::Pulling)
    }
}

/// An export row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    pub id: String,
    pub name: String,
    pub project_id: String,
    pub created_by: String,
    pub created_at: String,
    pub updated_at: String,
}

impl FromRow for Export {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Export {
            id: r.text("id")?,
            name: r.text("name")?,
            project_id: r.opt_text("project_id")?.unwrap_or_default(),
            created_by: r.text("created_by")?,
            created_at: r.text("created_at")?,
            updated_at: r.text("updated_at")?,
        })
    }
}

const SELECT_EXPORT: &str = "SELECT id, name, project_id, created_by, created_at, updated_at FROM exports";

/// # Errors
/// A database error (a name already taken included).
pub fn create(db: &Db, e: &Export) -> Result<()> {
    db.execute(
        "INSERT INTO exports(id, name, project_id, created_by, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        &[
            e.id.as_str().into(),
            e.name.as_str().into(),
            e.project_id.as_str().into(),
            e.created_by.as_str().into(),
            e.created_at.as_str().into(),
        ],
    )
    .map(drop)
}

/// # Errors
/// A database error.
pub fn get(db: &Db, id: &str) -> Result<Option<Export>> {
    db.query_one_as(&format!("{SELECT_EXPORT} WHERE id = ?1"), &[id.into()])
}

/// # Errors
/// A database error.
pub fn by_name(db: &Db, name: &str) -> Result<Option<Export>> {
    db.query_one_as(&format!("{SELECT_EXPORT} WHERE name = ?1"), &[name.into()])
}

impl FromRow for super::ExportName {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(super::ExportName {
            id: r.text("id")?,
            name: r.text("name")?,
            project_id: r.opt_text("project_id")?.unwrap_or_default(),
        })
    }
}

/// Every export's id, name and project, by name (the Library's name prompt).
///
/// # Errors
/// A database error.
pub fn names(db: &Db) -> Result<Vec<super::ExportName>> {
    db.query_as("SELECT id, name, project_id FROM exports ORDER BY name", &[])
}

/// Put a clip on an export (copy pending).
///
/// # Errors
/// A database error.
pub fn add_clip(db: &Db, export: &str, clip: &str, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO export_clips(export_id, clip_id, copy_status) VALUES (?1, ?2, ?3)",
        &[export.into(), clip.into(), CopyStatus::Pending.as_str().into()],
    )?;
    touch(db, export, now)
}

/// # Errors
/// A database error.
pub fn touch(db: &Db, export: &str, now: &str) -> Result<()> {
    db.execute("UPDATE exports SET updated_at = ?2 WHERE id = ?1", &[export.into(), now.into()]).map(drop)
}

/// A clip on an export, with what the card and the screen show of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportClip {
    pub clip_id: String,
    pub mag_id: String,
    pub mag_folder: String,
    pub mag_status: MagStatus,
    pub rel: String,
    pub original_filename: String,
    pub in_point: String,
    pub out_point: String,
    pub copy_status: CopyStatus,
}

impl FromRow for ExportClip {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(ExportClip {
            clip_id: r.text("clip_id")?,
            mag_id: r.text("mag_id")?,
            mag_folder: r.text("folder")?,
            mag_status: r.parse("status")?,
            rel: r.text("relative_path")?,
            original_filename: r.text("original_filename")?,
            in_point: r.opt_text("in_point")?.unwrap_or_default(),
            out_point: r.opt_text("out_point")?.unwrap_or_default(),
            copy_status: r.parse("copy_status")?,
        })
    }
}

/// An export's clips, by mag folder, then path.
///
/// # Errors
/// A database error.
pub fn clips(db: &Db, export: &str) -> Result<Vec<ExportClip>> {
    db.query_as(
        "SELECT e.clip_id, c.mag_id, m.folder, m.status, c.relative_path, c.original_filename, e.in_point,
                e.out_point, e.copy_status
           FROM export_clips e JOIN clips c ON c.id = e.clip_id JOIN mags m ON m.id = c.mag_id
          WHERE e.export_id = ?1
          ORDER BY m.folder, c.relative_path",
        &[export.into()],
    )
}

/// A cold-pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdPull {
    pub id: String,
    pub mag_id: String,
    pub export_id: String,
    pub status: PullStatus,
}

impl FromRow for ColdPull {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(ColdPull {
            id: r.text("id")?,
            mag_id: r.text("mag_id")?,
            export_id: r.opt_text("export_id")?.unwrap_or_default(),
            status: r.parse("status")?,
        })
    }
}

/// Ask the Zmag manager to pull a cold mag back, for an export. The zmag is left for it to
/// choose (from the mag's placements).
///
/// # Errors
/// A database error.
pub fn request_pull(db: &Db, id: &str, mag: &str, export: &str, by: &str, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO cold_pull_requests(id, mag_id, zmag_id, export_id, requested_by, status, created_at)
         VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6)",
        &[id.into(), mag.into(), Value::from(Some(export)), by.into(), PullStatus::Pending.as_str().into(), now.into()],
    )
    .map(drop)
}

/// An export's cold-pull requests, oldest first.
///
/// # Errors
/// A database error.
pub fn pulls_of(db: &Db, export: &str) -> Result<Vec<ColdPull>> {
    db.query_as(
        "SELECT id, mag_id, export_id, status FROM cold_pull_requests WHERE export_id = ?1 ORDER BY created_at, id",
        &[export.into()],
    )
}

/// A cold-pull request still open, for the Zmag manager's operations strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPull {
    pub id: String,
    pub mag_id: String,
    pub folder: String,
    pub export_name: String,
    /// The zmag chosen for it (empty until one is).
    pub zmag_id: String,
    pub status: PullStatus,
}

impl FromRow for OpenPull {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(OpenPull {
            id: r.text("id")?,
            mag_id: r.text("mag_id")?,
            folder: r.opt_text("folder")?.unwrap_or_default(),
            export_name: r.opt_text("name")?.unwrap_or_default(),
            zmag_id: r.opt_text("zmag_id")?.unwrap_or_default(),
            status: r.parse("status")?,
        })
    }
}

/// The open cold-pull requests (pending, dock needed, pulling), oldest first.
///
/// # Errors
/// A database error.
pub fn open_pulls(db: &Db) -> Result<Vec<OpenPull>> {
    let open: Vec<Value> = PullStatus::ALL.iter().filter(|s| s.open()).map(|s| s.as_str().into()).collect();
    db.query_as(
        "SELECT p.id, p.mag_id, m.folder, e.name, p.zmag_id, p.status FROM cold_pull_requests p
         LEFT JOIN mags m ON m.id = p.mag_id LEFT JOIN exports e ON e.id = p.export_id
         WHERE p.status IN (?1, ?2, ?3) ORDER BY p.created_at, p.id",
        &open,
    )
}

/// A cold pull moves on (the Zmag manager's worker): the zmag it waits for or comes from,
/// and why it failed. A finished one (complete, failed, cancelled) gets its time.
///
/// # Errors
/// A database error.
pub fn set_pull(
    db: &Db,
    id: &str,
    status: PullStatus,
    zmag: Option<&str>,
    error: Option<&str>,
    now: &str,
) -> Result<()> {
    let done = (!status.open()).then_some(now);
    db.execute(
        "UPDATE cold_pull_requests SET status = ?2, zmag_id = COALESCE(?3, zmag_id), error = ?4,
         completed_at = ?5 WHERE id = ?1",
        &[id.into(), status.as_str().into(), Value::from(zmag), Value::from(error), Value::from(done)],
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000f1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000f2";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000f3";

    #[test]
    fn an_export_lists_its_clips_with_their_mags_and_its_pulls() {
        let s = testkit::server("lib-store");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("B/C2.MP4", b"two"), ("A/C1.MP4", b"one")]);
        let e = Export {
            id: X.into(),
            name: "Cutaways".into(),
            project_id: P.into(),
            created_by: "op".into(),
            created_at: "t1".into(),
            updated_at: "t1".into(),
        };
        create(&s.db, &e).unwrap();
        assert!(create(&s.db, &Export { id: "other".into(), ..e.clone() }).is_err(), "names are unique");
        assert_eq!(by_name(&s.db, "Cutaways").unwrap(), Some(e.clone()));
        add_clip(&s.db, X, &testkit::clip_id(M, 0), "t2").unwrap();
        add_clip(&s.db, X, &testkit::clip_id(M, 1), "t3").unwrap();
        assert!(add_clip(&s.db, X, &testkit::clip_id(M, 1), "t4").is_err(), "once per export");
        let list = clips(&s.db, X).unwrap();
        assert_eq!(list.iter().map(|c| c.rel.as_str()).collect::<Vec<_>>(), ["A/C1.MP4", "B/C2.MP4"]);
        assert_eq!((list[0].mag_status, list[0].copy_status), (MagStatus::Online, CopyStatus::Pending));
        assert_eq!(get(&s.db, X).unwrap().unwrap().updated_at, "t3");
        request_pull(&s.db, "pull-1", M, X, "op", "t5").unwrap();
        let pulls = pulls_of(&s.db, X).unwrap();
        assert_eq!((pulls.len(), pulls[0].status, pulls[0].status.open()), (1, PullStatus::Pending, true));
        assert!(!PullStatus::Complete.open());
        let open = open_pulls(&s.db).unwrap();
        assert_eq!((open[0].folder.as_str(), open[0].export_name.as_str()), (testkit::folder(M).as_str(), "Cutaways"));
        set_pull(&s.db, &open[0].id, PullStatus::Complete, None, None, "t9").unwrap();
        assert!(open_pulls(&s.db).unwrap().iter().all(|p| p.id != open[0].id), "complete: no longer open");
        assert_eq!(PullStatus::ALL.iter().filter(|s| s.open()).count(), 3, "the three IN (…) slots");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
