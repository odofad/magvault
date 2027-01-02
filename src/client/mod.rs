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
//! `field_sets` (the mounted field sets as this login has them), `sync`, `staging` (the local staging cache), `temps` (offline temp projects), `issues`
//! (the issue queue), `outbox` (Logging's changes on their way to serve), `logging` (what Logging
//! reads: the catalogue's copy with those changes over it), `proxies` (what it plays: the proxy
//! cache).

mod caches;
pub mod client_ingest;
mod field_sets;
mod issues;
pub mod lately;
pub mod logging;
pub mod outbox;
pub mod proxies;
pub mod staging;
pub mod state;
pub mod sync;
pub mod temps;
mod transport;

pub use caches::{
    check_server_camera, choose_project, locations, people, pick_lists, project_requirements, projects,
    projects_read_at, remember_place, remember_project, requirements, role, server_cameras, with_server_short_names,
    Locations, People, Synced,
};
pub use field_sets::{field_sets, mark_sent, open_for_all, set_to_fill, sets_on};
pub use issues::{finish_issues, queue_issue, Issues};
pub use transport::{parse_serve, Hello, ServerStatus, Transport, COMMITTER_DOWN};

/// Temp files in the config folder of cache writes killed before their rename (a TUI closed
/// mid-write); each removed one is logged.
pub fn sweep_temps(cc: &crate::config::ClientConfig, log: &crate::log::Log) {
    for name in crate::textfile::sweep_temps(&cc.dir) {
        log.info("system", &format!("left-over temp file removed: {name}"));
    }
}

#[cfg(test)]
mod tests {
    use crate::ingest;

    #[test]
    fn rsync_progress2_lines() {
        assert_eq!(
            ingest::parse_progress2("     1,000,000  50%    1.00MB/s    0:00:01 (xfr#1, to-chk=1/2)"),
            Some((1_000_000, 2_000_000))
        );
        assert_eq!(ingest::parse_progress2("        32,768 100%  1.00MB/s"), Some((32_768, 32_768)));
        assert_eq!(ingest::parse_progress2("sending incremental file list"), None);
    }
}
