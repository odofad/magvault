//! serve's folders for messages (PLAN.md D42): made at every start with their modes, and
//! moved once into the event folder when path.conf names one for the first time.
//!
//! The move: the requests still waiting in the old folders are applied and answered, the
//! answers and event files go to the new folders, and a link stays where clients' key lines
//! (`.results`) and outside scripts (`events:`) still look. Everything else about the old
//! folders goes. The events folder is renamed whole where it can be, as serve need not be in
//! its group; every other new folder takes the group of the one it replaces, and ACLs set by
//! hand are not copied. Files keep their times. A move cut off half way goes on at the next
//! start.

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
    rename_events(cfg, log)?;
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

/// The old events folder renamed into the event folder: its group, ACL and files stay as they
/// are. Another file system, or a new folder there already: [`move_in`] moves the files.
fn rename_events(cfg: &Config, log: &Log) -> Result<()> {
    let (Some(root), Some(old), Some(new)) = (&cfg.paths.event_folder, &cfg.paths.events_before, &cfg.paths.events)
    else {
        return Ok(());
    };
    if !is_folder(old) || new.exists() {
        return Ok(());
    }
    mkdir_mode(root, layout::EVENT_FOLDER_MODE)?;
    if std::fs::rename(old, new).is_ok() {
        said(old, new, leave_link(old, new), log);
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
        for name in [layout::READERS, layout::LIBRARY] {
            mkdir_mode(&root.join(name), layout::PUBLISHED_MODE)?;
        }
        strict.push((layout::ADMIN_ANSWERS.at(cfg), layout::ADMIN_ANSWERS.mode));
    }
    for f in &FOLDERS {
        // The admin's answers take no group: the old folder's was the producers'.
        let like = f.before(cfg).filter(|_| *f != layout::ADMIN_ANSWERS).filter(|l| l.exists());
        let new = !f.at(cfg).exists();
        make_like(&f.at(cfg), f.mode, like.as_deref(), log)?;
        if let (true, None, Some(group)) = (new, like, f.group) {
            give_group(&f.at(cfg), f.mode, group);
        }
    }
    if let Some(claims) = crate::claims::folder(cfg) {
        // The gate's account writes it too, as it does the client spool.
        let like = layout::CLIENT_SPOOL.at(cfg);
        for dir in [claims.clone(), claims.join(crate::claims::EXPIRED)] {
            make_like(&dir, layout::CLAIMS_MODE, Some(&like), log)?;
        }
    }
    if let Some(imports) = crate::imports::folder(cfg) {
        make_like(&imports, layout::IMPORTS_MODE, cfg.paths.events.as_deref(), log)?;
    }
    // The group of the admin's answers gives nothing (0700); serve's own says so. The old
    // folder's group came along on a server that moved early.
    if cfg.paths.event_folder.is_some() {
        let dir = layout::ADMIN_ANSWERS.at(cfg);
        if let Err(e) = std::os::unix::fs::chown(&dir, None, Some(crate::sys::own_ids().1)) {
            log.warn("system", &format!("cannot set the group of {}: {e}", dir.display()));
        }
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
    let group = std::fs::metadata(like).ctx(format!("cannot read {}", like.display()))?.gid();
    let set = std::os::unix::fs::chown(dir, None, Some(group))
        .and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)));
    if let Err(e) = set {
        let (new, old) = (dir.display(), like.display());
        log.warn(
            "system",
            &format!(
                "cannot give {new} the group of {old}: {e}; its accounts cannot use it until root runs: \
                 chgrp -R {group} {new}"
            ),
        );
    }
    Ok(())
}

/// Give a new folder the group it is for. Where that group is not there, or serve is not in
/// it, the folder keeps serve's own, as on a server set up by hand (docs/sop/event-folder.md).
fn give_group(dir: &Path, mode: u32, group: &str) {
    let Some(gid) = crate::readers::group_id(group) else { return };
    let set = std::os::unix::fs::chown(dir, None, Some(gid))
        .and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)));
    if let Err(e) = set {
        crate::log::dbg("system", &format!("{} does not get the group {group}: {e}", dir.display()));
    }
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
        log.info(
            "system",
            &format!(
                "{requests} left in the old request folders applied",
                requests = crate::util::count(applied, "request")
            ),
        );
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
    said(old, new, done.and_then(|()| link.map_or(Ok(()), |to| leave_link(old, to))), log);
}

fn leave_link(old: &Path, to: &Path) -> Result<()> {
    std::os::unix::fs::symlink(to, old).ctx(format!("cannot leave a link at {}", old.display()))
}

fn said(old: &Path, new: &Path, done: Result<()>, log: &Log) {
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
            if new.exists() || std::fs::rename(&old, &new).is_err() {
                copy_file(&old, &new, &m)?;
                std::fs::remove_file(&old).ctx(format!("cannot remove {}", old.display()))?;
            }
            // The folder's accounts read it, whatever group the file had before.
            let group = std::fs::metadata(to).ctx(format!("cannot read {}", to.display()))?.gid();
            std::os::unix::fs::chown(&new, None, Some(group))
                .ctx(format!("cannot give {} its folder's group", new.display()))?;
        } else {
            crate::bail!("{} is not a plain file", old.display());
        }
    }
    Ok(())
}

/// `old` to another file system, with its mode and its time (lists show the newest first).
fn copy_file(old: &Path, new: &Path, m: &std::fs::Metadata) -> Result<()> {
    if new.exists() {
        return Ok(());
    }
    let data = std::fs::read(old).ctx(format!("cannot read {}", old.display()))?;
    crate::textfile::atomic_write_mode(new, &data, m.mode() & 0o7777)?;
    let time = m.modified().ctx(format!("cannot read the time of {}", old.display()))?;
    let f = std::fs::File::options().write(true).open(new).ctx(format!("cannot open {}", new.display()))?;
    f.set_modified(time).ctx(format!("cannot set the time of {}", new.display()))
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
            ("answers/admin", 0o700),
            ("events", 0o2750),
            ("readers", 0o2750),
            ("library", 0o2750),
            ("claims", 0o2775),
            ("claims/expired", 0o2775),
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
        assert!(text.contains("2 requests left in the old request folders applied"), "{text}");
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
        // A list written before the admin gave its folder the clients' group.
        let results = s.cfg.paths.incoming.join(".results");
        std::fs::write(results.join("people.txt"), "x\n").unwrap();
        std::os::unix::fs::chown(&results, None, Some(4243)).unwrap();
        std::fs::create_dir_all(CLIENT_SPOOL.at(&s.cfg).join("dit-a")).unwrap();
        prepare(&s.cfg, &s.db, &s.log).unwrap();
        let new = PRODUCER_SPOOL.at(&s.cfg);
        assert_eq!((std::fs::metadata(&new).unwrap().gid(), mode(&new)), (4242, 0o3770));
        let inbox = s.cfg.paths.event_folder.clone().unwrap().join(INBOX).join("dit-a");
        assert_eq!((std::fs::metadata(&inbox).unwrap().gid(), mode(&inbox)), (4243, 0o2770));
        assert_eq!(std::fs::metadata(CLIENT_ANSWERS.at(&s.cfg).join("people.txt")).unwrap().gid(), 4243);
    }

    #[test]
    fn the_events_folder_keeps_its_group_and_every_file_its_time() {
        let (s, old) = before("ef-events");
        let mut cfg = s.cfg.clone();
        let dir = old.paths.events.clone().unwrap();
        cfg.paths.events_before = Some(dir.clone());
        std::fs::write(dir.join("e1"), "event\n").unwrap();
        let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        std::fs::File::options().write(true).open(dir.join("e1")).unwrap().set_modified(long_ago).unwrap();
        // The folder itself moved, not a new one: its group and ACL come along.
        let ino = std::fs::metadata(&dir).unwrap().ino();
        prepare(&cfg, &s.db, &s.log).unwrap();
        let new = cfg.paths.events.clone().unwrap();
        assert_eq!(std::fs::metadata(&new).unwrap().ino(), ino);
        assert_eq!(std::fs::read_link(&dir).unwrap(), new);
        // As between two file systems.
        let (a, b) = (new.join("e1"), new.join("e1-copy"));
        copy_file(&a, &b, &std::fs::metadata(&a).unwrap()).unwrap();
        let m = std::fs::metadata(&b).unwrap();
        assert_eq!((m.modified().unwrap(), mode(&b)), (long_ago, mode(&a)));
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "event\n");
    }
}
