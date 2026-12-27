//! What people did to the exports in the bins (PLAN.md D38: over Samba they may delete an
//! export or a mag in it). serve looks every 10 minutes and the screens when they are
//! shown: an export whose folder is gone is **removed**, a mag that is missing or not as it
//! was copied makes it **changed**. A look compares names, sizes and dates; the full check
//! reads every file's hash, and only when the admin asks for it (`export-check`).
//!
//! A removed export stays listed. Exporting under its name again brings it back with the
//! mags exported then ([`bring_back`]).

use super::export::{hidden, shown};
use super::store::{self, Export, ExportMag, ExportState};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::events::{self, Event};
use crate::log::Log;
use crate::mag::store::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How often serve looks at every export.
pub const EVERY: Duration = Duration::from_secs(600);

/// The export's folder is gone: it had mags, none of them still on its way, and there is
/// neither a shown nor a hidden folder. Never when the bins themselves cannot be seen.
pub fn gone(cfg: &Config, e: &Export, mags: &[ExportMag]) -> bool {
    let settled = |m: &ExportMag| matches!(m.state, ExportState::Done | ExportState::Failed);
    !mags.is_empty() && mags.iter().all(settled) && no_folder(cfg, e)
}

fn no_folder(cfg: &Config, e: &Export) -> bool {
    cfg.paths.bins.is_dir() && !shown(cfg, &e.name).exists() && !hidden(cfg, &e.name).exists()
}

/// Every export's name and project, with whether its folder is gone now: serve's own look
/// may be 10 minutes old.
///
/// # Errors
/// A database error.
pub fn names(cfg: &Config, db: &Db) -> Result<Vec<super::ExportName>> {
    let mut all = store::names(db)?;
    for x in &mut all {
        let Some(e) = store::get(db, &x.id)? else { continue };
        x.removed = gone(cfg, &e, &store::mags(db, &x.id)?);
    }
    Ok(all)
}

/// An export's mags with how each copy differs now (`changed`), as [`names`]: serve's own
/// look may be old. Nothing is said while the export is being built or has no folder.
///
/// # Errors
/// A database error.
pub fn mags(cfg: &Config, db: &Db, e: &Export) -> Result<Vec<ExportMag>> {
    let mut all = store::mags(db, &e.id)?;
    let there = shown(cfg, &e.name).is_dir() && !hidden(cfg, &e.name).exists();
    for m in &mut all {
        m.changed = match there && m.state == ExportState::Done {
            true => look(cfg, e, m, &crate::mag::store::files_of(db, &m.mag_id)?).unwrap_or_default(),
            false => String::new(),
        };
    }
    Ok(all)
}

/// What differs in a copied mag, by its files' names, sizes and dates; `None`: it is as it
/// was copied, or the last full check's finding. Files people added are not Magvault's.
pub fn look(cfg: &Config, e: &Export, m: &ExportMag, files: &[File]) -> Option<String> {
    let dir = shown(cfg, &e.name).join(&m.folder);
    if !dir.is_dir() {
        return Some("deleted from the bins".into());
    }
    let archive = cfg.paths.mags.join(&m.folder);
    let mut found = files.iter().filter_map(|f| differs(&dir, &archive, f));
    match (found.next(), found.count()) {
        (Some(first), 0) => Some(first),
        (Some(first), n) => Some(format!("{first} (and {n} more)")),
        (None, _) => (!m.hash_error.is_empty()).then(|| m.hash_error.clone()),
    }
}

/// How the copy of `f` in `dir` differs from the stored file.
fn differs(dir: &Path, archive: &Path, f: &File) -> Option<String> {
    let Ok(there) = std::fs::metadata(dir.join(&f.rel)) else { return Some(format!("{} is missing", f.rel)) };
    if there.len() != f.size {
        return Some(format!("{} has another size", f.rel));
    }
    let secs = |m: &std::fs::Metadata| m.modified().ok().map(crate::time::system_time_secs);
    let date = secs(&there);
    // The date stored at ingest, or the date the archive's own file has (what was copied).
    if date == crate::time::parse_iso(&f.mtime) {
        return None;
    }
    let as_the_source = match std::fs::metadata(archive.join(&f.rel)) {
        Ok(source) => date.is_some() && secs(&source) == date,
        // Not in the archive now (a cold mag): it cannot explain the date.
        Err(_) => false,
    };
    (!as_the_source).then(|| format!("{} has another date", f.rel))
}

/// serve's look at every export: what changed since the last one is logged and kept.
///
/// # Errors
/// The database cannot be read or written.
pub fn pass(cfg: &Config, db: &Db, log: &Log) -> Result<()> {
    for x in store::names(db)? {
        let Some(e) = store::get(db, &x.id)? else { continue };
        let mags = store::mags(db, &e.id)?;
        if gone(cfg, &e, &mags) {
            let new = db.transaction(|db| removed(cfg, db, &e, mags.len()))?;
            if new {
                log.info("export", &format!("{} is removed: its folder is gone from the bins", e.name));
            }
            continue;
        }
        if !shown(cfg, &e.name).is_dir() {
            continue;
        }
        if !e.removed_at.is_empty() {
            store::set_removed(db, &e.id, None)?;
            log.info("export", &format!("{} is in the bins again", e.name));
        }
        for m in mags.iter().filter(|m| m.state == ExportState::Done) {
            let found = look(cfg, &e, m, &crate::mag::store::files_of(db, &m.mag_id)?).unwrap_or_default();
            if found == m.changed {
                continue;
            }
            store::set_changed(db, &e.id, &m.mag_id, &found)?;
            let what = format!("{} in {}", m.folder, e.name);
            if found.is_empty() {
                log.info("export", &format!("{what} is as it was copied again"));
            } else {
                log.warn("export", &format!("{what} is changed: {found}"));
            }
        }
    }
    Ok(())
}

/// Record a removed export, once, with its event. `false`: it was known, or a mag was
/// queued on it since it was looked at.
fn removed(cfg: &Config, db: &Db, e: &Export, mags: usize) -> Result<bool> {
    if !e.removed_at.is_empty() || !store::set_removed(db, &e.id, Some(&super::export::now()))? {
        return Ok(false);
    }
    let f = [
        ("export", e.name.clone()),
        ("export_id", e.id.clone()),
        ("export_path", shown(cfg, &e.name).display().to_string()),
        ("mags", mags.to_string()),
    ];
    events::record(db, Event::ExportRemoved, &f)?;
    Ok(true)
}

/// A removed export is exported to again: it starts empty, and gets the mags exported now.
/// `false`: it is not removed. (Its removal's event is written if no look had seen it yet.)
///
/// # Errors
/// A database error.
pub fn bring_back(cfg: &Config, db: &Db, e: &Export, now: &str) -> Result<bool> {
    let mags = store::mags(db, &e.id)?;
    if !gone(cfg, e, &mags) {
        return Ok(false);
    }
    removed(cfg, db, e, mags.len())?;
    store::clear(db, &e.id, now)?;
    Ok(true)
}

/// Before a mag is copied into an export whose folder people deleted meanwhile: the mags
/// copied before went with it, and are taken off, so the export is never shown without mags
/// it lists.
///
/// # Errors
/// A database error.
pub fn drop_deleted(cfg: &Config, db: &Db, log: &Log, e: &Export) -> Result<()> {
    if !no_folder(cfg, e) {
        return Ok(());
    }
    let n = store::drop_done(db, &e.id)?;
    if n > 0 {
        let what = format!(
            "the folder of {} is gone from the bins, with {mags} copied before",
            e.name,
            mags = crate::util::count(n, "mag")
        );
        log.warn("export", &format!("{what}: it gets the mags still to copy"));
    }
    Ok(())
}

/// The full check of one mag the admin asked for: every file's hash read. `false`: none
/// is waiting. A check cut short by serve stopping stays asked for.
///
/// # Errors
/// The database cannot be read or written.
pub fn check_one(cfg: &Config, db: &Db, log: &Log, stop: &AtomicBool) -> Result<bool> {
    let Some(m) = store::next_check(db)? else { return Ok(false) };
    let Some(e) = store::get(db, &m.export_id)? else { return Ok(false) };
    let what = format!("{} in {}", m.folder, e.name);
    log.info("export", &format!("full check of {what}: every file's hash"));
    let files = crate::mag::store::files_of(db, &m.mag_id)?;
    let dir = shown(cfg, &e.name).join(&m.folder);
    let mut wrong = Vec::new();
    for f in &files {
        let read = crate::hash::hash_file(&dir.join(&f.rel), false, &mut |_| !stop.load(Ordering::SeqCst));
        if stop.load(Ordering::SeqCst) {
            return Ok(true);
        }
        match read {
            Ok(h) if h.sha256 == f.sha256 => {}
            Ok(_) => wrong.push(format!("{} has other contents (SHA-256)", f.rel)),
            Err(err) => wrong.push(format!("{} cannot be read: {err}", f.rel)),
        }
    }
    let found = match wrong.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, more @ ..] => format!("{first} (and {} more)", more.len()),
    };
    store::set_checked(db, &e.id, &m.mag_id, &found, &super::export::now())?;
    if found.is_empty() {
        log.info(
            "export",
            &format!(
                "full check of {what}: every hash is right ({files})",
                files = crate::util::count(files.len(), "file")
            ),
        );
    } else {
        log.warn("export", &format!("full check of {what}: changed: {found}"));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::super::export::{drain, tick};
    use super::*;
    use crate::projects::{Kind, Request};
    use crate::testkit::{self, Server};

    const P: &str = "cce28b9f-0000-4000-8000-0000000000e1";
    const A: &str = "cce28b9f-0000-4000-8000-0000000000e2";
    const B: &str = "cce28b9f-0000-4000-8000-0000000000e3";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000e4";
    const Y: &str = "cce28b9f-0000-4000-8000-0000000000e5";

    fn send(s: &Server, r: &Request) -> Result<String> {
        crate::projects::apply(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs), r, "odofad").map(|(m, _)| m)
    }

    fn add(s: &Server, mag: &str) -> String {
        send(s, &Request::export_add(X, mag).unwrap()).unwrap()
    }

    /// The export Cuts with mags A and B, copied and shown.
    fn install(name: &str) -> Server {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, A, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        testkit::mag_on_disk(&s, B, P, &[("B/C3.MP4", b"three")]);
        send(&s, &Request::export_create(X, P, "Cuts").unwrap()).unwrap();
        add(&s, A);
        add(&s, B);
        drain(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs));
        assert!(shown(&s.cfg, "Cuts").is_dir());
        s
    }

    fn look_now(s: &Server) {
        pass(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs)).unwrap();
    }

    fn mag(s: &Server, id: &str) -> ExportMag {
        store::mags(&s.db, X).unwrap().into_iter().find(|m| m.mag_id == id).unwrap()
    }

    fn removals(s: &Server) -> usize {
        s.db.query("SELECT seq FROM event_outbox WHERE event = 'export-removed'", &[]).unwrap().len()
    }

    #[test]
    fn a_missing_mag_and_a_file_of_another_size_or_date_are_changed_until_put_right() {
        let s = install("watch-changed");
        look_now(&s);
        assert_eq!((mag(&s, A).changed, mag(&s, B).changed), (String::new(), String::new()));
        let log = || testkit::log_text(&s.cfg.paths.logs);
        assert!(!log().contains("changed"), "{}", log());
        let dir = shown(&s.cfg, "Cuts").join(testkit::folder(A));
        // A file people added is not Magvault's.
        std::fs::write(dir.join("A/.DS_Store"), b"x").unwrap();
        look_now(&s);
        assert_eq!(mag(&s, A).changed, "");
        std::fs::write(dir.join("A/C1.MP4"), b"longer").unwrap();
        std::fs::remove_file(dir.join("A/C2.MP4")).unwrap();
        std::fs::remove_dir_all(shown(&s.cfg, "Cuts").join(testkit::folder(B))).unwrap();
        look_now(&s);
        assert_eq!(mag(&s, A).changed, "A/C1.MP4 has another size (and 1 more)");
        assert_eq!(mag(&s, B).changed, "deleted from the bins");
        look_now(&s);
        assert_eq!(log().matches("is changed: deleted from the bins").count(), 1, "said once");
        // The same size, written later: another date.
        std::fs::write(dir.join("A/C1.MP4"), b"0ne").unwrap();
        std::fs::copy(s.cfg.paths.mags.join(testkit::folder(A)).join("A/C2.MP4"), dir.join("A/C2.MP4")).unwrap();
        look_now(&s);
        assert!(mag(&s, A).changed.starts_with("A/C1.MP4 has another date"), "{}", mag(&s, A).changed);
        // Added again: copied again, and not changed any more.
        add(&s, A);
        assert_eq!(mag(&s, A).changed, "");
        drain(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs));
        look_now(&s);
        assert_eq!((mag(&s, A).state, mag(&s, A).changed), (ExportState::Done, String::new()));
        assert_eq!(removals(&s), 0);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_deleted_export_is_removed_once_and_the_same_name_brings_it_back_with_the_new_mags() {
        let s = install("watch-removed");
        let dir = shown(&s.cfg, "Cuts");
        std::fs::remove_dir_all(&dir).unwrap();
        look_now(&s);
        look_now(&s);
        assert_eq!(removals(&s), 1, "one event");
        assert!(!store::get(&s.db, X).unwrap().unwrap().removed_at.is_empty());
        assert_eq!(store::mags(&s.db, X).unwrap().len(), 2, "still listed, with its mags");
        let msg = add(&s, B);
        assert!(msg.contains("added to Cuts (1 mag)"), "{msg}");
        assert!(hidden(&s.cfg, "Cuts").is_dir() && store::get(&s.db, X).unwrap().unwrap().removed_at.is_empty());
        look_now(&s);
        assert_eq!(removals(&s), 1, "on its way: not removed");
        drain(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs));
        assert!(dir.join(testkit::folder(B)).is_dir() && !dir.join(testkit::folder(A)).exists());
        // Deleted and named again before any look: the screens and commands see it at once,
        // and `export-create` takes the name too.
        let removed = || names(&s.cfg, &s.db).unwrap().remove(0).removed;
        assert!(!removed());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(removed());
        let msg = send(&s, &Request::export_create(Y, P, "Cuts").unwrap()).unwrap();
        assert!(msg.contains("brought back"), "{msg}");
        assert_eq!((removals(&s), store::mags(&s.db, X).unwrap().len()), (2, 0));
        assert!(hidden(&s.cfg, "Cuts").is_dir() && store::get(&s.db, Y).unwrap().is_none(), "the same export");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_folder_put_back_is_no_longer_removed_and_unseen_bins_remove_nothing() {
        let s = install("watch-back");
        let (bins, aside) = (s.cfg.paths.bins.clone(), s.root.join("aside"));
        std::fs::rename(&bins, &aside).unwrap();
        look_now(&s);
        assert_eq!(removals(&s), 0, "the bins themselves are not there");
        std::fs::rename(&aside, &bins).unwrap();
        std::fs::rename(bins.join("Cuts"), s.root.join("Cuts")).unwrap();
        look_now(&s);
        assert_eq!(removals(&s), 1);
        std::fs::rename(s.root.join("Cuts"), bins.join("Cuts")).unwrap();
        look_now(&s);
        assert!(store::get(&s.db, X).unwrap().unwrap().removed_at.is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_folder_deleted_while_a_mag_waits_takes_the_mags_copied_before_off_the_export() {
        let s = install("watch-deleted-midway");
        add(&s, B);
        std::fs::remove_dir_all(shown(&s.cfg, "Cuts")).unwrap();
        tick(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs), &AtomicBool::new(false)).unwrap();
        let on: Vec<String> = store::mags(&s.db, X).unwrap().into_iter().map(|m| m.mag_id).collect();
        assert_eq!(on, [B], "never listed as done and not there");
        assert!(shown(&s.cfg, "Cuts").join(testkit::folder(B)).is_dir());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_full_check_is_asked_for_and_finds_what_a_look_cannot() {
        let s = install("watch-full");
        let file = shown(&s.cfg, "Cuts").join(testkit::folder(A)).join("A/C1.MP4");
        let date = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::fs::write(&file, b"0ne").unwrap();
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(date).unwrap();
        look_now(&s);
        assert_eq!(mag(&s, A).changed, "", "the same name, size and date");
        let log = Log::new(&s.cfg.paths.logs);
        let go = AtomicBool::new(false);
        assert!(!check_one(&s.cfg, &s.db, &log, &go).unwrap(), "only when asked");
        let msg = send(&s, &Request::export_check(X).unwrap()).unwrap();
        assert!(msg.contains("full check of Cuts queued: 2 mags"), "{msg}");
        assert!(check_one(&s.cfg, &s.db, &log, &AtomicBool::new(true)).unwrap());
        assert_eq!(mag(&s, A).hash_error, "", "cut short: still asked for");
        while check_one(&s.cfg, &s.db, &log, &go).unwrap() {}
        assert_eq!(mag(&s, A).hash_error, "A/C1.MP4 has other contents (SHA-256)");
        assert_eq!(mag(&s, B).hash_error, "");
        look_now(&s);
        assert_eq!(mag(&s, A).changed, "A/C1.MP4 has other contents (SHA-256)", "a later look keeps it");
        std::fs::remove_dir_all(shown(&s.cfg, "Cuts")).unwrap();
        let why = send(&s, &Request::export_check(X).unwrap()).unwrap_err();
        assert!(why.msg().contains("not in the bins"), "{}", why.msg());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
