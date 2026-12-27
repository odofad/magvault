//! How many of a job's items are clips and how many are photos (PLAN.md D30): a mag's 320p job
//! makes the previews of its photos too.

use super::{Every320p, Job, JobToRun};
use crate::cliplog::Held;

/// How many of the items of a job `j` are photos.
pub(super) const PHOTOS: &str = "(SELECT COUNT(*) FROM encoder_job_clips x JOIN clips c ON c.id = x.clip_id
                 WHERE x.job_id = j.id AND c.kind = 'photo') AS photos";

impl Job {
    pub fn held(&self) -> Held {
        Held::of(self.clips_total, self.photos)
    }

    /// How far it is: `1/4 clips`, `previews 14 of 1,480`, `9/250 clips and photos`.
    pub fn so_far(&self) -> String {
        let (done, all) = (crate::util::number(self.clips_done), crate::util::number(self.clips_total));
        match self.held() {
            Held { clips: 0, photos: 1.. } => format!("previews {done} of {all}"),
            h => format!("{done}/{all} {}", h.name()),
        }
    }
}

impl JobToRun {
    pub fn held(&self) -> Held {
        Held::of(self.clips_total, self.photos)
    }
}

impl Every320p {
    /// `12 320p jobs, 340 clips`.
    pub fn count(&self) -> String {
        let jobs = crate::util::count(self.jobs.len(), "320p job");
        format!("{jobs}, {}", Held::of(self.clips, self.photos).text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_says_what_it_makes() {
        let job = |clips_total, photos| Job { clips_done: 1, clips_total, photos, ..Job::default() };
        assert_eq!(job(1, 0).so_far(), "1/1 clips");
        assert_eq!(job(1480, 1480).so_far(), "previews 1 of 1,480");
        assert_eq!(job(250, 212).so_far(), "1/250 clips and photos");
    }
}
