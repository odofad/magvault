//! Client issues on the server log (PLAN.md "Client issues on the server log"): operational
//! problems and, with debug on, DEBUG lines are queued in `<config>/issues.pending` and sent
//! with the gate's `log` verb when the gate answers. Bounded, identical lines rate-limited.
//!
//! The queue belongs to one client run (decision Q4: no global): the client command starts
//! it and carries it in its config, so everything that has the config can queue a line; the
//! TUI's threads share it through their copies of the config.

use super::Transport;
use crate::config::ClientConfig;
use crate::log::Level;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The version line (rulebook §17) of `issues.pending`, its first line; a queue without it
/// (written by an older build) is read too. The gate's `log` verb gets the queued lines only.
pub const ISSUES_FORMAT: &str = "magvault-issues/1";
const ISSUES_MAX_LINES: usize = 200;
const SAME_LINE_SECONDS: u64 = 60;

/// The issue queue of one client run.
#[derive(Clone)]
pub struct Issues(Arc<Mutex<Queue>>);

struct Queue {
    path: PathBuf,
    recent: HashMap<String, Instant>,
    dropped: usize,
}

impl std::fmt::Debug for Issues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Issues({})", crate::util::lock(&self.0).path.display())
    }
}

impl Issues {
    /// Start the queue in the client's config folder; DEBUG lines are queued too (the log's
    /// forwarder).
    pub fn start(dir: &Path) -> Issues {
        let q = Issues::new(dir);
        let fwd = q.clone();
        crate::log::set_forward(Some(Arc::new(move |level, module, msg| {
            fwd.queue(level, &format!("{module}: {msg}"))
        })));
        q
    }

    /// A queue in the client's config folder, without the log's forwarder.
    pub fn new(dir: &Path) -> Issues {
        Issues(Arc::new(Mutex::new(Queue {
            path: super::state::ISSUES.in_dir(dir),
            recent: HashMap::new(),
            dropped: 0,
        })))
    }

    /// Queue an operational problem (or a DEBUG line) for the server log. Never secrets: the
    /// callers pass Magvault's own messages; the server cleans each line again.
    pub fn queue(&self, level: Level, msg: &str) {
        let mut q = crate::util::lock(&self.0);
        let key = format!("{} {msg}", level.as_str());
        if q.recent.get(&key).is_some_and(|t| t.elapsed() < Duration::from_secs(SAME_LINE_SECONDS)) {
            return;
        }
        q.recent.insert(key, Instant::now());
        let existing = std::fs::read_to_string(&q.path).map(|t| queued(&t).lines().count()).unwrap_or(0);
        if existing >= ISSUES_MAX_LINES {
            q.dropped += 1;
            return;
        }
        let mut line = format!(
            "{} [{}] {}\n",
            level.as_str(),
            crate::time::iso_utc(crate::time::now_secs()),
            crate::gate::clean_line(msg)
        );
        // A new queue starts with its version line.
        if std::fs::metadata(&q.path).map(|m| m.len() == 0).unwrap_or(true) {
            line.insert_str(0, &crate::textfile::version_line(ISSUES_FORMAT));
        }
        use std::io::Write;
        // Best effort: the issue is already in the client log; only its copy for the server is lost.
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&q.path)
            .and_then(|mut f| f.write_all(line.as_bytes()));
    }

    /// Send queued lines with the gate's `log` verb (best effort; kept on failure).
    pub fn flush(&self, t: &Transport) {
        let (path, dropped) = {
            let mut q = crate::util::lock(&self.0);
            (q.path.clone(), std::mem::take(&mut q.dropped))
        };
        let sending = path.with_extension("sending");
        // A sending file left by a flush that did not finish goes back in front of the queue;
        // the next flush would otherwise rename the queue over it and lose its lines.
        if !put_back(&path, &sending) {
            return;
        }
        let Some(queued) = read_or_empty(&path) else { return };
        let text = to_send(&queued, dropped);
        if text.trim().is_empty() {
            return;
        }
        if std::fs::rename(&path, &sending).is_err() && dropped == 0 {
            return;
        }
        // Not through `call` (its DEBUG line would queue another line while sending).
        if t.call_input("log", Some(&text)).is_ok() {
            // Sent. A leftover file (the remove failed) is sent again next time: the server
            // log may show those lines twice, but none is lost.
            let _ = std::fs::remove_file(&sending);
        } else {
            // Not sent: the lines go back in front of anything queued meanwhile, or stay in
            // the sending file for the next flush.
            put_back(&path, &sending);
        }
    }
}

/// Put the lines of `sending` (if there is one) back in front of the queue at `path`, and
/// remove it only once they are there. False when that could not be done: the sending file
/// stays, and nothing else is sent now.
fn put_back(path: &std::path::Path, sending: &std::path::Path) -> bool {
    let Some(unsent) = read_or_empty(sending) else { return false };
    if unsent.is_empty() {
        return true;
    }
    let Some(newer) = read_or_empty(path) else { return false };
    if std::fs::write(path, requeue(&unsent, &newer)).is_err() {
        return false;
    }
    // The lines are back in the queue; a sending file left now is sent twice, not lost.
    let _ = std::fs::remove_file(sending);
    true
}

/// A file's text: empty when there is none; `None` when it is there but cannot be read.
fn read_or_empty(path: &std::path::Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

/// The queued lines of a queue file, without its version line. A queue in another format
/// version is taken whole: the gate drops the lines it cannot read.
fn queued(text: &str) -> &str {
    crate::textfile::versioned(text, ISSUES_FORMAT).unwrap_or(text)
}

/// What the gate's `log` verb gets: the queued lines, and a line for those dropped.
fn to_send(text: &str, dropped: usize) -> String {
    let mut text = queued(text).to_string();
    if dropped > 0 {
        text.push_str(&format!(
            "WARN {lines} dropped (client queue full)\n",
            lines = crate::util::count(dropped, "more client line")
        ));
    }
    text
}

/// The queue after a failed send: the unsent lines in front of those queued meanwhile,
/// under one version line.
fn requeue(unsent: &str, newer: &str) -> String {
    format!("{}{}{}", crate::textfile::version_line(ISSUES_FORMAT), queued(unsent), queued(newer))
}

/// Queue a line in this run's queue (nothing when the run has none: tests, `init`).
pub fn queue_issue(cc: &ClientConfig, level: Level, msg: &str) {
    if let Some(q) = &cc.issues {
        q.queue(level, msg);
    }
}

/// End of a client command: send what is still queued if the server answers.
pub fn finish_issues(cc: &ClientConfig) {
    let queue = super::state::ISSUES.at(cc);
    let has =
        std::fs::metadata(&queue).map(|m| m.len() > 0).unwrap_or(false) || queue.with_extension("sending").exists();
    if has {
        if let (Some(t), Some(q)) = (Transport::new(cc), &cc.issues) {
            // Without the forwarder: a failed send must not queue more lines.
            crate::log::set_forward(None);
            q.flush(&t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn lines_left_in_a_sending_file_go_back_in_front_and_are_not_lost() {
        let dir = testkit::scratch("issues-put-back");
        let (path, sending) = (
            crate::client::state::ISSUES.in_dir(&dir),
            crate::client::state::ISSUES.in_dir(&dir).with_extension("sending"),
        );
        std::fs::write(&sending, "format: magvault-issues/1\nWARN [t] old\n").unwrap();
        std::fs::write(&path, "format: magvault-issues/1\nWARN [t] new\n").unwrap();
        assert!(put_back(&path, &sending));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "format: magvault-issues/1\nWARN [t] old\nWARN [t] new\n");
        assert!(!sending.exists(), "removed once its lines are back");
        // The queue cannot be read: the sending file stays, nothing is written over.
        std::fs::write(&sending, "WARN [t] kept\n").unwrap();
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(!put_back(&path, &sending));
        assert_eq!(std::fs::read_to_string(&sending).unwrap(), "WARN [t] kept\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The queued lines; a queue file starts with its version line.
    fn lines(dir: &Path) -> Vec<String> {
        let text = std::fs::read_to_string(crate::client::state::ISSUES.in_dir(dir)).unwrap_or_default();
        if !text.is_empty() {
            assert!(text.starts_with("format: magvault-issues/1\n"), "{text}");
        }
        queued(&text).lines().map(str::to_string).collect()
    }

    #[test]
    fn the_gate_gets_the_queued_lines_and_a_failed_send_keeps_one_version_line() {
        let a = "WARN [2026-12-08T10:00:00Z] one\n";
        let b = "ERROR [2026-12-08T10:01:00Z] two\n";
        let with = |t: &str| format!("format: {ISSUES_FORMAT}\n{t}");
        // With and without the version line (a queue from an older build), the same lines.
        assert_eq!(to_send(&with(a), 0), a);
        assert_eq!(to_send(a, 0), a);
        assert_eq!(to_send(&with(a), 2), format!("{a}WARN 2 more client lines dropped (client queue full)\n"));
        assert_eq!(requeue(&with(a), &with(b)), with(&format!("{a}{b}")));
        assert_eq!(requeue(a, ""), with(a));
    }

    #[test]
    fn a_line_is_queued_once_a_minute_and_the_queue_is_bounded() {
        let dir = testkit::scratch("issues-queue");
        let q = Issues::new(&dir);
        q.queue(Level::Warn, "server up, committer down; sync waiting");
        q.queue(Level::Warn, "server up, committer down; sync waiting");
        q.queue(Level::Error, "server up, committer down; sync waiting");
        q.queue(Level::Warn, "a card\nwith a newline");
        let got = lines(&dir);
        assert_eq!(got.len(), 3, "the same line again within a minute is not queued: {got:?}");
        assert!(got[0].starts_with("WARN [") && got[0].ends_with("] server up, committer down; sync waiting"));
        assert!(got[1].starts_with("ERROR ["), "another level is another line");
        assert!(!got[2].contains('\n') && got[2].ends_with("with a newline"), "{}", got[2]);
        for i in 0..ISSUES_MAX_LINES {
            q.queue(Level::Debug, &format!("line {i}"));
        }
        assert_eq!(lines(&dir).len(), ISSUES_MAX_LINES, "bounded");
        assert_eq!(crate::util::lock(&q.0).dropped, 3, "the lines past the bound are counted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_run_without_a_queue_queues_nothing_and_copies_share_one_queue() {
        let dir = testkit::scratch("issues-run");
        let mut cc = ClientConfig::for_tests(&dir);
        queue_issue(&cc, Level::Warn, "not queued");
        assert!(lines(&dir).is_empty());
        cc.issues = Some(Issues::new(&dir));
        let copy = cc.clone();
        queue_issue(&cc, Level::Warn, "queued once");
        queue_issue(&copy, Level::Warn, "queued once");
        assert_eq!(lines(&dir).len(), 1, "the TUI's threads share the run's queue");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
