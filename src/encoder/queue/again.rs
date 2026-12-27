//! Every mag's 320p proxies encoded again (PLAN.md D53): after a change to how proxies are
//! made.

use super::{job_clips, s, Is, JobClipStatus, JobStatus, JobType, PHOTOS};
use crate::db::{Db, FromRow, NamedRow};
use crate::error::Result;
use crate::mag::store::MagStatus;

/// What `encoder requeue --all-320p` would do now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Every320p {
    /// The jobs to queue again: the latest of each mag on the server.
    pub jobs: Vec<String>,
    /// Their clips and photos, and how many are photos.
    pub clips: i64,
    pub photos: i64,
    /// Mags that are not on the server: their proxies stay as they are.
    pub away: usize,
    /// Jobs that run now: left to end.
    pub running: usize,
}

impl Every320p {
    /// What stays as it is, and why; empty when nothing does.
    pub fn left(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.away > 0 {
            out.push(format!(
                "nothing for {mags} not on the server: the proxies stay as they are; re-queue when the footage is back",
                mags = crate::util::count(self.away, "mag")
            ));
        }
        if self.running > 0 {
            out.push(format!(
                "{jobs} running now, and left to end; re-queue after that",
                jobs = crate::util::count(self.running, "job")
            ));
        }
        out
    }
}

struct Latest {
    id: String,
    status: JobStatus,
    mag: MagStatus,
    clips: i64,
    photos: i64,
}

impl FromRow for Latest {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Latest {
            id: r.text("id")?,
            status: r.parse("status")?,
            mag: r.parse("mag")?,
            clips: r.int("clips_total")?,
            photos: r.int("photos")?,
        })
    }
}

/// Every mag's latest 320p job: which are queued again, and which are left.
///
/// # Errors
/// A database error.
pub fn every_320p(db: &Db) -> Result<Every320p> {
    let rows: Vec<Latest> = db.query_as(
        &format!(
            "SELECT j.id, j.status, m.status AS mag, j.clips_total, {PHOTOS}
               FROM encoder_jobs j JOIN mags m ON m.id = j.mag_id
         WHERE j.type = ?1 AND j.rowid = (SELECT x.rowid FROM encoder_jobs x WHERE x.mag_id = j.mag_id AND x.type = ?1
                                          ORDER BY x.created_at DESC, x.rowid DESC LIMIT 1)
         ORDER BY j.created_at, j.id"
        ),
        &[s(JobType::P320)],
    )?;
    let mut e = Every320p::default();
    for r in rows {
        if r.status == JobStatus::Running {
            e.running += 1;
        } else if r.mag != MagStatus::Online {
            e.away += 1;
        } else {
            e.clips += r.clips;
            e.photos += r.photos;
            e.jobs.push(r.id);
        }
    }
    Ok(e)
}

/// The priority of the jobs queued again: after every other job, so a mag that comes in
/// meanwhile does not wait for the whole archive.
pub const LAST: i64 = -9;

/// Queue `e`'s jobs again, every clip of them. A proxy that is there stays ready: it is
/// whole, and it is replaced in one step when the new one is.
///
/// # Errors
/// A database error.
pub fn requeue_every_320p(db: &Db, e: &Every320p, now: &str) -> Result<()> {
    for job in &e.jobs {
        db.execute(
            "UPDATE encoder_job_clips SET status = ?2, error = NULL WHERE job_id = ?1",
            &[job.into(), s(JobClipStatus::Queued)],
        )?;
        crate::mag::store::proxies_wanted(db, &job_clips(db, job, Is::In, JobClipStatus::Queued)?, now)?;
        db.execute(
            "UPDATE encoder_jobs SET status = ?2, priority = ?3, error = NULL, cancel_requested = 0, clips_done = 0,
                    progress = 0, finished_at = NULL WHERE id = ?1",
            &[job.into(), s(JobStatus::Queued), LAST.into()],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_is_said_with_its_reason() {
        let mut e = Every320p { jobs: vec!["a".into(), "b".into()], clips: 9, ..Every320p::default() };
        assert_eq!((e.count().as_str(), e.left().len()), ("2 320p jobs, 9 clips", 0));
        (e.away, e.running) = (3, 1);
        let left = e.left();
        assert!(
            left[0].starts_with("nothing for 3 mags not on the server") && left[1].starts_with("1 job running now")
        );
    }
}
