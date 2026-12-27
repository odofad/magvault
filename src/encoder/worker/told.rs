//! What a job's run records and tells: a clip's end, the job's end, and the event for
//! outside scripts.

use super::super::ffmpeg::{ClipEnd, Frames};
use super::super::queue::{self, JobClipStatus, JobType};
use super::super::{logged, short};
use super::{backend_name, now, JobRun};
use crate::util::count;
use std::ops::ControlFlow;
use std::time::Instant;

impl JobRun<'_> {
    /// Record a clip's end: done or failed (the run goes on), cancelled or stopped (it ends).
    pub(super) fn record(&mut self, c: &queue::ClipTodo, result: ClipEnd) -> ControlFlow<()> {
        let (db, job, log, kind, folder, total) = (self.db, self.job, self.log, self.kind, &self.folder, self.total);
        match result {
            ClipEnd::Done(frames) => {
                if let Some(source) = frames.source_when_other() {
                    log.warn(
                        "encoder",
                        &uneven(&format!("{kind} job {} for {folder}: {}", short(job), c.rel), frames, source),
                    );
                }
                self.done += 1;
                let done = self.done;
                logged(
                    log,
                    &format!("clip {} done", c.rel),
                    queue::set_clip(db, job, &c.id, JobClipStatus::Done, None),
                );
                if kind == JobType::P320 {
                    logged(
                        log,
                        &format!("the proxy of {} ready", c.rel),
                        crate::mag::store::set_proxy_status(db, &c.id, crate::mag::store::ProxyStatus::Ready, &now()),
                    );
                }
                logged(
                    log,
                    &format!("job {} progress", short(job)),
                    queue::set_clips_done(db, job, done, done * 100 / total),
                );
            }
            ClipEnd::Failed(e) => {
                logged(
                    log,
                    &format!("clip {} failed", c.rel),
                    queue::set_clip(db, job, &c.id, JobClipStatus::Failed, Some(&e)),
                );
                if kind == JobType::P320 {
                    logged(
                        log,
                        &format!("the proxy of {} failed", c.rel),
                        crate::mag::store::set_proxy_status(db, &c.id, crate::mag::store::ProxyStatus::Failed, &now()),
                    );
                }
                log.warn("encoder", &format!("{kind} job {} for {folder}: {} failed: {e}", short(job), c.rel));
                self.failed.push(format!("{}: {e}", c.rel));
            }
            ClipEnd::Cancelled => {
                let done = self.done;
                logged(log, &format!("the clips of job {} queued", short(job)), queue::running_clips_queued(db, job));
                logged(log, &format!("job {} cancelled", short(job)), queue::mark_cancelled_running(db, job, &now()));
                log.info(
                    "encoder",
                    &format!(
                        "{kind} job {} for {folder} cancelled ({done} of {} done)",
                        short(job),
                        self.held.some(total as usize)
                    ),
                );
                return ControlFlow::Break(());
            }
            ClipEnd::Stopped => {
                logged(log, &format!("the clips of job {} queued", short(job)), queue::running_clips_queued(db, job));
                logged(
                    log,
                    &format!("job {} queued again", short(job)),
                    queue::mark_stopped(db, job, self.done * 100 / total),
                );
                log.info(
                    "encoder",
                    &format!("{kind} job {} for {folder} stopped with serve; queued again", short(job)),
                );
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }

    /// Every clip was tried: the job is done, or failed with its first clip's reason.
    pub(super) fn finish(&self, started: Instant) {
        let (db, job, log, kind, folder, done, total) =
            (self.db, self.job, self.log, self.kind, &self.folder, self.done, self.total);
        let secs = started.elapsed().as_secs();
        let used = backend_name(&self.profile);
        if self.failed.is_empty() {
            logged(log, &format!("job {} done", short(job)), queue::mark_done(db, job, done, &now()));
            log.info(
                "encoder",
                &format!(
                    "{kind} job {} for {folder} done: {} on the {used} ({}) in {secs} s{}",
                    short(job),
                    self.held.some(done as usize),
                    self.profile.id,
                    self.fallbacks()
                ),
            );
            self.record_event(secs, None);
        } else {
            let err = format!(
                "{} of {} failed; first: {}",
                self.failed.len(),
                self.held.some(total as usize),
                self.failed[0]
            );
            logged(log, &format!("job {} failed", short(job)), queue::mark_failed(db, job, Some(done), &now(), &err));
            log.warn("encoder", &format!("{kind} job {} for {folder} failed on the {used}: {err}", short(job)));
            self.record_event(secs, Some(&err));
        }
    }

    /// The job's event for outside scripts (PLAN.md D29): `proxies-done`, or a problem
    /// `encode-failed` with `err`.
    fn record_event(&self, secs: u64, err: Option<&str>) {
        let mag_id = queue::mag_id(self.db, self.job).ok().flatten().unwrap_or_default();
        let mut f = vec![
            ("mag", self.folder.clone()),
            ("mag_id", mag_id),
            ("mag_path", self.cfg.paths.mags.join(&self.folder).display().to_string()),
            ("job", self.job.to_string()),
        ];
        if let Some(e) = err {
            let what = format!("{} job {} for {} failed: {e}", self.kind, short(self.job), self.folder);
            crate::events::problem(self.db, self.log, crate::events::Problem::EncodeFailed, &what, &f);
            return;
        }
        f.extend([
            ("job_kind", self.kind.to_string()),
            ("profile", self.profile.id.clone()),
            ("proxies_path", self.out_dir.display().to_string()),
            ("clips", self.held.clips.to_string()),
            ("photos", self.held.photos.to_string()),
            ("seconds", secs.to_string()),
            ("decoded_on_cpu", self.cpu_decoded.to_string()),
            ("on_cpu_profile", self.cpu_profiled.to_string()),
        ]);
        crate::events::record_or_warn(self.db, self.log, crate::events::Event::ProxiesDone, &f);
    }

    /// The clips that did not run wholly on the card, for the job's end line ("" when none).
    fn fallbacks(&self) -> String {
        let mut parts = Vec::new();
        if self.cpu_decoded > 0 {
            parts.push(format!("{} decoded on the CPU", self.cpu_decoded));
        }
        if self.cpu_profiled > 0 {
            parts.push(format!("{} on the CPU profile {}", self.cpu_profiled, self.be.cpu.id));
        }
        if parts.is_empty() {
            return String::new();
        }
        format!("; fell back: {}", parts.join(", "))
    }
}

/// The line for a clip whose encode has another number of frames than its source (PLAN.md D58).
fn uneven(clip: &str, Frames { repeated, left_out, written, .. }: Frames, source: u64) -> String {
    let repeated = count(repeated, "frame");
    format!(
        "{clip} has gaps or an uneven frame rate: {repeated} repeated and {left_out} left out, so that picture and \
         sound stay in step ({written} frames, the source has {source})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_with_gaps_is_told_with_both_counts() {
        let f = Frames { written: 105, repeated: 5, left_out: 0 };
        let line = uneven("320p job 1a2b3c4d for 20261201_x: A/C1.MP4", f, 100);
        assert!(line.starts_with("320p job 1a2b3c4d for 20261201_x: A/C1.MP4 has gaps or an uneven"), "{line}");
        assert!(
            line.contains("5 frames repeated and 0 left out") && line.ends_with("(105 frames, the source has 100)")
        );
    }
}
