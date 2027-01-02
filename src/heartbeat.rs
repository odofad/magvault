//! serve's heartbeat: that it runs, and what it is doing. Every 2 s `alive <unix> <pid> <state>`
//! goes into the results folders; the gate reads it ([`crate::gate::serve_state`], [`reading`]).

use crate::access::came::Came;
use crate::ui::Ui;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The state while an upload is checked and committed: `committing <folder>`, and while its
/// files are read `committing <folder> <bytes read> <bytes in all>`.
const COMMITTING: &str = "committing";

/// Heartbeat for clients (`gate::serve_state`): written every 2 s by a thread while serve
/// runs, with what it is doing; `stopped` when it ends.
pub struct Heartbeat {
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<String>>,
    thread: Option<std::thread::JoinHandle<()>>,
    paths: Vec<PathBuf>,
}

impl Heartbeat {
    /// One heartbeat file per results folder: the clients' (gate) and the producer's (the
    /// Project manager), so neither needs to read the other's folder.
    pub fn start(results: &[&Path]) -> Heartbeat {
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new("idle".to_string()));
        let paths: Vec<PathBuf> = results.iter().map(|r| r.join(crate::layout::ALIVE_FILE)).collect();
        let (s2, st2, p2) = (stop.clone(), state.clone(), paths.clone());
        let thread = std::thread::spawn(move || {
            while !s2.load(Ordering::SeqCst) {
                let line =
                    format!("alive {} {} {}\n", crate::time::now_secs(), std::process::id(), crate::util::lock(&st2));
                for p in &p2 {
                    // The heartbeat is rewritten every 2 s; one missed beat is within its 10 s margin.
                    let _ = crate::textfile::replace_quickly(p, line.as_bytes(), crate::layout::SHARED_FILE);
                }
                for _ in 0..20 {
                    if s2.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Heartbeat { stop, state, thread: Some(thread), paths }
    }
    pub fn set(&self, s: &str) {
        *crate::util::lock(&self.state) = s.to_string();
    }
}

impl Drop for Heartbeat {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            // The heartbeat thread only writes files; a panic there has nothing to hand back.
            let _ = t.join();
        }
        for p in &self.paths {
            // Best effort at shutdown: without it the heartbeat goes stale and reads as down.
            let _ = crate::textfile::replace_quickly(
                p,
                format!("stopped {}\n", crate::time::now_secs()).as_bytes(),
                crate::layout::SHARED_FILE,
            );
        }
    }
}

impl Heartbeat {
    /// The [`Ui`] of a commit: how far it has read `folder`, which `came` sent, goes into the
    /// heartbeat.
    pub fn committing<'a>(&'a self, folder: &'a str, came: Came) -> Committing<'a> {
        self.set(&format!("{COMMITTING} {folder}"));
        Committing { beat: self, folder, came }
    }
}

pub struct Committing<'a> {
    beat: &'a Heartbeat,
    pub folder: &'a str,
    pub came: Came,
}

impl Ui for Committing<'_> {
    fn say(&self, line: &str) {
        crate::out::Out.say(line);
    }
    fn progress_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }
    fn progress(&self, label: &str, done: u64, total: u64) {
        self.beat.set(&format!("{COMMITTING} {} {done} {total}", self.folder));
        if crate::out::Out.progress_every().is_some() {
            crate::out::Out.progress(label, done, total);
        }
    }
    fn progress_end(&self, label: &str, done: u64, total: u64) {
        self.beat.set(&format!("{COMMITTING} {}", self.folder));
        crate::out::Out.progress_end(label, done, total);
    }
    fn pass_through(&self, raw: &[u8]) -> bool {
        crate::out::Out.pass_through(raw)
    }
    fn confirm(&self, question: &str) -> crate::error::Result<bool> {
        crate::out::Out.confirm(question)
    }
    fn choose(&self, question: &str, options: &[&str]) -> crate::error::Result<Option<usize>> {
        crate::out::Out.choose(question, options)
    }
}

/// How much of `folder` serve has read for its check, by the heartbeat in `results`: the
/// bytes, and all of them. `None` when it reads nothing of it now.
pub fn reading(results: &Path, folder: &str) -> Option<(u64, u64)> {
    // `serve_state` says why there is no heartbeat, or that it cannot be read.
    let Ok(text) = std::fs::read_to_string(results.join(crate::layout::ALIVE_FILE)) else { return None };
    match text.split_whitespace().collect::<Vec<_>>()[..] {
        ["alive", _, _, COMMITTING, f, done, total] if f == folder => Some((done.parse().ok()?, total.parse().ok()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heartbeat_says_how_far_an_upload_is_read() {
        let d = crate::testkit::scratch("heartbeat-reading");
        let now = |want: Option<(u64, u64)>| {
            let end = std::time::Instant::now() + Duration::from_secs(20);
            while reading(&d, "a") != want {
                assert!(std::time::Instant::now() < end, "{:?}", reading(&d, "a"));
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        assert_eq!(reading(&d, "a"), None, "no serve");
        let beat = Heartbeat::start(&[&d]);
        let ui = beat.committing("a", Came::default());
        ui.progress("verifying upload", 5, 20);
        now(Some((5, 20)));
        assert_eq!(reading(&d, "b"), None, "another mag");
        assert!(crate::gate::serve_state(&d).is_alive());
        ui.progress_end("verifying upload", 20, 20);
        now(None);
        drop(beat);
        assert_eq!(reading(&d, "a"), None);
    }
}
