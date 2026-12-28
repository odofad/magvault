//! Every folder and published file Magvault exchanges with its senders, with its mode: the
//! folders requests arrive in, the folders serve answers in, and the files clients read.
//! serve makes the folders ([`FOLDERS`]); serve, the gate, the CLI and the TUIs find them
//! here.
//!
//! With an `event_folder:` in path.conf (PLAN D42, MagStudio's layout) requests are in
//! `inbox/<sender>/` and answers in `answers/<sender>/`. An install without that line keeps
//! them in the hidden folders under the incoming root. Card uploads stay under the incoming
//! root either way: they must be on the mags dataset. Phase 9's install checks read
//! [`FOLDERS`].
//!
//! Owners and groups are in `docs/sop/` (the admin account, `magvault-producer`,
//! `magvault-spool`).

use crate::config::Config;
use std::path::{Path, PathBuf};

/// A folder serve makes, with its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Folder {
    /// Its name under the incoming root, where there is no event folder.
    pub name: &'static str,
    /// Its place in the event folder; `None` stays under the incoming root.
    pub event: Option<&'static str>,
    pub mode: u32,
    /// The group whose accounts use it, where that is not serve's own. serve gives it to a new
    /// folder when it is a member (the server's package sees to that).
    pub group: Option<&'static str>,
    /// What it holds, for install checks and the docs.
    pub what: &'static str,
}

/// The group of the clients' account and of the producers.
const UPLOADS: Option<&str> = Some("magvault-spool");
const PRODUCERS: Option<&str> = Some("magvault-producer");

impl Folder {
    pub fn at(&self, cfg: &Config) -> PathBuf {
        match (&cfg.paths.event_folder, self.event) {
            (Some(root), Some(place)) => root.join(place),
            _ => cfg.paths.incoming.join(self.name),
        }
    }

    /// Where it was before the event folder; `None` when it did not move.
    pub fn before(&self, cfg: &Config) -> Option<PathBuf> {
        let moved = cfg.paths.event_folder.is_some() && self.event.is_some();
        moved.then(|| cfg.paths.incoming.join(self.name))
    }
}

/// The folder clients are answered from **now**. A saved event folder holds only once serve
/// has started with it (its heartbeat is there); until then a client sent there would find
/// no server and no lists.
pub fn client_answers_now(cfg: &Config) -> PathBuf {
    let new = CLIENT_ANSWERS.at(cfg);
    match CLIENT_ANSWERS.before(cfg) {
        Some(old) if old.is_dir() && !new.join(ALIVE_FILE).exists() => old,
        _ => new,
    }
}

/// The admin's requests: serve's account only (security review 2026-12-12, S2). Admin-only
/// requests are taken from here and nowhere else.
pub const ADMIN_SPOOL: Folder =
    Folder { name: ".admin", event: Some("inbox/admin"), mode: 0o700, group: None, what: "the admin's requests" };

/// The producers' requests: sticky, so no account renames or removes another's request.
pub const PRODUCER_SPOOL: Folder = Folder {
    name: ".producer",
    event: Some("inbox/producer"),
    mode: 0o3770,
    group: PRODUCERS,
    what: "the producers' requests",
};

/// serve's answers to the producers' requests, and the local accounts' heartbeat.
pub const PRODUCER_ANSWERS: Folder = Folder {
    name: ".producer-results",
    event: Some("answers/producer"),
    mode: 0o2750,
    group: PRODUCERS,
    what: "serve's answers to the producers",
};

/// serve's answers to the admin's requests: serve's account only, which is the admin's.
/// (Without an event folder they are in the producers' folder, with its mode.)
pub const ADMIN_ANSWERS: Folder = Folder {
    name: ".producer-results",
    event: Some("answers/admin"),
    mode: 0o700,
    group: None,
    what: "serve's answers to the admin",
};

/// One folder per client key ([`CLIENT_FOLDER_MODE`]): its uploads and its log lines (and
/// its Job card requests, without an event folder).
pub const CLIENT_SPOOL: Folder =
    Folder { name: ".clients", event: None, mode: 0o2770, group: UPLOADS, what: "each client key's uploads" };

/// What clients read: the lists ([`List`]), the heartbeat, and one folder of answers per key.
/// Any account may pass through it to its own answers; listing it takes its group.
pub const CLIENT_ANSWERS: Folder = Folder {
    name: ".results",
    event: Some("answers"),
    mode: 0o2751,
    group: UPLOADS,
    what: "the lists for clients, the heartbeat, answers per key",
};

/// Every folder serve makes, in the order it makes them.
pub const FOLDERS: [Folder; 6] =
    [CLIENT_SPOOL, CLIENT_ANSWERS, PRODUCER_ANSWERS, ADMIN_ANSWERS, ADMIN_SPOOL, PRODUCER_SPOOL];

/// The event folder itself: any account may pass through to the parts it may read.
pub const EVENT_FOLDER_MODE: u32 = 0o755;
/// `inbox/`: only serve makes, renames or removes a sender's folder in it, so no account can
/// put a folder of its own where the admin's is (S2). Any account passes through to its own.
pub const INBOX: &str = "inbox";
pub const INBOX_MODE: u32 = 0o751;
/// The senders that are roles, not client keys.
pub use crate::shared::reader_access::ROLES;

/// Where client keys' requests are and how each is answered: serve reads them, the gate
/// writes them. One rule for both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientRequests {
    /// `inbox/<label>/<id>.req`, answered `answers/<label>/<id>.result`.
    Inbox(PathBuf),
    /// Without an event folder: `.clients/<label>/jobcard/<id>.req`, answered
    /// `.results/<label>/jobcard-<id>.result`.
    Spool(PathBuf),
}

impl ClientRequests {
    /// As serve has them.
    pub fn of(cfg: &Config) -> ClientRequests {
        match &cfg.paths.event_folder {
            Some(root) => ClientRequests::Inbox(root.join(INBOX)),
            None => ClientRequests::Spool(CLIENT_SPOOL.at(cfg)),
        }
    }

    /// As the gate finds them from the two folders its key line names (it may run without a
    /// config).
    ///
    /// # Errors
    /// The answers folder cannot be reached: which of the two holds cannot be told.
    pub fn beside(spool: &Path, answers: &Path) -> crate::error::Result<ClientRequests> {
        use crate::error::Context;
        // Through the link the move leaves at `.results`.
        let real = std::fs::canonicalize(answers).ctx(format!("cannot reach {}", answers.display()))?;
        let named = real.file_name().and_then(|n| n.to_str()) == CLIENT_ANSWERS.event;
        let inbox = real.parent().filter(|_| named).map(|p| p.join(INBOX)).filter(|p| p.is_dir());
        Ok(inbox.map_or_else(|| ClientRequests::Spool(spool.to_path_buf()), ClientRequests::Inbox))
    }

    /// The folder with one folder per client key.
    pub fn root(&self) -> &Path {
        match self {
            ClientRequests::Inbox(p) | ClientRequests::Spool(p) => p,
        }
    }

    /// The folder of key `label`'s requests.
    pub fn folder(&self, label: &str) -> PathBuf {
        match self {
            ClientRequests::Inbox(p) => p.join(label),
            ClientRequests::Spool(p) => p.join(label).join(JOBCARD),
        }
    }

    /// The answer to request `id`, in the key's folder of answers.
    pub fn answer_name(&self, id: &str) -> String {
        match self {
            ClientRequests::Inbox(_) => format!("{id}.result"),
            ClientRequests::Spool(_) => format!("{JOBCARD}-{id}.result"),
        }
    }
}

/// A client key's own folder in [`CLIENT_SPOOL`] (the gate makes it), in the inbox and in
/// [`CLIENT_ANSWERS`] (serve makes it): setgid, the group's.
pub const CLIENT_FOLDER_MODE: u32 = 0o2770;
pub const CLIENT_ANSWERS_MODE: u32 = 0o2750;

/// A client's Job card requests in its spool folder, without an event folder; their answers
/// are `jobcard-<id>.result`. (With one they are in `inbox/<label>/`, answered `<id>.result`.)
/// (A client's Library requests went with D35: serve reads no `library/` folder.)
pub const JOBCARD: &str = "jobcard";

/// serve's heartbeat (`gate::serve_state`), in both answer folders.
pub const ALIVE_FILE: &str = "serve.alive";

/// A client's log lines for the server log, in its spool folder (the gate appends; serve
/// drains it).
pub const CLIENT_LOG: &str = ".client-log";

/// Where the gate leaves reader keys' lines for the server log, a folder per key with its
/// [`CLIENT_LOG`] and its lock (PLAN D36). The root helper makes it, as it is the reader
/// account's. The dot keeps it apart from a client key's inbox.
pub const READER_MAILBOX: &str = ".reader-keys";
pub const READER_LOCK: &str = "lock";

/// [`READER_MAILBOX`] in the inbox; `None` without an event folder.
pub fn reader_mailbox(cfg: &Config) -> Option<PathBuf> {
    Some(cfg.paths.event_folder.as_ref()?.join(INBOX).join(READER_MAILBOX))
}

/// The mailbox of the computers that ask to be let in (`crate::join`): `inbox/.join`, which
/// their one account writes, and `answers/.join`, which it reads. The root helper makes both.
pub const JOIN: &str = ".join";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinMail {
    /// The event folder.
    pub root: PathBuf,
}

impl JoinMail {
    /// `None` without an event folder.
    pub fn of(cfg: &Config) -> Option<JoinMail> {
        cfg.paths.event_folder.clone().map(|root| JoinMail { root })
    }

    pub fn inbox(&self) -> PathBuf {
        self.root.join(INBOX).join(JOIN)
    }

    pub fn answers(&self) -> PathBuf {
        self.root.join("answers").join(JOIN)
    }

    /// The letter of the computer whose connection has this id.
    pub fn knock(&self, id: &str) -> PathBuf {
        self.inbox().join(format!("{id}.knock"))
    }

    pub fn answer(&self, id: &str) -> PathBuf {
        self.answers().join(format!("{id}.answer"))
    }

    /// The ids of the computers that wait, the first to come first.
    pub fn knocks(&self) -> Vec<String> {
        let mut all: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(self.inbox())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let id = e.file_name().to_str()?.strip_suffix(".knock")?.to_string();
                // One that went in the meantime is no letter any more.
                let Ok(m) = e.metadata() else { return None };
                Some((m.modified().ok().filter(|_| m.is_file())?, id))
            })
            .collect();
        all.sort();
        all.into_iter().map(|(_, id)| id).collect()
    }

    /// Nothing left in it of an earlier code.
    ///
    /// # Errors
    /// It is not there, or cannot be emptied.
    pub fn empty(&self) -> crate::error::Result<()> {
        use crate::error::Context;
        for dir in [self.inbox(), self.answers()] {
            let what = "this server is not ready to let a computer in";
            for e in std::fs::read_dir(&dir).ctx(what)? {
                std::fs::remove_file(e.ctx(what)?.path()).ctx(what)?;
            }
        }
        Ok(())
    }
}

/// A file serve's group reads: answers, lists, events, the keys file.
pub const SHARED_FILE: u32 = 0o640;
/// serve's answer to a reader key: in the key's own folder, which no other account enters,
/// and whose account is not in serve's group.
pub const READER_ANSWER: u32 = 0o644;
/// A request file: every producer account writes the spool.
pub const REQUEST_FILE: u32 = 0o660;
/// The health file: anyone may read it (outside monitors).
pub const HEALTH_FILE: u32 = 0o644;
/// The event files for outside scripts (PLAN D29; `<event folder>/events`, or `events:` in
/// path.conf without one): setgid, the admin gives it a group.
pub const EVENTS_MODE: u32 = 0o2750;

/// Published data for other programs (PLAN D36), in the event folder: `readers/` for any
/// reading program, `library/` with the names of people too. The admin gives each its group.
pub const READERS: &str = "readers";
pub const LIBRARY: &str = "library";
pub const PUBLISHED_MODE: u32 = 0o2750;

/// The claimbox in the event folder (`crate::claims`, PLAN D41): serve and the gate write it,
/// any account may read who is logging a mag.
pub const CLAIMS: &str = "claims";
pub const CLAIMS_MODE: u32 = 0o2775;
pub const CLAIM_FILE: u32 = 0o664;

/// What outside tools offer for Logging (`crate::imports`, PLAN D31), in the event folder:
/// sticky, so a script cannot touch another's files; the group is the event files'.
pub const IMPORTS: &str = "imports";
pub const IMPORTS_MODE: u32 = 0o3770;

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
        assert_eq!(names, [".clients", ".results", ".producer-results", ".producer-results", ".admin", ".producer"]);
        let places: Vec<Option<&str>> = FOLDERS.iter().map(|f| f.event).collect();
        let want = ["answers", "answers/producer", "answers/admin", "inbox/admin", "inbox/producer"];
        assert_eq!(places[0], None, "uploads stay on the mags dataset");
        assert_eq!(places[1..], want.map(Some));
        let modes: Vec<u32> = FOLDERS.iter().map(|f| f.mode).collect();
        assert_eq!(modes, [0o2770, 0o2751, 0o2750, 0o700, 0o700, 0o3770]);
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
        assert_eq!((JOBCARD, ALIVE_FILE, CLIENT_LOG), ("jobcard", "serve.alive", ".client-log"));
    }
    #[test]
    fn the_folders_are_in_the_event_folder_only_when_path_conf_names_one() {
        let s = crate::testkit::server("layout-places");
        let root = s.cfg.paths.event_folder.clone().unwrap();
        assert_eq!(ADMIN_SPOOL.at(&s.cfg), root.join("inbox/admin"));
        assert_eq!(ADMIN_SPOOL.before(&s.cfg), Some(s.cfg.paths.incoming.join(".admin")));
        assert_eq!(CLIENT_SPOOL.at(&s.cfg), s.cfg.paths.incoming.join(".clients"));
        assert_eq!(CLIENT_SPOOL.before(&s.cfg), None);
        let mut old = s.cfg.clone();
        old.paths.event_folder = None;
        assert_eq!(ADMIN_SPOOL.at(&old), old.paths.incoming.join(".admin"));
        assert_eq!(ADMIN_ANSWERS.at(&old), PRODUCER_ANSWERS.at(&old), "one folder, as before");
        assert_eq!(ADMIN_SPOOL.before(&old), None);
        // The gate finds the inbox from the answers folder its key line names, or the link.
        let answers = CLIENT_ANSWERS.at(&s.cfg);
        std::fs::create_dir_all(&answers).unwrap();
        std::fs::create_dir_all(root.join(INBOX)).unwrap();
        let link = old.paths.incoming.join(".results");
        std::os::unix::fs::symlink(&answers, &link).unwrap();
        let inbox = std::fs::canonicalize(root.join(INBOX)).unwrap();
        let beside = |a: &Path| ClientRequests::beside(&CLIENT_SPOOL.at(&s.cfg), a).unwrap();
        assert_eq!(beside(&answers), ClientRequests::Inbox(inbox.clone()));
        assert_eq!(beside(&link), ClientRequests::Inbox(inbox));
        std::fs::remove_file(&link).unwrap();
        std::fs::create_dir(&link).unwrap();
        assert_eq!(beside(&link), ClientRequests::Spool(CLIENT_SPOOL.at(&s.cfg)), "an install without an event folder");
    }
}
