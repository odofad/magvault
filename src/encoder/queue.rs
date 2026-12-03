//! The encoder queue: the `encoder_jobs` and `encoder_job_clips` tables. Only this module
//! reads or writes them (rulebook §15); states and types are the enums below, bound as
//! parameters, never spelled in SQL (§14). serve's worker, its admin requests, ingest and the
//! Project manager (320p jobs), the CLI and the TUI all go through these functions.
//!
//! `clips.proxy_status` is still set here for the clips of a retried or re-queued 320p job,
//! because the clips are chosen through `encoder_job_clips`; it moves to the mags and clips
//! owner in wave 3, step 4.

use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::{Error, Result};

crate::text_enum! {
    /// `encoder_jobs.status`. A new job is queued.
    #[derive(Default)]
    pub enum JobStatus {
        #[default]
        Queued = "queued",
        Running = "running",
        Done = "done",
        Failed = "failed",
        Cancelled = "cancelled",
    }
}

crate::text_enum! {
    /// `encoder_job_clips.status`.
    pub enum JobClipStatus {
        Queued = "queued",
        Running = "running",
        Done = "done",
        Failed = "failed",
    }
}

crate::text_enum! {
    /// `encoder_jobs.type`: 320p proxy, HQ proxy, ad-hoc (`custom_encode/`).
    #[derive(Default)]
    pub enum JobType {
        #[default]
        P320 = "320p",
        Hq = "hq",
        Custom = "custom",
    }
}

fn s(v: impl std::fmt::Display) -> Value {
    v.to_string().into()
}

// ---- reading ----------------------------------------------------------------------------------

/// A job as `encoder status` and the TUI show it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Job {
    pub id: String,
    pub kind: JobType,
    pub status: JobStatus,
    pub folder: String,
    pub project: String,
    /// The profile the job last ran with (a 320p job follows the backend: the GPU profile, or
    /// the CPU one after a fallback); the requested one until it first runs.
    pub profile: String,
    pub priority: i64,
    pub clips_total: i64,
    pub clips_done: i64,
    pub progress: i64,
    pub attempts: i64,
    pub cancel_requested: bool,
    pub error: String,
    pub created_at: String,
    pub started_at: String,
    pub finished_at: String,
    pub output_root: String,
}

impl FromRow for Job {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let text = |c: &str| r.opt_text(c).map(Option::unwrap_or_default);
        let int = |c: &str| r.opt_int(c).map(|v| v.unwrap_or(0));
        Ok(Job {
            id: r.text("id")?,
            kind: r.parse("type")?,
            status: r.parse("status")?,
            folder: text("folder")?,
            project: text("project")?,
            profile: r.text("profile_id")?,
            priority: int("priority")?,
            clips_total: int("clips_total")?,
            clips_done: int("clips_done")?,
            progress: int("progress")?,
            attempts: int("attempts")?,
            cancel_requested: int("cancel_requested")? != 0,
            error: text("error")?,
            created_at: text("created_at")?,
            started_at: text("started_at")?,
            finished_at: text("finished_at")?,
            output_root: r.text("output_root")?,
        })
    }
}

/// Running, then queued (priority, age), then failed, then the last `done_n` finished.
///
/// # Errors
/// A database error.
pub fn jobs(db: &Db, done_n: usize) -> Result<Vec<Job>> {
    let rows: Vec<Job> = db.query_as(
        "SELECT j.id, j.type, j.status, m.folder, m.project_id AS project, j.profile_id, j.priority, j.clips_total,
                j.clips_done, j.progress, j.attempts, j.cancel_requested, j.error, j.created_at, j.started_at,
                j.finished_at, j.output_root
         FROM encoder_jobs j JOIN mags m ON m.id = j.mag_id
         ORDER BY CASE j.status WHEN ?1 THEN 0 WHEN ?2 THEN 1 WHEN ?3 THEN 2 ELSE 3 END,
                  CASE WHEN j.status IN (?4, ?5) THEN j.finished_at END DESC, j.priority DESC, j.created_at, j.id",
        &[
            s(JobStatus::Running),
            s(JobStatus::Queued),
            s(JobStatus::Failed),
            s(JobStatus::Done),
            s(JobStatus::Cancelled),
        ],
    )?;
    // The project's name, from its owner (the query read the project's id).
    let names: std::collections::BTreeMap<String, String> =
        crate::projects::store::list(db)?.into_iter().map(|p| (p.id, p.name)).collect();
    let mut done = 0;
    Ok(rows
        .into_iter()
        .map(|mut j| {
            j.project = names.get(&j.project).cloned().unwrap_or_default();
            j
        })
        .filter(|j| {
            if matches!(j.status, JobStatus::Done | JobStatus::Cancelled) {
                done += 1;
                done <= done_n
            } else {
                true
            }
        })
        .collect())
}

struct Id {
    id: String,
}

impl FromRow for Id {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Id { id: r.text("id")? })
    }
}

struct Count {
    n: i64,
}

impl FromRow for Count {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Count { n: r.int("n")? })
    }
}

/// A job by full UUID or a unique prefix (at least 4 characters).
///
/// # Errors
/// A malformed key, no such job, several jobs, or a database error.
pub fn find_job(db: &Db, key: &str) -> Result<String> {
    if key.len() < 4 || !key.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        crate::bail!("a job is named by its UUID or the first characters of it (at least 4)");
    }
    let rows: Vec<Id> = db.query_as("SELECT id FROM encoder_jobs WHERE id LIKE ?1 || '%'", &[key.into()])?;
    match rows.as_slice() {
        [one] => Ok(one.id.clone()),
        [] => Err(Error::new(format!("no encoder job {key}"))),
        _ => Err(Error::new(format!("{key} matches {} jobs; give more of the UUID", rows.len()))),
    }
}

/// How many jobs wait in the queue.
///
/// # Errors
/// A database error.
pub fn count_queued(db: &Db) -> Result<i64> {
    let c: Option<Count> =
        db.query_one_as("SELECT COUNT(*) AS n FROM encoder_jobs WHERE status = ?1", &[s(JobStatus::Queued)])?;
    Ok(c.map_or(0, |c| c.n))
}

/// The mag has a job of this type (any state).
///
/// # Errors
/// A database error.
pub fn has_job(db: &Db, mag_id: &str, kind: JobType) -> Result<bool> {
    let c: Option<Count> = db.query_one_as(
        "SELECT COUNT(*) AS n FROM encoder_jobs WHERE mag_id = ?1 AND type = ?2",
        &[mag_id.into(), s(kind)],
    )?;
    Ok(c.is_some_and(|c| c.n > 0))
}

/// The oldest of the highest-priority queued jobs.
///
/// # Errors
/// A database error.
pub fn next_queued(db: &Db) -> Result<Option<String>> {
    let j: Option<Id> = db.query_one_as(
        "SELECT id FROM encoder_jobs WHERE status = ?1 ORDER BY priority DESC, created_at, id LIMIT 1",
        &[s(JobStatus::Queued)],
    )?;
    Ok(j.map(|j| j.id))
}

/// What the worker needs to run a job.
#[derive(Debug, Clone)]
pub struct JobToRun {
    pub kind: JobType,
    pub profile_id: String,
    pub output_root: String,
    pub folder: String,
    pub cancel_requested: bool,
    pub clips_total: i64,
}

impl FromRow for JobToRun {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(JobToRun {
            kind: r.parse("type")?,
            profile_id: r.text("profile_id")?,
            output_root: r.text("output_root")?,
            folder: r.text("folder")?,
            cancel_requested: r.int("cancel_requested")? != 0,
            clips_total: r.int("clips_total")?,
        })
    }
}

/// # Errors
/// A database error, or a row that does not read.
pub fn job_to_run(db: &Db, id: &str) -> Result<Option<JobToRun>> {
    db.query_one_as(
        "SELECT j.type, j.profile_id, j.output_root, m.folder, j.cancel_requested, j.clips_total
         FROM encoder_jobs j JOIN mags m ON m.id = j.mag_id WHERE j.id = ?1",
        &[id.into()],
    )
}

/// A clip of a job that is not done yet.
#[derive(Debug, Clone)]
pub struct ClipTodo {
    pub id: String,
    pub rel: String,
    pub duration_ms: Option<i64>,
    pub wh: Option<(i64, i64)>,
}

impl FromRow for ClipTodo {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(ClipTodo {
            id: r.text("id")?,
            rel: r.text("relative_path")?,
            duration_ms: r.opt_int("duration_ms")?,
            wh: r.opt_int("width")?.zip(r.opt_int("height")?),
        })
    }
}

/// The job's clips that are not done, by path.
///
/// # Errors
/// A database error.
pub fn clips_to_do(db: &Db, job: &str) -> Result<Vec<ClipTodo>> {
    db.query_as(
        "SELECT c.id, c.relative_path, c.duration_ms, c.width, c.height
         FROM encoder_job_clips jc JOIN clips c ON c.id = jc.clip_id
         WHERE jc.job_id = ?1 AND jc.status <> ?2 ORDER BY c.relative_path",
        &[job.into(), s(JobClipStatus::Done)],
    )
}

/// The admin asked to cancel the running job.
///
/// # Errors
/// A database error.
pub fn cancel_requested(db: &Db, job: &str) -> Result<bool> {
    struct Flag {
        on: bool,
    }
    impl FromRow for Flag {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Flag { on: r.int("cancel_requested")? != 0 })
        }
    }
    let f: Option<Flag> = db.query_one_as("SELECT cancel_requested FROM encoder_jobs WHERE id = ?1", &[job.into()])?;
    Ok(f.is_some_and(|f| f.on))
}

/// A job's state, type and mag folder (admin requests check them first).
#[derive(Debug, Clone)]
pub struct JobRef {
    pub status: JobStatus,
    pub kind: JobType,
    pub folder: String,
}

impl FromRow for JobRef {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(JobRef {
            status: r.parse("status")?,
            kind: r.parse("type")?,
            folder: r.opt_text("folder")?.unwrap_or_default(),
        })
    }
}

/// # Errors
/// No such job, or a database error.
pub fn job_ref(db: &Db, id: &str) -> Result<JobRef> {
    db.query_one_as(
        "SELECT status, type, (SELECT folder FROM mags WHERE id = mag_id) AS folder FROM encoder_jobs WHERE id = ?1",
        &[id.into()],
    )?
    .ok_or_else(|| Error::new(format!("no encoder job {id}")))
}

// ---- creating ---------------------------------------------------------------------------------

/// A job to queue: 320p proxies of a mag (ingest, a serve commit, the Project manager) or an
/// ad-hoc job (`job-new`).
pub struct NewJob<'a> {
    pub kind: JobType,
    pub mag_id: &'a str,
    pub profile: &'a str,
    pub priority: i64,
    pub output_root: String,
    pub requested_by: &'a str,
    pub now: &'a str,
    pub clip_ids: &'a [String],
}

/// Queue a job and its clip list (one `encoder_job_clips` row per clip). The caller is inside
/// a transaction. Returns the job's id.
///
/// # Errors
/// A database error.
pub fn create(db: &Db, j: &NewJob) -> Result<String> {
    let id = crate::util::uuid_v4()?;
    db.execute(
        "INSERT INTO encoder_jobs(id, type, mag_id, profile_id, priority, status, clips_total, output_root,
                                  requested_by, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        &[
            id.as_str().into(),
            s(j.kind),
            j.mag_id.into(),
            j.profile.into(),
            j.priority.into(),
            s(JobStatus::Queued),
            (j.clip_ids.len() as i64).into(),
            j.output_root.as_str().into(),
            j.requested_by.into(),
            j.now.into(),
        ],
    )?;
    for clip in j.clip_ids {
        db.execute(
            "INSERT INTO encoder_job_clips(job_id, clip_id, status) VALUES (?1, ?2, ?3)",
            &[id.as_str().into(), clip.as_str().into(), s(JobClipStatus::Queued)],
        )?;
    }
    Ok(id)
}

/// Queue the 320p proxy job of a mag (ingest, a serve commit, the Project manager assigning a
/// temp's mags). The caller is inside a transaction. Returns the job's id.
///
/// # Errors
/// A database error.
pub fn create_proxy_job(
    db: &Db,
    mag_id: &str,
    folder: &str,
    profile: &str,
    requested_by: &str,
    now: &str,
    clip_ids: &[String],
) -> Result<String> {
    create(
        db,
        &NewJob {
            kind: JobType::P320,
            mag_id,
            profile,
            priority: 0,
            output_root: format!("proxies/db/{folder}"),
            requested_by,
            now,
            clip_ids,
        },
    )
}

// ---- the worker -------------------------------------------------------------------------------

/// Jobs and clips left running by a stopped serve go back to the queue (done clips stay
/// done). Returns how many jobs.
///
/// # Errors
/// A database error.
pub fn requeue_interrupted(db: &Db) -> Result<usize> {
    let n = db.execute(
        "UPDATE encoder_jobs SET status = ?1, progress = 0 WHERE status = ?2",
        &[s(JobStatus::Queued), s(JobStatus::Running)],
    )?;
    db.execute(
        "UPDATE encoder_job_clips SET status = ?1 WHERE status = ?2",
        &[s(JobClipStatus::Queued), s(JobClipStatus::Running)],
    )?;
    Ok(n)
}

/// # Errors
/// A database error.
pub fn mark_running(db: &Db, job: &str, now: &str, clips_done: i64, progress: i64, profile: &str) -> Result<()> {
    db.execute(
        "UPDATE encoder_jobs SET status = ?2, started_at = ?3, finished_at = NULL, error = NULL, attempts = attempts + 1,
                clips_done = ?4, progress = ?5, profile_id = ?6 WHERE id = ?1",
        &[job.into(), s(JobStatus::Running), now.into(), clips_done.into(), progress.into(), profile.into()],
    )
    .map(drop)
}

/// The profile the job runs with now (a GPU failure reruns it on the CPU profile).
///
/// # Errors
/// A database error.
pub fn set_profile(db: &Db, job: &str, profile: &str) -> Result<()> {
    db.execute("UPDATE encoder_jobs SET profile_id = ?2 WHERE id = ?1", &[job.into(), profile.into()]).map(drop)
}

/// # Errors
/// A database error.
pub fn set_progress(db: &Db, job: &str, progress: i64) -> Result<()> {
    db.execute("UPDATE encoder_jobs SET progress = ?2 WHERE id = ?1", &[job.into(), progress.into()]).map(drop)
}

/// # Errors
/// A database error.
pub fn set_clips_done(db: &Db, job: &str, done: i64, progress: i64) -> Result<()> {
    db.execute(
        "UPDATE encoder_jobs SET clips_done = ?2, progress = ?3 WHERE id = ?1",
        &[job.into(), done.into(), progress.into()],
    )
    .map(drop)
}

/// A clip's state; `error` is kept for a failed clip and cleared otherwise.
///
/// # Errors
/// A database error.
pub fn set_clip(db: &Db, job: &str, clip: &str, status: JobClipStatus, error: Option<&str>) -> Result<()> {
    let sql = match status {
        JobClipStatus::Running => {
            "UPDATE encoder_job_clips SET status = ?3, error = NULL WHERE job_id = ?1 AND clip_id = ?2"
        }
        JobClipStatus::Failed => {
            "UPDATE encoder_job_clips SET status = ?3, error = ?4 WHERE job_id = ?1 AND clip_id = ?2"
        }
        _ => "UPDATE encoder_job_clips SET status = ?3 WHERE job_id = ?1 AND clip_id = ?2",
    };
    let mut p: Vec<Value> = vec![job.into(), clip.into(), s(status)];
    if status == JobClipStatus::Failed {
        p.push(error.unwrap_or_default().into());
    }
    db.execute(sql, &p).map(drop)
}

/// The job's running clip goes back to the queue (a cancel or a stop).
///
/// # Errors
/// A database error.
pub fn running_clips_queued(db: &Db, job: &str) -> Result<()> {
    db.execute(
        "UPDATE encoder_job_clips SET status = ?2 WHERE job_id = ?1 AND status = ?3",
        &[job.into(), s(JobClipStatus::Queued), s(JobClipStatus::Running)],
    )
    .map(drop)
}

/// Cancelled before it ran: a queued job (the admin), or one whose cancel was requested before
/// the worker picked it up.
///
/// # Errors
/// A database error.
pub fn mark_cancelled(db: &Db, job: &str, now: &str) -> Result<()> {
    db.execute(
        "UPDATE encoder_jobs SET status = ?2, finished_at = ?3 WHERE id = ?1",
        &[job.into(), s(JobStatus::Cancelled), now.into()],
    )
    .map(drop)
}

/// Cancelled while it ran, at the admin's request (the request is cleared).
///
/// # Errors
/// A database error.
pub fn mark_cancelled_running(db: &Db, job: &str, now: &str) -> Result<()> {
    db.execute(
        "UPDATE encoder_jobs SET status = ?2, cancel_requested = 0, finished_at = ?3 WHERE id = ?1",
        &[job.into(), s(JobStatus::Cancelled), now.into()],
    )
    .map(drop)
}

/// Back in the queue because serve stopped during the job.
///
/// # Errors
/// A database error.
pub fn mark_stopped(db: &Db, job: &str, progress: i64) -> Result<()> {
    db.execute(
        "UPDATE encoder_jobs SET status = ?2, progress = ?3 WHERE id = ?1",
        &[job.into(), s(JobStatus::Queued), progress.into()],
    )
    .map(drop)
}

/// # Errors
/// A database error.
pub fn mark_done(db: &Db, job: &str, clips_done: i64, now: &str) -> Result<()> {
    db.execute(
        "UPDATE encoder_jobs SET status = ?2, progress = 100, clips_done = ?3, finished_at = ?4, error = NULL WHERE id = ?1",
        &[job.into(), s(JobStatus::Done), clips_done.into(), now.into()],
    )
    .map(drop)
}

/// Failed: before it ran (`clips_done` None: setup, profile, output root) or after its clips.
///
/// # Errors
/// A database error.
pub fn mark_failed(db: &Db, job: &str, clips_done: Option<i64>, now: &str, error: &str) -> Result<()> {
    match clips_done {
        None => db.execute(
            "UPDATE encoder_jobs SET status = ?2, error = ?3, finished_at = ?4 WHERE id = ?1",
            &[job.into(), s(JobStatus::Failed), error.into(), now.into()],
        ),
        Some(n) => db.execute(
            "UPDATE encoder_jobs SET status = ?2, clips_done = ?3, finished_at = ?4, error = ?5 WHERE id = ?1",
            &[job.into(), s(JobStatus::Failed), n.into(), now.into(), error.into()],
        ),
    }
    .map(drop)
}

// ---- admin requests (inside serve's transaction) --------------------------------------------

/// Retry: the clips not done are queued again (a 320p job's proxies pending again), and the
/// job is queued.
///
/// # Errors
/// A database error.
pub fn retry(db: &Db, job: &str, kind: JobType, now: &str) -> Result<()> {
    db.execute(
        "UPDATE encoder_job_clips SET status = ?2, error = NULL WHERE job_id = ?1 AND status <> ?3",
        &[job.into(), s(JobClipStatus::Queued), s(JobClipStatus::Done)],
    )?;
    if kind == JobType::P320 {
        db.execute(
            "UPDATE clips SET proxy_status = 'pending', updated_at = ?2
             WHERE id IN (SELECT clip_id FROM encoder_job_clips WHERE job_id = ?1 AND status = ?3)",
            &[job.into(), now.into(), s(JobClipStatus::Queued)],
        )?;
    }
    db.execute(
        "UPDATE encoder_jobs SET status = ?2, error = NULL, cancel_requested = 0, finished_at = NULL WHERE id = ?1",
        &[job.into(), s(JobStatus::Queued)],
    )
    .map(drop)
}

/// Re-queue: every clip is encoded again (a 320p job's proxies pending again).
///
/// # Errors
/// A database error.
pub fn requeue(db: &Db, job: &str, kind: JobType, now: &str) -> Result<()> {
    db.execute(
        "UPDATE encoder_job_clips SET status = ?2, error = NULL WHERE job_id = ?1",
        &[job.into(), s(JobClipStatus::Queued)],
    )?;
    if kind == JobType::P320 {
        db.execute(
            "UPDATE clips SET proxy_status = 'pending', updated_at = ?2
             WHERE id IN (SELECT clip_id FROM encoder_job_clips WHERE job_id = ?1)",
            &[job.into(), now.into()],
        )?;
    }
    db.execute(
        "UPDATE encoder_jobs SET status = ?2, error = NULL, cancel_requested = 0, clips_done = 0, progress = 0,
                finished_at = NULL WHERE id = ?1",
        &[job.into(), s(JobStatus::Queued)],
    )
    .map(drop)
}

/// Ask the worker to stop the running job (its running clip stops).
///
/// # Errors
/// A database error.
pub fn request_cancel(db: &Db, job: &str) -> Result<()> {
    db.execute("UPDATE encoder_jobs SET cancel_requested = 1 WHERE id = ?1", &[job.into()]).map(drop)
}

/// # Errors
/// A database error.
pub fn set_priority(db: &Db, job: &str, priority: i64) -> Result<()> {
    db.execute("UPDATE encoder_jobs SET priority = ?2 WHERE id = ?1", &[job.into(), priority.into()]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A database with one real project, one mag and two clips.
    fn db(name: &str) -> (Db, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("magvault-queue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        let req = crate::cardinfo::Requirements::default();
        let p = crate::projects::store::NewProject {
            id: "p",
            name: "ACME",
            kind: crate::projects::store::Kind::Real,
            notes: "",
            requirements: &req,
            seq: 1,
            now: "t",
            approved_by: None,
        };
        crate::projects::store::create(&db, &p).unwrap();
        db.exec(
            "INSERT INTO mags(id, project_id, folder, shoot_date, file_format, gamma, gamut, status, size_bytes, file_count,
                              ingested_by, ingested_at, updated_at)
             VALUES ('m', 'p', 'MAG1', '2026-12-03', 'XAVC', 'S-Log3', 'S-Gamut3', 'online', 1, 2, 'op', 't', 't');
             INSERT INTO clips(id, mag_id, relative_path, original_filename, size, checksum, created_at, updated_at)
             VALUES ('c1', 'm', 'A/C1.MP4', 'C1.MP4', 1, 'x', 't', 't'), ('c2', 'm', 'A/C2.MP4', 'C2.MP4', 1, 'y', 't', 't');",
        )
        .unwrap();
        (db, dir)
    }

    fn new_job(db: &Db, kind: JobType, priority: i64, now: &str) -> String {
        let clips = ["c1".to_string(), "c2".to_string()];
        let j = NewJob {
            kind,
            mag_id: "m",
            profile: "default-320p",
            priority,
            output_root: "proxies/db/MAG1".into(),
            requested_by: "magvault",
            now,
            clip_ids: &clips,
        };
        create(db, &j).unwrap()
    }

    #[test]
    fn a_job_runs_through_the_queue() {
        let (db, dir) = db("life");
        assert!(!has_job(&db, "m", JobType::P320).unwrap());
        let a = new_job(&db, JobType::P320, 0, "2026-12-03T10:00:00Z");
        let b = new_job(&db, JobType::Custom, 3, "2026-12-03T11:00:00Z");
        assert!(has_job(&db, "m", JobType::P320).unwrap() && !has_job(&db, "m", JobType::Hq).unwrap());
        assert_eq!(count_queued(&db).unwrap(), 2);
        assert_eq!(next_queued(&db).unwrap().as_deref(), Some(b.as_str()), "higher priority first");
        assert_eq!(find_job(&db, &a[..8]).unwrap(), a);
        let run = job_to_run(&db, &a).unwrap().unwrap();
        assert_eq!(
            (run.kind, run.folder.as_str(), run.clips_total, run.cancel_requested),
            (JobType::P320, "MAG1", 2, false)
        );
        assert_eq!(
            clips_to_do(&db, &a).unwrap().iter().map(|c| c.rel.as_str()).collect::<Vec<_>>(),
            ["A/C1.MP4", "A/C2.MP4"]
        );
        mark_running(&db, &a, "t1", 0, 0, "default-320p-gpu").unwrap();
        set_clip(&db, &a, "c1", JobClipStatus::Done, None).unwrap();
        set_clip(&db, &a, "c2", JobClipStatus::Running, None).unwrap();
        // serve stops and starts again: the running job and clip go back to the queue.
        assert_eq!(requeue_interrupted(&db).unwrap(), 1);
        assert_eq!(clips_to_do(&db, &a).unwrap().len(), 1, "done clips stay done");
        set_clip(&db, &a, "c2", JobClipStatus::Failed, Some("ffmpeg exit 1")).unwrap();
        mark_failed(&db, &a, Some(1), "t2", "1 of 2 clip(s) failed").unwrap();
        let ref_a = job_ref(&db, &a).unwrap();
        assert_eq!((ref_a.status, ref_a.kind, ref_a.folder.as_str()), (JobStatus::Failed, JobType::P320, "MAG1"));
        retry(&db, &a, JobType::P320, "t3").unwrap();
        assert_eq!(job_ref(&db, &a).unwrap().status, JobStatus::Queued);
        assert_eq!(clips_to_do(&db, &a).unwrap().len(), 1, "a retry keeps the done clips");
        mark_done(&db, &a, 2, "t4").unwrap();
        requeue(&db, &a, JobType::P320, "t5").unwrap();
        assert_eq!(clips_to_do(&db, &a).unwrap().len(), 2, "a re-queue encodes every clip again");
        request_cancel(&db, &b).unwrap();
        assert!(cancel_requested(&db, &b).unwrap());
        mark_cancelled_running(&db, &b, "t6").unwrap();
        assert!(!cancel_requested(&db, &b).unwrap());
        // The view: queued before cancelled, the profile it last ran with.
        let v = jobs(&db, 8).unwrap();
        assert_eq!(
            v.iter().map(|j| (j.id.as_str(), j.status.as_str())).collect::<Vec<_>>(),
            [(a.as_str(), "queued"), (b.as_str(), "cancelled")]
        );
        assert_eq!((v[0].profile.as_str(), v[0].project.as_str()), ("default-320p-gpu", "ACME"));
        assert!(
            jobs(&db, 0).unwrap().iter().all(|j| j.status != JobStatus::Cancelled),
            "finished jobs: the last done_n only"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
