//! The worker thread inside `magvault serve`: one job at a time (priority, then age), each
//! clip decoded, scaled and encoded on the GPU where the card can (CPU decoding next, the CPU
//! profile last), every state change recorded (and a failed record logged).

use super::args::{Decode, Source};
use super::ffmpeg::{device_failed, encode_clip, with_vaapi_hint, ClipEnd, Frames};
use super::queue::{self, JobClipStatus, JobType};
use super::{
    backend, backend_line, ffmpeg_args, ffmpeg_path, logged, output_rel, paused, short, Backend, FFMPEG_MISSING,
};
use crate::config::Config;
use crate::db::Db;
use crate::log::Log;
use crate::profiles::EncoderProfile;
use crate::time;
use crate::util::count;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Worker {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    pub fn stop(self) {
        drop(self);
    }
}

/// A worker that goes out of scope stops cleanly, also when serve returns early with an
/// error: a running encode is stopped and its clip queued again, never cut off by the
/// process exit.
impl Drop for Worker {
    fn drop(&mut self) {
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
    let db = match Db::open_existing(&cfg.paths.db_file()) {
        Ok(d) => d,
        Err(e) => {
            log.error("encoder", &format!("encoder not started: {}", e.msg()), &[]);
            return;
        }
    };
    // A job left running by a stopped serve goes back to the queue (done clips stay done).
    match queue::requeue_interrupted(&db) {
        Ok(0) => {}
        Ok(n) => log.info("encoder", &format!("{} queued again: running when serve stopped", count(n, "job"))),
        Err(e) => logged(&log, "the jobs left running as queued", Err(e)),
    }
    let mut live_at = Some(Instant::now());
    let mut said_missing = false;
    let mut said_cpu = false;
    let mut unreadable = Unreadable::default();
    let mut no_gpu_decode = std::collections::BTreeSet::new();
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
        // A read that fails waits and is said once: never "not paused", "nothing queued" or
        // "no clips left".
        let next = paused(&db).and_then(|p| if p { Ok(None) } else { queue::next_queued(&db) });
        let job = match next {
            Ok(Some(job)) => job,
            Ok(None) => {
                sleep_unless(&stop, Duration::from_secs(1));
                continue;
            }
            Err(e) => {
                unreadable.say(&log, &e);
                sleep_unless(&stop, Duration::from_secs(5));
                continue;
            }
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
        let tools = Tools { ffmpeg: &ffmpeg, stop: &stop, no_gpu_decode: &mut no_gpu_decode };
        match run_job(&cfg, &db, &log, &be, &job, tools) {
            Ok(()) => unreadable = Unreadable::default(),
            Err(e) => {
                unreadable.say(&log, &e);
                sleep_unless(&stop, Duration::from_secs(5));
            }
        }
    }
}

/// A WARN the first time the queue cannot be read; quiet until a read works again.
#[derive(Default)]
struct Unreadable {
    said: bool,
}

impl Unreadable {
    fn say(&mut self, log: &Log, e: &crate::error::Error) {
        if !self.said {
            log.warn("encoder", &format!("cannot read the encoder queue, trying again: {}", e.msg()));
        }
        self.said = true;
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

/// What a job runs with beyond the database and the backend: ffmpeg, the stop flag, and the
/// video formats the card failed to decode while serve runs (their clips go straight to CPU
/// decoding, still scaled and encoded on the GPU; not kept across a restart, so a new
/// driver or card is tried again).
struct Tools<'a> {
    ffmpeg: &'a Path,
    stop: &'a AtomicBool,
    no_gpu_decode: &'a mut std::collections::BTreeSet<String>,
}

/// Run one queued job to its end.
///
/// # Errors
/// The job or its clips cannot be read: the job stays queued and is tried again. Never
/// "no clips left", which would mark it done with no proxies made.
fn run_job(cfg: &Config, db: &Db, log: &Log, be: &Backend, job: &str, tools: Tools<'_>) -> crate::error::Result<()> {
    let Some(j) = queue::job_to_run(db, job)? else {
        return Ok(());
    };
    if j.cancel_requested {
        logged(log, &format!("job {} cancelled", short(job)), queue::mark_cancelled(db, job, &now()));
        return Ok(());
    }
    let clips = queue::clips_to_do(db, job)?;
    let Some((profile, gpu_first)) = job_profile(cfg, db, log, be, job, &j) else {
        return Ok(());
    };
    let (kind, output_root, folder) = (j.kind, j.output_root, j.folder);
    let Some((out_dir, keep)) = output_dirs(cfg, db, log, job, &output_root) else {
        return Ok(());
    };
    let total = j.clips_total.max(1);
    let done_before = total - clips.len() as i64;
    logged(
        log,
        &format!("job {} running", short(job)),
        queue::mark_running(db, job, &now(), done_before, done_before * 100 / total, &profile.id),
    );
    let started = Instant::now();
    log.info(
        "encoder",
        &format!(
            "{kind} job {} for {folder} started: {}, {} profile {}",
            short(job),
            count(clips.len(), "clip"),
            backend_name(&profile),
            profile.id
        ),
    );
    let mut run = JobRun {
        cfg,
        db,
        log,
        be,
        job,
        tools,
        kind,
        folder,
        out_dir,
        keep,
        total,
        profile,
        on_gpu: gpu_first,
        cpu_decoded: 0,
        cpu_profiled: 0,
        done: done_before,
        failed: Vec::new(),
    };
    // A clip that stops the job (cancel, stop, a failed device) ends it here.
    if clips.iter().all(|c| run.clip(c).is_continue()) {
        run.finish(started);
    }
    Ok(())
}

fn now() -> String {
    time::iso_utc(time::now_secs())
}

fn backend_name(p: &EncoderProfile) -> &'static str {
    if p.vaapi() {
        "GPU"
    } else {
        "CPU"
    }
}

/// The profile a job runs with: a 320p job follows the backend (the GPU profile when
/// usable, else the CPU one); others use their own. (profile, starts on the GPU) — `None`:
/// the profile is not valid, and the job is failed.
fn job_profile(
    cfg: &Config,
    db: &Db,
    log: &Log,
    be: &Backend,
    job: &str,
    j: &queue::JobToRun,
) -> Option<(EncoderProfile, bool)> {
    let (kind, profile_id, folder) = (j.kind, &j.profile_id, &j.folder);
    let encs = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
    if kind == JobType::P320 {
        return Some(match &be.gpu {
            Some(g) => (g.clone(), true),
            None => (be.cpu.clone(), false),
        });
    }
    match encs.iter().find(|e| &e.id == profile_id) {
        Some(p) => Some((p.clone(), false)),
        None => {
            fail_job(db, log, job, &format!("bad profile: {profile_id} is not a valid encoder profile"));
            log.error(
                "encoder",
                &format!("job {} ({kind} {folder}) failed: bad profile {profile_id}", short(job)),
                &[],
            );
            None
        }
    }
}

/// Where a job writes, and the folder that is never removed when empty folders are cleaned
/// up after a clip that was not encoded (proxies/db, custom_encode). `None`: a bad output
/// root, and the job is failed.
fn output_dirs(cfg: &Config, db: &Db, log: &Log, job: &str, output_root: &str) -> Option<(PathBuf, PathBuf)> {
    match output_root.split_once('/') {
        Some(("proxies", rest)) => {
            Some((cfg.paths.proxies.join(rest), cfg.paths.proxies.join(rest.split('/').next().unwrap_or(rest))))
        }
        Some(("custom_encode", rest)) => Some((cfg.paths.custom_encode.join(rest), cfg.paths.custom_encode.clone())),
        _ => {
            fail_job(db, log, job, &format!("bad output root {output_root:?}"));
            None
        }
    }
}

/// One job's run: what each clip needs, and what the run has done so far.
struct JobRun<'a> {
    cfg: &'a Config,
    db: &'a Db,
    log: &'a Log,
    be: &'a Backend,
    job: &'a str,
    tools: Tools<'a>,
    kind: JobType,
    folder: String,
    out_dir: PathBuf,
    keep: PathBuf,
    total: i64,
    /// The profile in use: the CPU one after a GPU failure.
    profile: EncoderProfile,
    on_gpu: bool,
    /// Clips done on the card but decoded on the CPU, and clips done on the CPU profile.
    cpu_decoded: i64,
    cpu_profiled: i64,
    done: i64,
    failed: Vec<String>,
}

/// One clip's paths and probed facts, the same for every attempt.
struct ClipRun {
    rel: String,
    src: PathBuf,
    out: PathBuf,
    source: Source,
    dur: Option<i64>,
    format: String,
}

/// A clip's video format as the card sees it: codec and profile (`h264 High 4:2:2 Intra`),
/// and `interlaced` (deinterlaced on the card as well).
fn video_format(info: &crate::probe::MediaInfo) -> String {
    let f = match (info.codec.as_deref(), info.profile.as_deref()) {
        (Some(c), Some(p)) => format!("{c} {p}"),
        (Some(c), None) => c.to_string(),
        (None, _) => "unknown format".to_string(),
    };
    if info.interlaced {
        format!("{f} interlaced")
    } else {
        f
    }
}

impl JobRun<'_> {
    /// Encode one clip and record what happened. `Break`: the job was cancelled or serve
    /// stopped, and the run ends here.
    fn clip(&mut self, c: &queue::ClipTodo) -> ControlFlow<()> {
        let (db, job) = (self.db, self.job);
        logged(
            self.log,
            &format!("clip {} running", c.rel),
            queue::set_clip(db, job, &c.id, JobClipStatus::Running, None),
        );
        let result = self.encode(c);
        if !matches!(result, ClipEnd::Done(_)) {
            // Hardware test 2026-12-03: a cancelled job left its empty folders behind.
            if let Some(dir) = self.out_dir.join(&c.rel).parent() {
                prune_empty(dir, &self.keep);
            }
        }
        self.record(c, result)
    }

    /// The clip's encode, offloading all the card takes (PLAN.md "Encoder backends"): a VAAPI
    /// profile decodes on the GPU first, then on the CPU (still scaled and encoded on the GPU);
    /// only when both fail does the clip run on the CPU profile.
    fn encode(&mut self, c: &queue::ClipTodo) -> ClipEnd {
        let src = self.cfg.paths.mags.join(&self.folder).join(&c.rel);
        if !src.is_file() {
            return ClipEnd::Failed(format!("source file missing: {}", c.rel));
        }
        let info = crate::probe::ffprobe(&src);
        let clip = ClipRun {
            rel: c.rel.clone(),
            out: self.out_dir.join(output_rel(&c.rel, &self.profile.container)),
            source: Source::of(&info, c.wh),
            dur: info.duration_ms.or(c.duration_ms),
            format: video_format(&info),
            src,
        };
        if !self.profile.vaapi() {
            return self.attempt(&self.profile, Decode::Cpu, &clip);
        }
        match self.on_card(&clip) {
            Ok(end) => end,
            // A VAAPI profile of its own (not a 320p job): there is no CPU profile to go to.
            Err(e) if !self.on_gpu => ClipEnd::Failed(e),
            Err(e) => self.on_cpu_profile(&clip, e),
        }
    }

    /// The clip on the card: decoded there unless the card already failed on this format
    /// while serve runs, else decoded on the CPU. `Err`: neither worked (the last error).
    fn on_card(&mut self, clip: &ClipRun) -> std::result::Result<ClipEnd, String> {
        let p = self.profile.clone();
        // A picture shown turned is turned by the CPU: the card's frames cannot be.
        if !clip.source.turned && !self.tools.no_gpu_decode.contains(&clip.format) {
            match self.attempt(&p, Decode::Gpu, clip) {
                ClipEnd::Failed(e) if device_failed(&e) => return Err(e),
                ClipEnd::Failed(e) => {
                    self.tools.no_gpu_decode.insert(clip.format.clone());
                    // A fixed limit of the card, said once while serve runs: not a fault.
                    self.log.info(
                        "encoder",
                        &format!(
                            "the GPU cannot decode {fmt} ({} in {}: {e}); {fmt} clips are decoded on the CPU, still scaled and encoded on the GPU, until serve restarts",
                            clip.rel,
                            self.folder,
                            fmt = clip.format
                        ),
                    );
                }
                other => return Ok(other),
            }
        }
        match self.attempt(&p, Decode::Cpu, clip) {
            ClipEnd::Failed(e) => Err(e),
            ClipEnd::Done(f) => {
                self.cpu_decoded += 1;
                Ok(ClipEnd::Done(f))
            }
            other => Ok(other),
        }
    }

    /// The last resort, the CPU profile: for this clip, or for the rest of the job when the
    /// render device itself cannot be opened (no clip would run on the card).
    fn on_cpu_profile(&mut self, clip: &ClipRun, e: String) -> ClipEnd {
        let (kind, job, folder, cpu) = (self.kind, short(self.job), &self.folder, &self.be.cpu.id);
        if !device_failed(&e) {
            self.log.warn(
                "encoder",
                &format!(
                    "{kind} job {job} for {folder}: {} failed on the GPU ({e}); it runs on the CPU profile {cpu}",
                    clip.rel
                ),
            );
            let end = self.attempt(&self.be.cpu, Decode::Cpu, clip);
            self.cpu_profiled += i64::from(matches!(end, ClipEnd::Done(_)));
            return end;
        }
        self.log.warn(
            "encoder",
            &format!("{kind} job {job} for {folder}: GPU not usable ({e}); the rest of the job runs on the CPU profile {cpu}"),
        );
        self.on_gpu = false;
        self.profile = self.be.cpu.clone();
        logged(
            self.log,
            &format!("job {job} on the CPU profile"),
            queue::set_profile(self.db, self.job, &self.profile.id),
        );
        self.attempt(&self.profile, Decode::Cpu, clip)
    }

    /// One ffmpeg run of the clip with profile `p`, into a partial file that is moved into
    /// place when it succeeds. Progress is recorded as it goes; a cancel request stops it.
    fn attempt(&self, p: &EncoderProfile, decode: Decode, clip: &ClipRun) -> ClipEnd {
        let (db, job, log) = (self.db, self.job, self.log);
        let out = &clip.out;
        if let Some(parent) = out.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return ClipEnd::Failed(format!("cannot create {}: {e}", parent.display()));
            }
        }
        let name = out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let tmp = out.with_file_name(format!(".{name}.partial"));
        let args = match ffmpeg_args(p, &clip.src, &tmp, &clip.source, &self.be.device, decode) {
            Ok(a) => a,
            Err(e) => return ClipEnd::Failed(e.into_msg()),
        };
        log.debug("encoder", &args_line(short(job), &self.folder, clip, &tmp, decode, &args));
        let progress_failed = std::cell::Cell::new(false);
        let progress = |f: f64| -> bool {
            let pct = (((self.done as f64) + f) * 100.0 / self.total as f64) as i64;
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
        match encode_clip(self.tools.ffmpeg, &args, &tmp, clip.dur, progress, self.tools.stop) {
            ClipEnd::Done(frames) => match std::fs::rename(&tmp, out) {
                Ok(()) => ClipEnd::Done(frames),
                Err(e) => ClipEnd::Failed(format!("cannot move the output into place: {e}")),
            },
            ClipEnd::Failed(e) if p.vaapi() => ClipEnd::Failed(with_vaapi_hint(e, &self.be.device)),
            other => other,
        }
    }

    /// Record a clip's end: done or failed (the run goes on), cancelled or stopped (it ends).
    fn record(&mut self, c: &queue::ClipTodo, result: ClipEnd) -> ControlFlow<()> {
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
                        count(total, "clip")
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
    fn finish(&self, started: Instant) {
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
                    count(done, "clip"),
                    self.profile.id,
                    self.fallbacks()
                ),
            );
            self.record_event(secs, None);
        } else {
            let err = format!("{} of {} failed; first: {}", self.failed.len(), count(total, "clip"), self.failed[0]);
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
            ("clips", self.done.to_string()),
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

/// The DEBUG line before each ffmpeg run (`debug: on`): the arguments as run, with the
/// source as `<mag folder>/<clip>` and the output by its file name. A test reads the filters
/// here instead of racing `ps` for a clip that takes a few seconds (Phase 5 hardware test,
/// finding 6).
fn args_line(job: &str, folder: &str, clip: &ClipRun, tmp: &Path, decode: Decode, args: &[String]) -> String {
    let (src, out) = (clip.src.to_string_lossy(), tmp.to_string_lossy());
    let out_name = tmp.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let shown: Vec<String> = args
        .iter()
        .map(|a| match a.as_str() {
            a if a == src => format!("{folder}/{}", clip.rel),
            a if a == out => out_name.clone(),
            a => a.to_string(),
        })
        .map(|a| if a.contains(' ') { format!("'{a}'") } else { a })
        .collect();
    let decoded = match decode {
        Decode::Gpu => "GPU",
        Decode::Cpu => "CPU",
    };
    format!("job {job} {folder}/{} ({decoded} decode): ffmpeg {}", clip.rel, shown.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_debug_line_shows_the_arguments_with_short_paths() {
        let clip = ClipRun {
            rel: "PRIVATE/AVCHD/BDMV/STREAM/00000.MTS".into(),
            src: "/srv/magvault/mags/20150101_x/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS".into(),
            out: "/srv/magvault/proxies/db/20150101_x/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS.mp4".into(),
            source: Source::default(),
            dur: Some(5),
            format: "h264 High".into(),
        };
        let tmp = clip.out.with_file_name(".00000.MTS.mp4.partial");
        let args: Vec<String> = [
            "-hwaccel",
            "vaapi",
            "-i",
            &clip.src.to_string_lossy(),
            "-vf",
            "deinterlace_vaapi=mode=bob:rate=frame",
            "-metadata",
            "title=a b",
        ]
        .iter()
        .map(|s| s.to_string())
        .chain([tmp.to_string_lossy().into_owned()])
        .collect();
        let line = args_line("dcc437a0", "20150101_x", &clip, &tmp, Decode::Gpu, &args);
        assert_eq!(
            line,
            "job dcc437a0 20150101_x/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS (GPU decode): ffmpeg -hwaccel vaapi \
             -i 20150101_x/PRIVATE/AVCHD/BDMV/STREAM/00000.MTS -vf deinterlace_vaapi=mode=bob:rate=frame \
             -metadata 'title=a b' .00000.MTS.mp4.partial"
        );
        assert!(!line.contains("/srv/"), "no server path");
    }

    #[test]
    fn a_clip_with_gaps_is_told_with_both_counts() {
        let f = Frames { written: 105, repeated: 5, left_out: 0 };
        let line = uneven("320p job 1a2b3c4d for 20261201_x: A/C1.MP4", f, 100);
        assert!(line.starts_with("320p job 1a2b3c4d for 20261201_x: A/C1.MP4 has gaps or an uneven"), "{line}");
        assert!(
            line.contains("5 frames repeated and 0 left out") && line.ends_with("(105 frames, the source has 100)")
        );
    }

    #[test]
    fn a_job_whose_clips_cannot_be_read_stays_queued_and_is_not_done() {
        use crate::projects::store::Kind;
        let s = crate::testkit::server("enc-unreadable");
        crate::testkit::project(&s.db, "p1", "Bamba", Kind::Real, None);
        crate::testkit::mag(&s.db, "m1", "p1", &[("C1.MP4", b"one"), ("C2.MP4", b"two")]);
        let clips: Vec<String> = crate::mag::store::clips_of(&s.db, "m1").unwrap().into_iter().map(|c| c.id).collect();
        let folder = crate::testkit::folder("m1");
        let job =
            queue::create_proxy_job(&s.db, "m1", &folder, "default-320p", "t", "2026-12-01T10:00:00Z", &clips).unwrap();
        // The clip list of the job cannot be read (a busy or broken database, in a test).
        s.db.exec("ALTER TABLE encoder_job_clips RENAME TO hidden").unwrap();
        let be = crate::encoder::settings::backend(&s.cfg).unwrap();
        let log = Log::new(&s.cfg.paths.logs);
        let (stop, mut no_gpu) = (AtomicBool::new(false), std::collections::BTreeSet::new());
        let tools = Tools { ffmpeg: Path::new("/nonexistent/ffmpeg"), stop: &stop, no_gpu_decode: &mut no_gpu };
        assert!(run_job(&s.cfg, &s.db, &log, &be, &job, tools).is_err(), "an error, not \"no clips left\"");
        s.db.exec("ALTER TABLE hidden RENAME TO encoder_job_clips").unwrap();
        let j = queue::job(&s.db, &job).unwrap().unwrap();
        assert_eq!(j.status, queue::JobStatus::Queued, "not marked done or running");
        let text = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(!text.contains(" done"), "no done line: {text}");
        // The loop says it once, then stays quiet while reads keep failing.
        let e = crate::error::Error::new("database is locked".into());
        let mut quiet = Unreadable::default();
        quiet.say(&log, &e);
        quiet.say(&log, &e);
        let text = crate::testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(
            text.matches("cannot read the encoder queue, trying again: database is locked").count(),
            1,
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&s.root);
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
