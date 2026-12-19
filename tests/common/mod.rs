//! Fixtures for the integration tests (`tests/*.rs`): a server install made by `magvault
//! init` under cargo's per-target temp folder (never /tmp), projects and mags written through
//! their stores, and Project manager requests put straight into the producer spool (as
//! `projects::submit` does, without asking for a running serve). Nothing here is a test
//! double. Each test file uses part of it.
#![allow(dead_code)]
// Test fixtures: a failed setup step should stop the test where it happened (clippy.toml
// allows unwrap in #[test] functions; these helpers are their setup).
#![allow(clippy::unwrap_used)]

use magvault::cardinfo::Requirements;
use magvault::config::Config;
use magvault::db::Db;
use magvault::ingest::Kind;
use magvault::log::Log;
use magvault::mag::store as mags;
use magvault::projects::{self, Outcome, Request, RequestAction};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

pub const NOW: &str = "2026-12-01T10:00:00Z";

/// A server install: `magvault init` with its config in `<root>/config` and the data roots
/// under `<root>/data`.
pub struct Server {
    pub root: PathBuf,
    pub cfg: Config,
    pub db: Db,
    pub log: Log,
}

impl Drop for Server {
    fn drop(&mut self) {
        // Cleanup of the test's own folder; a leftover is overwritten by the next run.
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub fn server(name: &str) -> Server {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    magvault::init::run(&root.join("config"), Some(&root.join("data")), false).unwrap();
    let cfg = magvault::config::load(&root.join("config")).unwrap();
    let db = Db::open(&cfg.paths.db_file()).unwrap();
    magvault::db::ensure_schema(&db).unwrap();
    std::fs::create_dir_all(magvault::layout::PRODUCER_SPOOL.at(&cfg)).unwrap();
    std::fs::create_dir_all(magvault::layout::ADMIN_SPOOL.at(&cfg)).unwrap();
    std::fs::create_dir_all(magvault::layout::PRODUCER_ANSWERS.at(&cfg)).unwrap();
    let log = Log::new(&cfg.paths.logs);
    Server { root, cfg, db, log }
}

/// A project UUID for test number `n`.
pub fn uuid(n: u32) -> String {
    format!("cce28b9f-0000-4000-8000-{n:012}")
}

pub fn fps(f: u32) -> Requirements {
    Requirements { fps: Some(f), ..Default::default() }
}

/// An open project. `fps` is its required frame rate (none: no requirements).
pub fn project(s: &Server, id: &str, name: &str, kind: Kind, fps: Option<u32>) {
    let req = Requirements { fps, ..Default::default() };
    let p = projects::store::NewProject {
        id,
        name,
        kind,
        notes: "",
        requirements: &req,
        seq: projects::store::next_seq(&s.db).unwrap(),
        now: NOW,
        approved_by: None,
    };
    projects::store::create(&s.db, &p).unwrap();
}

pub fn folder(id: &str) -> String {
    format!("20261201_{id}")
}

/// A mag of `project`: its record (a clip for each `.MP4`), and its folder in `mags/` with
/// the files and a `magcard.txt` rendered from the database.
pub fn mag(s: &Server, id: &str, project: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let total: u64 = files.iter().map(|f| f.1.len() as u64).sum();
    let folder = folder(id);
    mags::insert(
        &s.db,
        &mags::NewMag {
            id,
            project_id: project,
            folder: &folder,
            shoot_date: "2026-12-01",
            camera_profile_id: Some("sony-pxw-fs5"),
            file_format: "XAVC HD",
            gamma: "S-Log2",
            gamut: "S-Gamut",
            size_bytes: total,
            file_count: files.len() as i64,
            source_label: "CARD1",
            ingested_by: "op@host",
            now: NOW,
            notes: "",
            seq: 1,
        },
    )
    .unwrap();
    let dir = s.cfg.paths.mags.join(&folder);
    for (i, (rel, bytes)) in files.iter().enumerate() {
        let sha = sha256(bytes);
        let clip = rel.ends_with(".MP4").then(|| clip_id(id, i));
        if let Some(c) = &clip {
            let c = mags::NewClip {
                id: c,
                mag_id: id,
                relative_path: rel,
                original_filename: rel,
                size: bytes.len() as u64,
                checksum: &sha,
                duration_ms: Some(1000),
                fps: Some("25"),
                width: Some(1920),
                height: Some(1080),
                audio_streams: Some(1),
                audio_channels: Some("2"),
                proxy_status: mags::ProxyStatus::None,
                now: NOW,
                seq: 1,
            };
            mags::insert_clip(&s.db, &c).unwrap();
        }
        let role = if clip.is_some() { magvault::probe::Role::Media } else { magvault::probe::Role::Other };
        let f = mags::NewFile {
            mag_id: id,
            rel,
            size: bytes.len() as u64,
            mtime: NOW,
            sha256: &sha,
            role,
            clip_id: clip.as_deref(),
        };
        mags::insert_file(&s.db, &f).unwrap();
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, bytes).unwrap();
    }
    let rec = magvault::catalog::load_record(&s.db, id).unwrap().unwrap();
    let card = magvault::catalog::card_from_record(&rec, None).render().unwrap();
    std::fs::write(dir.join(magvault::magcard::FILE_NAME), card).unwrap();
    dir
}

/// SHA-256 of `bytes`, as the manifest stores it.
/// The id of the clip made from file `i` of mag `id`: a UUID when the mag's is one (the
/// mag's with a first group of its own).
pub fn clip_id(id: &str, i: usize) -> String {
    match id.get(8..) {
        Some(rest) if id.len() == 36 => format!("c11b{i:04x}{rest}"),
        _ => format!("{id}-clip{i}"),
    }
}

pub fn sha256(bytes: &[u8]) -> String {
    let mut h = magvault::hash::Sha256::new();
    h.update(bytes);
    magvault::hash::hex(&h.finalize())
}

/// A request for `action` with the fields `fill` sets.
pub fn request(action: RequestAction, fill: impl FnOnce(&mut Request)) -> Request {
    let mut r = Request::new(action).unwrap();
    fill(&mut r);
    r
}

/// Put a request into this account's spool as it is (the admin's: the tests run as the
/// account that owns the database): no `seq:` unless the request has one
/// (`projects::submit` also gives it the spool's next number).
pub fn queue(s: &Server, r: &Request) -> PathBuf {
    let path = projects::my_spool(&s.cfg).join(format!("{}.req", r.id));
    std::fs::write(&path, r.render()).unwrap();
    path
}

/// Queue one request, let serve's spool pass apply it, and return serve's answer.
pub fn apply(s: &Server, r: &Request) -> Outcome {
    queue(s, r);
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 1, "one request handled");
    projects::result(&s.cfg, &r.id).expect("serve answers every request")
}

/// Everything in the daily log files (empty when there are none).
pub fn log_text(dir: &Path) -> String {
    let Ok(rd) = std::fs::read_dir(dir) else { return String::new() };
    let mut files: Vec<PathBuf> =
        rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "log")).collect();
    files.sort();
    files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect()
}

/// The log lines at `level` (`INFO`, `WARN`, `ERROR`) from `module`.
pub fn log_lines(s: &Server, level: &str, module: &str) -> Vec<String> {
    let tag = format!("  {level:<5}  {module:<8}  ");
    log_text(&s.cfg.paths.logs).lines().filter(|l| l.contains(&tag)).map(String::from).collect()
}

/// Records what a pipeline tells the operator. A question is refused: these tests run the
/// pipelines as `--yes` would.
#[derive(Default)]
pub struct Recorder {
    pub lines: std::sync::Mutex<Vec<String>>,
    pub progress: std::sync::Mutex<Vec<(String, u64, u64)>>,
    pub ended: std::sync::Mutex<Vec<(String, u64, u64)>>,
}

impl magvault::ui::Ui for Recorder {
    fn say(&self, line: &str) {
        self.lines.lock().unwrap().push(line.into());
    }
    fn progress_every(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::ZERO)
    }
    fn progress(&self, label: &str, done: u64, total: u64) {
        self.progress.lock().unwrap().push((label.into(), done, total));
    }
    fn progress_end(&self, label: &str, done: u64, total: u64) {
        self.ended.lock().unwrap().push((label.into(), done, total));
    }
    fn pass_through(&self, _raw: &[u8]) -> bool {
        false
    }
    fn confirm(&self, question: &str) -> magvault::error::Result<bool> {
        magvault::bail!("unexpected question: {question}")
    }
    fn choose(&self, question: &str, _options: &[&str]) -> magvault::error::Result<Option<usize>> {
        magvault::bail!("unexpected choice: {question}")
    }
}
