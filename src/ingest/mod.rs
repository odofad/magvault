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
//!
//! Files, one per stage: `check` (tools, source, probe, details, requirements, space),
//! `verify` (hashing, and the copy checked against it), `copy` (rsync), `cards` (the record,
//! `magcard.txt`, the ASC MHL), `commit` (the transaction and the 320p profile); and
//! `project` (the project an ingest goes to), `naming` (mag folder names), `guard` (the
//! locked staging folder), `seal` (a mag folder closed to the upload account). The shared types and the server ingest ([`run`]) are here.

mod cards;
mod check;
mod commit;
mod copy;
mod facts;
mod guard;
pub mod late_photos;
mod naming;
pub mod picture;
mod project;
pub mod seal;
mod verify;
pub use cards::{build_record, write_cards, CardExtras};
pub use check::{
    check_source, check_space, choose_details, confirm_clips, confirm_mixed, load_cameras_logged, print_summary,
    probe_source, require_tool, requirement_lines,
};
use commit::resolve_320p_profile;
pub use commit::{commit_db, insert_known, proxy_profile_id};
pub use copy::{parse_progress2, rsync_copy, rsync_to, sending_begins, Way};
pub use facts::{card_facts, choose_facts, fact_lines, PickLists, NOT_ON_LIST};
pub use guard::{warn_stale_incoming, Staged};
pub use naming::{is_mag_folder, new_folder_name, new_named_folder, MagKind};
pub use project::{
    choose_project, log_to_project, new_temp, pick_project, project_name_arg, requirements_with, with_requirements,
    Known,
};
pub use verify::{expected_of, file_entries, hash_source, not_the_same, verify_tree};

use crate::cardinfo::{self, Check, Requirements, Summary};
use crate::catalog::{card_from_record, MagRecord};
use crate::cmd::{self, Cmd};
use crate::config::{self, Config};
use crate::db::{self, Db};
use crate::error::{Context, Error, ErrorKind, Result};
use crate::hash;
use crate::interrupt;
use crate::log::{Level, Log};
use crate::magcard::{self, ManifestRow};
use crate::mhl;
use crate::probe::{self, Clip, Probe, Role};
use crate::profiles::{self, CameraProfile, EncoderProfile};
use crate::textfile::{atomic_write, check_card_field, sync_dir};
use crate::time;
use crate::ui::{Progress, Ui};
use crate::util::{self, esc, human};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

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
    /// `--allow-empty`: ingest a card with no clips (its files only).
    pub allow_empty: bool,
    /// `--location`: where the card was mainly shot, a name on the locations list (D37).
    pub location: Option<String>,
    /// `--new-place`, on a client: the location is on no list, and is made with this mag.
    pub new_place: bool,
    /// `--operator`: the camera operator, a name or id on the people list (D39).
    pub operator: Option<String>,
}

/// The project kind (owned by the projects store; named here as before).
use crate::projects::Kind;

#[derive(Debug, Clone)]
pub enum ProjectChoice {
    Existing {
        id: String,
        name: String,
        status: crate::projects::store::ProjectStatus,
        kind: Kind,
    },
    /// A temp project the server does not have yet: created with this mag (server ingest),
    /// or on commit of the client's upload (from the magcard's project keys).
    New {
        id: String,
        name: String,
        /// Requirements chosen at creation (a frame rate, but for a card of photos only).
        req: Requirements,
        notes: String,
    },
}

/// A project the database has.
impl From<crate::projects::store::Project> for ProjectChoice {
    fn from(p: crate::projects::store::Project) -> ProjectChoice {
        ProjectChoice::Existing { status: p.status(), id: p.id, name: p.name, kind: p.kind }
    }
}

impl ProjectChoice {
    /// The project's requirements with this card in it: one with no frame rate yet has the
    /// card's from now on. Unassigned never has any.
    pub fn with_rate_of(&self, req: Requirements, card: &cardinfo::Summary) -> Requirements {
        if self.kind() == Kind::Unassigned {
            return req;
        }
        req.or_rate_of(card)
    }

    /// A new temp project takes the card's frame rate when it has none yet.
    pub fn taking_rate_of(mut self, card: &cardinfo::Summary) -> ProjectChoice {
        if let ProjectChoice::New { req, .. } = &mut self {
            *req = req.or_rate_of(card);
        }
        self
    }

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
    pub fn status(&self) -> crate::projects::store::ProjectStatus {
        match self {
            ProjectChoice::Existing { status, .. } => *status,
            ProjectChoice::New { .. } => crate::projects::store::ProjectStatus::Open,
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
                format!("{name} (T) [{id}]  temp project, until a producer merges or approves it")
            }
            ProjectChoice::Existing { name, id, kind: Kind::Unassigned, .. } => {
                format!("{name} [{id}]  not sorted into a project yet")
            }
            ProjectChoice::New { name, req, .. } => format!(
                "{name} (T)  NEW temp project (requires {}), until a producer merges or approves it",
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
    /// How the format, the gamma and the gamut are known.
    pub known: [picture::Known; 3],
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
    /// Location, kind and camera operator (D37, D39, D40); the primary project is the
    /// project chosen.
    pub facts: crate::mag::store::MagFacts,
    /// The mag's folder name and UUID, made once the location is chosen ([`choose_facts`]),
    /// so the operator sees the name before confirming.
    pub folder: String,
    pub mag_uuid: String,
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
    /// `38 clips · 212 photos`.
    pub media: String,
    pub bytes: u64,
    /// A 320p job was queued (a mag with clips).
    pub proxy_queued: bool,
}

// ---- server (Phase 0) ingest ------------------------------------------------------------

pub fn run(cfg: &Config, a: Args, ui: &dyn Ui) -> Result<Outcome> {
    let log = Log::new(&cfg.paths.logs);
    require_tool("rsync", &["--version"], "rsync is required for every copy")?;
    config::ensure_roots(&cfg.paths)?;
    config::check_incoming(&cfg.paths)?;
    let db = Db::open_existing(&cfg.paths.db_file())?;
    db::ensure_schema_logged(&db, &log)?;
    let plan = prepare(cfg, &db, &log, &a, ui)?;

    // ---- after confirmation: every failure is cleaned up and logged as ERROR ------------
    interrupt::install();
    let mut staged: Option<Staged> = None;
    let result = copy_and_commit(cfg, &db, &plan, ui, &mut staged);
    if let Some(st) = staged {
        st.finish(result.is_ok());
    }
    if let Ok((folder, _)) = &result {
        crate::readers::let_in(cfg, &log, folder);
    }
    finish(cfg, &db, &log, &plan, result, ui)
}

/// What the operator confirmed, before anything is written.
struct Plan {
    src: PathBuf,
    probe: Probe,
    d: Details,
    project: ProjectChoice,
    check: Check,
    extras: CardExtras,
    /// The 320p profile a real project's job is queued with.
    proxy_profile: String,
}

/// Check the source and the settings, probe the card, choose the details and the project,
/// show the summary and ask (unless --yes). Nothing is written.
fn prepare(cfg: &Config, db: &Db, log: &Log, a: &Args, ui: &dyn Ui) -> Result<Plan> {
    let src = check_source(&a.source, &cfg.paths.data_roots())?;
    warn_stale_incoming(&cfg.paths.incoming, log, ui);

    let cams = load_cameras_logged(&cfg.paths.cameras, log, ui);
    let encs = profiles::load_encoders(&cfg.paths.encoders);
    for (p, e) in &encs.invalid {
        ui.say(&format!("warning: encoder profile {} ignored: {e}", p.display()));
    }
    let proxy_profile = resolve_320p_profile(cfg, &encs.profiles)?;

    let probe = probe_source(&src, ui)?;
    for missing in probe::missing_tools(Some(&probe)) {
        log.warn("ingest", missing);
    }
    let mut d = choose_details(a, &probe, &cams, &src)?;
    let lists = PickLists::server(cfg)?;
    choose_facts(a, &lists, &mut d, ui)?;
    let summary = cardinfo::summarize(&probe);
    let project = choose_project(db, a, &summary)?;
    let req = requirements_with(db, &project, &summary)?;
    let check = req.check(&summary);
    let mut extra = requirement_lines(&req, &summary, &check);
    // Every mag with clips, in any project (PLAN.md D5).
    if !probe.clips.is_empty() {
        extra.push(proxy_line(cfg, &proxy_profile.id));
    }
    extra.extend(fact_lines(&d, &lists.people, &format!("{}/", cfg.paths.mags.display())));
    print_summary(&src, &probe, a, &d, &project, &extra, ui);
    confirm_clips(a, &probe, ui)?;
    confirm_mixed(a, &d, ui)?;
    if !a.yes && !ui.confirm("Pull (verified copy) with these values?")? {
        crate::bail!("cancelled; nothing was written");
    }
    let extras = CardExtras::new(&d, &project, &check);
    Ok(Plan { src, probe, d, project, check, extras, proxy_profile: proxy_profile.id.clone() })
}

/// The summary's 320p line: the profile serve will encode with. With the GPU set, serve uses
/// the GPU profile and falls back to the CPU one; both are named.
fn proxy_line(cfg: &Config, cpu: &str) -> String {
    format!("proxy       320p job queued: {}", proxy_profiles(cfg, cpu))
}

/// The 320p profiles serve encodes with: `default-320p-gpu (GPU), else default-320p` with
/// the GPU set, else the CPU one. The summary and the log line say the same.
fn proxy_profiles(cfg: &Config, cpu: &str) -> String {
    match crate::encoder::settings(cfg) {
        Ok(s) if s.gpu => format!("{} (GPU), else {cpu}", s.gpu_profile),
        _ => cpu.to_string(),
    }
}

/// Hash the card, copy it into incoming/, verify the copy, write the cards, then rename it
/// into mags/ and commit it to the database. (folder, a 320p job was queued)
fn copy_and_commit(
    cfg: &Config,
    db: &Db,
    plan: &Plan,
    ui: &dyn Ui,
    staged: &mut Option<Staged>,
) -> Result<(String, bool)> {
    let (probe, d, project) = (&plan.probe, &plan.d, &plan.project);
    let hashes = hash_source(probe, ui)?;
    check_space(&cfg.paths.incoming, probe.total_bytes, 1 << 30)?;
    interrupt::check()?;
    let (folder, mag_uuid) = (d.folder.clone(), d.mag_uuid.clone());
    let final_dir = cfg.paths.mags.join(&folder);
    if final_dir.exists() {
        crate::bail!("{folder} already exists in mags/ (UUID collision?); nothing was written");
    }
    let st = staged.insert(Staged::create(&cfg.paths.incoming, &folder)?);
    std::fs::create_dir(&st.dir).ctx(format!("cannot create {}", st.dir.display()))?;
    let rels: Vec<&str> = probe.files.iter().map(|f| f.rel.as_str()).collect();
    rsync_copy(&probe.root, &rels, &st.dir, &st.list, ui)?;
    let entries = file_entries(probe, &hashes);
    verify_tree(&st.dir, &expected_of(&entries), "verifying", ui)?;
    interrupt::check()?;
    let rec = build_record(&folder, &mag_uuid, project, d, &entries);
    let c4s: Vec<String> = hashes.iter().map(|h| h.c4.clone()).collect();
    write_cards(&st.dir, &rec, &d.cam, &plan.extras, &entries, &c4s)?;
    // Last point where a stop signal is honoured. From here the rename into mags/ and the
    // database commit run to the end; a signal arriving now is held off (PLAN.md Threat model).
    interrupt::check()?;
    let queued = commit_db(db, &rec, &entries, &probe.clips, &plan.proxy_profile, project, &st.dir, &final_dir)?;
    Ok((folder, queued))
}

/// A copied mag's notes: the requirement warning (said and logged to the project) and a
/// card of several cameras.
fn notes(db: &Db, log: &Log, plan: &Plan, folder: &str, ui: &dyn Ui) {
    let (project, check) = (&plan.project, &plan.check);
    if !check.ok() {
        ui.say(&format!("WARNING: {} {}; logged to project {}", cardinfo::WARNING, check.line(), project.name()));
        let mag = crate::shared::rules::mag_folder_uuid(folder).unwrap_or(folder);
        log_to_project(db, log, project, mag, folder, &check.line());
    }
    if !plan.d.mixed.is_empty() {
        log.warn(
            "ingest",
            &format!(
                "Mag {folder}: card held clips of several cameras ({}); ingested as one mag",
                plan.d.mixed.join(", ")
            ),
        );
    }
}

/// After the copy: the requirement and mixed-camera notes, the log lines, the outcome; a
/// failure is logged as ERROR.
fn finish(
    cfg: &Config,
    db: &Db,
    log: &Log,
    plan: &Plan,
    result: Result<(String, bool)>,
    ui: &dyn Ui,
) -> Result<Outcome> {
    let (probe, project) = (&plan.probe, &plan.project);
    if let Ok((folder, _)) = &result {
        notes(db, log, plan, folder, ui);
    }
    match result {
        // `proxy_queued`: a 320p job row was inserted in the commit (a mag with clips);
        // the encoder log line and the output say so only then.
        Ok((folder, proxy_queued)) => {
            let media = cardinfo::summarize(probe).media();
            let msg = format!(
                "Mag {folder} ingested ({}) · {}, {media} · project {}",
                human(probe.total_bytes),
                util::count(probe.files.len(), "file"),
                project.name()
            );
            log.write(Level::Info, "ingest", &msg, &[]);
            if proxy_queued {
                log.info(
                    "encoder",
                    &format!(
                        "320p proxy job queued for {folder} ({media}, profile {})",
                        proxy_profiles(cfg, &plan.proxy_profile)
                    ),
                );
            }
            if interrupt::requested() {
                ui.say("note: a stop signal arrived while the mag was being committed; the ingest completed");
            }
            let mag_dir = cfg.paths.mags.join(&folder);
            Ok(Outcome { folder, mag_dir, files: probe.files.len(), media, bytes: probe.total_bytes, proxy_queued })
        }
        Err(e) => {
            log_failure(log, &plan.src, &e);
            Err(e)
        }
    }
}

pub fn log_failure(log: &Log, src: &Path, e: &Error) {
    let context: Vec<String> = e.msg().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    log.error("ingest", &format!("Ingest of {} failed; nothing committed", src.display()), &context);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{self, Server};

    pub(super) const REAL: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    pub(super) const CLOSED: &str = "cce28b9f-0000-4000-8000-0000000000a2";

    pub(super) fn known(id: &str, open: bool, kind: Kind) -> Known {
        Known { id: id.into(), name: "Night".into(), open, kind }
    }

    pub(super) fn fps(f: u32) -> Requirements {
        Requirements { fps: Some(f), ..Default::default() }
    }

    pub(super) fn with_flags(req: Option<Requirements>) -> Args {
        Args { requirements: req, ..Default::default() }
    }

    pub(super) fn existing(id: &str, kind: Kind) -> ProjectChoice {
        ProjectChoice::Existing {
            id: id.into(),
            name: "Night".into(),
            status: crate::projects::store::ProjectStatus::Open,
            kind,
        }
    }

    /// The confirmed values of an FS5 card (what the operator would accept).
    pub(super) fn details(s: &Server) -> Details {
        Details {
            cam: testkit::camera(s, "sony-pxw-fs5"),
            file_format: "XAVC HD".into(),
            gamma: "S-Log2".into(),
            gamut: "S-Gamut".into(),
            known: [picture::Known::Given; 3],
            shoot_date: "2026-12-01".into(),
            shoot_src: "given",
            notes: "B cam".into(),
            source_label: "CARD1".into(),
            model_hint: None,
            mixed: Vec::new(),
            facts: crate::mag::store::MagFacts { kind: "video".into(), ..Default::default() },
            folder: "20261201_cce28b9f-0000-4000-8000-0000000000f1".into(),
            mag_uuid: "cce28b9f-0000-4000-8000-0000000000f1".into(),
        }
    }

    /// A small FS5-style card in `dir/CARD`: two clips and a sidecar.
    pub(super) fn card(dir: &Path) -> PathBuf {
        let card = dir.join("CARD");
        let clips = card.join("PRIVATE/XDROOT/Clip");
        std::fs::create_dir_all(&clips).unwrap();
        std::fs::write(clips.join("Clip0001.MXF"), b"first clip").unwrap();
        std::fs::write(clips.join("Clip0002.MXF"), b"second clip").unwrap();
        std::fs::write(clips.join("Clip0001M01.XML"), b"<NonRealTimeMeta/>").unwrap();
        card
    }

    #[test]
    fn the_320p_line_names_the_profile_serve_encodes_with() {
        let mut s = testkit::server("ingest-proxy-line");
        s.cfg.settings.encoder = crate::config::Encoder::Cpu;
        assert_eq!(proxy_line(&s.cfg, "default-320p"), "proxy       320p job queued: default-320p");
        s.cfg.settings.encoder = crate::config::Encoder::Gpu;
        assert_eq!(
            proxy_line(&s.cfg, "default-320p"),
            "proxy       320p job queued: default-320p-gpu (GPU), else default-320p"
        );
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
