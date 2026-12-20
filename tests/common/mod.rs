//! Fixtures for the integration tests (`tests/*.rs`): the crate's own kit
//! (`magvault::testkit`: the server install, projects, mags), and what only these tests need:
//! Project manager requests put straight into the spool (as `projects::submit` does, without
//! asking for a running serve), log lines by level, and a `Ui` that records. Nothing here is
//! a test double. Each test file uses part of it.
#![allow(dead_code)]
// Each test file includes this module on its own and uses part of the kit it re-exports.
#![allow(unused_imports)]
// Test fixtures: a failed setup step should stop the test where it happened (clippy.toml
// allows unwrap in #[test] functions; these helpers are their setup).
#![allow(clippy::unwrap_used)]

use magvault::cardinfo::Requirements;
use magvault::projects::Kind;
use magvault::projects::{self, Outcome, Request, RequestAction};
use std::path::PathBuf;

pub use magvault::testkit::{clip_id, folder, log_text, server, sha256, Server, NOW};

/// A project UUID for test number `n`.
pub fn uuid(n: u32) -> String {
    format!("cce28b9f-0000-4000-8000-{n:012}")
}

pub fn fps(f: u32) -> Requirements {
    Requirements { fps: Some(f), ..Default::default() }
}

/// An open project. `fps` is its required frame rate (none: no requirements).
pub fn project(s: &Server, id: &str, name: &str, kind: Kind, fps: Option<u32>) {
    magvault::testkit::project(&s.db, id, name, kind, fps);
}

/// A mag of `project`: its record (a clip for each `.MP4`), and its folder in `mags/` with
/// the files and a `magcard.txt` rendered from the database.
pub fn mag(s: &Server, id: &str, project: &str, files: &[(&str, &[u8])]) -> PathBuf {
    magvault::testkit::mag_on_disk(s, id, project, files)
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
