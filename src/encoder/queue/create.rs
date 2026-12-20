//! Queueing a job and its clip list: 320p proxies of a mag, or an ad-hoc job.

use super::{s, JobClipStatus, JobStatus, JobType};
use crate::db::Db;
use crate::error::Result;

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
