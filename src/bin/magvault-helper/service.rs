//! Magvault's service, started again from the dashboard (issue 52, points 1 and 2).
//!
//!   serve-start    the server's own pool opened when it is closed, its folders mounted, and
//!                  the service started. When it stops again at once, its last words are the
//!                  reason.
//!
//! On a server that was set up by hand only the service is started: its drives are not known.

use super::setup::{server_pools, SERVICE};
use super::setup_rules::{config_dir, DATASETS, POINTER};
use super::zmag::capture;
use super::zmag_rules::STEP;
use super::{die, mounts, moved, run};
use std::time::Duration;

/// A service that cannot work says so within this.
const SETTLE: Duration = Duration::from_secs(4);

/// This server's settings are on its own pool, as the setup makes it.
fn is_from_setup() -> bool {
    std::fs::read_to_string(POINTER).is_ok_and(|p| p.trim() == config_dir())
}

/// Mount what of the server's folders is not mounted. How many that were.
fn mount(pool: &str) -> usize {
    let there = |name: &String| capture("zfs", &["list", "-H", "-o", "name", name]).0 == Some(0);
    let shut = |name: &String| !mounts().iter().any(|(source, _)| source == name);
    let names = DATASETS.iter().map(|d| format!("{pool}/{}", d.name)).filter(there).filter(shut);
    names.map(|name| run("zfs", &["mount", &name])).count()
}

/// The last lines the service itself wrote, the newest last.
fn last_words() -> String {
    let of = format!("_SYSTEMD_UNIT={SERVICE}");
    let (_, said) = capture("journalctl", &["--no-pager", "-q", "-o", "cat", "-n", "2", &of]);
    said.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("; ")
}

fn start() {
    if is_from_setup() {
        // One that was updated has its settings there on a pool without the mark.
        let open = mounts().iter().any(|(_, at)| *at == config_dir());
        if !open && server_pools().is_empty() {
            moved::open_own();
        }
        let mounted = server_pools().iter().map(|p| mount(p)).sum::<usize>();
        if mounted > 0 {
            println!("{STEP}{mounted} folders mounted");
        }
    }
    // One that failed too often is not started again until this.
    let _ = capture("systemctl", &["reset-failed", SERVICE]);
    let started = capture("systemctl", &["start", SERVICE]).0 == Some(0);
    std::thread::sleep(SETTLE);
    if !started || capture("systemctl", &["is-active", SERVICE]).1.trim() != "active" {
        let said = last_words();
        let why = if said.is_empty() { "it left no word".to_string() } else { format!("its last words: {said}") };
        die(&format!("the server was started and stopped again; {why}"));
    }
    println!("the server runs");
}

/// Run a verb of the service. Returns false when it is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    match (verb, args) {
        ("serve-start", []) => start(),
        ("serve-start", _) => die("usage: serve-start"),
        _ => return false,
    }
    true
}
