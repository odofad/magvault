//! serve's folders for messages (PLAN.md D42): made at every start with their modes, and
//! moved once into the event folder when path.conf names one for the first time.
//!
//! The move: the requests still waiting in the old folders are applied and answered, the
//! answers and event files go to the new folders, and a link stays where clients' key lines
//! (`.results`) and outside scripts (`events:`) still look. Everything else about the old
//! folders goes. Each new folder takes the group of the one it replaces. ACLs set by hand
//! are not copied. A move cut off half way goes on at the next start.

use crate::config::Config;
use crate::db::Db;
use crate::error::{Context, Result};
use crate::layout::{self, Folder, FOLDERS};
use crate::log::Log;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Make `p` with `mode` when it is missing; one that exists keeps its mode.
pub fn mkdir_mode(p: &Path, mode: u32) -> Result<()> {
    if !p.exists() {
        std::fs::create_dir_all(p).ctx(format!("cannot create {}", p.display()))?;
        // The setgid default of the parent applies when this fails; serve keeps working.
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode));
    }
    Ok(())
}

/// serve at its start: every message folder there, the old ones moved in.
///
/// # Errors
/// A folder cannot be made: serve could take no request, so it does not start.
pub fn prepare(cfg: &Config, db: &Db, log: &Log) -> Result<()> {
    make_folders(cfg, log)?;
    if cfg.paths.event_folder.is_some() {
        move_in(cfg, db, log);
        client_inboxes(cfg, log);
    }
    if let (Some(line), Some(dir)) = (&cfg.paths.events_before, &cfg.paths.events) {
        log.info(
            "events",
            &format!(
                "the line events: {} in path.conf is not used: the events are in {}",
                line.display(),
                dir.display()
            ),
        );
    }
    Ok(())
}

/// Every folder of [`FOLDERS`] and the event files' folder, each with its mode.
///
/// # Errors
/// A folder cannot be made.
pub fn make_folders(cfg: &Config, log: &Log) -> Result<()> {
    // Closed to strangers by their mode, or open enough for each sender to reach its own
    // folder: set on folders that exist too (the Settings screen makes the event folder).
    let mut strict = vec![(layout::ADMIN_SPOOL.at(cfg), layout::ADMIN_SPOOL.mode)];
    strict.push((layout::PRODUCER_SPOOL.at(cfg), layout::PRODUCER_SPOOL.mode));
    if let Some(root) = &cfg.paths.event_folder {
        let ours = [(root.clone(), layout::EVENT_FOLDER_MODE), (root.join(layout::INBOX), layout::INBOX_MODE)];
        for (dir, mode) in ours {
            mkdir_mode(&dir, mode)?;
            strict.push((dir, mode));
        }
    }
    for f in &FOLDERS {
        make_like(&f.at(cfg), f.mode, f.before(cfg).as_deref(), log)?;
    }
    // One serve does not own keeps its mode; serve still works, and says so.
    for (dir, mode) in strict {
        if let Err(e) = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)) {
            log.warn("system", &format!("cannot set the mode of {}: {e}", dir.display()));
        }
    }
    match &cfg.paths.events {
        Some(dir) => make_like(dir, layout::EVENTS_MODE, cfg.paths.events_before.as_deref(), log),
        None => Ok(()),
    }
}

/// Make `dir` when it is missing, with the group of `like` (the folder it replaces, or the
/// one whose accounts use it) when that is there.
fn make_like(dir: &Path, mode: u32, like: Option<&Path>, log: &Log) -> Result<()> {
    if dir.exists() {
        return Ok(());
    }
    mkdir_mode(dir, mode)?;
    let Some(like) = like.filter(|l| l.exists()) else { return Ok(()) };
    // The mode again after the group: a change of group may clear setgid.
    let set = std::fs::metadata(like)
        .and_then(|m| std::os::unix::fs::chown(dir, None, Some(m.gid())))
        .and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)));
    if let Err(e) = set {
        log.warn(
            "system",
            &format!(
                "cannot give {} the group of {}: {e}; its accounts cannot use it until it has",
                dir.display(),
                like.display()
            ),
        );
    }
    Ok(())
}

/// An inbox for every client key that has a folder in the client spool (the gate makes that
/// one). Only serve may make it: `inbox/` is closed to every other account.
pub fn client_inboxes(cfg: &Config, log: &Log) {
    let Some(root) = &cfg.paths.event_folder else { return };
    let spool = layout::CLIENT_SPOOL.at(cfg);
    let Ok(clients) = std::fs::read_dir(&spool) else { return };
    for c in clients.flatten() {
        let label = c.file_name().to_string_lossy().into_owned();
        let dir = root.join(layout::INBOX).join(&label);
        if !crate::gate::client_label(&label) || dir.exists() {
            continue;
        }
        if let Err(e) = make_like(&dir, layout::CLIENT_FOLDER_MODE, Some(&spool), log) {
            log.warn("system", &format!("no inbox for client key {label}: {}", e.msg()));
        }
    }
}

/// The old folders' contents into the event folder. A part that cannot move is said and
/// stays where it is; serve works with the new folders either way.
fn move_in(cfg: &Config, db: &Db, log: &Log) {
    let old: Vec<(Folder, PathBuf)> = FOLDERS
        .into_iter()
        .filter_map(|f| f.before(cfg).filter(|p| is_folder(p)).map(|p| (f, p)))
        // One old folder held both the admin's and the producers' answers; they go to one.
        .filter(|(f, _)| *f != layout::ADMIN_ANSWERS)
        .collect();
    let applied = if old.is_empty() { 0 } else { crate::projects::spool::apply_left_behind(cfg, db, log) };
    if applied > 0 {
        log.info("system", &format!("{applied} request(s) left in the old request folders applied"));
    }
    for (f, dir) in old {
        let requests = f == layout::ADMIN_SPOOL || f == layout::PRODUCER_SPOOL;
        let link = (f == layout::CLIENT_ANSWERS).then(|| f.at(cfg));
        let done = if requests { remove_counter(&dir) } else { move_files(&dir, &f.at(cfg)) };
        finish(&dir, &f.at(cfg), link.as_deref(), done, log);
    }
    if let (Some(dir), Some(new)) = (&cfg.paths.events_before, &cfg.paths.events) {
        if is_folder(dir) {
            finish(dir, new, Some(new), move_files(dir, new), log);
        }
    }
}

/// A folder itself, not a link to one (a link: moved before).
fn is_folder(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

/// The old folder is empty: remove it, leave the link, say so. Anything left in it: a WARN.
fn finish(old: &Path, new: &Path, link: Option<&Path>, moved: Result<()>, log: &Log) {
    let done = moved.and_then(|()| std::fs::remove_dir(old).ctx(format!("cannot remove {}", old.display())));
    let done = done.and_then(|()| match link {
        Some(to) => std::os::unix::fs::symlink(to, old).ctx(format!("cannot leave a link at {}", old.display())),
        None => Ok(()),
    });
    match done {
        Ok(()) => log.info("system", &format!("{} moved to {}", old.display(), new.display())),
        Err(e) => log.warn("system", &format!("{} not moved whole to {}: {}", old.display(), new.display(), e.msg())),
    }
}

/// A request folder's counter; the new folder starts its own.
fn remove_counter(dir: &Path) -> Result<()> {
    let p = dir.join(crate::projects::SEQ_FILE);
    if p.exists() {
        std::fs::remove_file(&p).ctx(format!("cannot remove {}", p.display()))?;
    }
    Ok(())
}

/// Every file below `from` to the same place below `to` (often another file system, as the
/// incoming root is on the mags dataset). One already there is newer and stays. serve writes
/// only plain files here; a link is not followed and stops the move.
fn move_files(from: &Path, to: &Path) -> Result<()> {
    for e in std::fs::read_dir(from).ctx(format!("cannot read {}", from.display()))?.flatten() {
        let (old, new) = (e.path(), to.join(e.file_name()));
        let m = std::fs::symlink_metadata(&old).ctx(format!("cannot read {}", old.display()))?;
        if m.is_dir() {
            mkdir_mode(&new, m.mode() & 0o7777)?;
            move_files(&old, &new)?;
            std::fs::remove_dir(&old).ctx(format!("cannot remove {}", old.display()))?;
        } else if m.is_file() {
            if !new.exists() {
                let data = std::fs::read(&old).ctx(format!("cannot read {}", old.display()))?;
                crate::textfile::atomic_write_mode(&new, &data, m.mode() & 0o7777)?;
            }
            std::fs::remove_file(&old).ctx(format!("cannot remove {}", old.display()))?;
        } else {
            crate::bail!("{} is not a plain file", old.display());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{ClientRequests, ADMIN_SPOOL, CLIENT_ANSWERS, CLIENT_SPOOL, INBOX, PRODUCER_SPOOL};
    use crate::projects::{Request, RequestAction};

    fn mode(p: &Path) -> u32 {
        std::fs::symlink_metadata(p).unwrap().mode() & 0o7777
    }

    /// An install from before the event folder, with every old folder made as serve made it.
    fn before(name: &str) -> (crate::testkit::Server, Config) {
        let s = crate::testkit::server(name);
        let mut old = s.cfg.clone();
        std::fs::remove_dir_all(old.paths.event_folder.take().unwrap()).unwrap();
        old.paths.events = Some(s.root.join("data/events"));
        make_folders(&old, &s.log).unwrap();
        (s, old)
    }

    #[test]
    fn a_new_install_has_every_folder_with_its_mode_and_only_serve_can_change_the_inbox() {
        let s = crate::testkit::server("ef-new");
        let root = s.cfg.paths.event_folder.clone().unwrap();
        std::fs::create_dir_all(CLIENT_SPOOL.at(&s.cfg).join("dit-a")).unwrap();
        std::fs::create_dir_all(CLIENT_SPOOL.at(&s.cfg).join("producer")).unwrap();
        // As the Settings screen's save leaves a new root under a tight umask.
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        prepare(&s.cfg, &s.db, &s.log).unwrap();
        for (p, m) in [
            ("", 0o755),
            ("inbox", 0o751),
            ("inbox/admin", 0o700),
            ("inbox/producer", 0o3770),
            ("inbox/dit-a", 0o2770),
            ("answers", 0o2751),
            ("answers/producer", 0o2750),
            ("answers/admin", 0o2750),
            ("events", 0o2750),
        ] {
            assert_eq!(mode(&root.join(p)), m, "{p}");
        }
        assert!(!s.cfg.paths.incoming.join(".results").exists(), "no link: no key line names it");
    }

    #[test]
    fn the_first_start_with_an_event_folder_applies_moves_and_leaves_links() {
        let (s, old) = before("ef-move");
        let incoming = &s.cfg.paths.incoming;
        // One request waits in the admin's old folder, one in a client's.
        let r = Request::new(RequestAction::EncoderPause).unwrap();
        std::fs::write(incoming.join(".admin").join(format!("{}.req", r.id)), r.render()).unwrap();
        std::fs::write(incoming.join(".admin/seq"), "format: magvault-seq/1\n4\n").unwrap();
        let jobs = ClientRequests::of(&old).folder("dit-a");
        std::fs::create_dir_all(&jobs).unwrap();
        let j = Request::requirements("cce28b9f-0000-4000-8000-0000000000a1", Default::default()).unwrap();
        std::fs::write(jobs.join(format!("{}.req", j.id)), j.render()).unwrap();
        // A commit result a client still asks for, and an event file.
        std::fs::create_dir_all(incoming.join(".results/dit-a")).unwrap();
        std::fs::write(incoming.join(".results/dit-a/20261201_x.result"), "committed\n").unwrap();
        std::fs::write(old.paths.events.as_ref().unwrap().join("e1"), "event\n").unwrap();
        let mut cfg = s.cfg.clone();
        cfg.paths.events_before = old.paths.events.clone();

        prepare(&cfg, &s.db, &s.log).unwrap();
        let root = cfg.paths.event_folder.clone().unwrap();
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        assert!(read(&format!("answers/admin/{}.result", r.id)).contains("status: ok"), "applied, answered");
        assert!(read(&format!("answers/dit-a/jobcard-{}.result", j.id)).contains("status: refused"), "not a producer");
        assert_eq!(mode(&root.join("answers/dit-a")), layout::CLIENT_ANSWERS_MODE);
        assert_eq!(read("answers/dit-a/20261201_x.result"), "committed\n");
        assert_eq!(read("events/e1"), "event\n");
        for gone in [".admin", ".producer", ".producer-results"] {
            assert!(!incoming.join(gone).exists(), "{gone}");
        }
        assert!(!jobs.exists(), "the Job card folder went with its queue");
        // An old key line and an old script still read the same files.
        assert_eq!(std::fs::read_link(incoming.join(".results")).unwrap(), root.join("answers"));
        let by_key_line = ClientRequests::beside(&incoming.join(".clients"), &incoming.join(".results")).unwrap();
        assert_eq!(by_key_line, ClientRequests::of(&cfg), "the gate finds the inbox through the link");
        assert_eq!(std::fs::read_link(old.paths.events.as_ref().unwrap()).unwrap(), root.join("events"));
        let text = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(text.contains("2 request(s) left in the old request folders applied"), "{text}");
        assert!(!text.contains("not moved whole"), "{text}");
        assert!(text.contains("in path.conf is not used: the events are in"), "{text}");
        prepare(&cfg, &s.db, &s.log).unwrap();
        let again = crate::testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(again.matches(" moved to ").count(), 5, "a second start has nothing to move: {again}");
    }

    #[test]
    fn a_folder_with_something_else_in_it_stays_and_is_said() {
        let (s, _) = before("ef-left");
        let stray = s.cfg.paths.incoming.join(".producer/notes.txt");
        std::fs::write(&stray, "mine").unwrap();
        prepare(&s.cfg, &s.db, &s.log).unwrap();
        assert!(stray.exists(), "not serve's to remove");
        assert!(PRODUCER_SPOOL.at(&s.cfg).is_dir() && ADMIN_SPOOL.at(&s.cfg).is_dir(), "the new ones work");
        let text = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(text.contains(".producer not moved whole to"), "{text}");
    }

    #[test]
    fn a_new_folder_takes_the_group_of_the_one_it_replaces() {
        let (s, _) = before("ef-group");
        let old = s.cfg.paths.incoming.join(".producer");
        // Only root may give a group it is not in.
        if !crate::sys::is_root() {
            return;
        }
        std::os::unix::fs::chown(&old, None, Some(4242)).unwrap();
        std::os::unix::fs::chown(CLIENT_SPOOL.at(&s.cfg), None, Some(4243)).unwrap();
        std::fs::create_dir_all(CLIENT_SPOOL.at(&s.cfg).join("dit-a")).unwrap();
        prepare(&s.cfg, &s.db, &s.log).unwrap();
        let new = PRODUCER_SPOOL.at(&s.cfg);
        assert_eq!((std::fs::metadata(&new).unwrap().gid(), mode(&new)), (4242, 0o3770));
        let inbox = s.cfg.paths.event_folder.clone().unwrap().join(INBOX).join("dit-a");
        assert_eq!((std::fs::metadata(&inbox).unwrap().gid(), mode(&inbox)), (4243, 0o2770));
        assert!(CLIENT_ANSWERS.at(&s.cfg).is_dir());
    }
}
