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
use crate::profiles::{EncoderProfile, RateControl};
use crate::time;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub mod queue;
use queue::{JobClipStatus, JobStatus, JobType};

/// Encoder actions (admin only), applied by serve.
/// `encoder-open`: sent by the server TUI when the producer presses `t`, so that serve refuses
/// and logs it like any other encoder action from the producer (hardware test 2026-12-03).
/// serve's answer to an encoder request that is not the admin's.
pub const NOT_ADMIN: &str =
    "Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only";
/// The gate's and the client's answer: client keys never reach the Encoder.
pub const NOT_CLIENT: &str = "the Encoder is on the server, for the admin; client keys (producer or not) cannot use it";

pub const DEFAULT_DEVICE: &str = "/dev/dri/renderD128";

// ---- ffmpeg ---------------------------------------------------------------------------------

static FFMPEG_CONF: OnceLock<PathBuf> = OnceLock::new();
static FFMPEG: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// `ffmpeg: <path>` from magvault.conf (set once at config load).
pub fn configure_ffmpeg(path: Option<&str>) {
    if let Some(p) = path.map(str::trim).filter(|p| !p.is_empty()) {
        // Set once at config load; a second load keeps the first value.
        let _ = FFMPEG_CONF.set(PathBuf::from(p));
    }
}

/// Where ffmpeg is: on PATH, else the `ffmpeg:` path, else the usual places (as ffprobe).
/// Looked up again while not found (D1), and checked before each job (it may be removed).
pub fn ffmpeg_path() -> Option<PathBuf> {
    crate::probe::cached_tool(&FFMPEG, || {
        crate::probe::search_tool(
            "ffmpeg",
            std::env::var_os("PATH"),
            FFMPEG_CONF.get(),
            &["/usr/bin", "/usr/local/bin", "/snap/bin"],
        )
    })
}

pub const FFMPEG_MISSING: &str = "ffmpeg not found (PATH, `ffmpeg:` in magvault.conf, /usr/bin, /usr/local/bin): encoder jobs stay queued until it is installed";

// ---- settings and backend -------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub gpu: bool,
    pub cpu_profile: String,
    pub gpu_profile: String,
    pub device: PathBuf,
}

pub fn settings(cfg: &Config) -> Result<Settings> {
    let gpu = match cfg.setting("encoder").unwrap_or("gpu") {
        "gpu" => true,
        "cpu" => false,
        other => crate::bail!("encoder: {other:?} in magvault.conf must be gpu or cpu"),
    };
    Ok(Settings {
        gpu,
        cpu_profile: crate::ingest::proxy_profile_id(cfg)?,
        gpu_profile: cfg.setting("default_profile_320p_gpu").unwrap_or("default-320p-gpu").to_string(),
        device: PathBuf::from(cfg.setting("vaapi_device").unwrap_or(DEFAULT_DEVICE)),
    })
}

/// The render device can be opened for reading and writing (the `render` group).
pub fn device_usable(dev: &Path) -> std::result::Result<(), String> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dev)
        .map(|_| ())
        .map_err(|e| format!("{}: {e} (is magvault in group render? check with vainfo)", dev.display()))
}

/// What 320p jobs run with: the GPU profile when `encoder: gpu` and the device and profile
/// are usable, else the CPU profile (`why_cpu` says why, logged once).
#[derive(Debug, Clone)]
pub struct Backend {
    pub cpu: EncoderProfile,
    pub gpu: Option<EncoderProfile>,
    pub device: PathBuf,
    pub why_cpu: Option<String>,
}

pub fn backend(cfg: &Config) -> Result<Backend> {
    let s = settings(cfg)?;
    let encs = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
    let find = |id: &str| encs.iter().find(|e| e.id == id).cloned();
    let cpu = find(&s.cpu_profile).ok_or_else(|| {
        Error::new(format!("CPU profile {} not found in {}", s.cpu_profile, cfg.paths.encoders.display()))
    })?;
    if cpu.vaapi() {
        crate::bail!("default_profile_320p {} is a VAAPI profile; it must be the CPU profile (libx264)", cpu.id);
    }
    if !s.gpu {
        return Ok(Backend { cpu, gpu: None, device: s.device, why_cpu: None });
    }
    let why = match find(&s.gpu_profile) {
        None => Some(format!("GPU profile {} not found in {}", s.gpu_profile, cfg.paths.encoders.display())),
        Some(g) if !g.vaapi() => Some(format!("default_profile_320p_gpu {} is not a VAAPI profile", g.id)),
        Some(_) => device_usable(&s.device).err(),
    };
    match why {
        Some(w) => Ok(Backend { cpu, gpu: None, device: s.device, why_cpu: Some(w) }),
        None => Ok(Backend { gpu: find(&s.gpu_profile), cpu, device: s.device, why_cpu: None }),
    }
}

/// One line for a backend: "GPU · <profile> · <device>" or "CPU · <profile> (GPU not usable: …)".
pub fn backend_line(b: &Backend) -> String {
    match (&b.gpu, &b.why_cpu) {
        (Some(g), _) => format!("GPU · {} · {}", g.id, b.device.display()),
        (None, Some(why)) => format!("CPU · {} (GPU not usable: {why})", b.cpu.id),
        (None, None) => format!("CPU · {}", b.cpu.id),
    }
}

fn settings_key(cfg: &Config) -> String {
    match settings(cfg) {
        Ok(s) => format!(
            "encoder: {} · CPU {} · GPU {} · {}",
            if s.gpu { "gpu" } else { "cpu" },
            s.cpu_profile,
            s.gpu_profile,
            s.device.display()
        ),
        Err(e) => e.into_msg(),
    }
}

/// A failed write of the encoder's state (jobs, job clips, proxy status, serve's live values)
/// is logged as an ERROR naming the change, never ignored (D4: an ignored failure could
/// leave a job "running" with no log line until serve restarted). What the running serve's
/// worker records: its backend line, whether it finds ffmpeg, and the
/// settings it read at start (hardware test 2026-12-03: `encoder status` worked the backend
/// out from the config file, as the caller, so it could differ from serve).
fn logged(log: &Log, what: &str, r: Result<()>) {
    if let Err(e) = r {
        log.error("encoder", &format!("could not record {what}: {}", e.msg()), &[]);
    }
}

/// The encoder as `encoder status` and the TUI show it.
/// Record what this serve uses (before its heartbeat says it is alive, so `encoder status`
/// never shows the previous serve's backend).
pub fn record_live(cfg: &Config, db: &Db, log: &Log) {
    logged(log, "the encoder settings", db.record_encoder_settings(&settings_key(cfg)));
    let line = match backend(cfg) {
        Ok(b) => backend_line(&b),
        Err(e) => format!("not usable: {}", e.msg()),
    };
    logged(log, "the encoder backend", db.record_encoder_backend(&line));
    logged(log, "whether ffmpeg is found", db.record_encoder_ffmpeg(ffmpeg_path().as_deref()));
}

pub struct Live {
    /// The backend line: serve's own while serve runs, else worked out from the config.
    pub backend: String,
    /// serve is running and reported its backend.
    pub from_serve: bool,
    pub ffmpeg_missing: bool,
    /// magvault.conf changed since serve started: what it says now (a restart applies it).
    pub config_changed: Option<String>,
}

pub fn live(cfg: &Config, db: &Db) -> Live {
    let from_config = || match backend(cfg) {
        Ok(b) => backend_line(&b),
        Err(e) => format!("not usable: {}", e.msg()),
    };
    let alive = crate::gate::serve_state(&crate::projects::results_dir(cfg)) == "serve alive";
    let rec = db.encoder_live().unwrap_or_default();
    match (alive, rec.backend) {
        (true, Some(line)) => {
            let now = settings_key(cfg);
            let then = rec.settings.unwrap_or_default();
            Live {
                backend: line,
                from_serve: true,
                ffmpeg_missing: rec.ffmpeg_found == Some(false),
                config_changed: (now != then).then_some(now),
            }
        }
        _ => Live {
            backend: from_config(),
            from_serve: false,
            ffmpeg_missing: ffmpeg_path().is_none(),
            config_changed: None,
        },
    }
}

/// Output width for a height, keeping the source aspect, rounded to even.
pub fn even_width(src_w: i64, src_h: i64, h: u32) -> u32 {
    let w = (src_w as f64 * h as f64 / src_h as f64 / 2.0).round() as u32 * 2;
    w.max(2)
}

/// The ffmpeg command line for one clip (without the program name). `src_wh`: the source
/// size (needed for VAAPI scaling). `device`: the render device for a VAAPI profile.
pub fn ffmpeg_args(
    p: &EncoderProfile,
    src: &Path,
    out: &Path,
    src_wh: Option<(i64, i64)>,
    device: &Path,
) -> Result<Vec<String>> {
    let mut a: Vec<String> =
        ["-hide_banner", "-nostdin", "-y", "-loglevel", "error"].iter().map(|s| s.to_string()).collect();
    if p.vaapi() {
        a.extend(["-vaapi_device".to_string(), device.display().to_string()]);
    }
    a.extend(["-i".to_string(), src.display().to_string()]);
    // First video stream, every audio stream (each keeps its channels: no -ac), nothing else.
    a.extend(
        ["-map", "0:v:0", "-map", "0:a?", "-map_metadata", "0", "-fps_mode", "passthrough"]
            .iter()
            .map(|s| s.to_string()),
    );
    let vf = if p.vaapi() {
        // PLAN.md: 8-bit 4:2:0 for every camera, scaled on the GPU, width from the source.
        match (p.height, src_wh) {
            (Some(h), Some((w0, h0))) if w0 > 0 && h0 > 0 => {
                format!("format=nv12,hwupload,scale_vaapi=w={}:h={h}", even_width(w0, h0, h))
            }
            (Some(_), _) => {
                crate::bail!("source size unknown (ffprobe found no video size); the GPU needs it to scale")
            }
            (None, _) => "format=nv12,hwupload".to_string(),
        }
    } else {
        match p.height {
            Some(h) => format!("scale=-2:{h},format=yuv420p"),
            None => "format=yuv420p".to_string(),
        }
    };
    a.extend(["-vf".to_string(), vf, "-c:v".to_string(), p.codec.clone()]);
    match &p.rate {
        RateControl::Crf(n) => a.extend(["-crf".to_string(), n.to_string()]),
        RateControl::Bitrate(b) => a.extend(["-b:v".to_string(), b.clone()]),
        RateControl::Qp(n) => a.extend(["-rc_mode".to_string(), "CQP".to_string(), "-qp".to_string(), n.to_string()]),
    }
    if let Some(pr) = &p.preset {
        a.extend(["-preset".to_string(), pr.clone()]);
    }
    a.extend(["-c:a".to_string(), p.audio_codec.clone()]);
    if let Some(b) = &p.audio_bitrate {
        a.extend(["-b:a".to_string(), b.clone()]);
    }
    let muxer = match p.container.as_str() {
        "mkv" => "matroska",
        c => c,
    };
    if muxer == "mp4" || muxer == "mov" {
        a.extend(["-movflags".to_string(), "+faststart".to_string()]);
    }
    a.extend([
        "-f".to_string(),
        muxer.to_string(),
        "-progress".to_string(),
        "pipe:1".to_string(),
        "-nostats".to_string(),
        out.display().to_string(),
    ]);
    Ok(a)
}

/// The proxy / output file for a clip: the relative path with the container's extension
/// added (`A001.MOV` → `A001.MOV.mp4`), so two clips that differ only in extension do not
/// collide, and folders mirror the mag (PLAN.md "Directory layout": relative path preserved).
pub fn output_rel(rel: &str, container: &str) -> String {
    format!("{rel}.{container}")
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

enum ClipEnd {
    Done,
    Failed(String),
    Cancelled,
    Stopped,
}

/// Kill ffmpeg's whole process group (it was started as its own group): nothing it started
/// keeps running or keeps its output pipes open.
fn kill_group(child: &mut std::process::Child) {
    crate::sys::signal_group(child.id(), crate::sys::SIGKILL);
    // The process group was killed above; the child may be gone already.
    let _ = child.kill();
}

/// One ffmpeg run, with progress (0.0–1.0 of the clip) and cancellation.
fn encode_clip(
    ffmpeg: &Path,
    args: &[String],
    out_tmp: &Path,
    duration_ms: Option<i64>,
    mut on_progress: impl FnMut(f64) -> bool,
    stop: &AtomicBool,
) -> ClipEnd {
    // Its own process group: a Ctrl-C on serve's terminal reaches serve, which stops the
    // worker (the job goes back to the queue), not ffmpeg directly (which would fail the clip).
    let mut child = match Command::new(ffmpeg)
        .args(args)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return ClipEnd::Failed(format!("cannot run {}: {e}", ffmpeg.display())),
    };
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        // What was read is kept; ffmpeg's exit status says the rest.
        let _ = std::io::Read::read_to_string(&mut BufReader::new(stderr), &mut s);
        s
    });
    let (tx, rx) = std::sync::mpsc::channel::<f64>();
    let dur = duration_ms.filter(|d| *d > 0);
    let out_thread = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(|l| l.ok()) {
            if let (Some(v), Some(d)) =
                (line.strip_prefix("out_time_us=").or_else(|| line.strip_prefix("out_time_ms=")), dur)
            {
                if let Ok(us) = v.trim().parse::<i64>() {
                    // The encode loop has stopped listening (done or cancelled).
                    let _ = tx.send((us as f64 / 1000.0 / d as f64).clamp(0.0, 1.0));
                }
            }
        }
    });
    let mut last = Instant::now() - Duration::from_secs(5);
    let mut frac = 0.0;
    let end = loop {
        while let Ok(f) = rx.try_recv() {
            frac = f;
        }
        if stop.load(Ordering::SeqCst) {
            kill_group(&mut child);
            break ClipEnd::Stopped;
        }
        if last.elapsed() >= Duration::from_secs(1) {
            last = Instant::now();
            if !on_progress(frac) {
                kill_group(&mut child);
                break ClipEnd::Cancelled;
            }
        }
        match child.try_wait() {
            Ok(Some(st)) if st.success() => break ClipEnd::Done,
            Ok(Some(st)) => {
                // The progress reader only feeds progress; a panic there loses only progress.
                let _ = out_thread.join();
                let err = err_thread.join().unwrap_or_default();
                let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("no error output").to_string();
                // Cleanup of the partial output; a leftover is replaced by the next run.
                let _ = std::fs::remove_file(out_tmp);
                return ClipEnd::Failed(format!(
                    "ffmpeg {}: {first}",
                    st.code().map(|c| format!("exit {c}")).unwrap_or_else(|| "killed".into())
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => break ClipEnd::Failed(format!("ffmpeg: {e}")),
        }
    };
    // Reaping only; the clip's result is already decided.
    let _ = child.wait();
    // The progress reader only feeds progress; a panic there loses only progress.
    let _ = out_thread.join();
    // Its text is only used on failure, which was handled above.
    let _ = err_thread.join();
    if !matches!(end, ClipEnd::Done) {
        // Cleanup of the partial output; a leftover is replaced by the next run.
        let _ = std::fs::remove_file(out_tmp);
    }
    end
}

/// ffmpeg's own words when the VAAPI device cannot be opened. Matched by wording because
/// ffmpeg's exit code does not say why it failed (rulebook §4 exception, kept on purpose).
const VAAPI_DEVICE_ERRORS: &[&str] =
    &["Device creation failed", "Failed to initialise VAAPI", "No VA display found", "vaInitialize failed"];

/// A VAAPI encode's failure, with a hint when the device could not be opened (Slice 4
/// report: "ffmpeg exit 187: Device creation failed: -542398533." is accurate but hard to read).
fn with_vaapi_hint(err: String, device: &Path) -> String {
    if VAAPI_DEVICE_ERRORS.iter().any(|m| err.contains(m)) {
        format!(
            "{err} (the VAAPI device {} could not be used: check vaapi_device in magvault.conf; is magvault in group render? check with vainfo)",
            device.display()
        )
    } else {
        err
    }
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
    fn a_vaapi_device_failure_gets_a_hint() {
        let dev = Path::new("/dev/dri/renderD128");
        let e = with_vaapi_hint("ffmpeg exit 187: Device creation failed: -542398533.".into(), dev);
        assert_eq!(
            e,
            "ffmpeg exit 187: Device creation failed: -542398533. (the VAAPI device /dev/dri/renderD128 could not be used: check vaapi_device in magvault.conf; is magvault in group render? check with vainfo)"
        );
        // Any other failure keeps ffmpeg's words alone.
        let other = "ffmpeg exit 1: C0001.MP4: Invalid data found when processing input";
        assert_eq!(with_vaapi_hint(other.into(), dev), other);
    }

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

    use crate::profiles::parse_encoder;

    fn prof(name: &str) -> EncoderProfile {
        let text = match name {
            "default-320p" => include_str!("../../share/encoders/default-320p.enc"),
            "default-320p-gpu" => include_str!("../../share/encoders/default-320p-gpu.enc"),
            _ => include_str!("../../share/encoders/hevc-hq.enc"),
        };
        parse_encoder(Path::new(&format!("{name}.enc")), text).unwrap()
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

    #[test]
    fn widths_keep_the_aspect_and_are_even() {
        assert_eq!(even_width(3840, 2160, 320), 568);
        assert_eq!(even_width(1920, 1080, 320), 568);
        assert_eq!(even_width(4096, 2160, 320), 606);
        assert_eq!(even_width(1080, 1920, 320), 180);
        assert_eq!(even_width(720, 576, 320), 400);
    }

    #[test]
    fn cpu_args_follow_the_proxy_rules() {
        let a = ffmpeg_args(
            &prof("default-320p"),
            Path::new("/m/A001.MOV"),
            Path::new("/p/.A001.MOV.mp4.partial"),
            Some((3840, 2160)),
            Path::new("/dev/dri/renderD128"),
        )
        .unwrap();
        let s = a.join(" ");
        assert!(s.contains("-i /m/A001.MOV -map 0:v:0 -map 0:a? "), "{s}");
        assert!(s.contains("-fps_mode passthrough"), "frame rate exact: {s}");
        assert!(s.contains("-vf scale=-2:320,format=yuv420p -c:v libx264 -crf 23 -preset veryfast"), "{s}");
        assert!(s.contains("-c:a aac -b:a 128k"), "{s}");
        assert!(!s.contains(" -ac ") && !s.contains(" -r ") && !s.contains("vaapi"), "no downmix, no rate change: {s}");
        assert!(s.ends_with("-f mp4 -progress pipe:1 -nostats /p/.A001.MOV.mp4.partial"), "{s}");
    }

    #[test]
    fn vaapi_args_scale_on_the_gpu_with_a_computed_width() {
        let a = ffmpeg_args(
            &prof("default-320p-gpu"),
            Path::new("/m/C0001.MP4"),
            Path::new("/p/o"),
            Some((1920, 1080)),
            Path::new("/dev/dri/renderD128"),
        )
        .unwrap();
        let s = a.join(" ");
        assert!(s.contains("-vaapi_device /dev/dri/renderD128 -i /m/C0001.MP4"), "{s}");
        assert!(
            s.contains("-vf format=nv12,hwupload,scale_vaapi=w=568:h=320 -c:v h264_vaapi -rc_mode CQP -qp 26"),
            "{s}"
        );
        assert!(!s.contains("-crf") && !s.contains("-preset"), "{s}");
        assert!(ffmpeg_args(&prof("default-320p-gpu"), Path::new("/m/x"), Path::new("/p/o"), None, Path::new("/d"))
            .unwrap_err()
            .msg()
            .contains("source size unknown"));
        let hq = ffmpeg_args(&prof("hevc-hq"), Path::new("/m/x"), Path::new("/p/o"), None, Path::new("/d"))
            .unwrap()
            .join(" ");
        assert!(hq.contains("-vf format=yuv420p -c:v libx265 -b:v 40M -preset medium"), "source size, no scale: {hq}");
    }

    #[test]
    fn output_names_do_not_collide() {
        assert_eq!(output_rel("DCIM/100CANON/MVI_0001.MOV", "mp4"), "DCIM/100CANON/MVI_0001.MOV.mp4");
        assert_ne!(output_rel("A001.MOV", "mp4"), output_rel("A001.MP4", "mp4"));
    }

    #[test]
    fn the_backend_is_the_gpu_profile_only_when_usable_and_its_line_says_why_not() {
        // D6: serve's start-up line is backend_line, with the reason on the same line.
        let mut s = crate::testkit::server("enc-backend");
        s.cfg.settings.insert("encoder".into(), "cpu".into());
        let b = backend(&s.cfg).unwrap();
        assert_eq!((b.gpu.is_none(), b.why_cpu.is_none()), (true, true), "encoder: cpu is not a fallback");
        assert_eq!(backend_line(&b), "CPU · default-320p");
        s.cfg.settings.insert("encoder".into(), "gpu".into());
        s.cfg.settings.insert("vaapi_device".into(), s.root.join("no-such-device").display().to_string());
        let b = backend(&s.cfg).unwrap();
        let why = b.why_cpu.clone().expect("a device that cannot be opened");
        assert_eq!(backend_line(&b), format!("CPU · default-320p (GPU not usable: {why})"));
        s.cfg.settings.insert("default_profile_320p_gpu".into(), "default-320p".into());
        assert!(backend(&s.cfg).unwrap().why_cpu.is_some(), "a GPU profile that is not VAAPI");
        s.cfg.settings.insert("default_profile_320p".into(), "default-320p-gpu".into());
        assert!(backend(&s.cfg).is_err(), "the CPU profile must not be a VAAPI profile");
        s.cfg.settings.insert("encoder".into(), "fast".into());
        assert!(backend(&s.cfg).is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn encoder_status_shows_what_the_running_serve_uses_and_a_config_change_since() {
        // Hardware test of 5d6f535: `encoder status` worked the backend out from the config
        // file as the caller read it, so it could differ from what serve used.
        let mut s = crate::testkit::server("enc-live");
        s.cfg.settings.insert("encoder".into(), "cpu".into());
        record_live(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs));
        let alive = crate::projects::results_dir(&s.cfg).join(crate::gate::ALIVE_FILE);
        std::fs::create_dir_all(alive.parent().unwrap()).unwrap();
        std::fs::write(&alive, format!("alive {} 42 idle\n", time::now_secs())).unwrap();
        let l = live(&s.cfg, &s.db);
        assert_eq!((l.backend.as_str(), l.from_serve, l.config_changed.is_none()), ("CPU · default-320p", true, true));
        s.cfg.settings.insert("encoder".into(), "gpu".into());
        let l = live(&s.cfg, &s.db);
        assert_eq!(l.backend, "CPU · default-320p", "serve's own line until it restarts");
        assert!(l.config_changed.is_some(), "magvault.conf changed since serve started");
        std::fs::write(&alive, format!("stopped {}\n", time::now_secs())).unwrap();
        let l = live(&s.cfg, &s.db);
        assert!(!l.from_serve, "serve is not running: worked out from the config");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
