//! The `zmags`, `placements` and `copy_jobs` (kind `zmag_copy`) tables (rulebook §15: only
//! this module reads or writes them). serve writes them; the Zmag manager reads them.

use super::Role;
use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;

crate::text_enum! {
    /// `placements.status`.
    pub enum PlacementStatus {
        Copying = "copying",
        Complete = "complete",
        Failed = "failed",
        Suspect = "suspect",
    }
}

crate::text_enum! {
    /// `copy_jobs.status`.
    pub enum CopyJobStatus {
        Queued = "queued",
        Running = "running",
        Done = "done",
        Failed = "failed",
        Cancelled = "cancelled",
    }
}

crate::text_enum! {
    /// `copy_jobs.kind`; the Zmag manager's are `zmag_copy`.
    pub enum CopyKind {
        ZmagCopy = "zmag_copy",
        ExportCopy = "export_copy",
        IncomingCommit = "incoming_commit",
    }
}

/// The two words `zmags.station` holds besides a remote station's name.
const LOCAL: &str = "local";
const FORGOTTEN: &str = "forgotten";

/// Where a zmag is, as `zmags.station` holds it: parsed once, in the row reader, so no
/// code compares the column's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Station {
    /// This server's (plugged in or not).
    Local,
    /// The admin said it is gone for good (destroyed, retired): its copies do not count.
    Forgotten,
    /// A remote station's, by its name (status only here). A station cannot be named
    /// `local` or `forgotten`.
    Remote(String),
}

impl Station {
    pub fn parse(s: &str) -> Station {
        match s {
            LOCAL => Station::Local,
            FORGOTTEN => Station::Forgotten,
            name => Station::Remote(name.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Station::Local => LOCAL,
            Station::Forgotten => FORGOTTEN,
            Station::Remote(name) => name,
        }
    }
}

impl std::fmt::Display for Station {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A `zmags` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zmag {
    pub id: String,
    pub role: Role,
    pub pool_guid: String,
    pub station: Station,
    pub capacity: Option<i64>,
    pub created_at: String,
    pub last_seen_at: String,
}

impl Zmag {
    pub fn is_local(&self) -> bool {
        self.station == Station::Local
    }

    pub fn is_forgotten(&self) -> bool {
        self.station == Station::Forgotten
    }
}

/// What recording a local pool found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    New,
    Known,
    /// Known by name, but the pool is another one (destroyed and created again): the
    /// copies recorded on the old pool are no longer there.
    Recreated,
}

impl FromRow for Zmag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Zmag {
            id: r.text("id")?,
            role: r.parse("role")?,
            pool_guid: r.text("pool_guid")?,
            station: Station::parse(&r.text("station")?),
            capacity: r.opt_int("capacity_bytes")?,
            created_at: r.text("created_at")?,
            last_seen_at: r.opt_text("last_seen_at")?.unwrap_or_default(),
        })
    }
}

/// Every zmag the database knows, by name.
///
/// # Errors
/// A database error.
pub fn zmags(db: &Db) -> Result<Vec<Zmag>> {
    db.query_as(
        "SELECT id, role, pool_guid, station, capacity_bytes, created_at, last_seen_at FROM zmags ORDER BY id",
        &[],
    )
}

/// A local pool seen now: added the first time (its role from the pool), else its size,
/// last-seen time and place (back to local, if it had been forgotten) brought up to date.
/// A pool recreated under a known name has its old copies marked suspect.
///
/// # Errors
/// A database error.
pub fn seen(db: &Db, id: &str, role: Role, guid: &str, size: u64, now: &str) -> Result<Seen> {
    let before = zmags(db)?.into_iter().find(|z| z.id == id);
    let n = db.execute(
        "UPDATE zmags SET pool_guid = ?2, capacity_bytes = ?3, last_seen_at = ?4, station = ?5 WHERE id = ?1",
        &[id.into(), guid.into(), size.into(), now.into(), LOCAL.into()],
    )?;
    if n > 0 {
        if before.is_some_and(|z| z.pool_guid != guid) {
            suspect(db, id, None, "pool made again")?;
            return Ok(Seen::Recreated);
        }
        return Ok(Seen::Known);
    }
    db.execute(
        "INSERT INTO zmags(id, role, pool_guid, station, capacity_bytes, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        &[id.into(), role.as_str().into(), guid.into(), LOCAL.into(), size.into(), now.into()],
    )?;
    Ok(Seen::New)
}

/// Complete copies on `zmag` (one mag's, or all) are no longer counted: marked suspect with
/// the reason. Returns how many.
///
/// # Errors
/// A database error.
pub fn suspect(db: &Db, zmag: &str, mag: Option<&str>, why: &str) -> Result<usize> {
    db.execute(
        "UPDATE placements SET status = ?3, error = ?4, check_asked = 0 WHERE zmag_id = ?1 AND status = ?2 AND (?5 IS NULL OR mag_id = ?5)",
        &[
            zmag.into(),
            PlacementStatus::Complete.as_str().into(),
            PlacementStatus::Suspect.as_str().into(),
            why.into(),
            Value::from(mag),
        ],
    )
}

/// A zmag gone for good (`zmag-forget`): its copies are suspect and its tab says forgotten.
/// It comes back as local, its copies still suspect, if it is ever plugged in again.
///
/// # Errors
/// A database error.
pub fn forget(db: &Db, zmag: &str) -> Result<usize> {
    let n = suspect(db, zmag, None, "zmag forgotten")?;
    db.execute("UPDATE zmags SET station = ?2 WHERE id = ?1", &[zmag.into(), FORGOTTEN.into()])?;
    Ok(n)
}

/// Remember a drive SMART calls failing (by serial; again updates what was said).
///
/// # Errors
/// A database error.
pub fn mark_failing(db: &Db, serial: &str, said: &str, by: &str, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO failing_drives (serial, said, seen_at, seen_by) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(serial) DO UPDATE SET said = ?2, seen_at = ?3, seen_by = ?4",
        &[serial.into(), said.into(), now.into(), by.into()],
    )?;
    Ok(())
}

/// The serials of the drives SMART called failing.
///
/// # Errors
/// A database error.
pub fn failing(db: &Db) -> Result<std::collections::BTreeSet<String>> {
    struct Serial(String);
    impl FromRow for Serial {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Serial(r.text("serial")?))
        }
    }
    Ok(db.query_as::<Serial>("SELECT serial FROM failing_drives", &[])?.into_iter().map(|s| s.0).collect())
}

/// A mag on a zmag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub mag_id: String,
    pub zmag_id: String,
    pub status: PlacementStatus,
    pub copy_number: Option<i64>,
    pub copied_at: String,
    /// When every hash of it was last found right: at the copy, or at a check since.
    pub verified_at: String,
    /// The admin asked for a check of it (`zmag-check`) that is still to come.
    pub check_asked: bool,
    pub error: String,
}

impl FromRow for Placement {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Placement {
            mag_id: r.text("mag_id")?,
            zmag_id: r.text("zmag_id")?,
            status: r.parse("status")?,
            copy_number: r.opt_int("copy_number")?,
            copied_at: r.opt_text("copied_at")?.unwrap_or_default(),
            verified_at: r.opt_text("verified_at")?.unwrap_or_default(),
            check_asked: r.int("check_asked")? != 0,
            error: r.opt_text("error")?.unwrap_or_default(),
        })
    }
}

/// Every placement.
///
/// # Errors
/// A database error.
pub fn placements(db: &Db) -> Result<Vec<Placement>> {
    db.query_as(
        "SELECT mag_id, zmag_id, status, copy_number, copied_at, verified_at, check_asked, error
           FROM placements ORDER BY zmag_id, mag_id",
        &[],
    )
}

/// A copy of `mag` to `zmag` starts (a failed one before is tried again).
///
/// # Errors
/// A database error.
pub fn placement_copying(db: &Db, id: &str, mag: &str, zmag: &str) -> Result<()> {
    db.execute(
        "INSERT INTO placements(id, mag_id, zmag_id, status) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(mag_id, zmag_id) DO UPDATE SET status = ?4, error = NULL, check_asked = 0",
        &[id.into(), mag.into(), zmag.into(), PlacementStatus::Copying.as_str().into()],
    )
    .map(drop)
}

/// The copy is complete and verified: its copy number is the mag's count of complete copies.
///
/// # Errors
/// A database error.
pub fn placement_complete(db: &Db, mag: &str, zmag: &str, now: &str) -> Result<i64> {
    struct Count(i64);
    impl FromRow for Count {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Count(r.int("n")?))
        }
    }
    let done = Value::from(PlacementStatus::Complete.as_str());
    let n = db
        .query_one_as::<Count>(
            "SELECT COUNT(*) AS n FROM placements WHERE mag_id = ?1 AND status = ?2",
            &[mag.into(), done.clone()],
        )?
        .map_or(0, |c| c.0);
    db.execute(
        "UPDATE placements SET status = ?3, copy_number = ?4, copied_at = ?5, verified_at = ?5, error = NULL
         WHERE mag_id = ?1 AND zmag_id = ?2",
        &[mag.into(), zmag.into(), done, (n + 1).into(), now.into()],
    )?;
    Ok(n + 1)
}

/// # Errors
/// A database error.
pub fn placement_failed(db: &Db, mag: &str, zmag: &str, error: &str) -> Result<()> {
    db.execute(
        "UPDATE placements SET status = ?3, error = ?4 WHERE mag_id = ?1 AND zmag_id = ?2",
        &[mag.into(), zmag.into(), PlacementStatus::Failed.as_str().into(), error.into()],
    )
    .map(drop)
}

/// The mags complete on a zmag (its manifest lists them).
///
/// # Errors
/// A database error.
pub fn complete_on(db: &Db, zmag: &str) -> Result<Vec<String>> {
    Ok(placements(db)?
        .into_iter()
        .filter(|p| p.zmag_id == zmag && p.status == PlacementStatus::Complete)
        .map(|p| p.mag_id)
        .collect())
}

/// Ask for a check of the complete copies on `zmag`: of these mags, or of all (none named).
/// How many.
///
/// # Errors
/// A database error.
pub fn ask_check(db: &Db, zmag: &str, mags: &[String]) -> Result<usize> {
    let mut n = 0;
    for p in placements(db)?.iter().filter(|p| p.zmag_id == zmag && p.status == PlacementStatus::Complete) {
        if mags.is_empty() || mags.contains(&p.mag_id) {
            n += db.execute(
                "UPDATE placements SET check_asked = 1 WHERE zmag_id = ?1 AND mag_id = ?2",
                &[zmag.into(), p.mag_id.as_str().into()],
            )?;
        }
    }
    Ok(n)
}

/// Is a check of `mag`'s copy on `zmag` still asked for?
///
/// # Errors
/// A database error.
pub fn check_asked(db: &Db, mag: &str, zmag: &str) -> Result<bool> {
    Ok(placements(db)?.iter().any(|p| p.mag_id == mag && p.zmag_id == zmag && p.check_asked))
}

/// The checks of `zmag` still to come are not wanted any more: how many.
///
/// # Errors
/// A database error.
pub fn drop_checks(db: &Db, zmag: &str) -> Result<usize> {
    db.execute("UPDATE placements SET check_asked = 0 WHERE zmag_id = ?1 AND check_asked = 1", &[zmag.into()])
}

/// Every hash of the copy was found right at `now`.
///
/// # Errors
/// A database error.
pub fn set_checked(db: &Db, mag: &str, zmag: &str, now: &str) -> Result<()> {
    db.execute(
        "UPDATE placements SET check_asked = 0, verified_at = ?3 WHERE mag_id = ?1 AND zmag_id = ?2",
        &[mag.into(), zmag.into(), now.into()],
    )
    .map(drop)
}

/// A whole-mag copy to a zmag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyJob {
    pub id: String,
    pub mag_id: String,
    pub folder: String,
    pub zmag_id: String,
    pub status: CopyJobStatus,
    pub bytes_total: i64,
    /// Copied, and once it is past `bytes_total`, also what was read back ([`CopyJob::step`]).
    pub bytes_done: i64,
    pub requested_by: String,
    pub created_at: String,
    pub error: String,
}

/// What a running copy is doing, and how many of its bytes that has done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyStep {
    Copying(i64),
    /// All is on the zmag; every file is read back and its hash compared.
    Checking(i64),
}

impl CopyStep {
    /// Of `total`, never over 100.
    pub fn percent(self, total: i64) -> i64 {
        let (CopyStep::Copying(done) | CopyStep::Checking(done)) = self;
        (done.max(0) * 100).checked_div(total).unwrap_or(0).min(100)
    }
}

impl CopyJob {
    pub fn step(&self) -> CopyStep {
        match self.bytes_done - self.bytes_total {
            checked if checked > 0 && self.status == CopyJobStatus::Running => CopyStep::Checking(checked),
            _ => CopyStep::Copying(self.bytes_done),
        }
    }
}

impl FromRow for CopyJob {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(CopyJob {
            id: r.text("id")?,
            mag_id: r.text("mag_id")?,
            folder: r.opt_text("folder")?.unwrap_or_default(),
            zmag_id: r.text("zmag_id")?,
            status: r.parse("status")?,
            bytes_total: r.opt_int("bytes_total")?.unwrap_or(0),
            bytes_done: r.opt_int("bytes_done")?.unwrap_or(0),
            requested_by: r.text("requested_by")?,
            created_at: r.text("created_at")?,
            error: r.opt_text("error")?.unwrap_or_default(),
        })
    }
}

/// A mag (its folder) and a zmag, for the health file (PLAN.md D34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagOn {
    pub folder: String,
    pub zmag: String,
}

impl FromRow for MagOn {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagOn { folder: r.text("folder")?, zmag: r.text("zmag")? })
    }
}

/// Copies marked suspect (they no longer count), by mag folder: not those on a zmag that
/// was forgotten, which are gone because someone said so.
///
/// # Errors
/// A database error.
pub fn suspect_copies(db: &Db) -> Result<Vec<MagOn>> {
    db.query_as(
        "SELECT m.folder AS folder, p.zmag_id AS zmag FROM placements p JOIN mags m ON m.id = p.mag_id
         LEFT JOIN zmags z ON z.id = p.zmag_id
         WHERE p.status = ?1 AND COALESCE(z.station, '') <> ?2 ORDER BY m.folder, p.zmag_id",
        &[PlacementStatus::Suspect.as_str().into(), FORGOTTEN.into()],
    )
}

/// How many mags ingested before `since` (ISO time) do not have complete copies on two zmags
/// that count (one that was forgotten does not).
///
/// # Errors
/// A database error.
pub fn without_two_copies(db: &Db, since: &str) -> Result<usize> {
    let short: Vec<MagOn> = db.query_as(
        "SELECT m.folder AS folder, '' AS zmag FROM mags m WHERE m.status IN (?1, ?2) AND m.ingested_at < ?3
         AND (SELECT COUNT(DISTINCT p.zmag_id) FROM placements p JOIN zmags z ON z.id = p.zmag_id
           WHERE p.mag_id = m.id AND p.status = ?4 AND z.station <> ?5) < 2",
        &[
            crate::mag::store::MagStatus::Online.as_str().into(),
            crate::mag::store::MagStatus::Cold.as_str().into(),
            since.into(),
            PlacementStatus::Complete.as_str().into(),
            FORGOTTEN.into(),
        ],
    )?;
    Ok(short.len())
}

/// Zmag copies of mags on the server that failed at or after `since` (ISO time; empty: ever)
/// and were not queued again after (a later copy of the same mag to the same zmag that is
/// waiting, running or done). A zmag that was forgotten gets no copies any more.
///
/// # Errors
/// A database error.
pub fn failed_copies_since(db: &Db, since: &str) -> Result<Vec<MagOn>> {
    db.query_as(
        "SELECT DISTINCT m.folder AS folder, j.zmag_id AS zmag FROM copy_jobs j JOIN mags m ON m.id = j.mag_id
         LEFT JOIN zmags z ON z.id = j.zmag_id
         WHERE j.kind = ?1 AND j.status = ?2 AND j.finished_at >= ?3 AND m.status = ?7
         AND COALESCE(z.station, '') <> ?8
         AND NOT EXISTS (SELECT 1 FROM copy_jobs k WHERE k.kind = ?1 AND k.mag_id = j.mag_id
           AND k.zmag_id IS j.zmag_id AND k.created_at > j.created_at AND k.status IN (?4, ?5, ?6))
         ORDER BY m.folder, j.zmag_id",
        &[
            CopyKind::ZmagCopy.as_str().into(),
            CopyJobStatus::Failed.as_str().into(),
            since.into(),
            CopyJobStatus::Queued.as_str().into(),
            CopyJobStatus::Running.as_str().into(),
            CopyJobStatus::Done.as_str().into(),
            crate::mag::store::MagStatus::Online.as_str().into(),
            FORGOTTEN.into(),
        ],
    )
}

const SELECT_JOB: &str = "SELECT j.id, j.mag_id, m.folder, j.zmag_id, j.status, j.bytes_total, j.bytes_done,
    j.requested_by, j.created_at, j.error FROM copy_jobs j LEFT JOIN mags m ON m.id = j.mag_id";

/// The zmag copies still to do or running, oldest first (in the order queued within one
/// second), then the last `finished` others.
///
/// # Errors
/// A database error.
pub fn jobs(db: &Db, finished: i64) -> Result<Vec<CopyJob>> {
    let kind = Value::from(CopyKind::ZmagCopy.as_str());
    let (q, r) = (CopyJobStatus::Queued.as_str(), CopyJobStatus::Running.as_str());
    let mut open: Vec<CopyJob> = db.query_as(
        &format!("{SELECT_JOB} WHERE j.kind = ?1 AND j.status IN (?2, ?3) ORDER BY j.created_at, j.rowid"),
        &[kind.clone(), q.into(), r.into()],
    )?;
    let old: Vec<CopyJob> = db.query_as(
        &format!(
            "{SELECT_JOB} WHERE j.kind = ?1 AND j.status NOT IN (?2, ?3) ORDER BY j.finished_at DESC, j.id LIMIT ?4"
        ),
        &[kind, q.into(), r.into(), finished.into()],
    )?;
    open.extend(old);
    Ok(open)
}

/// A copy of this mag to this zmag is queued or running.
///
/// # Errors
/// A database error.
pub fn has_open_job(db: &Db, mag: &str, zmag: &str) -> Result<bool> {
    Ok(jobs(db, 0)?.iter().any(|j| j.mag_id == mag && j.zmag_id == zmag))
}

/// Queue a whole-mag copy.
///
/// # Errors
/// A database error.
pub fn queue(db: &Db, id: &str, mag: &str, zmag: &str, total: i64, by: &str, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO copy_jobs(id, kind, mag_id, zmag_id, status, bytes_total, requested_by, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        &[
            id.into(),
            CopyKind::ZmagCopy.as_str().into(),
            mag.into(),
            zmag.into(),
            CopyJobStatus::Queued.as_str().into(),
            total.into(),
            by.into(),
            now.into(),
        ],
    )
    .map(drop)
}

/// # Errors
/// A database error.
pub fn set_status(db: &Db, id: &str, status: CopyJobStatus, error: Option<&str>, now: &str) -> Result<()> {
    let col = if status == CopyJobStatus::Running { "started_at" } else { "finished_at" };
    db.execute(
        &format!("UPDATE copy_jobs SET status = ?2, error = ?3, {col} = ?4, attempts = attempts + ?5 WHERE id = ?1"),
        &[
            id.into(),
            status.as_str().into(),
            Value::from(error),
            now.into(),
            i64::from(status == CopyJobStatus::Running).into(),
        ],
    )
    .map(drop)
}

/// # Errors
/// A database error.
pub fn set_progress(db: &Db, id: &str, done: u64) -> Result<()> {
    db.execute("UPDATE copy_jobs SET bytes_done = ?2 WHERE id = ?1", &[id.into(), done.into()]).map(drop)
}

/// Copies left running by a stopped serve are queued again (they start over).
///
/// # Errors
/// A database error.
pub fn requeue_interrupted(db: &Db) -> Result<usize> {
    db.execute(
        "UPDATE copy_jobs SET status = ?2, bytes_done = 0 WHERE kind = ?1 AND status = ?3",
        &[
            CopyKind::ZmagCopy.as_str().into(),
            CopyJobStatus::Queued.as_str().into(),
            CopyJobStatus::Running.as_str().into(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_is_parsed_once_and_written_back_as_it_was_stored() {
        for (text, st) in [
            ("local", Station::Local),
            ("forgotten", Station::Forgotten),
            ("station-2", Station::Remote("station-2".into())),
        ] {
            assert_eq!(Station::parse(text), st);
            assert_eq!(st.as_str(), text);
        }
    }
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000a2";

    #[test]
    fn zmags_placements_and_copy_jobs_round_trip() {
        let s = testkit::server("zmag-store");
        let db = &s.db;
        testkit::project(db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag(db, M, P, &[("A/C1.MP4", b"one")]);
        assert_eq!(seen(db, "zmag-01", Role::Primary, "g1", 100, "t1").unwrap(), Seen::New);
        assert_eq!(seen(db, "zmag-01", Role::Backup, "g1", 200, "t2").unwrap(), Seen::Known, "known: role kept");
        let z = &zmags(db).unwrap()[0];
        assert_eq!((z.role, z.capacity, z.last_seen_at.as_str(), z.is_local()), (Role::Primary, Some(200), "t2", true));
        queue(db, "j1", M, "zmag-01", 3, "magvault", "t3").unwrap();
        assert!(has_open_job(db, M, "zmag-01").unwrap());
        set_status(db, "j1", CopyJobStatus::Running, None, "t4").unwrap();
        set_progress(db, "j1", 2).unwrap();
        let j = &jobs(db, 5).unwrap()[0];
        assert_eq!(
            (j.status, j.bytes_done, j.bytes_total, j.folder.as_str()),
            (CopyJobStatus::Running, 2, 3, testkit::folder(M).as_str())
        );
        assert_eq!(requeue_interrupted(db).unwrap(), 1);
        set_status(db, "j1", CopyJobStatus::Done, None, "t5").unwrap();
        assert!(!has_open_job(db, M, "zmag-01").unwrap());
        assert_eq!(jobs(db, 5).unwrap()[0].status, CopyJobStatus::Done);
        placement_copying(db, "p1", M, "zmag-01").unwrap();
        placement_failed(db, M, "zmag-01", "SHA-256 mismatch").unwrap();
        assert_eq!(placements(db).unwrap()[0].status, PlacementStatus::Failed);
        placement_copying(db, "p2", M, "zmag-01").unwrap();
        assert_eq!(placement_complete(db, M, "zmag-01", "t6").unwrap(), 1);
        let p = &placements(db).unwrap()[0];
        assert_eq!((p.status, p.copy_number, p.error.as_str()), (PlacementStatus::Complete, Some(1), ""));
        assert_eq!(complete_on(db, "zmag-01").unwrap(), [M]);
        // Recreated under the same name: the old copy is suspect, not counted.
        assert_eq!(seen(db, "zmag-01", Role::Primary, "g1-new", 200, "t8").unwrap(), Seen::Recreated);
        let p = &placements(db).unwrap()[0];
        assert_eq!(p.status, PlacementStatus::Suspect);
        assert_eq!(p.error, "pool made again");
        // Forgotten: its copies suspect, its tab forgotten; seen again: local, copies still suspect.
        placement_copying(db, "p3", M, "zmag-01").unwrap();
        placement_complete(db, M, "zmag-01", "t9").unwrap();
        assert_eq!(forget(db, "zmag-01").unwrap(), 1);
        assert!(zmags(db).unwrap()[0].is_forgotten() && complete_on(db, "zmag-01").unwrap().is_empty());
        assert_eq!(seen(db, "zmag-01", Role::Primary, "g1-new", 200, "t10").unwrap(), Seen::Known);
        assert!(zmags(db).unwrap()[0].is_local() && complete_on(db, "zmag-01").unwrap().is_empty());
        let m = &crate::mag::store::sizes(db).unwrap()[0];
        assert_eq!((m.id.as_str(), m.size), (M, 3));
        // Every state the enums name is one the schema accepts.
        for st in CopyJobStatus::ALL {
            set_status(db, "j1", *st, None, "t7").unwrap();
        }
        for st in PlacementStatus::ALL {
            db.execute("UPDATE placements SET status = ?1", &[st.as_str().into()]).unwrap();
        }
        // Queued in one second: they run in the order queued, whatever their ids.
        db.execute("DELETE FROM copy_jobs", &[]).unwrap();
        for id in ["jz", "ja", "jm"] {
            queue(db, id, M, "zmag-01", 3, "magvault", "t20").unwrap();
        }
        let order: Vec<String> = jobs(db, 0).unwrap().into_iter().map(|j| j.id).collect();
        assert_eq!(order, ["jz", "ja", "jm"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
