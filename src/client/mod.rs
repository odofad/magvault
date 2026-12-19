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
//! `sync`, `staging` (the local staging cache), `temps` (offline temp projects), `issues`
//! (the issue queue).

mod caches;
pub mod client_ingest;
mod issues;
pub mod staging;
pub mod state;
pub mod sync;
pub mod temps;
mod transport;

pub use caches::{
    check_server_camera, choose_project, parse_cameras, parse_projects, parse_requirements, producer_role,
    project_requirements, projects, remember_project, render_cameras, requirements, server_cameras, ServerCamera,
    CAMERAS_FORMAT, PROJECTS_FORMAT, REQUIREMENTS_FORMAT,
};
pub use issues::{finish_issues, queue_issue, Issues};
pub use transport::{parse_serve, ServerStatus, Transport, COMMITTER_DOWN};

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
