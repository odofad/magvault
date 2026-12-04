//! The worker thread inside `magvault serve`: one job at a time (priority, then age), each
//! clip one ffmpeg run, a GPU failure rerun once on the CPU profile, every state change
//! recorded (and a failed record logged).

use super::ffmpeg::{encode_clip, with_vaapi_hint, ClipEnd};
use super::queue::{self, JobClipStatus, JobType};
use super::{
    backend, backend_line, ffmpeg_args, ffmpeg_path, logged, output_rel, paused, short, Backend, FFMPEG_MISSING,
};
use crate::config::Config;
use crate::db::Db;
use crate::log::Log;
use crate::profiles::EncoderProfile;
use crate::time;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Worker {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            // The worker logs its own errors; a panic there has nothing to hand back.
            let _ = h.join();
        }
    }
}

/// Start the worker thread (its own database connection).
pub fn start(cfg: &Config) -> Worker {
    let stop = Arc::new(AtomicBool::new(false));
    let (cfg, s2) = (cfg.clone(), stop.clone());
    let handle = std::thread::spawn(move || worker(cfg, s2));
    Worker { stop, handle: Some(handle) }
}

fn sleep_unless(stop: &AtomicBool, d: Duration) {
    let end = Instant::now() + d;
    while Instant::now() < end && !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn worker(cfg: Config, stop: Arc<AtomicBool>) {
    let log = Log::new(&cfg.paths.logs);
    let db = match Db::open(&cfg.paths.db_file()) {
        Ok(d) => d,
        Err(e) => {
            log.error("encoder", &format!("encoder not started: {}", e.msg()), &[]);
            return;
        }
    };
    // A job left running by a stopped serve goes back to the queue (done clips stay done).
    match queue::requeue_interrupted(&db) {
        Ok(0) => {}
        Ok(n) => log.info("encoder", &format!("{n} job(s) that were running when serve stopped are queued again")),
        Err(e) => logged(&log, "the jobs left running as queued", Err(e)),
    }
    let mut live_at = Some(Instant::now());
    let mut said_missing = false;
    let mut said_cpu = false;
    while !stop.load(Ordering::SeqCst) {
        let ffmpeg_found = ffmpeg_path();
        logged(&log, "whether ffmpeg is found", db.record_encoder_ffmpeg(ffmpeg_found.as_deref()));
        // The backend serve would use for the next job, also while paused or idle (every 10 s;
        // each job also records the one it got).
        if live_at.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            let line = match backend(&cfg) {
                Ok(b) => backend_line(&b),
                Err(e) => format!("not usable: {}", e.msg()),
            };
            logged(&log, "the encoder backend", db.record_encoder_backend(&line));
            live_at = Some(Instant::now());
        }
        // Looked up before every job: a missing ffmpeg keeps the queue waiting (one WARN each
        // time it goes missing) instead of failing the next job.
        let Some(ffmpeg) = ffmpeg_found else {
            if !said_missing {
                log.warn("encoder", FFMPEG_MISSING);
                said_missing = true;
            }
            sleep_unless(&stop, Duration::from_secs(10));
            continue;
        };
        said_missing = false;
        if paused(&db) {
            sleep_unless(&stop, Duration::from_secs(1));
            continue;
        }
        let next = queue::next_queued(&db).ok().flatten();
        let Some(job) = next else {
            sleep_unless(&stop, Duration::from_secs(1));
            continue;
        };
        let be = match backend(&cfg) {
            Ok(b) => b,
            Err(e) => {
                fail_job(&db, &log, &job, &format!("encoder setup: {}", e.msg()));
                log.error("encoder", &format!("job {} failed: encoder setup: {}", short(&job), e.msg()), &[]);
                continue;
            }
        };
        logged(&log, "the encoder backend", db.record_encoder_backend(&backend_line(&be)));
        if let (Some(why), false) = (&be.why_cpu, said_cpu) {
            log.warn("encoder", &format!("GPU not used, 320p jobs run on the CPU profile {}: {why}", be.cpu.id));
            said_cpu = true;
        }
        run_job(&cfg, &db, &log, &be, &ffmpeg, &job, &stop);
    }
}

fn fail_job(db: &Db, log: &Log, job: &str, err: &str) {
    let now = time::iso_utc(time::now_secs());
    logged(log, &format!("job {} failed", short(job)), queue::mark_failed(db, job, None, &now, err));
}

/// Remove `dir` and its parents while they are empty, stopping at `keep` (never removed).
fn prune_empty(dir: &Path, keep: &Path) {
    let mut d = dir;
    while d.starts_with(keep) && d != keep {
        if std::fs::remove_dir(d).is_err() {
            break;
        }
        match d.parent() {
            Some(p) => d = p,
            None => break,
        }
    }
}

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
fn run_job(cfg: &Config, db: &Db, log: &Log, be: &Backend, ffmpeg: &Path, job: &str, stop: &AtomicBool) {
    let now = || time::iso_utc(time::now_secs());
    let Ok(Some(j)) = queue::job_to_run(db, job) else {
        return;
    };
    let (kind, profile_id, output_root, folder) = (j.kind, j.profile_id, j.output_root, j.folder);
    if j.cancel_requested {
        logged(log, &format!("job {} cancelled", short(job)), queue::mark_cancelled(db, job, &now()));
        return;
    }
    // Profile: 320p jobs follow the backend (GPU profile when usable); others use theirs.
    let encs = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
    let (mut profile, gpu_first) = if kind == JobType::P320 {
        match &be.gpu {
            Some(g) => (g.clone(), true),
            None => (be.cpu.clone(), false),
        }
    } else {
        match encs.iter().find(|e| e.id == profile_id) {
            Some(p) => (p.clone(), false),
            None => {
                fail_job(db, log, job, &format!("bad profile: {profile_id} is not a valid encoder profile"));
                log.error(
                    "encoder",
                    &format!("job {} ({kind} {folder}) failed: bad profile {profile_id}", short(job)),
                    &[],
                );
                return;
            }
        }
    };
    // `keep`: the folder that is never removed when empty folders are cleaned up after a clip
    // that was not encoded (proxies/db, custom_encode).
    let (out_dir, keep) = match output_root.split_once('/') {
        Some(("proxies", rest)) => {
            (cfg.paths.proxies.join(rest), cfg.paths.proxies.join(rest.split('/').next().unwrap_or(rest)))
        }
        Some(("custom_encode", rest)) => (cfg.paths.custom_encode.join(rest), cfg.paths.custom_encode.clone()),
        _ => {
            fail_job(db, log, job, &format!("bad output root {output_root:?}"));
            return;
        }
    };
    let clips = queue::clips_to_do(db, job).unwrap_or_default();
    let total = j.clips_total.max(1);
    let done_before = total - clips.len() as i64;
    logged(
        log,
        &format!("job {} running", short(job)),
        queue::mark_running(db, job, &now(), done_before, done_before * 100 / total, &profile.id),
    );
    let started = Instant::now();
    let backend_name = |p: &EncoderProfile| if p.vaapi() { "GPU" } else { "CPU" };
    log.info(
        "encoder",
        &format!(
            "{kind} job {} for {folder} started: {} clip(s), {} profile {}",
            short(job),
            clips.len(),
            backend_name(&profile),
            profile.id
        ),
    );
    let mut on_gpu = gpu_first;
    let mut failed: Vec<String> = Vec::new();
    let mut done = done_before;
    for c in &clips {
        let src = cfg.paths.mags.join(&folder).join(&c.rel);
        logged(log, &format!("clip {} running", c.rel), queue::set_clip(db, job, &c.id, JobClipStatus::Running, None));
        let result = if !src.is_file() {
            ClipEnd::Failed(format!("source file missing: {}", c.rel))
        } else {
            let info = crate::probe::ffprobe(&src);
            let wh = info.width.zip(info.height).or(c.wh);
            let dur = info.duration_ms.or(c.duration_ms);
            let out = out_dir.join(output_rel(&c.rel, &profile.container));
            let attempt = |p: &EncoderProfile| -> ClipEnd {
                if let Some(parent) = out.parent() {
                    if let Err(e) = std::fs::create_dir_all(parent) {
                        return ClipEnd::Failed(format!("cannot create {}: {e}", parent.display()));
                    }
                }
                let name = out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let tmp = out.with_file_name(format!(".{name}.partial"));
                let args = match ffmpeg_args(p, &src, &tmp, wh, &be.device) {
                    Ok(a) => a,
                    Err(e) => return ClipEnd::Failed(e.into_msg()),
                };
                let progress_failed = std::cell::Cell::new(false);
                let progress = |f: f64| -> bool {
                    let pct = (((done as f64) + f) * 100.0 / total as f64) as i64;
                    let w = queue::set_progress(db, job, pct.min(99));
                    // Progress is written many times a second: its first failure is logged.
                    if let Err(e) = w {
                        if !progress_failed.replace(true) {
                            log.error(
                                "encoder",
                                &format!("could not record the progress of job {}: {}", short(job), e.msg()),
                                &[],
                            );
                        }
                    }
                    // false = cancel requested
                    !queue::cancel_requested(db, job).unwrap_or(false)
                };
                match encode_clip(ffmpeg, &args, &tmp, dur, progress, stop) {
                    ClipEnd::Done => match std::fs::rename(&tmp, &out) {
                        Ok(()) => ClipEnd::Done,
                        Err(e) => ClipEnd::Failed(format!("cannot move the output into place: {e}")),
                    },
                    ClipEnd::Failed(e) if p.vaapi() => ClipEnd::Failed(with_vaapi_hint(e, &be.device)),
                    other => other,
                }
            };
            match attempt(&profile) {
                ClipEnd::Failed(e) if on_gpu => {
                    // PLAN.md: a job that fails on the GPU is rerun once on the CPU profile.
                    log.warn(
                        "encoder",
                        &format!("{kind} job {} for {folder}: GPU encode failed ({e}); rerunning the job on the CPU profile {}", short(job), be.cpu.id),
                    );
                    on_gpu = false;
                    profile = be.cpu.clone();
                    logged(
                        log,
                        &format!("job {} on the CPU profile", short(job)),
                        queue::set_profile(db, job, &profile.id),
                    );
                    attempt(&profile)
                }
                other => other,
            }
        };
        if !matches!(result, ClipEnd::Done) {
            // Hardware test 2026-12-03: a cancelled job left its empty folders behind.
            if let Some(dir) = out_dir.join(&c.rel).parent() {
                prune_empty(dir, &keep);
            }
        }
        match result {
            ClipEnd::Done => {
                done += 1;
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
                failed.push(format!("{}: {e}", c.rel));
            }
            ClipEnd::Cancelled => {
                logged(log, &format!("the clips of job {} queued", short(job)), queue::running_clips_queued(db, job));
                logged(log, &format!("job {} cancelled", short(job)), queue::mark_cancelled_running(db, job, &now()));
                log.info(
                    "encoder",
                    &format!("{kind} job {} for {folder} cancelled ({done} of {total} clip(s) done)", short(job)),
                );
                return;
            }
            ClipEnd::Stopped => {
                logged(log, &format!("the clips of job {} queued", short(job)), queue::running_clips_queued(db, job));
                logged(
                    log,
                    &format!("job {} queued again", short(job)),
                    queue::mark_stopped(db, job, done * 100 / total),
                );
                log.info(
                    "encoder",
                    &format!("{kind} job {} for {folder} stopped with serve; queued again", short(job)),
                );
                return;
            }
        }
    }
    let secs = started.elapsed().as_secs();
    let used = backend_name(&profile);
    if failed.is_empty() {
        logged(log, &format!("job {} done", short(job)), queue::mark_done(db, job, done, &now()));
        log.info(
            "encoder",
            &format!(
                "{kind} job {} for {folder} done: {done} clip(s) on the {used} ({}) in {secs} s",
                short(job),
                profile.id
            ),
        );
    } else {
        let err = format!("{} of {total} clip(s) failed; first: {}", failed.len(), failed[0]);
        logged(log, &format!("job {} failed", short(job)), queue::mark_failed(db, job, Some(done), &now(), &err));
        log.warn("encoder", &format!("{kind} job {} for {folder} failed on the {used}: {err}", short(job)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_removes_only_empty_folders_below_keep() {
        let t = std::env::temp_dir().join(format!("mv-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let keep = t.join("custom_encode");
        std::fs::create_dir_all(keep.join("MAG/hevc-hq/PRIVATE/AVCHD/STREAM")).unwrap();
        std::fs::create_dir_all(keep.join("MAG/default-320p/A")).unwrap();
        std::fs::write(keep.join("MAG/default-320p/A/C1.MP4.mp4"), b"x").unwrap();
        prune_empty(&keep.join("MAG/hevc-hq/PRIVATE/AVCHD/STREAM"), &keep);
        assert!(!keep.join("MAG/hevc-hq").exists(), "empty job folders removed");
        assert!(keep.join("MAG/default-320p/A/C1.MP4.mp4").exists(), "a folder with output stays");
        std::fs::remove_file(keep.join("MAG/default-320p/A/C1.MP4.mp4")).unwrap();
        prune_empty(&keep.join("MAG/default-320p/A"), &keep);
        assert!(keep.is_dir() && !keep.join("MAG").exists(), "up to, not including, keep");
        let _ = std::fs::remove_dir_all(&t);
    }
}
