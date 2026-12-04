//! Ingest building blocks and the server-side (Phase 0) manual-path ingest.
//!
//! Server ingest (PLAN.md "Ingest flow"):
//! 1. Probe the source: walk every file (no junk filter), pair sidecars, ffprobe media, guess camera
//!    and shoot day.
//! 2. Operator confirms camera, format, gamma, gamut, shoot day, project (flags or prompt).
//! 3. Hash at ingest: SHA-256 (and C4 for the ASC MHL) of every file, in the first read
//!    of the card (PLAN.md "Hashing").
//! 4. Copy with rsync into `incoming/<YYYYMMDD>_<uuid>/` (same filesystem as `mags/`,
//!    never /tmp).
//! 5. Verify every copied file against the stored SHA-256; any mismatch is an integrity
//!    error and nothing is committed.
//! 6. Write `magcard.txt` (header + manifest + empty logging section) and ASC MHL.
//! 7. One database transaction: project (if new), mag, clips, files, 320p encoder job.
//!    The folder is renamed into `mags/` inside that transaction and the transaction is
//!    committed only after the rename succeeded.
//!
//! From the confirmation on, every failure (including Ctrl+C / SIGTERM) removes the staging
//! folder, its `.files` list and its `.lock` file and is logged as ERROR. The `.lock` file is
//! held (flock) for the whole ingest so that a second ingest can tell a live staging folder
//! from one left by a killed ingest.
//!
//! The same blocks are used by client ingest (`client_ingest.rs`, Phase 1) and by the
//! server commit of client uploads (`serve.rs`).

use crate::cardinfo::{self, Check, Requirements, Summary};
use crate::catalog::{card_from_record, MagRecord};
use crate::config::{self, Config};
use crate::db::{self, Db};
use crate::error::{Context, Error, Result};
use crate::hash;
use crate::interrupt;
use crate::log::{Level, Log};
use crate::magcard::{self, ManifestRow};
use crate::mhl;
use crate::probe::{self, Clip, Probe, Role};
use crate::profiles::{self, CameraProfile, EncoderProfile};
use crate::textfile::{atomic_write, check_card_field, sync_dir};
use crate::time;
use crate::util::{self, esc, human, Progress};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Default, Clone)]
pub struct Args {
    pub source: PathBuf,
    pub project: Option<String>,
    pub project_id: Option<String>,
    pub camera: Option<String>,
    pub format: Option<String>,
    pub gamma: Option<String>,
    pub gamut: Option<String>,
    pub shoot_date: Option<String>,
    pub notes: Option<String>,
    /// `--model`: the camera model as the operator names it; replaces the model hint read
    /// from the card (and is used for the camera guess like one).
    pub model: Option<String>,
    pub yes: bool,
    /// `--require-fps / --require-resolution / --require-gop`: requirements of a NEW
    /// project (PLAN.md "Project requirements warning"; set at project creation).
    pub requirements: Option<Requirements>,
    /// `--mixed-ok`: the operator accepts a card whose clips name more than one camera.
    pub mixed_ok: bool,
    /// `--force`: ingest a card this client already dumped again (a new mag).
    pub force: bool,
}

/// The project kind (owned by the projects store; named here as before).
pub use crate::projects::store::Kind;

#[derive(Debug, Clone)]
pub enum ProjectChoice {
    Existing {
        id: String,
        name: String,
        status: String,
        kind: Kind,
    },
    /// A temp project the server does not have yet: created with this mag (server ingest),
    /// or on commit of the client's upload (from the magcard's project keys).
    New {
        id: String,
        name: String,
        /// Requirements chosen at creation (FPS required).
        req: Requirements,
        notes: String,
    },
}

impl ProjectChoice {
    pub fn id(&self) -> &str {
        match self {
            ProjectChoice::Existing { id, .. } | ProjectChoice::New { id, .. } => id,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            ProjectChoice::Existing { name, .. } | ProjectChoice::New { name, .. } => name,
        }
    }
    pub fn status(&self) -> &str {
        match self {
            ProjectChoice::Existing { status, .. } => status,
            ProjectChoice::New { .. } => "open",
        }
    }
    pub fn kind(&self) -> Kind {
        match self {
            ProjectChoice::Existing { kind, .. } => *kind,
            ProjectChoice::New { .. } => Kind::Temp,
        }
    }
    pub fn summary_line(&self) -> String {
        match self {
            ProjectChoice::Existing { name, id, kind: Kind::Real, .. } => format!("{name} [{id}]"),
            ProjectChoice::Existing { name, id, kind: Kind::Temp, .. } => {
                format!("{name} (T) [{id}]  temp project: not encoded until a producer assigns it")
            }
            ProjectChoice::New { name, req, .. } => format!(
                "{name} (T)  NEW temp project (requires {}); not encoded until a producer assigns it",
                req.display()
            ),
        }
    }
}

pub struct Hashed {
    pub sha256: String,
    pub c4: String,
}

/// What the operator confirmed (or what was guessed and accepted).
pub struct Details {
    pub cam: CameraProfile,
    pub file_format: String,
    pub gamma: String,
    pub gamut: String,
    pub shoot_date: String,
    pub shoot_src: &'static str,
    pub notes: String,
    pub source_label: String,
    /// Model hint (live-media metadata or --model) with its source, stored on the mag card
    /// as `camera_model_hint`. Not the camera profile; the operator confirms it.
    pub model_hint: Option<String>,
    /// Models named by live media when the card holds clips of more than one camera
    /// (empty otherwise). One mag is one camera: ingest warns and asks.
    pub mixed: Vec<String>,
}

/// Extra mag card header keys written at ingest (kept by reconcile).
#[derive(Debug, Clone, Default)]
pub struct CardExtras {
    /// `camera_model_hint`
    pub model_hint: Option<String>,
    /// `project_requirements`: a new temp project's requirements, so the server creates
    /// the project with them.
    pub project_requirements: Option<String>,
    /// `project_notes`: a new temp project's notes (same reason).
    pub project_notes: Option<String>,
    /// `requirements_warning`: what did not meet the project's requirements at ingest.
    pub requirements_warning: Option<String>,
    /// `mixed_cameras`: the operator accepted a card with clips of several cameras.
    pub mixed_cameras: Option<String>,
    /// `reingest_of`: the card was already dumped as this mag; ingested again on purpose.
    pub reingest_of: Option<String>,
}

impl CardExtras {
    pub fn new(d: &Details, project: &ProjectChoice, check: &Check) -> CardExtras {
        CardExtras {
            model_hint: d.model_hint.clone(),
            project_requirements: match project {
                ProjectChoice::New { req, .. } if !req.is_empty() => Some(req.render()),
                _ => None,
            },
            project_notes: match project {
                ProjectChoice::New { notes, .. } if !notes.is_empty() => Some(notes.clone()),
                _ => None,
            },
            requirements_warning: (!check.ok()).then(|| check.line().replace('|', "/")),
            mixed_cameras: (!d.mixed.is_empty()).then(|| d.mixed.join(", ").replace('|', "/")),
            reingest_of: None,
        }
    }
}

/// One file of a new mag as it goes into the manifest, the database and the MHL.
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub rel: String,
    pub size: u64,
    pub mtime: i64,
    pub sha256: String,
    pub role: Role,
    pub clip: Option<usize>,
}

pub struct Outcome {
    pub folder: String,
    pub mag_dir: PathBuf,
    pub files: usize,
    pub clips: usize,
    pub bytes: u64,
    /// A 320p job was queued (real project with clips).
    pub proxy_queued: bool,
}

// ---- building blocks -----------------------------------------------------------------

pub fn require_tool(name: &str, args: &[&str], why: &str) -> Result<()> {
    match Command::new(name).args(args).output() {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err(Error::new(format!("`{name}` not found or not working: {why}"))),
    }
}

/// Canonical source directory. Refuses sources that overlap a Magvault root and folders
/// that already are Magvault mags (they hold `magcard.txt` / `ascmhl/`).
pub fn check_source(source: &Path, roots: &[&Path]) -> Result<PathBuf> {
    let src = std::fs::canonicalize(source).ctx(format!("source {}", esc(&source.display().to_string())))?;
    if !src.is_dir() {
        crate::bail!("source {} is not a directory", esc(&src.display().to_string()));
    }
    for root in roots {
        if let Ok(r) = std::fs::canonicalize(root) {
            if src.starts_with(&r) || r.starts_with(&src) {
                crate::bail!(
                    "source {} overlaps the Magvault root {}; ingest from a card or a separate folder",
                    esc(&src.display().to_string()),
                    r.display()
                );
            }
        }
    }
    if src.join(magcard::FILE_NAME).exists() || src.join(mhl::DIR).is_dir() {
        crate::bail!(
            "source {} already contains {} or {}/ — it looks like a Magvault mag folder, not a card. \
             Mags on a field backup set are sent to the server with `magvault sync`.",
            esc(&src.display().to_string()),
            magcard::FILE_NAME,
            mhl::DIR
        );
    }
    if src.join(crate::fieldset::FILE).exists() {
        crate::bail!("source {} is a Magvault field backup drive, not a card", esc(&src.display().to_string()));
    }
    Ok(src)
}

pub fn load_cameras_logged(dir: &Path, log: &Log) -> Vec<CameraProfile> {
    let cams = profiles::load_cameras(dir);
    for (p, e) in &cams.invalid {
        crate::say!("warning: camera profile {} ignored: {e}", p.display());
        log.warn("ingest", &format!("camera profile {} ignored: {e}", p.display()));
    }
    cams.profiles
}

pub fn probe_source(src: &Path) -> Result<Probe> {
    crate::say!("probing {} …", esc(&src.display().to_string()));
    let use_ffprobe = probe::ffprobe_available();
    if !use_ffprobe {
        crate::say!("WARNING: {}", probe::FFPROBE_MISSING);
    }
    let probe = probe::probe(src, use_ffprobe)?;
    if probe.files.is_empty() {
        crate::bail!("nothing to ingest: {} contains no files", esc(&src.display().to_string()));
    }
    for c in &probe.clips {
        if let Some(e) = &c.info.probe_error {
            crate::say!("warning: ffprobe could not read {}: {}", esc(&probe.files[c.file].rel), esc(e));
        }
    }
    Ok(probe)
}

/// Camera, format, gamma, gamut, shoot day and notes: from flags, else guessed; values
/// only from the camera profile (PLAN.md "Camera profiles").
pub fn choose_details(a: &Args, probe: &Probe, cams: &[CameraProfile], src: &Path) -> Result<Details> {
    let card_hints = crate::camera_meta::read(probe);
    let mixed: Vec<String> =
        if card_hints.len() > 1 { card_hints.iter().map(|h| h.model.clone()).collect() } else { Vec::new() };
    let hints = match &a.model {
        Some(m) => {
            vec![crate::camera_meta::Hint { model: crate::camera_meta::normalise(m), source: "given by the operator" }]
        }
        None => card_hints,
    };
    let model_hint = crate::camera_meta::describe(&hints).map(|h| h.replace('|', "/"));
    if let Some(h) = &model_hint {
        check_card_field("model hint", h)?;
    }
    let cam = choose_camera(a, probe, cams, &hints)?.clone();
    let pick = |what: &str, given: &Option<String>, list: &[String], default: &str| -> Result<String> {
        let v = given.clone().unwrap_or_else(|| default.to_string());
        if !list.contains(&v) {
            crate::bail!(
                "{what} {v:?} is not offered by camera profile {} (choose one of: {})",
                cam.id,
                list.join(", ")
            );
        }
        Ok(v)
    };
    let file_format = pick("format", &a.format, &cam.file_formats, &cam.default_format)?;
    let gamma = pick("gamma", &a.gamma, &cam.gamma, &cam.default_gamma)?;
    let gamut = pick("gamut", &a.gamut, &cam.gamut, &cam.default_gamut)?;
    let (shoot_date, shoot_src) = match &a.shoot_date {
        Some(d) => {
            if time::parse_date(d).is_none() {
                crate::bail!("--shoot-date {d:?} must be a real date in the form YYYY-MM-DD");
            }
            (d.clone(), "given")
        }
        None => probe::guess_shoot_day(probe)
            .ok_or_else(|| Error::new("cannot guess the shoot day; pass --shoot-date YYYY-MM-DD".into()))?,
    };
    let notes = a.notes.clone().unwrap_or_default();
    check_card_field("--notes", &notes)?;
    let source_label = src.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    check_card_field("source folder name", &source_label)?;
    Ok(Details { cam, file_format, gamma, gamut, shoot_date, shoot_src, notes, source_label, model_hint, mixed })
}

/// One mag is one camera (PLAN.md "Mag rules"). A card whose live media names more than
/// one camera is never ingested silently: the operator is warned and asked; `--yes`
/// refuses unless `--mixed-ok` is given.
pub fn confirm_mixed(a: &Args, d: &Details) -> Result<()> {
    if d.mixed.is_empty() {
        return Ok(());
    }
    let msg = format!(
        "this card holds clips from more than one camera ({}); one mag is one camera, and the whole card would become one mag labelled {}",
        d.mixed.join(", "),
        d.cam.name
    );
    if a.mixed_ok {
        crate::say!("WARNING: {msg} (accepted with --mixed-ok)");
        return Ok(());
    }
    if a.yes {
        crate::bail!(
            "{msg}. Nothing copied. Split the card by camera, or pass --mixed-ok to ingest it as one mag anyway."
        );
    }
    crate::say!("WARNING: {msg}.");
    if !util::confirm("Ingest the whole card as one mag anyway?")? {
        crate::bail!("cancelled (mixed cameras); nothing was written");
    }
    Ok(())
}

/// The project's requirements and how the card compares (PLAN.md "Project requirements
/// warning"). Not a hard stop.
pub fn check_requirements(req: &Requirements, probe: &Probe) -> (Summary, Check) {
    let s = cardinfo::summarize(probe);
    let c = req.check(&s);
    (s, c)
}

/// Summary lines for the confirmation: the card's frame rate / resolution / GOP and, when
/// the project has requirements, the result.
pub fn requirement_lines(req: &Requirements, s: &Summary, c: &Check) -> Vec<String> {
    let mut v = vec![format!("card        {} · {} · {}", s.fps_label(), s.res_label(), s.gop_label())];
    if !req.is_empty() {
        v.push(format!("requires    {}", req.display()));
        if c.ok() {
            v.push("            card meets the project requirements".to_string());
        } else {
            v.push(format!(
                "WARNING     {} ({}). Not a hard stop; logged to the project.",
                cardinfo::WARNING,
                c.line()
            ));
        }
        if !c.unchecked.is_empty() {
            v.push(format!("            not checked: {}", c.unchecked.join(", ")));
        }
    }
    v
}

/// The mismatch in the project log (database) and the daily log (server side).
pub fn log_to_project(db: &Db, log: &Log, project: &ProjectChoice, mag_id: &str, folder: &str, line: &str) {
    let msg = format!("{} Mag {folder}: {line}", cardinfo::WARNING);
    let now = time::iso_utc(time::now_secs());
    if let Err(e) = crate::projects::store::add_log(db, project.id(), Some(mag_id), Level::Warn, &msg, &now) {
        log.error(
            "project",
            &format!("project {}: could not write to the project log: {}", project.name(), e.msg()),
            &[],
        );
    }
    log.warn("project", &format!("project {}: {msg}", project.name()));
}

/// The confirmation summary (stderr). `extra` lines go after the project line.
pub fn print_summary(src: &Path, probe: &Probe, a: &Args, d: &Details, project: &ProjectChoice, extra: &[String]) {
    let media_count = probe.clips.len();
    let sidecars = probe.files.iter().filter(|f| f.role == Role::Sidecar).count();
    crate::say!();
    crate::say!("  source      {}", esc(&src.display().to_string()));
    crate::say!(
        "  files       {} ({} clips, {} sidecars, {} other) · {}",
        probe.files.len(),
        media_count,
        sidecars,
        probe.files.len() - media_count - sidecars,
        human(probe.total_bytes)
    );
    let guessed = |given: bool| if given { "" } else { "  (guessed)" };
    crate::say!("  camera      {} [{}]{}", d.cam.name, d.cam.id, guessed(a.camera.is_some()));
    if let Some(h) = &d.model_hint {
        crate::say!("  model hint  {h}  — confirm, or pass --model <name>");
    }
    crate::say!("  format      {}{}", d.file_format, guessed(a.format.is_some()));
    crate::say!("  gamma       {}{}", d.gamma, guessed(a.gamma.is_some()));
    crate::say!("  gamut       {}{}", d.gamut, guessed(a.gamut.is_some()));
    crate::say!(
        "  shoot day   {}{}",
        d.shoot_date,
        if d.shoot_src == "given" { String::new() } else { format!("  (guessed: {})", d.shoot_src) }
    );
    crate::say!("  project     {}", project.summary_line());
    if !d.notes.is_empty() {
        crate::say!("  notes       {}", d.notes);
    }
    for l in extra {
        crate::say!("  {l}");
    }
    crate::say!();
}

/// First read of the card: SHA-256 (and C4) of every file (PLAN.md "Hashing").
pub fn hash_source(probe: &Probe) -> Result<Vec<Hashed>> {
    crate::log::dbg(
        "hash",
        &format!("start SHA-256 + C4 of {} file(s), {}", probe.files.len(), human(probe.total_bytes)),
    );
    let mut prog = Progress::new("hashing ", probe.total_bytes);
    let mut hashes: Vec<Hashed> = Vec::with_capacity(probe.files.len());
    for f in &probe.files {
        let h = hash::hash_file(&f.abs, true, &mut |n| {
            prog.add(n);
            !interrupt::requested()
        });
        interrupt::check()?;
        let h = h.ctx(format!("cannot read {}", esc(&f.rel)))?;
        if h.bytes != f.size {
            crate::bail!(
                "integrity error: {} changed size while it was being read ({} → {} bytes); is the card still being written?",
                esc(&f.rel),
                f.size,
                h.bytes
            );
        }
        hashes.push(Hashed { sha256: h.sha256, c4: h.c4.unwrap_or_default() });
    }
    prog.finish();
    crate::log::dbg("hash", &format!("end {} file(s) hashed", hashes.len()));
    Ok(hashes)
}

/// Free space on the filesystem of `dir`: `bytes` plus 1 % plus `extra`.
pub fn check_space(dir: &Path, bytes: u64, extra: u64) -> Result<()> {
    let need = bytes + bytes / 100 + extra;
    let avail = util::free_bytes(dir)?;
    if avail < need {
        crate::bail!(
            "not enough space in {}: need {} (card {} + margin), {} free",
            dir.display(),
            human(need),
            human(bytes),
            human(avail)
        );
    }
    Ok(())
}

pub fn file_entries(probe: &Probe, hashes: &[Hashed]) -> Vec<FileEntry> {
    probe
        .files
        .iter()
        .zip(hashes)
        .map(|(f, h)| FileEntry {
            rel: f.rel.clone(),
            size: f.size,
            mtime: f.mtime,
            sha256: h.sha256.clone(),
            role: f.role,
            clip: f.clip,
        })
        .collect()
}

pub fn new_folder_name(shoot_date: &str) -> Result<(String, String)> {
    let mag_uuid = util::uuid_v4()?;
    Ok((format!("{}_{}", shoot_date.replace('-', ""), mag_uuid), mag_uuid))
}

/// Mag folder name: `YYYYMMDD_<full lowercase uuid>`.
pub fn is_mag_folder(name: &str) -> bool {
    crate::shared::rules::is_mag_folder(name)
}

pub fn build_record(
    folder: &str,
    mag_uuid: &str,
    project: &ProjectChoice,
    d: &Details,
    entries: &[FileEntry],
) -> MagRecord {
    let now_iso = time::iso_utc(time::now_secs());
    MagRecord {
        mag_uuid: mag_uuid.into(),
        folder: folder.into(),
        project_uuid: project.id().into(),
        project_name: project.name().into(),
        project_status: project.status().into(),
        project_kind: project.kind().as_str().into(),
        shoot_date: d.shoot_date.clone(),
        camera_profile_id: Some(d.cam.id.clone()),
        file_format: d.file_format.clone(),
        gamma: d.gamma.clone(),
        gamut: d.gamut.clone(),
        source_label: d.source_label.clone(),
        ingested_by: util::identity(),
        ingested_at: now_iso.clone(),
        updated_at: now_iso,
        notes: d.notes.clone(),
        status: "online".into(),
        manifest: entries
            .iter()
            .map(|e| ManifestRow {
                rel: e.rel.clone(),
                size: e.size,
                sha256: e.sha256.clone(),
                mtime: time::iso_utc(e.mtime),
            })
            .collect(),
        logging: Vec::new(),
    }
}

/// Copy `rels` from `src_root` into `dest` with rsync (PLAN.md "Copy method"). Stops on
/// Ctrl+C / SIGTERM (a SIGTERM to Magvault alone is passed on to rsync).
pub fn rsync_copy(src_root: &Path, rels: &[&str], dest: &Path, list_file: &Path) -> Result<()> {
    rsync_to(src_root, rels, &dest.as_os_str().to_string_lossy(), list_file, &[])
}

/// rsync into a local directory or a remote `host:path` destination (`extra` = e.g.
/// `-e ssh …`). The file list is written to `list_file` and NUL-separated.
pub fn rsync_to(src_root: &Path, rels: &[&str], dest: &str, list_file: &Path, extra: &[String]) -> Result<()> {
    let mut list = Vec::new();
    for r in rels {
        list.extend_from_slice(r.as_bytes());
        list.push(0);
    }
    std::fs::write(list_file, &list).ctx(format!("cannot write {}", list_file.display()))?;
    let mut src_arg = src_root.as_os_str().to_owned();
    src_arg.push("/");
    let dst_arg = if dest.ends_with('/') { dest.to_string() } else { format!("{dest}/") };
    crate::say!("copying with rsync → {}", esc(&dst_arg));
    let label = if extra.is_empty() { "copying" } else { "uploading" };
    let started = std::time::Instant::now();
    crate::log::dbg("rsync", &format!("start {label} {} file(s) → {}", rels.len(), esc(&dst_arg)));
    let mut child = Command::new("rsync")
        .arg("-t")
        .arg("--no-links")
        .arg("--no-devices")
        .arg("--no-specials")
        .arg("--from0")
        .arg(format!("--files-from={}", list_file.display()))
        .arg("--info=progress2")
        .arg("--outbuf=L")
        .args(extra)
        .arg(&src_arg)
        .arg(&dst_arg)
        .env("LC_ALL", "C")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ctx("cannot start rsync")?;
    // rsync's progress (stdout) and messages (stderr) are passed on as they come: to the
    // terminal on the command line, as progress and lines in the TUI.
    let out_thread = child.stdout.take().map(|o| std::thread::spawn(move || relay_rsync_progress(o, label)));
    let err_thread = child.stderr.take().map(|e| {
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(e).lines().map_while(|l| l.ok()) {
                crate::say!("rsync: {line}");
            }
        })
    });
    // Ctrl+C reaches rsync directly (same process group). A SIGTERM sent to Magvault
    // alone does not, so rsync is stopped here when a signal has been recorded.
    let status = loop {
        if let Some(st) = child.try_wait().ctx("waiting for rsync")? {
            break st;
        }
        if interrupt::requested() {
            interrupt::stop_child(&mut child);
            crate::log::dbg("rsync", "stopped by an interrupt");
            return Err(interrupt::error());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    for t in [out_thread, err_thread].into_iter().flatten() {
        // A reader thread that panicked only loses the tool's output, not its exit status.
        let _ = t.join();
    }
    crate::log::dbg(
        "rsync",
        &format!("end {label} → {} ({status}, {:.1} s)", esc(&dst_arg), started.elapsed().as_secs_f64()),
    );
    interrupt::check()?;
    if !status.success() {
        crate::bail!(
            "rsync failed ({}); nothing committed",
            status.code().map_or("killed".into(), |c| format!("exit {c}"))
        );
    }
    Ok(())
}

/// Pass rsync `--info=progress2` output on: raw to stdout on the command line; as progress
/// (bytes, and the total worked out from the percentage) into the TUI.
fn relay_rsync_progress(mut o: std::process::ChildStdout, label: &'static str) {
    use std::io::{Read, Write};
    let mut buf = [0u8; 4096];
    let mut pending = String::new();
    while let Ok(n) = o.read(&mut buf) {
        if n == 0 {
            break;
        }
        if !crate::out::active() {
            let mut so = std::io::stdout();
            // Progress echo to the terminal; a closed stdout must not stop the copy.
            let _ = so.write_all(&buf[..n]);
            // Progress echo to the terminal; a closed stdout must not stop the copy.
            let _ = so.flush();
            continue;
        }
        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
        while let Some(i) = pending.find(['\r', '\n']) {
            let chunk: String = pending.drain(..=i).collect();
            if let Some((done, total)) = parse_progress2(&chunk) {
                crate::out::send(crate::out::Msg::Progress { label: label.into(), done, total });
            }
        }
    }
}

/// `   1,234,567  45%   12.34MB/s    0:00:05 (xfr#3, to-chk=2/10)` → (bytes, total).
///
/// ```text
/// parse_progress2("     1,000,000  50%  1.00MB/s  0:00:01") == Some((1_000_000, 2_000_000))
/// ```
pub fn parse_progress2(line: &str) -> Option<(u64, u64)> {
    let mut it = line.split_whitespace();
    let bytes: u64 = it.next()?.replace(',', "").parse().ok()?;
    let pct: u64 = it.next()?.strip_suffix('%')?.parse().ok()?;
    let total = if pct == 0 { bytes.max(1) * 100 } else { bytes * 100 / pct.min(100) };
    Some((bytes, total.max(bytes)))
}

fn internal(rel: &str) -> bool {
    rel == magcard::FILE_NAME
        || rel == mhl::DIR
        || rel.starts_with(&format!("{}/", mhl::DIR))
        || rel.starts_with(".magvault/")
}

/// Every later copy is verified against the hashes stored at ingest (PLAN.md "Hashing"):
/// exactly the expected files (Magvault's own `magcard.txt`, `ascmhl/`, `.magvault/` are
/// allowed alongside), each with the expected size and SHA-256.
pub fn verify_tree(dir: &Path, expected: &[(&str, u64, &str)], label: &str) -> Result<()> {
    crate::log::dbg(
        "verify",
        &format!("start {} {} file(s) in {}", label.trim(), expected.len(), esc(&dir.display().to_string())),
    );
    let r = verify_tree_inner(dir, expected, label);
    crate::log::dbg(
        "verify",
        &format!(
            "end {} {}: {}",
            label.trim(),
            esc(&dir.display().to_string()),
            if r.is_ok() { "ok" } else { "MISMATCH" }
        ),
    );
    r
}

fn verify_tree_inner(dir: &Path, expected: &[(&str, u64, &str)], label: &str) -> Result<()> {
    let copied = probe::walk(dir).ctx("cannot list the copied files")?;
    let copied: Vec<_> = copied.into_iter().filter(|f| !internal(&f.rel)).collect();
    let want: BTreeMap<&str, (u64, &str)> = expected.iter().map(|(r, s, h)| (*r, (*s, *h))).collect();
    let got: BTreeSet<&str> = copied.iter().map(|f| f.rel.as_str()).collect();
    let mut problems = Vec::new();
    for rel in want.keys().filter(|r| !got.contains(*r)) {
        problems.push(format!("missing after copy: {}", esc(rel)));
    }
    for rel in got.iter().filter(|r| !want.contains_key(*r)) {
        problems.push(format!("unexpected file after copy: {}", esc(rel)));
    }
    let total: u64 = expected.iter().map(|e| e.1).sum();
    let mut prog = Progress::new(label, total);
    for f in &copied {
        let Some(&(size, sha)) = want.get(f.rel.as_str()) else {
            continue;
        };
        if f.size != size {
            problems.push(format!("size differs: {} ({} vs {} bytes)", esc(&f.rel), f.size, size));
            continue;
        }
        let h = hash::hash_file(&f.abs, false, &mut |n| {
            prog.add(n);
            !interrupt::requested()
        });
        interrupt::check()?;
        let h = h.ctx(format!("cannot read copied {}", esc(&f.rel)))?;
        if h.sha256 != sha {
            problems.push(format!("SHA-256 mismatch: {} (expected {}, copy {})", esc(&f.rel), sha, h.sha256));
        }
    }
    prog.finish();
    if !problems.is_empty() {
        crate::bail!(
            "integrity error: the copy does not match the stored SHA-256; nothing committed\n  {}",
            problems.join("\n  ")
        );
    }
    Ok(())
}

pub fn expected_of(entries: &[FileEntry]) -> Vec<(&str, u64, &str)> {
    entries.iter().map(|e| (e.rel.as_str(), e.size, e.sha256.as_str())).collect()
}

/// Write `magcard.txt` and the ASC MHL into `dir`.
pub fn write_cards(
    dir: &Path,
    rec: &MagRecord,
    camera_model: &str,
    extras: &CardExtras,
    entries: &[FileEntry],
    c4s: &[String],
) -> Result<()> {
    let mut card = card_from_record(rec, Some(camera_model));
    // Extra header keys (kept by reconcile); the database has no columns for them.
    for (k, v) in [
        ("camera_model_hint", &extras.model_hint),
        ("mixed_cameras", &extras.mixed_cameras),
        ("project_requirements", &extras.project_requirements),
        ("project_notes", &extras.project_notes),
        ("requirements_warning", &extras.requirements_warning),
        ("reingest_of", &extras.reingest_of),
    ] {
        if let Some(v) = v {
            card.set(k, v.as_str());
        }
    }
    atomic_write(&dir.join(magcard::FILE_NAME), card.render()?.as_bytes())?;
    let mhl_entries: Vec<mhl::Entry> =
        entries.iter().zip(c4s).map(|(e, c4)| mhl::Entry { rel: &e.rel, size: e.size, mtime: e.mtime, c4 }).collect();
    let now = time::now_secs();
    mhl::write_initial(dir, &rec.folder, &mhl_entries, now, now, &util::hostname())?;
    Ok(())
}

/// One database transaction for a new mag: project (if new: a temp project), mag, clips,
/// files, and a queued 320p job when the project is real (PLAN.md "Phase 2 decisions": temp
/// mags are not encoded; the job is created when a producer assigns the mag). `staging` is renamed to `final_dir` inside the transaction; the transaction is
/// committed only after the rename succeeded, and the rename is undone if the commit fails.
#[allow(clippy::too_many_arguments)]
#[expect(
    clippy::too_many_lines,
    clippy::unwrap_used,
    reason = "rework: wave 5, split it (rulebook §18); invariant `expect` or an error (rulebook §4)"
)]
pub fn commit_db(
    db: &Db,
    rec: &MagRecord,
    entries: &[FileEntry],
    clips: &[Clip],
    proxy_profile: &str,
    project: &ProjectChoice,
    staging: &Path,
    final_dir: &Path,
) -> Result<bool> {
    let total: u64 = entries.iter().map(|e| e.size).sum();
    // The folder is published (renamed into mags/) as the transaction's last step; if the
    // COMMIT then fails, Db::transaction rolls back and the folder is taken back out.
    let published = std::cell::Cell::new(false);
    let res = db.transaction(|db| -> Result<bool> {
        let seq = db.next_seq()?;
        let now_iso = rec.ingested_at.as_str();
        if let ProjectChoice::New { id, name, req, notes } = project {
            use crate::projects::store;
            let p = store::NewProject {
                id,
                name,
                kind: Kind::Temp,
                notes,
                requirements: req,
                seq,
                now: now_iso,
                approved_by: None,
            };
            store::create(db, &p)?;
            let msg = format!("Temp project created with mag {} (by {})", rec.folder, rec.ingested_by);
            store::add_log(db, id, Some(&rec.mag_uuid), Level::Info, &msg, now_iso)?;
        }
        use crate::mag::store as mags;
        mags::insert(
            db,
            &mags::NewMag {
                id: &rec.mag_uuid,
                project_id: &rec.project_uuid,
                folder: &rec.folder,
                shoot_date: &rec.shoot_date,
                camera_profile_id: rec.camera_profile_id.as_deref(),
                file_format: &rec.file_format,
                gamma: &rec.gamma,
                gamut: &rec.gamut,
                size_bytes: total,
                file_count: entries.len() as i64,
                source_label: &rec.source_label,
                ingested_by: &rec.ingested_by,
                now: now_iso,
                notes: &rec.notes,
                seq,
            },
        )?;
        let queue_proxy = !clips.is_empty() && project.kind() == Kind::Real;
        let mut clip_ids = Vec::with_capacity(clips.len());
        for c in clips {
            let f = &entries[c.file];
            let id = util::uuid_v4()?;
            let name = Path::new(&f.rel).file_name().unwrap().to_string_lossy().into_owned();
            mags::insert_clip(
                db,
                &mags::NewClip {
                    id: &id,
                    mag_id: &rec.mag_uuid,
                    relative_path: &f.rel,
                    original_filename: &name,
                    size: f.size,
                    checksum: &f.sha256,
                    duration_ms: c.info.duration_ms,
                    fps: c.info.fps.as_deref(),
                    width: c.info.width,
                    height: c.info.height,
                    audio_streams: c.info.audio_streams,
                    audio_channels: c.info.audio_channels.as_deref(),
                    proxy_status: if queue_proxy { mags::ProxyStatus::Pending } else { mags::ProxyStatus::None },
                    now: now_iso,
                    seq,
                },
            )?;
            clip_ids.push(id);
        }
        for f in entries {
            mags::insert_file(
                db,
                &mags::NewFile {
                    mag_id: &rec.mag_uuid,
                    rel: &f.rel,
                    size: f.size,
                    mtime: &time::iso_utc(f.mtime),
                    sha256: &f.sha256,
                    role: f.role,
                    clip_id: f.clip.map(|i| clip_ids[i].as_str()),
                },
            )?;
        }
        if queue_proxy {
            crate::encoder::queue::create_proxy_job(
                db,
                &rec.mag_uuid,
                &rec.folder,
                proxy_profile,
                &rec.ingested_by,
                now_iso,
                &clip_ids,
            )?;
        }
        // Publish the folder, then commit. If the commit fails, take the folder back out.
        crate::log::dbg(
            "ingest",
            &format!("rename {} → {}", esc(&staging.display().to_string()), esc(&final_dir.display().to_string())),
        );
        std::fs::rename(staging, final_dir).ctx(format!(
            "cannot move {} into {}",
            staging.display(),
            final_dir.display()
        ))?;
        published.set(true);
        Ok(queue_proxy)
    });
    match res {
        Ok(q) => {
            if let Some(parent) = final_dir.parent() {
                sync_dir(parent);
            }
            Ok(q)
        }
        Err(e) => {
            if published.get() {
                // Best effort: the COMMIT failed after the rename; the error below is what
                // the caller reports, and a folder left in mags/ is found by reconcile.
                let _ = std::fs::rename(final_dir, staging);
            }
            Err(e)
        }
    }
}

// ---- server (Phase 0) ingest ------------------------------------------------------------

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
pub fn run(cfg: &Config, a: Args) -> Result<Outcome> {
    let log = Log::new(&cfg.paths.logs);
    require_tool("rsync", &["--version"], "rsync is required for every copy (PLAN.md \"Copy method\")")?;
    config::ensure_roots(&cfg.paths)?;
    config::check_incoming(&cfg.paths)?;
    let db = Db::open(&cfg.paths.db_file())?;
    db::ensure_schema(&db)?;

    let src = check_source(&a.source, &cfg.paths.data_roots())?;
    warn_stale_incoming(&cfg.paths.incoming, &log);

    let cams = load_cameras_logged(&cfg.paths.cameras, &log);
    let encs = profiles::load_encoders(&cfg.paths.encoders);
    for (p, e) in &encs.invalid {
        crate::say!("warning: encoder profile {} ignored: {e}", p.display());
    }
    let proxy_profile = resolve_320p_profile(cfg, &encs.profiles)?;

    let probe = probe_source(&src)?;
    if !probe::ffprobe_available() {
        log.warn("ingest", probe::FFPROBE_MISSING);
    }
    let d = choose_details(&a, &probe, &cams, &src)?;
    let project = choose_project(&db, &a)?;
    let req = project_requirements(&db, &project)?;
    let (summary, check) = check_requirements(&req, &probe);
    let mut extra = requirement_lines(&req, &summary, &check);
    extra.push(match project.kind() {
        Kind::Real => format!("proxy       320p job queued with profile {}", proxy_profile.id),
        Kind::Temp => {
            "proxy       none: temp project, encoded once a producer assigns it to a real project".to_string()
        }
    });
    extra.push(format!("destination {}/{}_<new uuid>/", cfg.paths.mags.display(), d.shoot_date.replace('-', "")));
    print_summary(&src, &probe, &a, &d, &project, &extra);
    confirm_mixed(&a, &d)?;
    if !a.yes && !util::confirm("Pull (verified copy) with these values?")? {
        crate::bail!("cancelled; nothing was written");
    }
    let extras = CardExtras::new(&d, &project, &check);

    // ---- after confirmation: every failure is cleaned up and logged as ERROR ------------
    interrupt::install();
    let mut staged: Option<Staged> = None;
    let result = (|| -> Result<(String, bool)> {
        let hashes = hash_source(&probe)?;
        check_space(&cfg.paths.incoming, probe.total_bytes, 1 << 30)?;
        interrupt::check()?;
        let (folder, mag_uuid) = new_folder_name(&d.shoot_date)?;
        let final_dir = cfg.paths.mags.join(&folder);
        if final_dir.exists() {
            crate::bail!("{folder} already exists in mags/ (UUID collision?); nothing was written");
        }
        let st = staged.insert(Staged::create(&cfg.paths.incoming, &folder)?);
        std::fs::create_dir(&st.dir).ctx(format!("cannot create {}", st.dir.display()))?;
        let rels: Vec<&str> = probe.files.iter().map(|f| f.rel.as_str()).collect();
        rsync_copy(&probe.root, &rels, &st.dir, &st.list)?;
        let entries = file_entries(&probe, &hashes);
        verify_tree(&st.dir, &expected_of(&entries), "verifying")?;
        interrupt::check()?;
        let rec = build_record(&folder, &mag_uuid, &project, &d, &entries);
        let c4s: Vec<String> = hashes.iter().map(|h| h.c4.clone()).collect();
        write_cards(&st.dir, &rec, &d.cam.name, &extras, &entries, &c4s)?;
        // Last point where a stop signal is honoured. From here the rename into mags/ and the
        // database commit run to the end; a signal arriving now is held off (PLAN.md Threat model).
        interrupt::check()?;
        let queued = commit_db(&db, &rec, &entries, &probe.clips, &proxy_profile.id, &project, &st.dir, &final_dir)?;
        Ok((folder, queued))
    })();
    if let Some(st) = staged {
        st.finish(result.is_ok());
    }
    if let Ok((folder, _)) = &result {
        if !check.ok() {
            crate::say!("WARNING: {} {}; logged to project {}", cardinfo::WARNING, check.line(), project.name());
            log_to_project(&db, &log, &project, &folder[9..], folder, &check.line());
        }
        if !d.mixed.is_empty() {
            log.warn(
                "ingest",
                &format!(
                    "Mag {folder}: card held clips of several cameras ({}); ingested as one mag",
                    d.mixed.join(", ")
                ),
            );
        }
    }
    let media_count = probe.clips.len();
    match result {
        // `proxy_queued`: a 320p job row was inserted in the commit (real project with clips);
        // the encoder log line and the output say so only then.
        Ok((folder, proxy_queued)) => {
            let msg = format!(
                "Mag {folder} ingested ({}) · {} files, {} clips · project {}",
                human(probe.total_bytes),
                probe.files.len(),
                media_count,
                project.name()
            );
            log.write(Level::Info, "ingest", &msg, &[]);
            if proxy_queued {
                log.info(
                    "encoder",
                    &format!(
                        "320p proxy job queued for {folder} ({} clips, profile {})",
                        media_count, proxy_profile.id
                    ),
                );
            }
            if interrupt::requested() {
                crate::say!("note: a stop signal arrived while the mag was being committed; the ingest completed");
            }
            let mag_dir = cfg.paths.mags.join(&folder);
            Ok(Outcome {
                folder,
                mag_dir,
                files: probe.files.len(),
                clips: media_count,
                bytes: probe.total_bytes,
                proxy_queued,
            })
        }
        Err(e) => {
            log_failure(&log, &src, &e);
            Err(e)
        }
    }
}

pub fn log_failure(log: &Log, src: &Path, e: &Error) {
    let context: Vec<String> = e.msg().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    log.error("ingest", &format!("Ingest of {} failed; nothing committed", src.display()), &context);
}

/// One ingest's footprint in an `incoming/` folder: the staging folder, its rsync list and
/// its lock. The lock file is created and flock-ed before the folder exists and held until
/// the end, so `warn_stale_incoming` never reports a folder whose ingest is still running.
pub struct Staged {
    pub dir: PathBuf,
    pub list: PathBuf,
    lock_path: PathBuf,
    lock: File,
}

impl Staged {
    pub fn create(incoming: &Path, folder: &str) -> Result<Staged> {
        std::fs::create_dir_all(incoming).ctx(format!("cannot create {}", incoming.display()))?;
        let dir = incoming.join(folder);
        let list = incoming.join(format!(".{folder}.files"));
        let lock_path = incoming.join(format!(".{folder}.lock"));
        if dir.exists() || list.exists() || lock_path.exists() {
            crate::bail!("{folder} already exists in incoming/ (UUID collision?); nothing was written");
        }
        let lock = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
            .ctx(format!("cannot create {}", lock_path.display()))?;
        lock.lock().ctx(format!("cannot lock {}", lock_path.display()))?;
        Ok(Staged { dir, list, lock_path, lock })
    }

    /// Remove what is left in `incoming/`. On success the folder has already been renamed
    /// out; on failure it is deleted. The lock file goes last.
    pub fn finish(self, committed: bool) {
        if !committed && self.dir.exists() {
            // Cleanup; a leftover is reported by warn_stale_incoming on the next ingest.
            let _ = std::fs::remove_dir_all(&self.dir);
        }
        // Cleanup of the rsync file list; a leftover is harmless.
        let _ = std::fs::remove_file(&self.list);
        // Cleanup; an unheld lock file is not reported as a running ingest.
        let _ = std::fs::remove_file(&self.lock_path);
        // Closing the file releases the lock anyway.
        let _ = self.lock.unlock();
    }
}

/// Report staging folders left by an ingest that was killed (SIGKILL, power loss): a folder
/// in `incoming/` whose `.lock` is not held by a running ingest. Printed and logged as WARN;
/// cleanup is manual. Folders of ingests still running are skipped.
pub fn warn_stale_incoming(incoming: &Path, log: &Log) {
    let Ok(rd) = std::fs::read_dir(incoming) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    let mut items = Vec::new();
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let lock = incoming.join(format!(".{name}.lock"));
        let live = match File::open(&lock) {
            Ok(f) => matches!(f.try_lock(), Err(TryLockError::WouldBlock)),
            Err(_) => false,
        };
        // Re-check: a live ingest may have just finished and moved its folder away.
        if live || !e.path().is_dir() {
            continue;
        }
        let mut item = format!("{}/", incoming.join(&name).display());
        for extra in [format!(".{name}.files"), format!(".{name}.lock")] {
            let p = incoming.join(&extra);
            if p.exists() {
                item.push_str(&format!(" + {}", p.display()));
            }
        }
        items.push(item);
    }
    if items.is_empty() {
        return;
    }
    let msg = format!(
        "{} holds {} folder(s) from an interrupted ingest (not in mags/, not in the database; remove by hand)",
        incoming.display(),
        items.len()
    );
    crate::say!("warning: {}", esc(&msg));
    for i in &items {
        crate::say!("  {}", esc(i));
    }
    log.write(Level::Warn, "ingest", &msg, &items);
}

fn resolve_320p_profile<'a>(cfg: &Config, encs: &'a [EncoderProfile]) -> Result<&'a EncoderProfile> {
    if let Some(id) = cfg.setting("default_profile_320p") {
        return encs.iter().find(|e| e.id == id && e.kind == "320p").ok_or_else(|| {
            Error::new(format!(
                "default_profile_320p {id:?} (magvault.conf) is not a valid type: 320p profile in {}",
                cfg.paths.encoders.display()
            ))
        });
    }
    let list: Vec<&EncoderProfile> = encs.iter().filter(|e| e.kind == "320p").collect();
    match list.as_slice() {
        [one] => Ok(one),
        [] => Err(Error::new(format!(
            "no valid encoder profile with `type: 320p` in {}; the 320p proxy job cannot be queued",
            cfg.paths.encoders.display()
        ))),
        many => Err(Error::new(format!(
            "several 320p encoder profiles ({}); set default_profile_320p in magvault.conf",
            many.iter().map(|e| e.id.as_str()).collect::<Vec<_>>().join(", ")
        ))),
    }
}

pub fn proxy_profile_id(cfg: &Config) -> Result<String> {
    let encs = profiles::load_encoders(&cfg.paths.encoders);
    Ok(resolve_320p_profile(cfg, &encs.profiles)?.id.clone())
}

fn choose_camera<'a>(
    a: &Args,
    probe: &Probe,
    cams: &'a [CameraProfile],
    hints: &[crate::camera_meta::Hint],
) -> Result<&'a CameraProfile> {
    let available = || cams.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", ");
    if cams.is_empty() {
        crate::bail!("no valid camera profiles; ingest can only offer values from existing profiles (missing profile? admin only)");
    }
    match &a.camera {
        Some(id) => cams
            .iter()
            .find(|c| &c.id == id)
            .ok_or_else(|| Error::new(format!("camera profile {id:?} not found (available: {})", available()))),
        None => crate::discover::guess_camera(probe, cams, hints).map_err(|why| {
            Error::new(format!("camera missing: {why}; pass --camera <profile id> (available: {})", available()))
        }),
    }
}

/// Server: pick an open project from the database by `--project-id` or `--project`
/// (PLAN.md "Producer key": open real project, then a known temp project, then a new temp
/// project, which needs `--require-fps`; ingest never creates a real project).
pub fn choose_project(db: &Db, a: &Args) -> Result<ProjectChoice> {
    if let Some(id) = &a.project_id {
        let row =
            crate::projects::store::by_id(db, id)?.ok_or_else(|| Error::new(format!("project {id} not found")))?;
        if !row.open {
            crate::bail!("project {} [{id}] is closed; closed projects do not receive new mags", row.name);
        }
        if let Some(name) = &a.project {
            if &row.name != name {
                crate::bail!("--project {name:?} does not match the name of project {id} ({:?})", row.name);
            }
        }
        let p = ProjectChoice::Existing {
            status: row.status().as_str().into(),
            id: row.id,
            name: row.name,
            kind: row.kind,
        };
        let current = project_requirements(db, &p)?;
        return with_requirements(p, a, &current);
    }
    let name = project_name_arg(a)?;
    let rows: Vec<Known> = crate::projects::store::by_name(db, &name)?
        .into_iter()
        .map(|p| Known { id: p.id, name: p.name, open: p.open, kind: p.kind })
        .collect();
    let p = pick_project(&name, &rows)?;
    let current = project_requirements(db, &p)?;
    with_requirements(p, a, &current)
}

/// Requirements stored for a project (a new one: what it is created with).
pub fn project_requirements(db: &Db, p: &ProjectChoice) -> Result<Requirements> {
    match p {
        ProjectChoice::New { req, .. } => Ok(*req),
        ProjectChoice::Existing { id, .. } => {
            Ok(crate::projects::store::by_id(db, id)?.map(|p| p.requirements).unwrap_or_default())
        }
    }
}

pub const FPS_NEEDED: &str =
    "a new temp project needs a frame rate: --require-fps 24, 25, 30, 50 or 60 (resolution and GOP are optional)";

/// `--require-*` flags: they set a new temp project's requirements (FPS required). An
/// existing project keeps its own; different flags are refused rather than ignored.
pub fn with_requirements(p: ProjectChoice, a: &Args, current: &Requirements) -> Result<ProjectChoice> {
    match (p, &a.requirements) {
        (ProjectChoice::New { id, name, notes, .. }, Some(r)) if r.fps.is_some() => {
            Ok(ProjectChoice::New { id, name, req: *r, notes })
        }
        (ProjectChoice::New { req, .. }, None) if req.fps.is_none() => Err(Error::new(FPS_NEEDED.into())),
        (ProjectChoice::New { .. }, Some(_)) => Err(Error::new(FPS_NEEDED.into())),
        (p @ ProjectChoice::Existing { .. }, Some(r)) if r != current => Err(Error::new(format!(
            "project {} already exists with requirements {}; requirements are set when a project is created (given: {})",
            p.name(),
            current.display(),
            r.display()
        ))),
        (p, _) => Ok(p),
    }
}

pub fn project_name_arg(a: &Args) -> Result<String> {
    let Some(name) = a.project.as_deref().map(str::trim).filter(|n| !n.is_empty()) else {
        crate::bail!(
            "choose a project: --project <name> (an open project, or a new temp project) or --project-id <uuid>"
        );
    };
    check_card_field("project name", name)?;
    Ok(name.to_string())
}

/// A project known by name (from the database, or the client's list).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub open: bool,
    pub kind: Kind,
}

/// From all projects with this name: the one open real project; else the one open temp
/// project; else a new temp project (its requirements come from the flags). Several open
/// projects of the same kind need `--project-id`; a name used only by closed projects is
/// refused. Never a name match across to another project: the name picks among projects
/// with exactly this name (PLAN.md "Temp project names": no auto-merge).
pub fn pick_project(name: &str, rows: &[Known]) -> Result<ProjectChoice> {
    for kind in [Kind::Real, Kind::Temp] {
        let open: Vec<&Known> = rows.iter().filter(|r| r.open && r.kind == kind).collect();
        match open.as_slice() {
            [] => continue,
            [one] => {
                return Ok(ProjectChoice::Existing {
                    id: one.id.clone(),
                    name: one.name.clone(),
                    status: "open".into(),
                    kind,
                })
            }
            many => {
                return Err(Error::new(format!(
                    "{} open {} projects are named {name:?}; pick one with --project-id ({})",
                    many.len(),
                    kind.as_str(),
                    many.iter().map(|r| r.id.clone()).collect::<Vec<_>>().join(", ")
                )))
            }
        }
    }
    if !rows.is_empty() {
        crate::bail!("project {name:?} exists but is closed; closed projects are hidden from ingest. Use another name or reopen it first.");
    }
    Ok(ProjectChoice::New {
        id: util::uuid_v4()?,
        name: name.to_string(),
        req: Requirements::default(),
        notes: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::store::{self as projects, ProjectStatus};
    use crate::testkit::{self, Server};

    const REAL: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const CLOSED: &str = "cce28b9f-0000-4000-8000-0000000000a2";

    fn known(id: &str, open: bool, kind: Kind) -> Known {
        Known { id: id.into(), name: "Night".into(), open, kind }
    }

    fn fps(f: u32) -> Requirements {
        Requirements { fps: Some(f), ..Default::default() }
    }

    fn with_flags(req: Option<Requirements>) -> Args {
        Args { requirements: req, ..Default::default() }
    }

    fn existing(id: &str, kind: Kind) -> ProjectChoice {
        ProjectChoice::Existing { id: id.into(), name: "Night".into(), status: "open".into(), kind }
    }

    /// The confirmed values of an FS5 card (what the operator would accept).
    fn details(s: &Server) -> Details {
        Details {
            cam: testkit::camera(s, "sony-pxw-fs5"),
            file_format: "XAVC HD".into(),
            gamma: "S-Log2".into(),
            gamut: "S-Gamut".into(),
            shoot_date: "2026-12-01".into(),
            shoot_src: "given",
            notes: "B cam".into(),
            source_label: "CARD1".into(),
            model_hint: None,
            mixed: Vec::new(),
        }
    }

    /// A small FS5-style card in `dir/CARD`: two clips and a sidecar.
    fn card(dir: &Path) -> PathBuf {
        let card = dir.join("CARD");
        let clips = card.join("PRIVATE/XDROOT/Clip");
        std::fs::create_dir_all(&clips).unwrap();
        std::fs::write(clips.join("Clip0001.MXF"), b"first clip").unwrap();
        std::fs::write(clips.join("Clip0002.MXF"), b"second clip").unwrap();
        std::fs::write(clips.join("Clip0001M01.XML"), b"<NonRealTimeMeta/>").unwrap();
        card
    }

    #[test]
    fn an_open_real_project_is_chosen_before_an_open_temp_of_the_same_name() {
        let rows = [known("t", true, Kind::Temp), known("r", true, Kind::Real), known("old", false, Kind::Real)];
        let p = pick_project("Night", &rows).unwrap();
        assert_eq!((p.id(), p.kind(), p.status()), ("r", Kind::Real, "open"));
        let p = pick_project("Night", &rows[..1]).unwrap();
        assert_eq!((p.id(), p.kind()), ("t", Kind::Temp), "the open temp when there is no open real project");
    }

    #[test]
    fn two_open_projects_of_one_kind_and_name_need_a_project_id() {
        for kind in [Kind::Real, Kind::Temp] {
            assert!(pick_project("Night", &[known("a", true, kind), known("b", true, kind)]).is_err(), "{kind}");
        }
    }

    #[test]
    fn a_name_used_only_by_closed_projects_is_refused_not_reused() {
        assert!(pick_project("Night", &[known("a", false, Kind::Real), known("b", false, Kind::Temp)]).is_err());
    }

    #[test]
    fn an_unknown_name_becomes_a_new_open_temp_project() {
        let p = pick_project("Night", &[]).unwrap();
        match &p {
            ProjectChoice::New { id, name, req, notes } => {
                assert!(util::uuid_ok(id), "a fresh project UUID");
                assert_eq!(name, "Night");
                assert!(req.is_empty() && notes.is_empty(), "requirements come from the flags later");
            }
            other => panic!("expected a new project, got {other:?}"),
        }
        assert_eq!((p.kind(), p.status()), (Kind::Temp, "open"));
        assert!(p.summary_line().contains("(T)"), "a temp project is marked (T) in the summary");
        assert!(!existing(REAL, Kind::Real).summary_line().contains("(T)"));
    }

    #[test]
    fn a_new_temp_project_takes_its_requirements_from_the_flags_and_needs_a_frame_rate() {
        let new = || pick_project("Night", &[]).unwrap();
        let none = Requirements::default();
        let p = with_requirements(new(), &with_flags(Some(fps(25))), &none).unwrap();
        assert!(matches!(p, ProjectChoice::New { req, .. } if req == fps(25)));
        assert!(with_requirements(new(), &with_flags(None), &none).is_err(), "no flags");
        assert!(with_requirements(new(), &with_flags(Some(none)), &none).is_err(), "flags without a frame rate");
    }

    #[test]
    fn an_existing_project_keeps_its_requirements_and_refuses_different_flags() {
        let current = fps(25);
        let p = with_requirements(existing(REAL, Kind::Real), &with_flags(None), &current).unwrap();
        assert_eq!(p.id(), REAL);
        assert!(with_requirements(existing(REAL, Kind::Real), &with_flags(Some(fps(25))), &current).is_ok());
        assert!(with_requirements(existing(REAL, Kind::Real), &with_flags(Some(fps(50))), &current).is_err());
    }

    #[test]
    fn the_project_name_is_required_trimmed_and_free_of_the_field_separator() {
        let named = |n: &str| Args { project: Some(n.into()), ..Default::default() };
        assert_eq!(project_name_arg(&named("  Night  ")).unwrap(), "Night");
        assert!(project_name_arg(&Args::default()).is_err());
        assert!(project_name_arg(&named("   ")).is_err());
        assert!(project_name_arg(&named("Night | Day")).is_err());
    }

    #[test]
    fn a_project_id_must_name_an_open_project_and_agree_with_a_given_name() {
        let s = testkit::server("ingest-choose");
        testkit::project(&s.db, REAL, "Night", Kind::Real, Some(25));
        testkit::project(&s.db, CLOSED, "Old", Kind::Real, Some(25));
        projects::set_status(&s.db, CLOSED, ProjectStatus::Closed, "2026-12-01T11:00:00Z").unwrap();
        let by_id = |id: &str, name: Option<&str>| Args {
            project_id: Some(id.into()),
            project: name.map(String::from),
            ..Default::default()
        };
        let p = choose_project(&s.db, &by_id(REAL, None)).unwrap();
        assert_eq!((p.id(), p.kind()), (REAL, Kind::Real));
        assert!(choose_project(&s.db, &by_id(REAL, Some("Night"))).is_ok());
        assert!(choose_project(&s.db, &by_id(REAL, Some("Day"))).is_err(), "the name of another project");
        assert!(choose_project(&s.db, &by_id(CLOSED, None)).is_err(), "closed");
        assert!(choose_project(&s.db, &by_id("cce28b9f-0000-4000-8000-0000000000ff", None)).is_err(), "unknown");
        let p = choose_project(&s.db, &Args { project: Some("Night".into()), ..Default::default() }).unwrap();
        assert_eq!(p.id(), REAL, "by name");
        assert_eq!(project_requirements(&s.db, &p).unwrap(), fps(25), "the stored requirements are checked");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn rsync_progress_lines_give_the_bytes_and_a_total_from_the_percentage() {
        let line = "     1,000,000  50%   12.34MB/s    0:00:05 (xfr#3, to-chk=2/10)\r";
        assert_eq!(parse_progress2(line), Some((1_000_000, 2_000_000)));
        assert_eq!(parse_progress2("  2,000,000 100%  1.00MB/s  0:00:01"), Some((2_000_000, 2_000_000)));
        assert_eq!(parse_progress2("  500   0%  0.00kB/s  0:00:00"), Some((500, 50_000)), "0 %: never below the bytes");
        assert_eq!(parse_progress2("sending incremental file list"), None);
        assert_eq!(parse_progress2(""), None);
    }

    #[test]
    fn a_new_mag_folder_is_the_compact_shoot_day_and_a_fresh_uuid() {
        let (folder, uuid) = new_folder_name("2026-12-01").unwrap();
        assert_eq!(folder, format!("20261201_{uuid}"));
        assert!(is_mag_folder(&folder));
        assert_ne!(new_folder_name("2026-12-01").unwrap().1, uuid, "a new UUID each time");
        assert!(!is_mag_folder("20261201_not-a-uuid"));
        assert!(!is_mag_folder(&uuid));
    }

    #[test]
    fn a_card_is_accepted_and_magvault_folders_or_roots_are_refused_as_sources() {
        let dir = testkit::scratch("ingest-source");
        let card = card(&dir);
        let mags = dir.join("mags");
        std::fs::create_dir_all(mags.join("inside")).unwrap();
        assert_eq!(check_source(&card, &[&mags]).unwrap(), std::fs::canonicalize(&card).unwrap());
        assert!(check_source(&dir.join("missing"), &[]).is_err());
        assert!(check_source(&card.join("PRIVATE/XDROOT/Clip/Clip0001.MXF"), &[]).is_err(), "a file");
        assert!(check_source(&mags.join("inside"), &[&mags]).is_err(), "inside a Magvault root");
        assert!(check_source(&dir, &[&mags]).is_err(), "a Magvault root inside the source");
        for marker in [magcard::FILE_NAME, crate::fieldset::FILE] {
            let d = dir.join(format!("with-{marker}"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(marker), "x").unwrap();
            assert!(check_source(&d, &[]).is_err(), "{marker}: a mag or a field backup drive, not a card");
        }
        let d = dir.join("with-mhl");
        std::fs::create_dir_all(d.join(mhl::DIR)).unwrap();
        assert!(check_source(&d, &[]).is_err(), "an ascmhl/ folder: a mag");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_is_verified_file_by_file_and_magvault_files_beside_it_are_allowed() {
        let dir = testkit::scratch("ingest-verify");
        let put = |rel: &str, bytes: &[u8]| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        };
        put("A/C1.MP4", b"one");
        put("B.XML", b"two");
        let (one, two) = (hash::sha256_hex(b"one"), hash::sha256_hex(b"two"));
        let expected = [("A/C1.MP4", 3, one.as_str()), ("B.XML", 3, two.as_str())];
        verify_tree(&dir, &expected, "verifying").unwrap();
        put(magcard::FILE_NAME, b"card");
        put("ascmhl/0001_x.mhl", b"mhl");
        put(".magvault/magcard.20261201-100000.backup", b"old card");
        verify_tree(&dir, &expected, "verifying").expect("Magvault's own files are allowed");
        put("C.TXT", b"extra");
        assert!(verify_tree(&dir, &expected, "verifying").is_err(), "an unexpected file");
        std::fs::remove_file(dir.join("C.TXT")).unwrap();
        put("B.XML", b"TWO");
        assert!(verify_tree(&dir, &expected, "verifying").is_err(), "same size, other content");
        put("B.XML", b"two!");
        assert!(verify_tree(&dir, &expected, "verifying").is_err(), "other size");
        put("B.XML", b"two");
        std::fs::remove_file(dir.join("A/C1.MP4")).unwrap();
        assert!(verify_tree(&dir, &expected, "verifying").is_err(), "a missing file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_entries_pair_each_probed_file_with_its_hash_in_order() {
        let dir = testkit::scratch("ingest-entries");
        let card = card(&dir);
        let probe = probe::probe(&card, false).unwrap();
        let hashes: Vec<Hashed> =
            probe.files.iter().map(|f| Hashed { sha256: format!("sha of {}", f.rel), c4: String::new() }).collect();
        let entries = file_entries(&probe, &hashes);
        assert_eq!(entries.len(), 3);
        for (e, f) in entries.iter().zip(&probe.files) {
            assert_eq!((&e.rel, e.size, e.role, e.clip), (&f.rel, f.size, f.role, f.clip));
            assert_eq!(e.sha256, format!("sha of {}", f.rel));
        }
        let expected = expected_of(&entries);
        assert_eq!(expected[0], (entries[0].rel.as_str(), entries[0].size, entries[0].sha256.as_str()));
        assert_eq!(entries.iter().filter(|e| e.role == Role::Media).count(), probe.clips.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_mag_record_carries_the_project_the_details_and_the_manifest_and_reads_back_from_its_card() {
        let s = testkit::server("ingest-record");
        let d = details(&s);
        let p = with_requirements(pick_project("Night", &[]).unwrap(), &with_flags(Some(fps(25))), &fps(25)).unwrap();
        let (folder, uuid) = new_folder_name(&d.shoot_date).unwrap();
        let entries = vec![FileEntry {
            rel: "PRIVATE/XDROOT/Clip/Clip0001.MXF".into(),
            size: 10,
            mtime: 0,
            sha256: "ab".repeat(32),
            role: Role::Media,
            clip: Some(0),
        }];
        let rec = build_record(&folder, &uuid, &p, &d, &entries);
        assert_eq!(
            (rec.project_uuid.as_str(), rec.project_name.as_str(), rec.project_kind.as_str()),
            (p.id(), "Night", Kind::Temp.as_str())
        );
        assert_eq!(rec.camera_profile_id.as_deref(), Some("sony-pxw-fs5"));
        assert_eq!(
            (rec.file_format.as_str(), rec.gamma.as_str(), rec.gamut.as_str()),
            ("XAVC HD", "S-Log2", "S-Gamut")
        );
        assert_eq!(
            (rec.shoot_date.as_str(), rec.notes.as_str(), rec.source_label.as_str()),
            ("2026-12-01", "B cam", "CARD1")
        );
        assert_eq!(rec.manifest[0].mtime, "1970-01-01T00:00:00Z", "file times are stored as UTC");
        assert_eq!(rec.ingested_at, rec.updated_at);
        let back = crate::catalog::record_from_card(&card_from_record(&rec, Some(&d.cam.name))).unwrap();
        assert_eq!((back.folder, back.mag_uuid, back.manifest), (rec.folder, rec.mag_uuid, rec.manifest));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn card_extras_keep_a_new_temps_requirements_and_what_did_not_match() {
        let s = testkit::server("ingest-extras");
        let mut d = details(&s);
        d.model_hint = Some("PXW-FS5 (live media)".into());
        d.mixed = vec!["PXW-FS5|A".into(), "ILME-FX6".into()];
        let new = ProjectChoice::New { id: REAL.into(), name: "Night".into(), req: fps(25), notes: "B cam".into() };
        let bad = Check { mismatches: vec!["frame rate 50 (project requires 25 fps)".into()], unchecked: Vec::new() };
        let e = CardExtras::new(&d, &new, &bad);
        assert_eq!(e.project_requirements, Some(fps(25).render()));
        assert_eq!(e.project_notes.as_deref(), Some("B cam"));
        assert_eq!(e.requirements_warning, Some(bad.line()));
        assert_eq!(e.mixed_cameras.as_deref(), Some("PXW-FS5/A, ILME-FX6"), "the field separator is replaced");
        assert_eq!(e.model_hint, d.model_hint);
        assert_eq!(e.reingest_of, None, "set by client ingest only");
        let plain = CardExtras::new(&details(&s), &existing(REAL, Kind::Real), &Check::default());
        assert_eq!(
            (plain.project_requirements, plain.project_notes, plain.requirements_warning, plain.mixed_cameras),
            (None, None, None, None),
            "an existing project and a matching card add nothing"
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn details_default_to_the_camera_profile_and_only_take_values_it_offers() {
        let s = testkit::server("ingest-details");
        let card = card(&s.root);
        let probe = probe::probe(&card, false).unwrap();
        let cams = profiles::load_cameras(&s.cfg.paths.cameras).profiles;
        let base =
            Args { camera: Some("sony-pxw-fs5".into()), shoot_date: Some("2026-12-01".into()), ..Default::default() };
        let d = choose_details(&base, &probe, &cams, &card).unwrap();
        assert_eq!(
            (d.cam.id.as_str(), d.file_format.as_str(), d.gamma.as_str(), d.gamut.as_str()),
            ("sony-pxw-fs5", "XAVC HD", "Rec.709", "Rec.709"),
            "the profile's defaults"
        );
        assert_eq!((d.shoot_date.as_str(), d.shoot_src, d.source_label.as_str()), ("2026-12-01", "given", "CARD"));
        let given = Args { gamma: Some("S-Log2".into()), model: Some("PXW-FS5".into()), ..base.clone() };
        let d = choose_details(&given, &probe, &cams, &card).unwrap();
        assert_eq!(d.gamma, "S-Log2");
        assert!(d.model_hint.is_some(), "--model becomes the model hint");
        for bad in [
            Args { format: Some("ProRes".into()), ..base.clone() },
            Args { gamma: Some("S-Log3".into()), ..base.clone() },
            Args { gamut: Some("S-Gamut3".into()), ..base.clone() },
            Args { shoot_date: Some("2026-02-30".into()), ..base.clone() },
            Args { notes: Some("a | b".into()), ..base.clone() },
            Args { camera: Some("no-such-camera".into()), ..base.clone() },
        ] {
            assert!(choose_details(&bad, &probe, &cams, &card).is_err(), "{bad:?}");
        }
        assert!(choose_details(&base, &probe, &[], &card).is_err(), "no camera profiles at all");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_card_of_several_cameras_needs_mixed_ok_when_nobody_is_asked() {
        let s = testkit::server("ingest-mixed");
        let mut d = details(&s);
        let yes = Args { yes: true, ..Default::default() };
        assert!(confirm_mixed(&yes, &d).is_ok(), "one camera");
        d.mixed = vec!["PXW-FS5".into(), "ILME-FX6".into()];
        assert!(confirm_mixed(&yes, &d).is_err(), "--yes alone refuses");
        assert!(confirm_mixed(&Args { mixed_ok: true, ..yes }, &d).is_ok());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn requirement_lines_add_the_result_only_when_the_project_has_requirements() {
        let dir = testkit::scratch("ingest-req-lines");
        let probe = probe::probe(&card(&dir), false).unwrap();
        let none = Requirements::default();
        let (summary, check) = check_requirements(&none, &probe);
        assert!(check.ok());
        assert_eq!(requirement_lines(&none, &summary, &check).len(), 1, "the card line only");
        let missing = Check { mismatches: vec!["frame rate".into()], unchecked: vec!["GOP".into()] };
        let lines = requirement_lines(&fps(25), &summary, &missing);
        assert_eq!(lines.len(), 4, "card, requires, the warning, what was not checked: {lines:?}");
        assert!(lines[2].starts_with("WARNING"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ingest_refuses_a_copy_that_would_not_fit() {
        let dir = testkit::scratch("ingest-space");
        assert!(check_space(&dir, 0, 0).is_ok());
        assert!(check_space(&dir, u64::MAX / 200, 0).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_staging_folder_is_locked_while_its_ingest_runs_and_removed_when_it_fails() {
        let dir = testkit::scratch("ingest-staged");
        let (incoming, logs) = (dir.join("incoming"), dir.join("logs"));
        let st = Staged::create(&incoming, "20261201_a").unwrap();
        std::fs::create_dir(&st.dir).unwrap();
        std::fs::write(&st.list, "A/C1.MP4\0").unwrap();
        assert!(Staged::create(&incoming, "20261201_a").is_err(), "the same folder twice");
        warn_stale_incoming(&incoming, &Log::new(&logs));
        assert_eq!(testkit::log_text(&logs), "", "a running ingest is not reported");
        st.finish(false);
        assert_eq!(std::fs::read_dir(&incoming).unwrap().count(), 0, "folder, file list and lock removed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_committed_staging_folder_leaves_nothing_behind_in_incoming() {
        let dir = testkit::scratch("ingest-committed");
        let incoming = dir.join("incoming");
        let st = Staged::create(&incoming, "20261201_b").unwrap();
        std::fs::create_dir(&st.dir).unwrap();
        std::fs::rename(&st.dir, dir.join("20261201_b")).unwrap();
        st.finish(true);
        assert_eq!(std::fs::read_dir(&incoming).unwrap().count(), 0);
        assert!(dir.join("20261201_b").is_dir(), "the committed folder is not touched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_left_by_a_killed_ingest_is_reported_as_one_warning_and_kept() {
        let dir = testkit::scratch("ingest-stale");
        let (incoming, logs) = (dir.join("incoming"), dir.join("logs"));
        std::fs::create_dir_all(incoming.join("20261201_c")).unwrap();
        std::fs::create_dir_all(incoming.join(".producer")).unwrap();
        std::fs::write(incoming.join(".20261201_c.files"), "").unwrap();
        std::fs::write(incoming.join(".20261201_c.lock"), "").unwrap();
        warn_stale_incoming(&incoming, &Log::new(&logs));
        let text = testkit::log_text(&logs);
        let warnings: Vec<&str> = text.lines().filter(|l| l.contains("  WARN ")).collect();
        assert_eq!(warnings.len(), 1, "{text}");
        let item = text.lines().find(|l| l.starts_with("  ")).unwrap_or_default();
        assert!(item.contains("20261201_c/") && item.contains(".20261201_c.files"), "{text}");
        assert!(!text.contains(".producer"), "hidden folders are not staging folders");
        assert!(incoming.join("20261201_c").is_dir(), "reported, never removed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_320p_profile_is_the_configured_one_or_else_the_only_one() {
        let mut s = testkit::server("ingest-320p");
        let encs = profiles::load_encoders(&s.cfg.paths.encoders).profiles;
        assert_eq!(resolve_320p_profile(&s.cfg, &encs).unwrap().id, "default-320p", "init's default_profile_320p");
        for wrong in ["hevc-hq", "no-such-profile"] {
            s.cfg.settings.insert("default_profile_320p".into(), wrong.into());
            assert!(resolve_320p_profile(&s.cfg, &encs).is_err(), "{wrong}");
        }
        s.cfg.settings.remove("default_profile_320p");
        assert!(resolve_320p_profile(&s.cfg, &encs).is_err(), "unset with two 320p profiles (CPU and GPU)");
        let cpu: Vec<EncoderProfile> = encs.iter().filter(|e| e.id == "default-320p").cloned().collect();
        assert_eq!(resolve_320p_profile(&s.cfg, &cpu).unwrap().id, "default-320p", "unset with one");
        assert!(resolve_320p_profile(&s.cfg, &[]).is_err(), "none");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_requirements_mismatch_goes_to_the_project_log_and_the_daily_log() {
        let s = testkit::server("ingest-mismatch");
        testkit::project(&s.db, REAL, "Night", Kind::Real, Some(25));
        testkit::mag(&s.db, "m1", REAL, &[("A/C1.MP4", b"one")]);
        let log = Log::new(&s.cfg.paths.logs);
        log_to_project(&s.db, &log, &existing(REAL, Kind::Real), "m1", "20261201_m1", "frame rate 50");
        assert_eq!(projects::warning_count(&s.db, REAL).unwrap(), 1);
        let line = projects::all_log_lines(&s.db, REAL).unwrap().pop().unwrap();
        assert_eq!(line.level, Level::Warn.as_str());
        let text = testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(text.lines().filter(|l| l.contains("  WARN   project ")).count(), 1, "{text}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_failed_ingest_is_one_error_entry_with_each_line_of_the_reason_under_it() {
        let dir = testkit::scratch("ingest-failure");
        let e = Error::new("integrity error: the copy does not match\n  missing after copy: A/C1.MP4\n".into());
        log_failure(&Log::new(&dir), Path::new("/media/CARD"), &e);
        let text = testkit::log_text(&dir);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].contains("  ERROR  ingest "));
        assert!(lines[1..].iter().all(|l| l.starts_with("  ")), "context lines under the entry");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
