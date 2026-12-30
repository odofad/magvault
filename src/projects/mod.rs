//! Project manager writes (PLAN.md "Producer key", "Project manager — Phase 2").
//!
//! One write path: the Project manager (TUI or `magvault projects …` on the server), whether
//! run by the producer (`magvault-producer`, read-only database) or the admin, writes a
//! request file into the producer spool. `serve` checks and applies it in one database
//! transaction, logs it with the Unix account that owns the request file, and writes a
//! result file. Nothing else changes projects.
//!
//! Requests `inbox/<sender>/<id>.req` in the event folder (written as `.tmp`, then renamed),
//! answers `answers/<sender>/<id>.result` (`layout`). Who may write the spool is decided by its
//! permissions (group `magvault-producer`, mode 3770: sticky, so no account renames another's
//! request; docs/phase2.md "Server setup"); the admin has a spool of its own (0700).
//! [`apply`] dispatches every request action, the other modules' included (Encoder,
//! Logging, Library, Keys, Zmags, Settings); the Project manager's own are these.
//!
//! Actions:
//! - `create`       a real project: name, requirements (no frame rate: its first card with video sets it), notes
//! - `merge`        a temp project's mags into an open real project; the temp is closed
//! - `approve`      a temp project becomes real (optionally under a new name)
//! - `rename`       an open project gets a new name
//! - `requirements` change an open project's requirements (later ingests only)
//! - `close` / `reopen`
//!
//! Merge and approve assign mags to a real project: their magcards are rewritten (previous
//! card backed up). Every mag has had its 320p job since its commit (PLAN.md D5); a mag
//! committed before D5 gets it here. A merged
//! temp keeps the project it went into (`projects.merged_into`, D48) and a line in
//! `project_log` ("Merged into <name> [<uuid>] …"); a later upload that names the merged temp
//! goes to the real project.
//!
//! Files: `request` (the request and answer files, the TUI/CLI round trip), `spool` (serve's
//! one pass over every request queue, `Sender`), `apply` (each action), `jobcard` (client producer keys), `store` (the project
//! tables), `pullback` (the client side of assignments); the spool paths, the accounts and
//! the assignments export are here.

use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use store::Project;

mod action;
mod apply;
pub mod askers;
mod body;
mod build;
mod checks;
#[cfg(test)]
mod goldens {
    mod tests;
}
mod held;
pub mod jobcard;
pub mod pullback;
mod request;
pub mod sender;
pub mod spool;
pub mod store;

pub use action::{Group, RequestAction, Slot};
pub use apply::{
    apply, apply_spool, recheck as recheck_mags, take_rate, NOT_ADMIN_KEYS, NOT_ADMIN_SETTINGS, UNASSIGNED_FIXED,
};
pub use apply::{Applied, ApplyCtx, Who};
pub use body::{
    Body, EncoderBody, KeyBody, LibraryBody, ListBody, LogBody, ProfileBody, ProjectBody, SettingsBody, ZmagBody,
};
pub use jobcard::{apply_jobcards, export_producers, gate_jobcard, producer_keys};
pub use request::{
    next_request_seq, parse_outcome, result, run, serve_alive, submit, wait, Outcome, Request, Status, SEQ_FILE,
    SEQ_FORMAT,
};
/// A project's kind: real or temp.
pub use store::Kind;

/// What the server's dashboard and `magvault status` count.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    pub open_real: usize,
    pub temps: usize,
    /// Mags in open temp projects, waiting for a producer to merge or approve them.
    pub temp_mags: i64,
    pub closed: usize,
    pub queued_jobs: i64,
}

impl Counts {
    pub fn of(projects: &[Project], queued_jobs: i64) -> Counts {
        let open_temps = || projects.iter().filter(|p| p.open && p.kind == Kind::Temp);
        Counts {
            open_real: projects.iter().filter(|p| p.open && p.kind == Kind::Real).count(),
            temps: open_temps().count(),
            temp_mags: open_temps().map(|p| p.mags).sum(),
            closed: projects.iter().filter(|p| !p.open).count(),
            queued_jobs,
        }
    }
}

/// Whether two project names are the same name: letter case does not count (PLAN.md D49).
/// Used wherever a project is found or a name is checked as free; names are stored as typed.
pub fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Where this account's requests go: the admin's spool for the account serve runs as, the
/// producer spool for every other.
pub fn my_spool(cfg: &Config) -> PathBuf {
    match own_uid() {
        Some(uid) if is_admin(uid, serve_uid(cfg)) => crate::layout::ADMIN_SPOOL.at(cfg),
        _ => crate::layout::PRODUCER_SPOOL.at(cfg),
    }
}

/// Where the answers to this account's requests are.
pub fn my_answers(cfg: &Config) -> PathBuf {
    match own_uid() {
        Some(uid) if is_admin(uid, serve_uid(cfg)) => crate::layout::ADMIN_ANSWERS.at(cfg),
        _ => crate::layout::PRODUCER_ANSWERS.at(cfg),
    }
}

/// Give a file the mode its readers need (`0o640`: serve's group; `0o660`: a request).
fn set_mode(path: &Path, mode: u32) {
    // The umask's mode applies when this fails; the file itself is written.
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

/// The uid this process runs as (serve: the admin account).
pub fn own_uid() -> Option<u32> {
    std::fs::metadata("/proc/self").map(|m| m.uid()).ok()
}

/// The one rule for "admin" (D5): the account serve runs as (PLAN.md "Producer key"). Only
/// its encoder requests are applied, and only it is offered the Encoder in the server TUI.
pub fn is_admin(uid: u32, serve_uid: Option<u32>) -> bool {
    serve_uid == Some(uid)
}

/// Is this process the admin (the account serve runs as)? An account that cannot be told
/// (no /proc, no heartbeat or database to compare with) is not.
pub fn running_as_admin(cfg: &Config) -> bool {
    own_uid().is_some_and(|uid| is_admin(uid, serve_uid(cfg)))
}

/// The account serve runs as, seen from another process: the owner of serve's heartbeat
/// file (serve rewrites it every two seconds), else of the database (serve is its writer),
/// else of the folder a lost database was in.
pub fn serve_uid(cfg: &Config) -> Option<u32> {
    serve_uid_from(&crate::layout::PRODUCER_ANSWERS.at(cfg).join(crate::layout::ALIVE_FILE), &cfg.paths.db_file())
}

fn serve_uid_from(heartbeat: &Path, db: &Path) -> Option<u32> {
    let folder = db.parent().unwrap_or(db);
    [heartbeat, db, folder].iter().find_map(|p| std::fs::metadata(p).ok()).map(|m| m.uid())
}

/// Unix account name of a uid (from /etc/passwd; "uid N" when not listed).
pub fn user_name(uid: u32) -> String {
    std::fs::read_to_string("/etc/passwd")
        .ok()
        .and_then(|t| {
            t.lines().find_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                (f.len() > 2 && f[2] == uid.to_string()).then(|| f[0].to_string())
            })
        })
        .unwrap_or_else(|| format!("uid {uid}"))
}

/// Who sits here, for the log and the screens: this account, or the person who came in as it
/// through sudo with their own password (`bridge`, PLAN.md D68).
pub fn person() -> String {
    let through_sudo = std::env::var("SUDO_USER").ok().filter(|u| !u.is_empty() && u != "root");
    through_sudo.or_else(|| own_uid().map(user_name)).unwrap_or_else(|| "unknown account".into())
}

/// Mag → its projects, for clients (gate `assignments`; PLAN.md "Assignment pull-back", D3):
/// `mag_uuid | project_uuid | mag_number | project_name | kind`, a line for each project of
/// every mag, in the order it joined them (Unassigned among them, D4).
pub fn export_assignments(db: &Db, results: &Path) -> Result<()> {
    let projects: std::collections::BTreeMap<String, Project> =
        store::list(db)?.into_iter().map(|p| (p.id.clone(), p)).collect();
    let mut rows = Vec::new();
    for l in crate::mag::store::named_links(db)? {
        let p = projects.get(&l.project_id).ok_or_else(|| Error::new(format!("no project {}", l.project_id)))?;
        let a = crate::published::Assignment {
            project: p.id.clone(),
            name: p.name.clone(),
            kind: p.kind,
            number: Some(l.mag_number),
        };
        rows.push((l.mag_id, a));
    }
    let text = crate::published::render_assignments(&rows);
    crate::textfile::publish(results, crate::layout::List::Assignments.file_name(), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_names_are_the_same_in_any_letter_case() {
        assert!(same_name("Night", "night"));
        assert!(same_name("Night ", "NIGHT"), "surrounding spaces do not count");
        assert!(same_name("Ödön", "öDÖN"), "beyond ASCII");
        assert!(!same_name("Night", "Night B"));
    }

    #[test]
    fn the_admin_is_the_account_serve_runs_as() {
        // Regression (D5): the server TUI offered the Encoder to any account that could write
        // the database (root), while serve applies encoder requests from its own account only.
        assert!(is_admin(1001, Some(1001)));
        assert!(!is_admin(0, Some(1001)), "root is not the admin when serve runs as another account");
        assert!(!is_admin(1001, None));
        let dir = std::env::temp_dir().join(format!("magvault-d5-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (hb, db) = (dir.join("serve.alive"), dir.join("magvault.sqlite"));
        assert_eq!(serve_uid_from(&hb, &db), own_uid(), "a lost database: the owner of its folder");
        assert_eq!(serve_uid_from(&dir.join("no/hb"), &dir.join("no/db")), None);
        std::fs::write(&db, "").unwrap();
        assert_eq!(serve_uid_from(&hb, &db), own_uid(), "the database owner without a heartbeat");
        std::fs::write(&hb, "alive 1 2 idle\n").unwrap();
        assert_eq!(serve_uid_from(&hb, &db), own_uid(), "the heartbeat's owner");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn root_is_a_user() {
        assert_eq!(user_name(0), "root");
        assert_eq!(user_name(4_000_000_000), "uid 4000000000");
    }
}
