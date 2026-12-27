//! The `exports`, `export_mags` and `cold_pull_requests` tables (rulebook §15: only this
//! module reads or writes them). An export is whole mags (PLAN.md D35); the export card in
//! the bins folder is the record, and these rows index it, so the screens can show an export
//! and its mags' copy state, and the Zmag manager can find the pulls asked of it.

use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;
use crate::mag::store::MagStatus;

crate::text_enum! {
    /// `export_mags.state`: where a mag's copy into the export stands.
    pub enum ExportState {
        /// Waiting for the export worker.
        Queued = "queued",
        /// Cold: waiting for its pull back from a zmag.
        Pulling = "pulling",
        /// There in the export already: every file being checked (copied again if one
        /// does not match).
        Checking = "checking",
        Copying = "copying",
        /// Copied and checked against its hashes.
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
    /// When its folder was found gone from the bins (PLAN.md D38); empty: it was not.
    pub removed_at: String,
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
            removed_at: r.opt_text("removed_at")?.unwrap_or_default(),
        })
    }
}

const SELECT_EXPORT: &str = "SELECT id, name, project_id, created_by, created_at, updated_at, removed_at FROM exports";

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
            removed: r.opt_text("removed_at")?.is_some(),
        })
    }
}

/// Every export's id, name and project, by name (the Library's name prompt).
///
/// # Errors
/// A database error.
pub fn names(db: &Db) -> Result<Vec<super::ExportName>> {
    db.query_as("SELECT id, name, project_id, removed_at FROM exports ORDER BY name", &[])
}

/// Put a mag on an export, in `state` (queued, or pulling for a cold mag).
///
/// # Errors
/// A database error (the mag on the export already included).
pub fn add_mag(db: &Db, export: &str, mag: &str, state: ExportState, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO export_mags(export_id, mag_id, state, added_at) VALUES (?1, ?2, ?3, ?4)",
        &[export.into(), mag.into(), state.as_str().into(), now.into()],
    )?;
    touch(db, export, now)
}

/// # Errors
/// A database error.
pub fn touch(db: &Db, export: &str, now: &str) -> Result<()> {
    db.execute("UPDATE exports SET updated_at = ?2 WHERE id = ?1", &[export.into(), now.into()]).map(drop)
}

/// A mag on an export, with what the card and the screens show of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMag {
    pub mag_id: String,
    pub folder: String,
    pub mag_status: MagStatus,
    pub state: ExportState,
    /// Why its copy failed (empty otherwise).
    pub error: String,
    pub added_at: String,
    /// When its copy was checked (empty before).
    pub done_at: String,
    /// How the copy in the bins differs now, as serve last saw it ([`super::watch`]).
    pub changed: String,
    /// What the last full check found wrong (empty: nothing).
    pub hash_error: String,
    /// A full check of it is asked for and not done yet.
    pub check_asked: bool,
}

impl FromRow for ExportMag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(ExportMag {
            mag_id: r.text("mag_id")?,
            folder: r.text("folder")?,
            mag_status: r.parse("status")?,
            state: r.parse("state")?,
            error: r.opt_text("error")?.unwrap_or_default(),
            added_at: r.text("added_at")?,
            done_at: r.opt_text("done_at")?.unwrap_or_default(),
            changed: r.opt_text("changed")?.unwrap_or_default(),
            hash_error: r.opt_text("hash_error")?.unwrap_or_default(),
            check_asked: r.int("check_asked")? != 0,
        })
    }
}

/// An export's mags, by folder.
///
/// # Errors
/// A database error.
pub fn mags(db: &Db, export: &str) -> Result<Vec<ExportMag>> {
    db.query_as(
        "SELECT e.mag_id, m.folder, m.status, e.state, e.error, e.added_at, e.done_at,
                e.changed, e.hash_error, e.check_asked
           FROM export_mags e JOIN mags m ON m.id = e.mag_id
          WHERE e.export_id = ?1
          ORDER BY m.folder",
        &[export.into()],
    )
}

/// A mag's copy into an export moves on; `done` gets its time, any other state none. What
/// was found about the copy before is over.
///
/// # Errors
/// A database error.
pub fn set_state(db: &Db, export: &str, mag: &str, state: ExportState, error: Option<&str>, now: &str) -> Result<()> {
    let done = (state == ExportState::Done).then_some(now);
    db.execute(
        "UPDATE export_mags SET state = ?3, error = ?4, done_at = ?5,
                changed = NULL, hash_error = NULL, check_asked = 0 WHERE export_id = ?1 AND mag_id = ?2",
        &[export.into(), mag.into(), state.as_str().into(), Value::from(error), Value::from(done)],
    )?;
    touch(db, export, now)
}

/// The export's folder is gone (`Some` time) or there again. Not recorded as gone when a mag
/// is on its way into it. `true`: recorded.
///
/// # Errors
/// A database error.
pub fn set_removed(db: &Db, export: &str, at: Option<&str>) -> Result<bool> {
    let n = match at {
        None => db.execute("UPDATE exports SET removed_at = NULL WHERE id = ?1", &[export.into()])?,
        Some(at) => db.execute(
            "UPDATE exports SET removed_at = ?2 WHERE id = ?1 AND NOT EXISTS
               (SELECT 1 FROM export_mags WHERE export_id = ?1 AND state NOT IN (?3, ?4))",
            &[export.into(), at.into(), ExportState::Done.as_str().into(), ExportState::Failed.as_str().into()],
        )?,
    };
    Ok(n > 0)
}

/// Take every mag off an export that is brought back.
///
/// # Errors
/// A database error.
pub fn clear(db: &Db, export: &str, now: &str) -> Result<()> {
    db.execute("DELETE FROM export_mags WHERE export_id = ?1", &[export.into()])?;
    set_removed(db, export, None)?;
    touch(db, export, now)
}

/// Take the copied mags off an export whose folder is gone: how many.
///
/// # Errors
/// A database error.
pub fn drop_done(db: &Db, export: &str) -> Result<usize> {
    let done = ExportState::Done.as_str();
    db.execute("DELETE FROM export_mags WHERE export_id = ?1 AND state = ?2", &[export.into(), done.into()])
}

/// How a copied mag differs in the bins; empty: it is as it was copied.
///
/// # Errors
/// A database error.
pub fn set_changed(db: &Db, export: &str, mag: &str, how: &str) -> Result<()> {
    let how = Value::from((!how.is_empty()).then_some(how));
    let sql = "UPDATE export_mags SET changed = ?3 WHERE export_id = ?1 AND mag_id = ?2";
    db.execute(sql, &[export.into(), mag.into(), how]).map(drop)
}

/// Ask for a full check of the export's copied mags: how many.
///
/// # Errors
/// A database error.
pub fn ask_check(db: &Db, export: &str) -> Result<usize> {
    let done = ExportState::Done.as_str();
    db.execute(
        "UPDATE export_mags SET check_asked = 1 WHERE export_id = ?1 AND state = ?2",
        &[export.into(), done.into()],
    )
}

/// The next copied mag whose full check is asked for.
///
/// # Errors
/// A database error.
pub fn next_check(db: &Db) -> Result<Option<Waiting>> {
    db.query_one_as(
        "SELECT e.export_id, e.mag_id, m.folder, m.status, e.state
           FROM export_mags e JOIN mags m ON m.id = e.mag_id
          WHERE e.check_asked = 1 AND e.state = ?1
          ORDER BY e.export_id, m.folder LIMIT 1",
        &[ExportState::Done.as_str().into()],
    )
}

/// A full check is done: what it found (empty: every hash is right, and the copy counts as
/// checked at `now`).
///
/// # Errors
/// A database error.
pub fn set_checked(db: &Db, export: &str, mag: &str, found: &str, now: &str) -> Result<()> {
    let sql = if found.is_empty() {
        "UPDATE export_mags SET check_asked = 0, hash_error = NULL, done_at = ?3 WHERE export_id = ?1 AND mag_id = ?2"
    } else {
        "UPDATE export_mags SET check_asked = 0, hash_error = ?3, changed = ?3 WHERE export_id = ?1 AND mag_id = ?2"
    };
    let v = if found.is_empty() { now } else { found };
    db.execute(sql, &[export.into(), mag.into(), v.into()]).map(drop)
}

/// The exports a mag is on, by name, with how its copy on each is (the Library's details).
///
/// # Errors
/// A database error.
pub fn exports_of_mag(db: &Db, mag: &str) -> Result<Vec<OnExport>> {
    db.query_as(
        "SELECT x.name, e.state, COALESCE(e.error, e.changed, '') AS error, x.removed_at,
                e.changed IS NOT NULL AS differs FROM export_mags e JOIN exports x ON x.id = e.export_id
          WHERE e.mag_id = ?1 ORDER BY x.name",
        &[mag.into()],
    )
}

/// An export a mag is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnExport {
    pub name: String,
    pub state: ExportState,
    /// Why its copy failed, or how it differs now (empty otherwise).
    pub error: String,
    /// What people did to it in the bins since.
    pub since: Since,
}

/// What people did to a copy in the bins (D38), as serve last saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Since {
    #[default]
    Kept,
    Changed,
    Removed,
}

impl Since {
    /// The word for a copy: `removed`, `changed`, or its state.
    pub fn word(self, state: ExportState) -> &'static str {
        match self {
            Since::Removed => "removed",
            Since::Changed => "changed",
            Since::Kept => state.as_str(),
        }
    }
}

impl OnExport {
    /// Its word in the Library.
    pub fn word(&self) -> &'static str {
        self.since.word(self.state)
    }
}

impl FromRow for OnExport {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let since = if r.opt_text("removed_at")?.is_some() {
            Since::Removed
        } else if r.int("differs")? != 0 {
            Since::Changed
        } else {
            Since::Kept
        };
        // A removed export's mags are gone together: no reason for each.
        let error = if since == Since::Removed { String::new() } else { r.text("error")? };
        Ok(OnExport { name: r.text("name")?, state: r.parse("state")?, error, since })
    }
}

/// A mag waiting on an export (queued or pulling), with its state on the server: what the
/// export worker looks at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub export_id: String,
    pub mag_id: String,
    pub folder: String,
    pub mag_status: MagStatus,
    pub state: ExportState,
}

impl FromRow for Waiting {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Waiting {
            export_id: r.text("export_id")?,
            mag_id: r.text("mag_id")?,
            folder: r.text("folder")?,
            mag_status: r.parse("status")?,
            state: r.parse("state")?,
        })
    }
}

/// Every mag still to copy into an export (queued or pulling), oldest first.
///
/// # Errors
/// A database error.
pub fn waiting(db: &Db) -> Result<Vec<Waiting>> {
    db.query_as(
        "SELECT e.export_id, e.mag_id, m.folder, m.status, e.state
           FROM export_mags e JOIN mags m ON m.id = e.mag_id
          WHERE e.state IN (?1, ?2)
          ORDER BY e.added_at, e.export_id, m.folder",
        &[ExportState::Queued.as_str().into(), ExportState::Pulling.as_str().into()],
    )
}

/// Checks and copies that were running when serve stopped go back to the queue (the ones
/// moved).
///
/// # Errors
/// A database error.
pub fn requeue_copying(db: &Db, now: &str) -> Result<Vec<Waiting>> {
    let rows: Vec<Waiting> = db.query_as(
        "SELECT e.export_id, e.mag_id, m.folder, m.status, e.state
           FROM export_mags e JOIN mags m ON m.id = e.mag_id WHERE e.state IN (?1, ?2)",
        &[ExportState::Checking.as_str().into(), ExportState::Copying.as_str().into()],
    )?;
    for r in &rows {
        set_state(db, &r.export_id, &r.mag_id, ExportState::Queued, None, now)?;
    }
    Ok(rows)
}

/// A cold-pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdPull {
    pub id: String,
    pub mag_id: String,
    pub export_id: String,
    pub status: PullStatus,
    /// Every zmag with a whole copy (`zmag-02 or zmag-04`); empty when the answer does not say.
    pub held_by: String,
}

impl FromRow for ColdPull {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(ColdPull {
            id: r.text("id")?,
            mag_id: r.text("mag_id")?,
            export_id: r.opt_text("export_id")?.unwrap_or_default(),
            status: r.parse("status")?,
            held_by: r.opt_text("held_by")?.unwrap_or_default(),
        })
    }
}

/// The zmags with a whole copy of the mag of pull `p`, the primary first, as one text.
const HELD_BY: &str = "(SELECT group_concat(id, ' or ') FROM
                    (SELECT z.id FROM placements c JOIN zmags z ON z.id = c.zmag_id
                     WHERE c.mag_id = p.mag_id AND c.status = 'complete'
                     ORDER BY z.role = 'primary' DESC, z.last_seen_at DESC, z.id)) AS held_by";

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

/// The same for a program (PLAN.md D36), with the reason it gave.
///
/// # Errors
/// A database error.
pub fn ask_pull(db: &Db, id: &str, mag: &str, by: &str, reason: &str, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO cold_pull_requests(id, mag_id, requested_by, status, created_at, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        &[id.into(), mag.into(), by.into(), PullStatus::Pending.as_str().into(), now.into(), reason.into()],
    )
    .map(drop)
}

/// An export's cold-pull requests, oldest first.
///
/// # Errors
/// A database error.
pub fn pulls_of(db: &Db, export: &str) -> Result<Vec<ColdPull>> {
    db.query_as(
        &format!(
            "SELECT p.id, p.mag_id, p.export_id, p.status, {HELD_BY}
             FROM cold_pull_requests p WHERE p.export_id = ?1 ORDER BY p.created_at, p.id"
        ),
        &[export.into()],
    )
}

/// Who asked for a cold mag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    /// An export with the mag on it.
    Export,
    /// Its request runs out ([`crate::zmag::asks::WAIT_DAYS`]).
    Program,
    /// In the Library (PLAN.md D66): it waits until the mag is back or somebody cancels it.
    Person,
}

/// A cold-pull request still open, for the Zmag manager's operations strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPull {
    pub id: String,
    pub mag_id: String,
    pub folder: String,
    /// The export that asked; empty when a program or a person did.
    pub export_id: String,
    pub export_name: String,
    /// Who asked (`program <account>`, `reader key <label>`, a person's account; the export's
    /// maker).
    pub by: String,
    /// A program's reason (empty: none given).
    pub reason: String,
    pub asked_at: String,
    /// The zmag chosen for it (empty until one is).
    pub zmag_id: String,
    /// Every zmag with a whole copy, the primary first: `zmag-02 or zmag-04`.
    pub held_by: String,
    pub status: PullStatus,
}

impl OpenPull {
    pub fn asker(&self) -> Asker {
        match (self.export_id.is_empty(), crate::projects::sender::is_program(&self.by)) {
            (false, _) => Asker::Export,
            (true, true) => Asker::Program,
            (true, false) => Asker::Person,
        }
    }

    /// `for the export Cuts`, `asked by program speciesnet`, `asked by anna`.
    pub fn asked(&self) -> String {
        match self.asker() {
            Asker::Export => format!("for the export {}", self.export_name),
            Asker::Program | Asker::Person => format!("asked by {}", self.by),
        }
    }
}

impl OpenPull {
    /// What brings it back: `dock zmag-03`.
    pub fn waits_for(&self) -> String {
        match self.status {
            PullStatus::Pulling => format!("back from {}", self.zmag_id),
            PullStatus::DockNeeded if self.held_by.is_empty() => format!("dock {}", self.zmag_id),
            PullStatus::DockNeeded => format!("dock {}", self.held_by),
            _ => "serve looks for its zmag".into(),
        }
    }
}

impl FromRow for OpenPull {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(OpenPull {
            id: r.text("id")?,
            mag_id: r.text("mag_id")?,
            folder: r.opt_text("folder")?.unwrap_or_default(),
            export_id: r.opt_text("export_id")?.unwrap_or_default(),
            export_name: r.opt_text("name")?.unwrap_or_default(),
            by: r.text("requested_by")?,
            reason: r.opt_text("notes")?.unwrap_or_default(),
            asked_at: r.text("created_at")?,
            zmag_id: r.opt_text("zmag_id")?.unwrap_or_default(),
            held_by: r.opt_text("held_by")?.unwrap_or_default(),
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
        &format!(
            "SELECT p.id, p.mag_id, m.folder, p.export_id, e.name, p.requested_by, p.notes, p.created_at, p.zmag_id,
                    p.status, {HELD_BY}
             FROM cold_pull_requests p
             LEFT JOIN mags m ON m.id = p.mag_id LEFT JOIN exports e ON e.id = p.export_id
             WHERE p.status IN (?1, ?2, ?3) ORDER BY p.created_at, p.id"
        ),
        &open,
    )
}

/// Why the last request for `mag` ended without the mag; empty when it did not fail.
///
/// # Errors
/// A database error.
pub fn last_failure(db: &Db, mag: &str) -> Result<String> {
    let last: Option<Ended> = db.query_one_as(
        "SELECT status, error FROM cold_pull_requests WHERE mag_id = ?1
         ORDER BY created_at DESC, id DESC LIMIT 1",
        &[mag.into()],
    )?;
    Ok(last.filter(|e| e.status == PullStatus::Failed).map(|e| e.error).unwrap_or_default())
}

/// How a request ended.
struct Ended {
    status: PullStatus,
    error: String,
}

impl FromRow for Ended {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Ended { status: r.parse("status")?, error: r.opt_text("error")?.unwrap_or_default() })
    }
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
    fn an_export_lists_its_mags_with_their_state_and_its_pulls() {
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
            removed_at: String::new(),
        };
        create(&s.db, &e).unwrap();
        assert!(create(&s.db, &Export { id: "other".into(), ..e.clone() }).is_err(), "names are unique");
        assert_eq!(by_name(&s.db, "Cutaways").unwrap(), Some(e.clone()));
        add_mag(&s.db, X, M, ExportState::Queued, "t2").unwrap();
        assert!(add_mag(&s.db, X, M, ExportState::Queued, "t3").is_err(), "once per export");
        let list = mags(&s.db, X).unwrap();
        assert_eq!((list.len(), list[0].folder.as_str()), (1, testkit::folder(M).as_str()));
        assert_eq!(
            (list[0].mag_status, list[0].state, list[0].done_at.as_str()),
            (MagStatus::Online, ExportState::Queued, "")
        );
        set_state(&s.db, X, M, ExportState::Failed, Some("a file did not match"), "t4").unwrap();
        assert_eq!(mags(&s.db, X).unwrap()[0].error, "a file did not match");
        set_state(&s.db, X, M, ExportState::Done, None, "t5").unwrap();
        let on =
            OnExport { name: "Cutaways".into(), state: ExportState::Done, error: String::new(), since: Since::Kept };
        assert_eq!(exports_of_mag(&s.db, M).unwrap(), [on]);
        let m = &mags(&s.db, X).unwrap()[0];
        assert_eq!((m.state, m.error.as_str(), m.done_at.as_str()), (ExportState::Done, "", "t5"));
        assert_eq!(get(&s.db, X).unwrap().unwrap().updated_at, "t5");
        request_pull(&s.db, "pull-1", M, X, "op", "t6").unwrap();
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
