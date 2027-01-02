//! Every file a client keeps between runs, by name, with what it holds (maintainability
//! audit 2026-12-19, B12). A module reads and writes its file through `X.at(cc)`; none builds
//! a client path of its own. PLAN.md D41 moves these into MagStudio's per-user layout in
//! Phase 8: that is one change here, plus a move step.
//!
//! The state files people's work lives in (`temp-projects.txt`, `dumps.txt`, `synced`) are
//! changed only through `textfile::rewrite` (one lock per change, no write over a file it
//! cannot read or one from a newer build; B2). The caches are copies of the server's lists,
//! written whole when the server answers and read as empty when they cannot be read.

use crate::config::ClientConfig;
use std::path::{Path, PathBuf};

/// A file in the client's config folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateFile {
    pub name: &'static str,
    /// What it holds, for the docs and the tests.
    pub what: &'static str,
}

impl StateFile {
    pub fn at(self, cc: &ClientConfig) -> PathBuf {
        cc.dir.join(self.name)
    }

    /// In a folder that is not a client config (a test's, the issue queue's own).
    pub fn in_dir(self, dir: &Path) -> PathBuf {
        dir.join(self.name)
    }
}

/// Projects and temps made on this client, until the server knows them
/// (`magvault-temp-projects/1`).
pub const TEMPS: StateFile = StateFile { name: "temp-projects.txt", what: "the projects made here" };
/// Every card dumped here, so a card is never dumped twice by mistake (`magvault-dumps/1`).
pub const DUMPS: StateFile = StateFile { name: "dumps.txt", what: "the dump ledger" };
/// Lines for the server log, queued until the gate takes them (`magvault-issues/1`).
pub const ISSUES: StateFile = StateFile { name: "issues.pending", what: "log lines waiting for the server" };
/// The server's open projects, as last read (`magvault-projects/1`).
pub const PROJECTS_CACHE: StateFile = StateFile { name: "projects.cache", what: "the server's projects" };
/// Each project's requirements, as last read (`magvault-requirements/1`).
pub const REQUIREMENTS_CACHE: StateFile =
    StateFile { name: "requirements.cache", what: "the server's project requirements" };
/// The server's camera profiles, as last read (`magvault-cameras/2`).
pub const CAMERAS_CACHE: StateFile = StateFile { name: "cameras.cache", what: "the server's camera profiles" };
/// What this client's key may do, as last read (`magvault-role/1`).
pub const ROLE_CACHE: StateFile = StateFile { name: "role.cache", what: "this key's role" };
/// Mags assigned to the client's projects, for the pull-back (`magvault-assignments/2`).
pub const ASSIGNMENTS_CACHE: StateFile = StateFile { name: "assignments.cache", what: "the server's mag assignments" };
/// The server's locations, as last read (`magvault-locations/1`); its time is when this
/// client last synced the list (PLAN.md D37: the SOP checks it before a shoot).
pub const LOCATIONS_CACHE: StateFile = StateFile { name: "locations.cache", what: "the server's locations" };
/// The server's people list, as last read (`magvault-people/1`, PLAN.md D39).
pub const PEOPLE_CACHE: StateFile = StateFile { name: "people.cache", what: "the server's people list" };

/// The server's catalogue (`magvault-catalogue/1`, PLAN.md D41): what this client logs from.
pub const CATALOGUE: StateFile = StateFile { name: "catalogue-1.sqlite", what: "the server's catalogue" };

/// The changes made in Logging here, a file each, until the catalogue has them
/// (`magvault-outbox/1`, PLAN.md D41).
pub const OUTBOX: StateFile = StateFile { name: "outbox", what: "Logging's changes on their way to the server" };

/// The animals last picked in Logging here (`magvault-recent-animals/1`, PLAN.md D60).
pub const RECENT_ANIMALS: StateFile = StateFile { name: "recent-animals.txt", what: "the animals last picked here" };

/// What a description had before the one saved because the window closed
/// (`magvault-logging-closed/1`, PLAN.md D67).
pub const LOGGING_CLOSED: StateFile =
    StateFile { name: "logging-closed.txt", what: "what Ctrl+Z takes back after a closed window" };

/// What happened to the mags here, for the dashboard (`magvault-lately/1`, PLAN.md D65).
pub const LATELY: StateFile = StateFile { name: "lately.txt", what: "what happened to the mags lately" };

/// The mags sent from field sets this login cannot write (`magvault-sent/1`, PLAN.md D86).
pub const SENT: StateFile = StateFile { name: "sent.txt", what: "the mags sent from another login's field sets" };

/// Every client state file.
pub const FILES: [StateFile; 16] = [
    TEMPS,
    DUMPS,
    ISSUES,
    PROJECTS_CACHE,
    REQUIREMENTS_CACHE,
    CAMERAS_CACHE,
    ROLE_CACHE,
    ASSIGNMENTS_CACHE,
    LOCATIONS_CACHE,
    PEOPLE_CACHE,
    CATALOGUE,
    OUTBOX,
    RECENT_ANIMALS,
    LOGGING_CLOSED,
    LATELY,
    SENT,
];

/// The client's folder on a staging disk: what is on that disk travels with it.
pub const STAGING_DIR: &str = ".magvault";
/// The mags on this staging disk the server has committed (`magvault-synced/1`).
pub const SYNCED: &str = "synced";

/// `<staging>/.magvault/synced`.
pub fn synced(staging: &Path) -> PathBuf {
    staging.join(STAGING_DIR).join(SYNCED)
}

/// The socket of the shared SSH connection to the server (OpenSSH's `ControlPath`; `%C` is
/// a 40-character hash of the host, port and user). It lives only while a connection does.
pub const SSH_CONTROL: &str = "ssh-%C";

/// Where the shared SSH connection's socket goes, or `None` when the folder's path is too
/// long for one: a Unix socket path holds about 104 bytes, and ssh adds a 17-character
/// suffix while it makes the socket. Without it, each call opens its own connection.
pub fn ssh_control(cc: &ClientConfig) -> Option<PathBuf> {
    let path = cc.dir.join(SSH_CONTROL);
    let expanded = path.as_os_str().len() - "%C".len() + 40;
    (expanded + 17 <= 100).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_files_keep_the_names_existing_clients_already_have() {
        let names: Vec<&str> = FILES.iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            [
                "temp-projects.txt",
                "dumps.txt",
                "issues.pending",
                "projects.cache",
                "requirements.cache",
                "cameras.cache",
                "role.cache",
                "assignments.cache",
                "locations.cache",
                "people.cache",
                "catalogue-1.sqlite",
                "outbox",
                "recent-animals.txt",
                "logging-closed.txt",
                "lately.txt",
                "sent.txt"
            ]
        );
        assert!(FILES.iter().all(|f| !f.what.is_empty()));
        assert_eq!(synced(Path::new("/stage")), Path::new("/stage/.magvault/synced"));
    }

    #[test]
    fn the_ssh_socket_is_in_the_client_folder_unless_its_path_is_too_long() {
        let mut cc = ClientConfig::for_tests(Path::new("/home/dit/.config/magvault"));
        assert_eq!(ssh_control(&cc), Some(PathBuf::from("/home/dit/.config/magvault/ssh-%C")));
        cc.dir = PathBuf::from(format!("/home/{}/magvault", "d".repeat(40)));
        assert_eq!(ssh_control(&cc), None, "too long for a socket: each call connects on its own");
    }
}
