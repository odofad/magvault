//! Every folder and published file Magvault keeps under the incoming root, with its mode:
//! the spools requests arrive in, the folders serve answers in, and the files clients read.
//! serve makes the folders ([`FOLDERS`]); serve, the gate, the CLI and the TUIs find them
//! here.
//!
//! PLAN D42 moves the spools and answers into `event_folder/inbox|answers` with MagStudio's
//! layout; that is a change here. Phase 9's install checks read [`FOLDERS`].
//!
//! Owners and groups are in `docs/sop/` (the admin account, `magvault-producer`,
//! `magvault-spool`).

use crate::config::Config;
use std::path::PathBuf;

/// A folder serve makes under the incoming root, with its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Folder {
    pub name: &'static str,
    pub mode: u32,
    /// What it holds, for install checks and the docs.
    pub what: &'static str,
}

impl Folder {
    pub fn at(&self, cfg: &Config) -> PathBuf {
        cfg.paths.incoming.join(self.name)
    }
}

/// The admin's requests: serve's account only (security review 2026-12-12, S2). Admin-only
/// requests are taken from here and nowhere else.
pub const ADMIN_SPOOL: Folder = Folder { name: ".admin", mode: 0o700, what: "the admin's requests" };

/// The producers' requests: sticky, so no account renames or removes another's request.
pub const PRODUCER_SPOOL: Folder = Folder { name: ".producer", mode: 0o3770, what: "the producers' requests" };

/// serve's answers to the admin's and the producers' requests, and their heartbeat.
pub const PRODUCER_ANSWERS: Folder =
    Folder { name: ".producer-results", mode: 0o2750, what: "serve's answers to the admin and the producers" };

/// One folder per client key ([`CLIENT_FOLDER_MODE`]): its uploads, its Job card and
/// Library requests, its log lines.
pub const CLIENT_SPOOL: Folder =
    Folder { name: ".clients", mode: 0o2770, what: "each client key's uploads and requests" };

/// What clients read: the lists ([`List`]), the heartbeat, and one folder of answers per key.
pub const CLIENT_ANSWERS: Folder =
    Folder { name: ".results", mode: 0o2750, what: "the lists for clients, the heartbeat, answers per key" };

/// Every folder serve makes, in the order it makes them.
pub const FOLDERS: [Folder; 5] = [CLIENT_SPOOL, CLIENT_ANSWERS, PRODUCER_ANSWERS, ADMIN_SPOOL, PRODUCER_SPOOL];

/// A client key's own folder in [`CLIENT_SPOOL`] (the gate makes it) and in
/// [`CLIENT_ANSWERS`] (serve makes it): setgid, the group's.
pub const CLIENT_FOLDER_MODE: u32 = 0o2770;
pub const CLIENT_ANSWERS_MODE: u32 = 0o2750;

/// A client's Job card requests, in its spool folder; their answers are `jobcard-<id>.result`.
pub const JOBCARD: &str = "jobcard";
/// A client's Library requests, likewise.
pub const LIBRARY: &str = "library";

/// serve's heartbeat (`gate::serve_state`), in both answer folders.
pub const ALIVE_FILE: &str = "serve.alive";

/// A client's log lines for the server log, in its spool folder (the gate appends; serve
/// drains it).
pub const CLIENT_LOG: &str = ".client-log";

/// A file serve's group reads: answers, lists, events, the keys file.
pub const SHARED_FILE: u32 = 0o640;
/// A request file: every producer account writes the spool.
pub const REQUEST_FILE: u32 = 0o660;
/// The health file: anyone may read it (outside monitors).
pub const HEALTH_FILE: u32 = 0o644;
/// The event folder for outside scripts (PLAN D29; `events:` in path.conf, not under the
/// incoming root): setgid, the admin gives it a group.
pub const EVENTS_MODE: u32 = 0o2750;

/// A list serve publishes for clients in [`CLIENT_ANSWERS`] (the gate reads it out).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Projects,
    Requirements,
    Cameras,
    Assignments,
    Producers,
    Locations,
    People,
}

impl List {
    pub const ALL: [List; 7] = [
        List::Projects,
        List::Requirements,
        List::Cameras,
        List::Assignments,
        List::Producers,
        List::Locations,
        List::People,
    ];

    pub fn file_name(self) -> &'static str {
        match self {
            List::Projects => "projects.txt",
            List::Requirements => "requirements.txt",
            List::Cameras => "cameras.txt",
            List::Assignments => "assignments.txt",
            List::Producers => "producers.txt",
            List::Locations => "locations.txt",
            List::People => "people.txt",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_and_files_keep_the_names_clients_and_the_gate_already_use() {
        // Wire and disk names (rulebook §8): the gate's key lines and clients name them.
        let names: Vec<&str> = FOLDERS.iter().map(|f| f.name).collect();
        assert_eq!(names, [".clients", ".results", ".producer-results", ".admin", ".producer"]);
        let modes: Vec<u32> = FOLDERS.iter().map(|f| f.mode).collect();
        assert_eq!(modes, [0o2770, 0o2750, 0o2750, 0o700, 0o3770]);
        let lists: Vec<&str> = List::ALL.iter().map(|l| l.file_name()).collect();
        assert_eq!(
            lists,
            [
                "projects.txt",
                "requirements.txt",
                "cameras.txt",
                "assignments.txt",
                "producers.txt",
                "locations.txt",
                "people.txt"
            ]
        );
        assert_eq!((JOBCARD, LIBRARY, ALIVE_FILE, CLIENT_LOG), ("jobcard", "library", "serve.alive", ".client-log"));
    }
}
