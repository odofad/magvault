//! The client side: the transport to the server's gate, the client ingest, sync, the
//! staging cache, temp projects, the caches of what the server publishes, and the issue
//! queue.
//!
//! Client issues (PLAN.md "Client issues on the server log"): operational problems and,
//! with debug on, DEBUG lines are queued in `<config>/issues.pending` and sent with the
//! gate's `log` verb when the gate answers. Bounded, identical lines rate-limited.
//!
//! Files: `transport` (the gate over ssh, or the local test transport), `caches` (what the
//! server publishes, cached for offline use, and the project choice), `client_ingest`,
//! `sync`, `staging` (the local staging cache), `temps` (offline temp projects); the issue
//! queue is here.

mod caches;
pub mod client_ingest;
pub mod staging;
pub mod sync;
pub mod temps;
mod transport;

pub use caches::{
    check_server_camera, choose_project, parse_cameras, parse_projects, parse_requirements, producer_role,
    project_requirements, projects, remember_project, render_cameras, requirements, server_cameras, ServerCamera,
};
pub use transport::{parse_serve, ServerStatus, Transport, COMMITTER_DOWN};

use crate::config::ClientConfig;
use crate::log::Level;
use std::path::PathBuf;
use std::time::{Duration, Instant};

// ---- client issues → server log ----------------------------------------------------------

const ISSUES_FILE: &str = "issues.pending";
const ISSUES_MAX_LINES: usize = 200;
const SAME_LINE_SECONDS: u64 = 60;

struct Issues {
    path: PathBuf,
    recent: std::collections::HashMap<String, Instant>,
    dropped: usize,
}

static ISSUES: std::sync::Mutex<Option<Issues>> = std::sync::Mutex::new(None);

/// Start the client-issue queue for this run; DEBUG lines are queued too (log forwarder).
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn start_issues(cc: &ClientConfig) {
    *ISSUES.lock().unwrap() = Some(Issues { path: cc.dir.join(ISSUES_FILE), recent: Default::default(), dropped: 0 });
    crate::log::set_forward(Some(|level, module, msg| queue_issue(level, &format!("{module}: {msg}"))));
}

/// Queue an operational problem (or a DEBUG line) for the server log. Never secrets: the
/// callers pass Magvault's own messages; the server cleans each line again.
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn queue_issue(level: Level, msg: &str) {
    let mut g = ISSUES.lock().unwrap();
    let Some(q) = g.as_mut() else { return };
    let key = format!("{} {msg}", level.as_str());
    if q.recent.get(&key).is_some_and(|t| t.elapsed() < Duration::from_secs(SAME_LINE_SECONDS)) {
        return;
    }
    q.recent.insert(key, Instant::now());
    let existing = std::fs::read_to_string(&q.path).map(|t| t.lines().count()).unwrap_or(0);
    if existing >= ISSUES_MAX_LINES {
        q.dropped += 1;
        return;
    }
    let line = format!(
        "{} [{}] {}\n",
        level.as_str(),
        crate::time::iso_utc(crate::time::now_secs()),
        crate::gate::clean_line(msg)
    );
    use std::io::Write;
    // Best effort: the issue is already in the client log; only its copy for the server is lost.
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&q.path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}

/// Send queued lines with the gate's `log` verb (best effort; kept on failure).
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn flush_issues(t: &Transport) {
    let (path, dropped) = {
        let mut g = ISSUES.lock().unwrap();
        let Some(q) = g.as_mut() else { return };
        (q.path.clone(), std::mem::take(&mut q.dropped))
    };
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    if dropped > 0 {
        text.push_str(&format!("WARN {dropped} more client line(s) dropped (client queue full)\n"));
    }
    if text.trim().is_empty() {
        return;
    }
    let sending = path.with_extension("sending");
    if std::fs::rename(&path, &sending).is_err() && dropped == 0 {
        return;
    }
    // Not through `call` (its DEBUG line would queue another line while sending).
    let ok = t.call_input("log", Some(&text)).is_ok();
    if ok {
        // Already sent; a leftover file is sent again next time (the server log may show it twice).
        let _ = std::fs::remove_file(&sending);
    } else {
        // Put the lines back in front of anything queued meanwhile.
        let newer = std::fs::read_to_string(&path).unwrap_or_default();
        // Best effort: the lines stay in the sending file, which is retried next time.
        let _ = std::fs::write(&path, format!("{}{newer}", std::fs::read_to_string(&sending).unwrap_or_default()));
        // Already sent; a leftover file is sent again next time (the server log may show it twice).
        let _ = std::fs::remove_file(&sending);
    }
}

/// End of a client command: send what is still queued if the server answers.
pub fn finish_issues(cc: &ClientConfig) {
    let has = std::fs::metadata(cc.dir.join(ISSUES_FILE)).map(|m| m.len() > 0).unwrap_or(false);
    if has {
        if let Some(t) = Transport::new(cc) {
            // Without the forwarder: a failed send must not queue more lines.
            crate::log::set_forward(None);
            flush_issues(&t);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ingest;
    use std::path::Path;

    #[test]
    fn rsync_progress2_lines() {
        assert_eq!(
            ingest::parse_progress2("     1,000,000  50%    1.00MB/s    0:00:01 (xfr#1, to-chk=1/2)"),
            Some((1_000_000, 2_000_000))
        );
        assert_eq!(ingest::parse_progress2("        32,768 100%  1.00MB/s"), Some((32_768, 32_768)));
        assert_eq!(ingest::parse_progress2("sending incremental file list"), None);
    }

    #[test]
    fn debug_setting_yes_no() {
        let f = Path::new("magvault.conf");
        assert!(!crate::config::debug_setting(None, f).unwrap());
        assert!(crate::config::debug_setting(Some("yes"), f).unwrap());
        assert!(!crate::config::debug_setting(Some("no"), f).unwrap());
        assert!(crate::config::debug_setting(Some("maybe"), f).is_err());
    }
}
