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
use crate::db::{Db, Value};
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

/// Encoder actions (admin only), applied by serve.
/// `encoder-open`: sent by the server TUI when the producer presses `t`, so that serve refuses
/// and logs it like any other encoder action from the producer (hardware test 2026-12-03).
/// serve's answer to an encoder request that is not the admin's.
pub const NOT_ADMIN: &str =
    "Encoder actions are for the admin (the account serve runs as); the producer has the Project manager only";
/// The gate's and the client's answer: client keys never reach the Encoder.
pub const NOT_CLIENT: &str = "the Encoder is on the server, for the admin; client keys (producer or not) cannot use it";

pub const ACTIONS: &[&str] = &[
    "encoder-open",
    "encoder-pause",
    "encoder-resume",
    "job-retry",
    "job-cancel",
    "job-requeue",
    "job-priority",
    "job-new",
];

const META_PAUSED: &str = "encoder_paused";
/// What the running serve's worker uses: the backend line, whether ffmpeg was found, and the
/// settings it read at start (hardware test 2026-12-03: `encoder status` worked the backend
/// out from the config file, as the caller, so it could differ from serve).
const META_LIVE: &str = "encoder_backend";
const META_LIVE_FFMPEG: &str = "encoder_ffmpeg";
const META_LIVE_SETTINGS: &str = "encoder_settings";
pub const DEFAULT_DEVICE: &str = "/dev/dri/renderD128";

// ---- ffmpeg ---------------------------------------------------------------------------------

static FFMPEG_CONF: OnceLock<PathBuf> = OnceLock::new();
static FFMPEG: OnceLock<PathBuf> = OnceLock::new();

/// `ffmpeg: <path>` from magvault.conf (set once at config load).
pub fn configure_ffmpeg(path: Option<&str>) {
    if let Some(p) = path.map(str::trim).filter(|p| !p.is_empty()) {
        let _ = FFMPEG_CONF.set(PathBuf::from(p));
    }
}

/// Where ffmpeg is: on PATH, else the `ffmpeg:` path, else the usual places (as ffprobe).
/// Looked up again while not found (D1).
pub fn ffmpeg_path() -> Option<PathBuf> {
    crate::probe::found_once(&FFMPEG, || {
        let mut tries: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).map(|d| d.join("ffmpeg")).filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        tries.extend(FFMPEG_CONF.get().cloned());
        tries.extend(["/usr/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/snap/bin/ffmpeg"].map(PathBuf::from));
        tries
            .into_iter()
            .find(|p| Command::new(p).arg("-version").output().map(|o| o.status.success()).unwrap_or(false))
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

/// A write of the encoder's state (jobs, job clips, proxy status, serve's live values). A
/// failure is logged as an ERROR, never ignored (D4: an ignored failure could leave a job
/// "running" with no log line until serve restarted). `what` names the change.
fn record(db: &Db, log: &Log, what: &str, sql: &str, params: &[Value]) {
    if let Err(e) = db.execute(sql, params) {
        log.error("encoder", &format!("could not record {what}: {}", e.msg()), &[]);
    }
}

fn set_meta(db: &Db, log: &Log, key: &str, value: &str) {
    record(
        db,
        log,
        &format!("{key} = {value}"),
        "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        &[key.into(), value.into()],
    );
}

fn meta(db: &Db, key: &str) -> Option<String> {
    db.query_one("SELECT value FROM meta WHERE key = ?1", &[key.into()]).ok().flatten().map(|r| r[0].s())
}

/// The encoder as `encoder status` and the TUI show it.
/// Record what this serve uses (before its heartbeat says it is alive, so `encoder status`
/// never shows the previous serve's backend).
pub fn record_live(cfg: &Config, db: &Db, log: &Log) {
    set_meta_if(db, log, META_LIVE_SETTINGS, &settings_key(cfg));
    set_meta_if(
        db,
        log,
        META_LIVE,
        &match backend(cfg) {
            Ok(b) => backend_line(&b),
            Err(e) => format!("not usable: {}", e.msg()),
        },
    );
    set_meta_if(db, log, META_LIVE_FFMPEG, if ffmpeg_path().is_some() { "ok" } else { "missing" });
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
    match (alive, meta(db, META_LIVE)) {
        (true, Some(line)) => {
            let now = settings_key(cfg);
            let then = meta(db, META_LIVE_SETTINGS).unwrap_or_default();
            Live {
                backend: line,
                from_serve: true,
                ffmpeg_missing: meta(db, META_LIVE_FFMPEG).as_deref() == Some("missing"),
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
    if let Ok(n) = db.execute("UPDATE encoder_jobs SET status = 'queued', progress = 0 WHERE status = 'running'", &[]) {
        if n > 0 {
            log.info("encoder", &format!("{n} job(s) that were running when serve stopped are queued again"));
        }
    }
    record(
        &db,
        &log,
        "the clips left running as queued",
        "UPDATE encoder_job_clips SET status = 'queued' WHERE status = 'running'",
        &[],
    );
    let mut live_at = Some(Instant::now());
    let mut said_missing = false;
    let mut said_cpu = false;
    while !stop.load(Ordering::SeqCst) {
        let ffmpeg_found = ffmpeg_path();
        set_meta_if(&db, &log, META_LIVE_FFMPEG, if ffmpeg_found.is_some() { "ok" } else { "missing" });
        // The backend serve would use for the next job, also while paused or idle (every 10 s;
        // each job also records the one it got).
        if live_at.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            set_meta_if(
                &db,
                &log,
                META_LIVE,
                &match backend(&cfg) {
                    Ok(b) => backend_line(&b),
                    Err(e) => format!("not usable: {}", e.msg()),
                },
            );
            live_at = Some(Instant::now());
        }
        let Some(ffmpeg) = ffmpeg_found else {
            if !said_missing {
                log.warn("encoder", FFMPEG_MISSING);
                said_missing = true;
            }
            sleep_unless(&stop, Duration::from_secs(10));
            continue;
        };
        if paused(&db) {
            sleep_unless(&stop, Duration::from_secs(1));
            continue;
        }
        let next = db
            .query_one(
                "SELECT id FROM encoder_jobs WHERE status = 'queued' ORDER BY priority DESC, created_at, id LIMIT 1",
                &[],
            )
            .ok()
            .flatten()
            .map(|r| r[0].s());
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
        set_meta_if(&db, &log, META_LIVE, &backend_line(&be));
        if let (Some(why), false) = (&be.why_cpu, said_cpu) {
            log.warn("encoder", &format!("GPU not used, 320p jobs run on the CPU profile {}: {why}", be.cpu.id));
            said_cpu = true;
        }
        run_job(&cfg, &db, &log, &be, &ffmpeg, &job, &stop);
    }
}

/// Write a meta value only when it changed (the worker loop runs every second).
fn set_meta_if(db: &Db, log: &Log, key: &str, value: &str) {
    if meta(db, key).as_deref() != Some(value) {
        set_meta(db, log, key, value);
    }
}

pub fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

pub fn paused(db: &Db) -> bool {
    db.query_one("SELECT value FROM meta WHERE key = ?1", &[META_PAUSED.into()])
        .ok()
        .flatten()
        .is_some_and(|r| r[0].s() == "yes")
}

fn fail_job(db: &Db, log: &Log, job: &str, err: &str) {
    record(
        db,
        log,
        &format!("job {} failed", short(job)),
        "UPDATE encoder_jobs SET status = 'failed', error = ?2, finished_at = ?3 WHERE id = ?1",
        &[job.into(), err.into(), time::iso_utc(time::now_secs()).into()],
    );
}

struct ClipTodo {
    id: String,
    rel: String,
    duration_ms: Option<i64>,
    wh: Option<(i64, i64)>,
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
                let _ = out_thread.join();
                let err = err_thread.join().unwrap_or_default();
                let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("no error output").to_string();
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
    let _ = child.wait();
    let _ = out_thread.join();
    let _ = err_thread.join();
    if !matches!(end, ClipEnd::Done) {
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
    let Ok(Some(row)) = db.query_one(
        "SELECT j.type, j.profile_id, j.output_root, m.folder, j.cancel_requested FROM encoder_jobs j JOIN mags m ON m.id = j.mag_id WHERE j.id = ?1",
        &[job.into()],
    ) else {
        return;
    };
    let (kind, profile_id, output_root, folder) = (row[0].s(), row[1].s(), row[2].s(), row[3].s());
    if row[4].int().unwrap_or(0) != 0 {
        record(
            db,
            log,
            &format!("job {} cancelled", short(job)),
            "UPDATE encoder_jobs SET status = 'cancelled', finished_at = ?2 WHERE id = ?1",
            &[job.into(), now().into()],
        );
        return;
    }
    // Profile: 320p jobs follow the backend (GPU profile when usable); others use theirs.
    let encs = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
    let (mut profile, gpu_first) = if kind == "320p" {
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
    let clips: Vec<ClipTodo> = db
        .query(
            "SELECT c.id, c.relative_path, c.duration_ms, c.width, c.height FROM encoder_job_clips jc JOIN clips c ON c.id = jc.clip_id
             WHERE jc.job_id = ?1 AND jc.status <> 'done' ORDER BY c.relative_path",
            &[job.into()],
        )
        .unwrap_or_default()
        .into_iter()
        .map(|r| ClipTodo { id: r[0].s(), rel: r[1].s(), duration_ms: r[2].int(), wh: r[3].int().zip(r[4].int()) })
        .collect();
    let total = db
        .query_one("SELECT clips_total FROM encoder_jobs WHERE id = ?1", &[job.into()])
        .ok()
        .flatten()
        .and_then(|r| r[0].int())
        .unwrap_or(clips.len() as i64)
        .max(1);
    let done_before = total - clips.len() as i64;
    record(
        db,
        log,
        &format!("job {} running", short(job)),
        "UPDATE encoder_jobs SET status = 'running', started_at = ?2, finished_at = NULL, error = NULL, attempts = attempts + 1, clips_done = ?3,
                progress = ?4, profile_id = ?5 WHERE id = ?1",
        &[job.into(), now().into(), done_before.into(), (done_before * 100 / total).into(), profile.id.as_str().into()],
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
        record(
            db,
            log,
            &format!("clip {} running", c.rel),
            "UPDATE encoder_job_clips SET status = 'running', error = NULL WHERE job_id = ?1 AND clip_id = ?2",
            &[job.into(), c.id.as_str().into()],
        );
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
                    let w = db.execute(
                        "UPDATE encoder_jobs SET progress = ?2 WHERE id = ?1",
                        &[job.into(), pct.min(99).into()],
                    );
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
                    db.query_one("SELECT cancel_requested FROM encoder_jobs WHERE id = ?1", &[job.into()])
                        .ok()
                        .flatten()
                        .and_then(|r| r[0].int())
                        .unwrap_or(0)
                        == 0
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
                    record(
                        db,
                        log,
                        &format!("job {} on the CPU profile", short(job)),
                        "UPDATE encoder_jobs SET profile_id = ?2 WHERE id = ?1",
                        &[job.into(), profile.id.as_str().into()],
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
                record(
                    db,
                    log,
                    &format!("clip {} done", c.rel),
                    "UPDATE encoder_job_clips SET status = 'done' WHERE job_id = ?1 AND clip_id = ?2",
                    &[job.into(), c.id.as_str().into()],
                );
                if kind == "320p" {
                    record(
                        db,
                        log,
                        &format!("the proxy of {} ready", c.rel),
                        "UPDATE clips SET proxy_status = 'ready', updated_at = ?2 WHERE id = ?1",
                        &[c.id.as_str().into(), now().into()],
                    );
                }
                record(
                    db,
                    log,
                    &format!("job {} progress", short(job)),
                    "UPDATE encoder_jobs SET clips_done = ?2, progress = ?3 WHERE id = ?1",
                    &[job.into(), done.into(), (done * 100 / total).into()],
                );
            }
            ClipEnd::Failed(e) => {
                record(
                    db,
                    log,
                    &format!("clip {} failed", c.rel),
                    "UPDATE encoder_job_clips SET status = 'failed', error = ?3 WHERE job_id = ?1 AND clip_id = ?2",
                    &[job.into(), c.id.as_str().into(), e.as_str().into()],
                );
                if kind == "320p" {
                    record(
                        db,
                        log,
                        &format!("the proxy of {} failed", c.rel),
                        "UPDATE clips SET proxy_status = 'failed', updated_at = ?2 WHERE id = ?1",
                        &[c.id.as_str().into(), now().into()],
                    );
                }
                log.warn("encoder", &format!("{kind} job {} for {folder}: {} failed: {e}", short(job), c.rel));
                failed.push(format!("{}: {e}", c.rel));
            }
            ClipEnd::Cancelled => {
                record(
                    db,
                    log,
                    &format!("the clips of job {} queued", short(job)),
                    "UPDATE encoder_job_clips SET status = 'queued' WHERE job_id = ?1 AND status = 'running'",
                    &[job.into()],
                );
                record(
                    db,
                    log,
                    &format!("job {} cancelled", short(job)),
                    "UPDATE encoder_jobs SET status = 'cancelled', cancel_requested = 0, finished_at = ?2 WHERE id = ?1",
                    &[job.into(), now().into()],
                );
                log.info(
                    "encoder",
                    &format!("{kind} job {} for {folder} cancelled ({done} of {total} clip(s) done)", short(job)),
                );
                return;
            }
            ClipEnd::Stopped => {
                record(
                    db,
                    log,
                    &format!("the clips of job {} queued", short(job)),
                    "UPDATE encoder_job_clips SET status = 'queued' WHERE job_id = ?1 AND status = 'running'",
                    &[job.into()],
                );
                record(
                    db,
                    log,
                    &format!("job {} queued again", short(job)),
                    "UPDATE encoder_jobs SET status = 'queued', progress = ?2 WHERE id = ?1",
                    &[job.into(), (done * 100 / total).into()],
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
        record(
            db,
            log,
            &format!("job {} done", short(job)),
            "UPDATE encoder_jobs SET status = 'done', progress = 100, clips_done = ?2, finished_at = ?3, error = NULL WHERE id = ?1",
            &[job.into(), done.into(), now().into()],
        );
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
        record(
            db,
            log,
            &format!("job {} failed", short(job)),
            "UPDATE encoder_jobs SET status = 'failed', clips_done = ?2, finished_at = ?3, error = ?4 WHERE id = ?1",
            &[job.into(), done.into(), now().into(), err.as_str().into()],
        );
        log.warn("encoder", &format!("{kind} job {} for {folder} failed on the {used}: {err}", short(job)));
    }
}

// ---- queue view ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub status: String,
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

/// Running, then queued (priority, age), then failed, then the last `done_n` finished.
pub fn jobs(db: &Db, done_n: usize) -> Result<Vec<Job>> {
    let rows = db.query(
        "SELECT j.id, j.type, j.status, m.folder, p.name, j.profile_id, j.priority, j.clips_total, j.clips_done, j.progress, j.attempts,
                j.cancel_requested, j.error, j.created_at, j.started_at, j.finished_at, j.output_root
         FROM encoder_jobs j JOIN mags m ON m.id = j.mag_id JOIN projects p ON p.id = m.project_id
         ORDER BY CASE j.status WHEN 'running' THEN 0 WHEN 'queued' THEN 1 WHEN 'failed' THEN 2 ELSE 3 END,
                  CASE WHEN j.status IN ('done','cancelled') THEN j.finished_at END DESC, j.priority DESC, j.created_at, j.id",
        &[],
    )?;
    let mut done = 0;
    Ok(rows
        .into_iter()
        .map(|r| Job {
            id: r[0].s(),
            kind: r[1].s(),
            status: r[2].s(),
            folder: r[3].s(),
            project: r[4].s(),
            profile: r[5].s(),
            priority: r[6].int().unwrap_or(0),
            clips_total: r[7].int().unwrap_or(0),
            clips_done: r[8].int().unwrap_or(0),
            progress: r[9].int().unwrap_or(0),
            attempts: r[10].int().unwrap_or(0),
            cancel_requested: r[11].int().unwrap_or(0) != 0,
            error: r[12].s(),
            created_at: r[13].s(),
            started_at: r[14].s(),
            finished_at: r[15].s(),
            output_root: r[16].s(),
        })
        .filter(|j| {
            if j.status == "done" || j.status == "cancelled" {
                done += 1;
                done <= done_n
            } else {
                true
            }
        })
        .collect())
}

/// A job by full UUID or a unique prefix (at least 4 characters).
pub fn find_job(db: &Db, key: &str) -> Result<String> {
    if key.len() < 4 || !key.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        crate::bail!("a job is named by its UUID or the first characters of it (at least 4)");
    }
    let rows = db.query("SELECT id FROM encoder_jobs WHERE id LIKE ?1 || '%'", &[key.into()])?;
    match rows.as_slice() {
        [one] => Ok(one[0].s()),
        [] => Err(Error::new(format!("no encoder job {key}"))),
        _ => Err(Error::new(format!("{key} matches {} jobs; give more of the UUID", rows.len()))),
    }
}

// ---- admin requests (applied by serve) --------------------------------------------------------

fn job_row(db: &Db, id: &str) -> Result<(String, String, String)> {
    let r = db
        .query_one(
            "SELECT status, type, (SELECT folder FROM mags WHERE id = mag_id) FROM encoder_jobs WHERE id = ?1",
            &[id.into()],
        )?
        .ok_or_else(|| Error::new(format!("no encoder job {id}")))?;
    Ok((r[0].s(), r[1].s(), r[2].s()))
}

/// Apply one encoder request inside serve's transaction. Returns the message.
#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
pub fn apply_tx(cfg: &Config, db: &Db, r: &crate::projects::Request, by: &str, now: &str) -> Result<String> {
    let set_meta = |v: &str| {
        db.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[META_PAUSED.into(), v.into()],
        )
    };
    match r.action.as_str() {
        "encoder-open" => Ok("the Encoder is open to the admin".into()),
        "encoder-pause" => {
            if paused(db) {
                crate::bail!("the encoder queue is already paused");
            }
            set_meta("yes")?;
            Ok("encoder queue paused (a running job finishes; no new job starts)".into())
        }
        "encoder-resume" => {
            if !paused(db) {
                crate::bail!("the encoder queue is not paused");
            }
            set_meta("no")?;
            Ok("encoder queue resumed".into())
        }
        "job-retry" => {
            let (st, kind, folder) = job_row(db, &r.job)?;
            if st != "failed" && st != "cancelled" {
                crate::bail!("job {} is {st}; only a failed or cancelled job is retried", short(&r.job));
            }
            db.execute(
                "UPDATE encoder_job_clips SET status = 'queued', error = NULL WHERE job_id = ?1 AND status <> 'done'",
                &[r.job.as_str().into()],
            )?;
            if kind == "320p" {
                db.execute(
                    "UPDATE clips SET proxy_status = 'pending', updated_at = ?2 WHERE id IN (SELECT clip_id FROM encoder_job_clips WHERE job_id = ?1 AND status = 'queued')",
                    &[r.job.as_str().into(), now.into()],
                )?;
            }
            db.execute("UPDATE encoder_jobs SET status = 'queued', error = NULL, cancel_requested = 0, finished_at = NULL WHERE id = ?1", &[r.job.as_str().into()])?;
            Ok(format!("{kind} job {} for {folder} queued again (clips already done are kept)", short(&r.job)))
        }
        "job-cancel" => {
            let (st, kind, folder) = job_row(db, &r.job)?;
            match st.as_str() {
                "queued" => {
                    db.execute(
                        "UPDATE encoder_jobs SET status = 'cancelled', finished_at = ?2 WHERE id = ?1",
                        &[r.job.as_str().into(), now.into()],
                    )?;
                    Ok(format!("{kind} job {} for {folder} cancelled", short(&r.job)))
                }
                "running" => {
                    db.execute("UPDATE encoder_jobs SET cancel_requested = 1 WHERE id = ?1", &[r.job.as_str().into()])?;
                    Ok(format!("{kind} job {} for {folder}: cancel requested (the running clip stops)", short(&r.job)))
                }
                _ => {
                    Err(Error::new(format!("job {} is {st}; only a queued or running job is cancelled", short(&r.job))))
                }
            }
        }
        "job-requeue" => {
            let (st, kind, folder) = job_row(db, &r.job)?;
            if st == "running" || st == "queued" {
                crate::bail!("job {} is {st}; re-queue is for a finished, failed or cancelled job", short(&r.job));
            }
            db.execute(
                "UPDATE encoder_job_clips SET status = 'queued', error = NULL WHERE job_id = ?1",
                &[r.job.as_str().into()],
            )?;
            if kind == "320p" {
                db.execute(
                    "UPDATE clips SET proxy_status = 'pending', updated_at = ?2 WHERE id IN (SELECT clip_id FROM encoder_job_clips WHERE job_id = ?1)",
                    &[r.job.as_str().into(), now.into()],
                )?;
            }
            db.execute(
                "UPDATE encoder_jobs SET status = 'queued', error = NULL, cancel_requested = 0, clips_done = 0, progress = 0, finished_at = NULL WHERE id = ?1",
                &[r.job.as_str().into()],
            )?;
            Ok(format!("{kind} job {} for {folder} re-queued (every clip is encoded again)", short(&r.job)))
        }
        "job-priority" => {
            let (st, kind, folder) = job_row(db, &r.job)?;
            if st != "queued" && st != "running" {
                crate::bail!("job {} is {st}; priority only matters for a waiting job", short(&r.job));
            }
            let p = r.priority.ok_or_else(|| Error::new("job-priority needs a priority".into()))?;
            if !(-9..=9).contains(&p) {
                crate::bail!("priority {p} must be between -9 and 9 (0 is normal)");
            }
            db.execute("UPDATE encoder_jobs SET priority = ?2 WHERE id = ?1", &[r.job.as_str().into(), p.into()])?;
            Ok(format!("{kind} job {} for {folder}: priority {p}", short(&r.job)))
        }
        "job-new" => {
            let mag = db
                .query_one(
                    "SELECT m.id, m.folder, m.status, p.kind, p.name FROM mags m LEFT JOIN projects p ON p.id = m.project_id WHERE m.id = ?1 OR m.folder = ?1",
                    &[r.mag.as_str().into()],
                )?
                .ok_or_else(|| Error::new(format!("no mag {}", r.mag)))?;
            let (mag_id, folder) = (mag[0].s(), mag[1].s());
            if mag[2].s() != "online" {
                crate::bail!("mag {folder} is {}; ad-hoc jobs are for online mags", mag[2].s());
            }
            // Hardware test 2026-12-03: temp-project mags are not offered (as for 320p jobs).
            if mag[3].s() != "real" {
                crate::bail!("mag {folder} is in the temp project {}; ad-hoc jobs are for mags of real projects (merge or approve the temp first)", mag[4].s());
            }
            let profiles = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
            let p = profiles
                .iter()
                .find(|e| e.id == r.profile)
                .ok_or_else(|| Error::new(format!("no valid encoder profile {:?}", r.profile)))?;
            let clips: Vec<(String, String)> = db
                .query(
                    "SELECT id, relative_path FROM clips WHERE mag_id = ?1 ORDER BY relative_path",
                    &[mag_id.as_str().into()],
                )?
                .into_iter()
                .map(|c| (c[0].s(), c[1].s()))
                .collect();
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
            let id = crate::util::uuid_v4()?;
            db.execute(
                "INSERT INTO encoder_jobs(id, type, mag_id, profile_id, priority, status, clips_total, output_root, requested_by, created_at)
                 VALUES (?1, 'custom', ?2, ?3, ?4, 'queued', ?5, ?6, ?7, ?8)",
                &[
                    id.as_str().into(),
                    mag_id.as_str().into(),
                    p.id.as_str().into(),
                    r.priority.unwrap_or(0).into(),
                    (chosen.len() as i64).into(),
                    format!("custom_encode/{folder}/{}", p.id).into(),
                    by.into(),
                    now.into(),
                ],
            )?;
            for c in &chosen {
                db.execute(
                    "INSERT INTO encoder_job_clips(job_id, clip_id, status) VALUES (?1, ?2, 'queued')",
                    &[id.as_str().into(), c.as_str().into()],
                )?;
            }
            Ok(format!(
                "custom job {} for {folder} queued: {} clip(s), profile {}, to custom_encode/{folder}/{}/ (not a proxy)",
                short(&id),
                chosen.len(),
                p.id,
                p.id
            ))
        }
        a => Err(Error::new(format!("unknown encoder action {a:?}"))),
    }
}

crate::text_enum! {
    /// `encoder_jobs.status`.
    pub enum JobStatus {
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
    pub enum JobType {
        P320 = "320p",
        Hq = "hq",
        Custom = "custom",
    }
}

crate::text_enum! {
    /// Encoder requests applied by serve (admin only); [`ACTIONS`] lists the same names.
    pub enum EncoderAction {
        Open = "encoder-open",
        Pause = "encoder-pause",
        Resume = "encoder-resume",
        Retry = "job-retry",
        Cancel = "job-cancel",
        Requeue = "job-requeue",
        Priority = "job-priority",
        New = "job-new",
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
        let log = Log::new(&dir.join("logs"));
        db.exec("CREATE TABLE encoder_jobs(id TEXT, status TEXT);").unwrap();
        record(&db, &log, "job 1a2b3c4d done", "UPDATE encoder_jobs SET status = 'done' WHERE id = ?1", &["x".into()]);
        assert!(!dir.join("logs").exists(), "a write that works logs nothing");
        record(&db, &log, "job 1a2b3c4d done", "UPDATE encoder_jobz SET status = 'done' WHERE id = ?1", &["x".into()]);
        let text: String = std::fs::read_dir(dir.join("logs"))
            .unwrap()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap())
            .collect();
        assert!(text.contains("  ERROR  encoder   could not record job 1a2b3c4d done: "), "{text}");
        assert!(text.contains("encoder_jobz"), "the database's own reason is kept: {text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn encoder_action_names_match_the_action_list() {
        let names: Vec<&str> = EncoderAction::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(names, ACTIONS);
    }
    use crate::profiles::parse_encoder;

    fn prof(name: &str) -> EncoderProfile {
        let text = match name {
            "default-320p" => include_str!("../share/encoders/default-320p.enc"),
            "default-320p-gpu" => include_str!("../share/encoders/default-320p-gpu.enc"),
            _ => include_str!("../share/encoders/hevc-hq.enc"),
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
}
