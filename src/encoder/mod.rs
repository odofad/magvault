//! The encoder (PLAN.md "Encoder module", "Encoder backend", "Encoder profiles", "Proxies").
//!
//! A worker thread inside `magvault serve` runs queued jobs one at a time (priority, then
//! age): `320p` library proxies into `proxies/db/<mag>/` and ad-hoc `custom` jobs into
//! `custom_encode/<mag>/<profile>/`. Each clip is one ffmpeg run under the locked proxy rules:
//! aspect kept (even width), frame rate passed through exactly, every audio stream kept with
//! its own channels (no downmix). Output is written to a temporary name and renamed.
//!
//! Backend (`magvault.conf`): `encoder: gpu|cpu` (default gpu), `default_profile_320p` (CPU),
//! `default_profile_320p_gpu`, `vaapi_device`. With `gpu`, 320p jobs use the GPU profile
//! (AMD VAAPI: decode on the CPU, `format=nv12,hwupload,scale_vaapi`). A render device that
//! is not usable at start means the CPU profile, with one WARN. A job that fails on the GPU
//! is rerun once on the CPU profile with a WARN; if that fails too, the job fails with the
//! CPU error.
//!
//! Every change to the queue (pause, retry, cancel, re-queue, priority, new ad-hoc job) is an
//! admin request applied by serve (`projects::apply_spool`), like the Project manager.

use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::log::Log;
use crate::profiles::EncoderProfile;
use crate::time;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod ffmpeg;
pub mod queue;
mod settings;
use queue::{JobClipStatus, JobStatus, JobType};

pub use ffmpeg::{configure_ffmpeg, even_width, ffmpeg_args, ffmpeg_path, output_rel, FFMPEG_MISSING};
use ffmpeg::{encode_clip, with_vaapi_hint, ClipEnd};
pub use settings::{
    backend, backend_line, device_usable, live, record_live, settings, Backend, Live, Settings, DEFAULT_DEVICE,
};

/// Encoder actions (admin only), applied by serve.
/// `encoder-open`: sent by the server TUI when the producer presses `t`, so that serve refuses
/// and logs it like any other encoder action from the producer (hardware test 2026-12-03).
/// serve's answer to an encoder request that is not the admin's.
pub const NOT_ADMIN: &str =
    "Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only";
/// The gate's and the client's answer: client keys never reach the Encoder.
pub const NOT_CLIENT: &str = "the Encoder is on the server, for the admin; client keys (producer or not) cannot use it";

/// A failed write of the encoder's state (jobs, job clips, proxy status, serve's live values)
/// is logged as an ERROR naming the change, never ignored (D4: an ignored failure could
/// leave a job "running" with no log line until serve restarted). What the running serve's
/// worker records: its backend line, whether it finds ffmpeg, and the
/// settings it read at start (hardware test 2026-12-03: `encoder status` worked the backend
/// out from the config file, as the caller, so it could differ from serve).
pub(super) fn logged(log: &Log, what: &str, r: Result<()>) {
    if let Err(e) = r {
        log.error("encoder", &format!("could not record {what}: {}", e.msg()), &[]);
    }
}

// ---- worker ---------------------------------------------------------------------------------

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

pub fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

pub fn paused(db: &Db) -> bool {
    db.encoder_paused().unwrap_or(false)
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

// ---- admin requests (applied by serve) --------------------------------------------------------

/// Apply one encoder request inside serve's transaction. Returns the message.
#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
pub fn apply_tx(cfg: &Config, db: &Db, r: &crate::projects::Request, by: &str, now: &str) -> Result<String> {
    use crate::projects::RequestAction as A;
    match r.action {
        A::EncoderOpen => Ok("the Encoder is open to the admin".into()),
        A::EncoderPause => {
            if paused(db) {
                crate::bail!("the encoder queue is already paused");
            }
            db.pause_encoder()?;
            Ok("encoder queue paused (a running job finishes; no new job starts)".into())
        }
        A::EncoderResume => {
            if !paused(db) {
                crate::bail!("the encoder queue is not paused");
            }
            db.resume_encoder()?;
            Ok("encoder queue resumed".into())
        }
        A::JobRetry => {
            let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &r.job)?;
            if !matches!(st, JobStatus::Failed | JobStatus::Cancelled) {
                crate::bail!("job {} is {st}; only a failed or cancelled job is retried", short(&r.job));
            }
            queue::retry(db, &r.job, kind, now)?;
            Ok(format!("{kind} job {} for {folder} queued again (clips already done are kept)", short(&r.job)))
        }
        A::JobCancel => {
            let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &r.job)?;
            match st {
                JobStatus::Queued => {
                    queue::mark_cancelled(db, &r.job, now)?;
                    Ok(format!("{kind} job {} for {folder} cancelled", short(&r.job)))
                }
                JobStatus::Running => {
                    queue::request_cancel(db, &r.job)?;
                    Ok(format!("{kind} job {} for {folder}: cancel requested (the running clip stops)", short(&r.job)))
                }
                _ => {
                    Err(Error::new(format!("job {} is {st}; only a queued or running job is cancelled", short(&r.job))))
                }
            }
        }
        A::JobRequeue => {
            let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &r.job)?;
            if matches!(st, JobStatus::Running | JobStatus::Queued) {
                crate::bail!("job {} is {st}; re-queue is for a finished, failed or cancelled job", short(&r.job));
            }
            queue::requeue(db, &r.job, kind, now)?;
            Ok(format!("{kind} job {} for {folder} re-queued (every clip is encoded again)", short(&r.job)))
        }
        A::JobPriority => {
            let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &r.job)?;
            if !matches!(st, JobStatus::Queued | JobStatus::Running) {
                crate::bail!("job {} is {st}; priority only matters for a waiting job", short(&r.job));
            }
            let p = r.priority.ok_or_else(|| Error::new("job-priority needs a priority".into()))?;
            if !(-9..=9).contains(&p) {
                crate::bail!("priority {p} must be between -9 and 9 (0 is normal)");
            }
            queue::set_priority(db, &r.job, p)?;
            Ok(format!("{kind} job {} for {folder}: priority {p}", short(&r.job)))
        }
        A::JobNew => {
            let mag = crate::mag::store::by_id_or_folder(db, &r.mag)?
                .ok_or_else(|| Error::new(format!("no mag {}", r.mag)))?;
            let (mag_id, folder) = (mag.id, mag.folder);
            if mag.status != crate::mag::store::MagStatus::Online {
                crate::bail!("mag {folder} is {}; ad-hoc jobs are for online mags", mag.status);
            }
            // Hardware test 2026-12-03: temp-project mags are not offered (as for 320p jobs).
            let project = crate::projects::store::by_id(db, &mag.project_id)?;
            if project.as_ref().map(|p| p.kind) != Some(crate::projects::store::Kind::Real) {
                let name = project.map(|p| p.name).unwrap_or_default();
                crate::bail!("mag {folder} is in the temp project {name}; ad-hoc jobs are for mags of real projects (merge or approve the temp first)");
            }
            let profiles = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
            let p = profiles
                .iter()
                .find(|e| e.id == r.profile)
                .ok_or_else(|| Error::new(format!("no valid encoder profile {:?}", r.profile)))?;
            let clips: Vec<(String, String)> =
                crate::mag::store::clips_of(db, &mag_id)?.into_iter().map(|c| (c.id, c.relative_path)).collect();
            let chosen: Vec<String> = if r.files.is_empty() {
                clips.iter().map(|c| c.0.clone()).collect()
            } else {
                r.files
                    .iter()
                    .map(|f| {
                        clips
                            .iter()
                            .find(|c| &c.1 == f)
                            .map(|c| c.0.clone())
                            .ok_or_else(|| Error::new(format!("{f} is not a clip of mag {folder}")))
                    })
                    .collect::<Result<_>>()?
            };
            if chosen.is_empty() {
                crate::bail!("mag {folder} has no clips to encode");
            }
            let id = queue::create(
                db,
                &queue::NewJob {
                    kind: JobType::Custom,
                    mag_id: &mag_id,
                    profile: &p.id,
                    priority: r.priority.unwrap_or(0),
                    output_root: format!("custom_encode/{folder}/{}", p.id),
                    requested_by: by,
                    now,
                    clip_ids: &chosen,
                },
            )?;
            Ok(format!(
                "custom job {} for {folder} queued: {} clip(s), profile {}, to custom_encode/{folder}/{}/ (not a proxy)",
                short(&id),
                chosen.len(),
                p.id,
                p.id
            ))
        }
        a => Err(Error::new(format!("unknown encoder action {:?}", a.as_str()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_state_write_is_logged_as_an_error() {
        // Regression (D4): job-state writes ignored their errors, so a failed update could
        // leave a job "running" with no log line until serve restarted.
        let dir = std::env::temp_dir().join(format!("magvault-d4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        let log = Log::new(&dir.join("logs"));
        logged(&log, "job 1a2b3c4d done", queue::mark_done(&db, "1a2b3c4d", 1, "t"));
        assert!(!dir.join("logs").exists(), "a write that works logs nothing");
        // A database without the schema: the write fails.
        let bare = Db::open(&dir.join("bare.sqlite")).unwrap();
        logged(&log, "job 1a2b3c4d done", queue::mark_done(&bare, "1a2b3c4d", 1, "t"));
        let text: String = std::fs::read_dir(dir.join("logs"))
            .unwrap()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap())
            .collect();
        assert!(text.contains("  ERROR  encoder   could not record job 1a2b3c4d done: "), "{text}");
        assert!(text.contains("no such table"), "the database's own reason is kept: {text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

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
