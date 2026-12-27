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

/// More clips for a mag that has its 320p job: they are added to it, and a finished one is
/// queued again for them. `false` when the mag has no such job. The caller is inside a
/// transaction.
///
/// # Errors
/// A database error.
pub fn more_clips(db: &Db, mag_id: &str, clip_ids: &[String]) -> Result<bool> {
    let newest = "id = (SELECT id FROM encoder_jobs WHERE mag_id = ?1 AND type = ?2 ORDER BY created_at DESC LIMIT 1)";
    let of = [mag_id.into(), s(JobType::P320)];
    for clip in clip_ids {
        let sql = format!(
            "INSERT INTO encoder_job_clips(job_id, clip_id, status) SELECT id, ?3, ?4 FROM encoder_jobs WHERE {newest}"
        );
        db.execute(&sql, &[of[0].clone(), of[1].clone(), clip.as_str().into(), s(JobClipStatus::Queued)])?;
    }
    let sql = format!(
        "UPDATE encoder_jobs SET clips_total = clips_total + ?3, status = CASE status WHEN ?4 THEN ?5 ELSE status END,
                finished_at = CASE status WHEN ?4 THEN NULL ELSE finished_at END WHERE {newest}"
    );
    let more = clip_ids.len() as i64;
    let [mag, kind] = of;
    Ok(db.execute(&sql, &[mag, kind, more.into(), s(JobStatus::Done), s(JobStatus::Queued)])? > 0)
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

#[cfg(test)]
mod tests {
    use super::super::{clips_to_do, job, mark_done};
    use super::*;
    use crate::testkit;

    #[test]
    fn more_clips_go_to_the_mags_own_job_and_a_finished_one_waits_again() {
        let s = testkit::server("more-clips");
        let m = "cce28b9f-0000-4000-8000-0000000000f3";
        testkit::project(&s.db, "p1", "ACME", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, m, "p1", &[("C1.MP4", b"one"), ("DCIM/A/1.JPG", b"two")]);
        let [clip, photo] = [0, 1].map(|i| vec![testkit::clip_id(m, i)]);
        assert!(!more_clips(&s.db, m, &photo).unwrap(), "no job yet");
        let id = create_proxy_job(&s.db, m, "f", "default-320p", "op", "t", &clip).unwrap();
        assert!(more_clips(&s.db, m, &[]).unwrap());
        super::super::set_clip(&s.db, &id, &clip[0], JobClipStatus::Done, None).unwrap();
        mark_done(&s.db, &id, 1, "t").unwrap();
        assert!(more_clips(&s.db, m, &photo).unwrap());
        let j = job(&s.db, &id).unwrap().unwrap();
        assert_eq!((j.status, j.clips_total, j.clips_done), (JobStatus::Queued, 2, 1));
        let todo = clips_to_do(&s.db, &id).unwrap();
        assert_eq!(todo.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), [photo[0].as_str()], "the clip stays done");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
