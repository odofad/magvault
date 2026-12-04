//! Project manager writes (PLAN.md "Producer key", "Project manager — Phase 2").
//!
//! One write path: the Project manager (TUI or `magvault projects …` on the server), whether
//! run by the producer (`magvault-producer`, read-only database) or the admin, writes a
//! request file into the producer spool. `serve` checks and applies it in one database
//! transaction, logs it with the Unix account that owns the request file, and writes a
//! result file. Nothing else changes projects.
//!
//! Spool `<incoming>/.producer/<id>.req` (written as `.tmp`, then renamed), results
//! `<incoming>/.producer-results/<id>.result`. Who may write the spool is decided by its
//! permissions (group `magvault-producer`, mode 2770; docs/phase2.md "Server setup").
//!
//! Actions:
//! - `create`       a real project: name, requirements (FPS required), notes
//! - `merge`        a temp project's mags into an open real project; the temp is closed
//! - `approve`      a temp project becomes real (optionally under a new name)
//! - `rename`       an open project gets a new name
//! - `requirements` change an open project's requirements (later ingests only)
//! - `close` / `reopen`
//!
//! Merge and approve assign mags to a real project: their 320p jobs are queued then (PLAN.md
//! "Phase 2 decisions"), and their magcards are rewritten (previous card backed up). The
//! merge is recorded in `project_log` ("Merged into <name> [<uuid>] …"); a later upload that
//! names the merged temp goes to the real project.

use crate::cardinfo::Requirements;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};

mod apply;
pub mod pullback;
mod request;
pub mod store;
use crate::log::Log;
use crate::textfile::{atomic_write, parse_config};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;
use store::Project;

pub use apply::{apply, apply_spool};
use request::{parse_outcome, render_outcome};
pub use request::{result, run, serve_alive, submit, wait, Outcome, Request, RequestAction};

pub fn spool_dir(cfg: &Config) -> PathBuf {
    cfg.paths.incoming.join(".producer")
}

pub fn results_dir(cfg: &Config) -> PathBuf {
    cfg.paths.incoming.join(".producer-results")
}

/// Give a file the mode its readers need (`0o640`: serve's group; `0o660`: a request).
pub(super) fn set_mode(path: &Path, mode: u32) {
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

/// The account serve runs as, seen from another process: the owner of serve's heartbeat
/// file (serve rewrites it every two seconds), else of the database (serve is its writer).
pub fn serve_uid(cfg: &Config) -> Option<u32> {
    serve_uid_from(&results_dir(cfg).join(crate::gate::ALIVE_FILE), &cfg.paths.db_file())
}

fn serve_uid_from(heartbeat: &Path, db: &Path) -> Option<u32> {
    std::fs::metadata(heartbeat).or_else(|_| std::fs::metadata(db)).map(|m| m.uid()).ok()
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

// ---- Job card (client producer keys) ---------------------------------------------------

/// Gate keys marked as producer keys (PLAN.md "Producer key"). Until the Key manager
/// (slice 6) keeps the flag in the managed keys file, it is the server setting
/// `producer_keys: <label>, <label>` in magvault.conf, read fresh each time (no restart).
pub fn producer_keys(cfg: &Config) -> Vec<String> {
    let text = std::fs::read_to_string(cfg.dir.join("magvault.conf")).unwrap_or_default();
    parse_config(&text)
        .into_iter()
        .filter(|(k, _)| k == "producer_keys")
        .flat_map(|(_, v)| crate::textfile::split_list(&v))
        .filter(|l| crate::gate::valid_client(l))
        .collect()
}

pub const PRODUCERS_FILE: &str = "producers.txt";
pub const JOBCARD_DIR: &str = "jobcard";

/// The producer key labels for the gate (`role`, `jobcard`): `<results>/producers.txt`.
pub fn export_producers(cfg: &Config, results: &Path) -> Result<()> {
    let text: String = producer_keys(cfg).iter().map(|l| format!("{l}\n")).collect();
    let path = results.join(PRODUCERS_FILE);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        atomic_write(&path, text.as_bytes())?;
        set_mode(&path, 0o640);
    }
    Ok(())
}

/// `serve`: Job card requests from clients (`<spool>/<label>/jobcard/<id>.req`, written by
/// the gate). Only `requirements` on an open project, only from a producer key; applied
/// like a Project manager request and logged with the key's label. The answer goes to
/// `<results>/<label>/jobcard-<id>.result`, where the gate waits for it.
pub fn apply_jobcards(cfg: &Config, db: &Db, log: &Log, spool: &Path, results: &Path) -> usize {
    let Ok(clients) = std::fs::read_dir(spool) else { return 0 };
    let producers = producer_keys(cfg);
    let mut n = 0;
    for c in clients.flatten() {
        let label = c.file_name().to_string_lossy().into_owned();
        if !crate::gate::valid_client(&label) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(c.path().join(JOBCARD_DIR)) else { continue };
        let mut reqs: Vec<PathBuf> =
            rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "req")).collect();
        reqs.sort();
        for path in reqs {
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let by = format!("client key {label}");
            let outcome = match Request::parse(&text) {
                Err(e) => Outcome { ok: false, message: format!("bad request: {e}"), project: String::new() },
                Ok(r) if r.id != stem => Outcome {
                    ok: false,
                    message: "request_id does not match the file name".into(),
                    project: String::new(),
                },
                Ok(r) if r.action != RequestAction::Requirements => {
                    Outcome { ok: false, message: "the Job card only changes requirements".into(), project: r.project }
                }
                Ok(r) if !producers.contains(&label) => {
                    log.warn("project", &format!("Job card by {by} refused: not a producer key"));
                    Outcome {
                        ok: false,
                        message: format!("the key {label} is not a producer key; the Job card is read-only for it"),
                        project: r.project,
                    }
                }
                Ok(r) => match apply(cfg, db, log, &r, &by) {
                    Ok((message, project)) => {
                        log.info("project", &format!("Job card by {by}: {message}"));
                        Outcome { ok: true, message, project }
                    }
                    Err(e) => {
                        log.warn("project", &format!("Job card by {by} refused: {}", e.msg()));
                        Outcome { ok: false, message: e.into_msg(), project: r.project.clone() }
                    }
                },
            };
            if crate::util::uuid_ok(&stem) {
                let dir = results.join(&label);
                let _ = std::fs::create_dir_all(&dir); // A failure shows as the answer not written below.
                let out = dir.join(format!("jobcard-{stem}.result"));
                if atomic_write(&out, render_outcome(&outcome).as_bytes()).is_ok() {
                    set_mode(&out, 0o640);
                }
            }
            let _ = std::fs::remove_file(&path); // Answered; a leftover is answered again, the same.
            n += 1;
        }
    }
    n
}

/// Gate side: queue a Job card request for this client and wait for serve's answer.
pub fn gate_jobcard(
    spool_mine: &Path,
    results: &Path,
    client: &str,
    project: &str,
    req: Requirements,
    timeout: Duration,
) -> Result<Outcome> {
    let mut r = Request::new(RequestAction::Requirements)?;
    r.project = project.into();
    r.requirements = Some(req);
    let dir = spool_mine.join(JOBCARD_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| Error::new(format!("cannot create {}: {e}", dir.display())))?;
    let tmp = dir.join(format!("{}.tmp", r.id));
    std::fs::write(&tmp, r.render()).map_err(|e| Error::new(format!("cannot write the request: {e}")))?;
    std::fs::rename(&tmp, dir.join(format!("{}.req", r.id)))
        .map_err(|e| Error::new(format!("cannot queue the request: {e}")))?;
    let out = results.join(client).join(format!("jobcard-{}.result", r.id));
    let end = std::time::Instant::now() + timeout;
    loop {
        if let Ok(t) = std::fs::read_to_string(&out) {
            return Ok(parse_outcome(&t));
        }
        if std::time::Instant::now() > end {
            crate::bail!("no answer from serve within {} s; the request stays queued", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Mag → project, for clients (gate `assignments`; PLAN.md "Assignment pull-back"):
/// `mag_uuid | project_uuid | project_name | kind` for every mag.
pub fn export_assignments(db: &Db, results: &Path) -> Result<()> {
    let projects: std::collections::BTreeMap<String, Project> =
        store::list(db)?.into_iter().map(|p| (p.id.clone(), p)).collect();
    let mut text = String::new();
    for m in crate::mag::store::all(db)? {
        let p = projects.get(&m.project_id).ok_or_else(|| Error::new(format!("mag {} has no project", m.id)))?;
        text.push_str(&format!("{} | {} | {} | {}\n", m.id, p.id, p.name, p.kind));
    }
    let path = results.join("assignments.txt");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        atomic_write(&path, text.as_bytes())?;
        set_mode(&path, 0o640);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(serve_uid_from(&hb, &db), None);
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
