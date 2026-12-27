//! serve's export worker (PLAN.md D35 step 2, D38): copies the mags queued on exports into
//! the bins, one at a time. A cold mag waits for its pull back from a zmag first.
//!
//! A mag is copied file by file with `std::fs::copy` (a block clone where OpenZFS allows it,
//! a full copy otherwise; never a link) into a hidden folder, checked against the SHA-256 stored
//! at ingest, then renamed into place. A new export is built hidden as a whole
//! (`bins/.exporting-<name>/`) and appears once every mag on it checks out; a mag added to
//! an export already shown is built in `bins/<name>/.exporting-<mag folder>/`. A mag already
//! there that still checks out is not copied again. Files are 0640 and folders 0770, so the
//! bins folder's default ACL entry for `magvault-bins` (D38, [`super::grant`]) gives that
//! group read and delete.

use super::store::{self, Export, ExportState, PullStatus, Waiting};
use super::watch;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, ErrorKind, Result};
use crate::events::{self, Event};
use crate::log::Log;
use crate::mag::store::MagStatus;
use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The start of a folder being built: hidden in the bins, and vetoed by the Samba share.
pub const BUILDING: &str = ".exporting-";
/// Files in an export: read by the bins group, changed by nobody but serve's account.
const FILE_MODE: u32 = 0o640;
/// Folders in an export: the bins group may delete in them (D38).
pub const DIR_MODE: u32 = 0o770;

/// The export's folder once shown: `bins/<name>`.
pub fn shown(cfg: &Config, name: &str) -> PathBuf {
    cfg.paths.bins.join(name)
}

/// The export's folder until every mag on it is copied: `bins/.exporting-<name>`.
pub fn hidden(cfg: &Config, name: &str) -> PathBuf {
    cfg.paths.bins.join(format!("{BUILDING}{name}"))
}

/// Where the export's folder is now: shown once it is, hidden before.
pub fn home(cfg: &Config, name: &str) -> PathBuf {
    let s = shown(cfg, name);
    if s.is_dir() {
        s
    } else {
        hidden(cfg, name)
    }
}

/// A hidden export shown as if its mags were copied (the screens' tests).
#[cfg(test)]
pub fn show_for_test(cfg: &Config, name: &str) -> std::io::Result<()> {
    std::fs::rename(hidden(cfg, name), shown(cfg, name))
}

/// Held while a card is written or an export folder is renamed into place, so serve's
/// request and the worker never write into a folder the other is moving. `None` when the
/// lock file cannot be taken: the work goes ahead, as before.
pub fn held(cfg: &Config) -> Option<std::fs::File> {
    let lock = cfg.paths.db_file().with_file_name("exports.lock");
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(lock);
    match f {
        Ok(f) if f.lock().is_ok() => Some(f),
        Ok(_) | Err(_) => None,
    }
}

/// Make a folder of an export (and its parents) with the export's folder mode.
///
/// # Errors
/// It cannot be made.
pub fn make_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| io(format!("cannot create {}: {e}", dir.display())))?;
    set_mode(dir, DIR_MODE)
}

fn set_mode(p: &Path, mode: u32) -> Result<()> {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode))
        .map_err(|e| io(format!("cannot set the mode of {}: {e}", p.display())))
}

fn io(msg: String) -> Error {
    Error::with(ErrorKind::Io, msg)
}

pub struct Worker {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

/// As the encoder's: stopped cleanly when it goes out of scope, also on an early return.
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if self.handle.take().is_some_and(|h| h.join().is_err()) {
            crate::log::dbg("export", "the export worker ended in a panic");
        }
    }
}

/// Start the worker thread.
pub fn start(cfg: &Config) -> Worker {
    let stop = Arc::new(AtomicBool::new(false));
    let (c2, s2) = (cfg.clone(), stop.clone());
    let handle = std::thread::spawn(move || worker(&c2, &s2));
    Worker { stop, handle: Some(handle) }
}

fn worker(cfg: &Config, stop: &AtomicBool) {
    let log = Log::new(&cfg.paths.logs);
    let db = match Db::open_existing(&cfg.paths.db_file()) {
        Ok(d) => d,
        Err(e) => {
            log.error("export", &format!("export worker not started: {}", e.msg()), &[]);
            return;
        }
    };
    match store::requeue_copying(&db, &now()) {
        Ok(v) if v.is_empty() => {}
        Ok(v) => log.info(
            "export",
            &format!("{} queued again: running when serve stopped", crate::util::count(v.len(), "export copy")),
        ),
        Err(e) => log.error("export", &format!("cannot queue the interrupted export copies again: {}", e.msg()), &[]),
    }
    if let Err(e) = show_finished(cfg, &db, &log) {
        log.error("export", &format!("cannot look for finished exports still hidden: {}", e.msg()), &[]);
    }
    match store::waiting(&db) {
        Ok(w) => log.info(
            "export",
            &format!("export worker started: {mags} waiting", mags = crate::util::count(w.len(), "mag")),
        ),
        Err(e) => log.warn("export", &format!("export worker started; its queue cannot be read: {}", e.msg())),
    }
    let mut said = None;
    let mut looked: Option<Instant> = None;
    while !stop.load(Ordering::SeqCst) {
        // Said once until it changes or reads again.
        let failed = tick(cfg, &db, &log, stop).err().map(|e| e.into_msg());
        if failed.is_some() && failed != said {
            log.warn("export", &format!("the export queue waits: {}", failed.as_deref().unwrap_or("")));
        }
        said = failed;
        // What people did in the bins (D38): at the start, then every 10 minutes.
        if looked.is_none_or(|t| t.elapsed() >= watch::EVERY) {
            look(cfg, &db, &log);
            looked = Some(Instant::now());
        }
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

pub(super) fn now() -> String {
    crate::time::iso_utc(crate::time::now_secs())
}

/// [`watch::pass`]; what it could not read is logged, and looked at again next time.
fn look(cfg: &Config, db: &Db, log: &Log) {
    if let Err(e) = watch::pass(cfg, db, log) {
        log.warn("export", &format!("cannot look at the exports in the bins: {}", e.msg()));
    }
}

/// One pass: mags that went cold while queued get their pull, pulls that ended without the
/// mag fail it, and the oldest mag that is online is copied. With none to copy, one mag's
/// full check, when the admin asked for it.
///
/// # Errors
/// The queue cannot be read.
pub fn tick(cfg: &Config, db: &Db, log: &Log, stop: &AtomicBool) -> Result<()> {
    let waiting = store::waiting(db)?;
    for w in waiting.iter().filter(|w| w.mag_status != MagStatus::Online) {
        if let Err(e) = wait_for_pull(cfg, db, log, w) {
            log.error("export", &format!("cannot follow the pull of {}: {}", w.folder, e.msg()), &[]);
        }
    }
    // A mag with damaged files waits until they are put back (D66).
    let held = |w: &Waiting| crate::zmag::mend::store::held(db, &w.mag_id).map(|h| h.is_some());
    let mut next = None;
    for w in waiting.iter().filter(|w| w.mag_status == MagStatus::Online) {
        if !held(w)? {
            next = Some(w);
            break;
        }
    }
    if let Some(w) = next {
        let e = store::get(db, &w.export_id)?.ok_or_else(|| Error::new(format!("no export {}", w.export_id)))?;
        watch::drop_deleted(cfg, db, log, &e)?;
        copy_one(cfg, db, log, &e, w, stop);
    } else {
        watch::check_one(cfg, db, log, stop)?;
    }
    Ok(())
}

/// Copy every mag that can be now, in this thread (`serve --once`).
pub fn drain(cfg: &Config, db: &Db, log: &Log) {
    let stop = AtomicBool::new(false);
    // Each pass copies one mag; a pass is run for each mag online now, and once at least for
    // the pulls.
    let online = store::waiting(db).map(|w| w.iter().filter(|w| w.mag_status == MagStatus::Online).count());
    for _ in 0..online.unwrap_or(0).max(1) {
        if let Err(e) = tick(cfg, db, log, &stop) {
            log.warn("export", &format!("the export queue waits: {}", e.msg()));
            return;
        }
    }
    look(cfg, db, log);
}

/// A mag not online: queued, it gets a cold pull (once); pulling, with no pull open any
/// more, it failed.
fn wait_for_pull(cfg: &Config, db: &Db, log: &Log, w: &Waiting) -> Result<()> {
    let pulls: Vec<_> = store::pulls_of(db, &w.export_id)?.into_iter().filter(|p| p.mag_id == w.mag_id).collect();
    let open = pulls.iter().any(|p| p.status.open());
    let t = now();
    match w.state {
        ExportState::Queued if w.mag_status == MagStatus::Cold => {
            if !open {
                let by = store::get(db, &w.export_id)?.map(|e| e.created_by).unwrap_or_default();
                store::request_pull(db, &crate::util::uuid_v4()?, &w.mag_id, &w.export_id, &by, &t)?;
            }
            store::set_state(db, &w.export_id, &w.mag_id, ExportState::Pulling, None, &t)?;
            log.info("export", &format!("{} is cold: a pull request for the Zmag manager first", w.folder));
        }
        ExportState::Pulling if !open && w.mag_status == MagStatus::Cold => {
            // Cancelled is the admin's own choice: no error.
            if pulls.last().is_some_and(|p| p.status == PullStatus::Cancelled) {
                let why = "its cold pull was cancelled; add it again to retry";
                store::set_state(db, &w.export_id, &w.mag_id, ExportState::Failed, Some(why), &t)?;
                log.warn("export", &format!("{}: {why}", w.folder));
            } else {
                let why = "its cold pull failed; add it again to retry";
                store::set_state(db, &w.export_id, &w.mag_id, ExportState::Failed, Some(why), &t)?;
                log.error("export", &format!("{}: {why}", w.folder), &[]);
            }
        }
        _ => return Ok(()),
    }
    card(cfg, db, log, &w.export_id);
    Ok(())
}

/// Copy one mag and record how it went.
fn copy_one(cfg: &Config, db: &Db, log: &Log, e: &Export, w: &Waiting, stop: &AtomicBool) {
    // A mag there already is checked first (`checking`), and copied again only if it must be.
    let there = home(cfg, &e.name).join(&w.folder).is_dir();
    if there && !begin(cfg, db, log, e, w, ExportState::Checking) {
        return;
    }
    let checked = if there { check_mag(cfg, db, e, w) } else { Ok(None) };
    let copied = match checked {
        Ok(Some(c)) => Ok(c),
        Ok(None) if !begin(cfg, db, log, e, w, ExportState::Copying) => return,
        Ok(None) => copy_in(cfg, db, e, w, stop),
        Err(err) => Err(err),
    };
    // serve is stopping: the copy stays `checking` or `copying`, queued again at the next start.
    if copied.is_err() && stop.load(Ordering::SeqCst) {
        return;
    }
    let t = now();
    match copied {
        Ok(c) => {
            let marked = store::set_state(db, &e.id, &w.mag_id, ExportState::Done, None, &t);
            if let Err(err) = marked {
                log.error("export", &format!("cannot record the copy of {}: {}", w.folder, err.msg()), &[]);
            }
            let how = if c.skipped { "already there and checked" } else { "copied and checked" };
            log.info(
                "export",
                &format!(
                    "{} in {}: {how} ({files}, {} bytes)",
                    w.folder,
                    e.name,
                    c.bytes,
                    files = crate::util::count(c.files, "file")
                ),
            );
            if let Err(err) = complete(cfg, db, log, e, &c) {
                not_shown(db, log, e, (&w.mag_id, &w.folder), &err);
            }
        }
        Err(err) => {
            let msg = err.msg().to_string();
            if let Err(e2) = store::set_state(db, &e.id, &w.mag_id, ExportState::Failed, Some(&msg), &t) {
                log.error("export", &format!("cannot record the failed copy of {}: {}", w.folder, e2.msg()), &[]);
            }
            let what = format!("export copy of {} into {} failed: {msg}", w.folder, e.name);
            log.error("export", &what, &[]);
            events::problem(db, log, events::Problem::CopyFailed, &what, &[("mag", w.folder.clone())]);
        }
    }
    card(cfg, db, log, &e.id);
}

/// Every mag is copied, but the export cannot be shown (a full disk): the last mag counts as
/// failed with the reason, so nobody is told that an export is there which they cannot see.
/// Added again, it is only checked, and the export is shown.
fn not_shown(db: &Db, log: &Log, e: &Export, (mag, folder): (&str, &str), err: &Error) {
    let full = if crate::util::says_full(err.msg()) { "the bins are full: " } else { "" };
    let why = format!("{full}every file is copied, but the export cannot be shown; add it again to finish it");
    if let Err(e2) = store::set_state(db, &e.id, mag, ExportState::Failed, Some(&why), &now()) {
        log.error("export", &format!("cannot record that {} is not shown: {}", e.name, e2.msg()), &[]);
    }
    let what = format!("{} is copied but not shown: {}", e.name, err.msg());
    log.error("export", &what, &[]);
    events::problem(db, log, events::Problem::CopyFailed, &what, &[("mag", folder.to_string())]);
}

/// At the worker's start: an export whose mags are all copied and that is still hidden
/// (serve stopped between the two) is shown.
fn show_finished(cfg: &Config, db: &Db, log: &Log) -> Result<()> {
    for x in store::names(db)? {
        if !hidden(cfg, &x.name).is_dir() || shown(cfg, &x.name).is_dir() {
            continue;
        }
        let (Some(e), mags) = (store::get(db, &x.id)?, store::mags(db, &x.id)?) else { continue };
        let Some(last) = mags.last() else { continue };
        if let Err(err) = complete(cfg, db, log, &e, &Copied { files: 0, bytes: 0, skipped: true }) {
            not_shown(db, log, &e, (&last.mag_id, &last.folder), &err);
            card(cfg, db, log, &e.id);
        }
    }
    Ok(())
}

/// The mag's state is `checking` or `copying`, said in the log and on the card; `false` when
/// the state could not be recorded (nothing is done then).
fn begin(cfg: &Config, db: &Db, log: &Log, e: &Export, w: &Waiting, state: ExportState) -> bool {
    if let Err(err) = store::set_state(db, &e.id, &w.mag_id, state, None, &now()) {
        log.error("export", &format!("cannot start the {} of {}: {}", state.as_str(), w.folder, err.msg()), &[]);
        return false;
    }
    card(cfg, db, log, &e.id);
    let line = match state {
        ExportState::Checking => format!("checking {} in {}", w.folder, e.name),
        _ => format!("copying {} into {}", w.folder, e.name),
    };
    log.info("export", &line);
    true
}

/// Every mag of the export copied and checked: a hidden export is shown, and `export-done`
/// says the export is complete (again, after mags were added to it). A mag that was only
/// checked (there already, nothing copied) writes no event, unless it shows the export.
///
/// # Errors
/// The export cannot be read, or its folder cannot be renamed into place.
fn complete(cfg: &Config, db: &Db, log: &Log, e: &Export, c: &Copied) -> Result<()> {
    let mags = store::mags(db, &e.id)?;
    if mags.iter().any(|m| m.state != ExportState::Done) {
        return Ok(());
    }
    let to = shown(cfg, &e.name);
    let revealed = {
        let _held = held(cfg);
        let from = home(cfg, &e.name);
        if from != to {
            rename(&from, &to)?;
        }
        from != to
    };
    if c.skipped && !revealed {
        return Ok(());
    }
    log.info(
        "export",
        &format!("{} is complete: {mags}, every file checked", e.name, mags = crate::util::count(mags.len(), "mag")),
    );
    let f = [
        ("export", e.name.clone()),
        ("export_id", e.id.clone()),
        ("export_path", to.display().to_string()),
        ("mags", mags.len().to_string()),
    ];
    events::record_or_warn(db, log, Event::ExportDone, &f);
    Ok(())
}

/// The card follows every change; one not written is logged, the next change writes it.
fn card(cfg: &Config, db: &Db, log: &Log, export: &str) {
    let written = store::get(db, export).and_then(|e| match e {
        Some(e) => super::apply::write_card(cfg, db, &e),
        None => Ok(()),
    });
    if let Err(e) = written {
        log.warn("export", &format!("the export card was not rewritten: {}", e.msg()));
    }
}

/// What a mag's copy came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Copied {
    pub files: usize,
    pub bytes: u64,
    /// Already there and checked: nothing copied.
    pub skipped: bool,
}

/// Copy a mag into its export, check it and put it in place (inside a hidden export, or
/// beside the mags of a shown one).
///
/// # Errors
/// The mag is not in the mags folder, a file cannot be copied, the copy does not match the
/// stored hashes, or a folder cannot be renamed. Nothing half-copied is ever shown.
pub fn copy_mag(cfg: &Config, db: &Db, e: &Export, w: &Waiting, stop: &AtomicBool) -> Result<Copied> {
    match check_mag(cfg, db, e, w)? {
        Some(c) => Ok(c),
        None => copy_in(cfg, db, e, w, stop),
    }
}

/// The mag's files as stored at ingest: (rel, size, SHA-256), and their bytes.
type Expected = (Vec<crate::mag::store::File>, u64);

fn expected(db: &Db, w: &Waiting) -> Result<Expected> {
    let stored = crate::mag::store::files_of(db, &w.mag_id)?;
    let bytes = stored.iter().map(|f| f.size).sum();
    Ok((stored, bytes))
}

/// The mag is in its export already and every file checks out: what it holds; `None` when
/// it is not there or must be copied again.
///
/// # Errors
/// A database error.
pub fn check_mag(cfg: &Config, db: &Db, e: &Export, w: &Waiting) -> Result<Option<Copied>> {
    let (stored, bytes) = expected(db, w)?;
    let want: Vec<(&str, u64, &str)> = stored.iter().map(|f| (f.rel.as_str(), f.size, f.sha256.as_str())).collect();
    let place = home(cfg, &e.name).join(&w.folder);
    let good = place.is_dir() && crate::ingest::verify_tree(&place, &want, "checking", &Quiet).is_ok();
    Ok(good.then_some(Copied { files: stored.len(), bytes, skipped: true }))
}

/// Copy the mag into its export (a copy there that did not check out is replaced), check
/// it, and put it in place.
fn copy_in(cfg: &Config, db: &Db, e: &Export, w: &Waiting, stop: &AtomicBool) -> Result<Copied> {
    let src = cfg.paths.mags.join(&w.folder);
    if w.folder.is_empty() || !src.is_dir() {
        crate::bail!("{} is not in the mags folder on the server", w.folder);
    }
    let (stored, bytes) = expected(db, w)?;
    let expected: Vec<(&str, u64, &str)> = stored.iter().map(|f| (f.rel.as_str(), f.size, f.sha256.as_str())).collect();
    let home = home(cfg, &e.name);
    let new = home != shown(cfg, &e.name);
    let place = home.join(&w.folder);
    {
        // In a hidden export the mag is built in place; in a shown one beside it, hidden.
        let build = if new { place.clone() } else { home.join(format!("{BUILDING}{}", w.folder)) };
        if build.exists() {
            std::fs::remove_dir_all(&build).map_err(|err| io(format!("cannot clear {}: {err}", build.display())))?;
        }
        if new {
            make_dir(&home)?;
        }
        copy_tree(&src, &build, stop)?;
        crate::ingest::verify_tree(&build, &expected, "checking", &Quiet)?;
        if !new {
            if place.exists() {
                std::fs::remove_dir_all(&place)
                    .map_err(|err| io(format!("cannot remove the old copy {}: {err}", place.display())))?;
            }
            rename(&build, &place)?;
        }
    }
    Ok(Copied { files: stored.len(), bytes, skipped: false })
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        crate::bail!("cannot put {} in place: {} is there already", from.display(), to.display());
    }
    std::fs::rename(from, to).map_err(|e| io(format!("cannot rename {} to {}: {e}", from.display(), to.display())))?;
    if let Some(parent) = to.parent() {
        crate::textfile::sync_dir(parent);
    }
    Ok(())
}

/// Copy every file of `src` into `dest` (made here) but Magvault's `.magvault/`:
/// `std::fs::copy`, the source's time, files 0640 (and read-only for the bins group where
/// they inherit its entry), folders 0770.
fn copy_tree(src: &Path, dest: &Path, stop: &AtomicBool) -> Result<()> {
    make_dir(dest)?;
    // Magvault's own state beside the card (backups, its lock) is not part of the mag.
    let files: Vec<_> = crate::probe::walk(src)?.into_iter().filter(|f| !f.rel.starts_with(".magvault/")).collect();
    // Parents sort before their folders.
    let dirs: BTreeSet<&Path> = files
        .iter()
        .flat_map(|f| Path::new(&f.rel).ancestors().skip(1).filter(|a| !a.as_os_str().is_empty()))
        .collect();
    for d in dirs {
        make_dir(&dest.join(d))?;
    }
    let mut written = Vec::new();
    for f in &files {
        if stop.load(Ordering::SeqCst) {
            crate::bail!("serve is stopping");
        }
        let to = dest.join(&f.rel);
        written.push(to.clone());
        std::fs::copy(&f.abs, &to).map_err(|e| io(format!("cannot copy {}: {e}", f.abs.display())))?;
        set_mode(&to, FILE_MODE)?;
        let modified = std::fs::metadata(&f.abs).and_then(|m| m.modified());
        let kept = modified.and_then(|t| std::fs::File::options().write(true).open(&to)?.set_modified(t));
        if let Err(e) = kept {
            crate::log::dbg("export", &format!("the time of {} was not kept: {e}", to.display()));
        }
    }
    // Read only for the bins group by its own entry, not only by the mask (D38).
    super::grant::read_only(dest, &written)
}

/// The check draws nothing: the worker has no operator.
struct Quiet;

impl crate::ui::Ui for Quiet {
    fn say(&self, line: &str) {
        crate::log::dbg("export", line);
    }
    fn progress_every(&self) -> Option<Duration> {
        None
    }
    fn progress(&self, _: &str, _: u64, _: u64) {}
    fn progress_end(&self, _: &str, _: u64, _: u64) {}
    fn pass_through(&self, _: &[u8]) -> bool {
        false
    }
    fn confirm(&self, _: &str) -> Result<bool> {
        crate::bail!("the export worker cannot ask")
    }
    fn choose(&self, _: &str, _: &[&str]) -> Result<Option<usize>> {
        crate::bail!("the export worker cannot ask")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::store::PullStatus;
    use crate::projects::{Kind, Request, RequestAction};
    use crate::testkit::{self, Server};
    use std::os::unix::fs::MetadataExt;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000d1";
    const WARM: &str = "cce28b9f-0000-4000-8000-0000000000d2";
    const OTHER: &str = "cce28b9f-0000-4000-8000-0000000000d3";
    const COLD: &str = "cce28b9f-0000-4000-8000-0000000000d4";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000d5";
    const NAME: &str = "Bamba-Cutaways";

    fn install(name: &str) -> Server {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let warm = testkit::mag_on_disk(&s, WARM, P, &[("A/C1.MP4", b"one"), ("A/sub/C2.XML", b"two")]);
        std::fs::create_dir_all(warm.join(".magvault")).unwrap();
        std::fs::write(warm.join(".magvault/magcard.lock"), b"").unwrap();
        testkit::mag_on_disk(&s, OTHER, P, &[("B/C3.MP4", b"three")]);
        testkit::mag(&s.db, COLD, P, &[("C/C4.MP4", b"four")]);
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[COLD.into()]).unwrap();
        let mut r = Request::new(RequestAction::ExportCreate).unwrap();
        (r.library_mut().export, r.library_mut().name, r.library_mut().project) = (X.into(), NAME.into(), P.into());
        super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "odofad", "t0").unwrap();
        s
    }

    fn add(s: &Server, mag: &str) {
        let r = Request::export_add(X, mag).unwrap();
        super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "odofad", "t1").unwrap();
    }

    fn states(s: &Server) -> Vec<(String, ExportState)> {
        store::mags(&s.db, X).unwrap().into_iter().map(|m| (m.mag_id, m.state)).collect()
    }

    fn state(s: &Server, mag: &str) -> ExportState {
        states(s).into_iter().find(|(m, _)| m == mag).unwrap().1
    }

    fn pass(s: &Server) {
        let log = Log::new(&s.cfg.paths.logs);
        tick(&s.cfg, &s.db, &log, &AtomicBool::new(false)).unwrap();
    }

    fn events(s: &Server, event: &str) -> Vec<String> {
        let rows = s.db.query("SELECT body FROM event_outbox WHERE event = ?1 ORDER BY seq", &[event.into()]).unwrap();
        rows.iter().map(|r| r[0].text().unwrap_or("").to_string()).collect()
    }

    fn mode(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().mode() & 0o777
    }

    #[test]
    fn a_new_export_is_built_hidden_and_shown_once_every_mag_checks_out() {
        let s = install("export-new");
        assert!(hidden(&s.cfg, NAME).is_dir() && !shown(&s.cfg, NAME).exists(), "hidden from the start");
        add(&s, WARM);
        add(&s, OTHER);
        pass(&s);
        assert_eq!(state(&s, WARM), ExportState::Done);
        let inside = hidden(&s.cfg, NAME).join(testkit::folder(WARM));
        assert!(inside.is_dir() && !shown(&s.cfg, NAME).exists(), "built inside, still hidden: one mag waits");
        assert!(events(&s, "export-done").is_empty());
        pass(&s);
        assert_eq!(state(&s, OTHER), ExportState::Done);
        let dir = shown(&s.cfg, NAME);
        assert!(!hidden(&s.cfg, NAME).exists(), "renamed into place");
        let mag = dir.join(testkit::folder(WARM));
        assert_eq!(std::fs::read(mag.join("A/sub/C2.XML")).unwrap(), b"two");
        assert!(mag.join(crate::magcard::FILE_NAME).is_file(), "the whole mag, its card too");
        assert!(!mag.join(".magvault").exists(), "not Magvault's own state");
        assert_eq!(
            (mode(&mag.join("A/C1.MP4")), mode(&mag.join("A/sub")), mode(&mag), mode(&dir)),
            (0o640, 0o770, 0o770, 0o770)
        );
        let src = std::fs::metadata(s.cfg.paths.mags.join(testkit::folder(WARM)).join("A/C1.MP4")).unwrap();
        assert_eq!(std::fs::metadata(mag.join("A/C1.MP4")).unwrap().mtime(), src.mtime(), "the source's time");
        let card = super::super::card::ExportCard::read(&dir).unwrap();
        assert!(card.mags.iter().all(|m| m.state == "done"), "the card follows");
        let done = events(&s, "export-done");
        assert_eq!(done.len(), 1, "once, when the last mag is in");
        assert!(
            done[0].contains(&format!("export_path: {}\n", dir.display())) && done[0].contains("mags: 2\n"),
            "{}",
            done[0]
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn an_export_that_cannot_be_shown_is_not_done_and_a_later_start_shows_a_finished_one() {
        let s = install("export-not-shown");
        add(&s, WARM);
        // A file in the way stands in for a full disk: the rename fails.
        std::fs::write(shown(&s.cfg, NAME), b"in the way").unwrap();
        pass(&s);
        assert_eq!(state(&s, WARM), ExportState::Failed);
        let why = store::mags(&s.db, X).unwrap()[0].error.clone();
        assert!(why.contains("the export cannot be shown; add it again to finish it"), "{why}");
        assert!(events(&s, "export-done").is_empty() && events(&s, "problem").len() == 1);
        std::fs::remove_file(shown(&s.cfg, NAME)).unwrap();
        add(&s, WARM);
        pass(&s);
        assert_eq!(state(&s, WARM), ExportState::Done);
        assert!(shown(&s.cfg, NAME).is_dir());
        // serve stopped after the last copy, before the rename.
        std::fs::rename(shown(&s.cfg, NAME), hidden(&s.cfg, NAME)).unwrap();
        show_finished(&s.cfg, &s.db, &Log::new(&s.cfg.paths.logs)).unwrap();
        assert!(shown(&s.cfg, NAME).is_dir() && !hidden(&s.cfg, NAME).exists());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_mag_added_later_is_built_beside_the_others_and_a_good_copy_is_not_made_again() {
        let s = install("export-later");
        add(&s, WARM);
        pass(&s);
        add(&s, OTHER);
        // A leftover of a copy that was cut short is cleared first.
        let leftover = shown(&s.cfg, NAME).join(format!("{BUILDING}{}", testkit::folder(OTHER)));
        std::fs::create_dir_all(&leftover).unwrap();
        std::fs::write(leftover.join("junk"), b"x").unwrap();
        pass(&s);
        assert_eq!(state(&s, OTHER), ExportState::Done);
        assert!(!leftover.exists());
        assert_eq!(events(&s, "export-done").len(), 2, "complete again");
        let other = shown(&s.cfg, NAME).join(testkit::folder(OTHER));
        assert_eq!(std::fs::read(other.join("B/C3.MP4")).unwrap(), b"three");
        // Copied again: a good copy stays, a changed one is replaced.
        let w = |mag: &str| store::waiting(&s.db).unwrap().into_iter().find(|w| w.mag_id == mag).unwrap();
        let e = store::get(&s.db, X).unwrap().unwrap();
        let stop = AtomicBool::new(false);
        store::set_state(&s.db, X, OTHER, ExportState::Queued, None, "t2").unwrap();
        assert!(copy_mag(&s.cfg, &s.db, &e, &w(OTHER), &stop).unwrap().skipped);
        std::fs::write(other.join("B/C3.MP4"), b"THREE").unwrap();
        let c = copy_mag(&s.cfg, &s.db, &e, &w(OTHER), &stop).unwrap();
        assert_eq!((c.skipped, c.files, c.bytes), (false, 1, 5));
        assert_eq!(std::fs::read(other.join("B/C3.MP4")).unwrap(), b"three");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_mag_exported_again_that_checks_out_is_only_checked_and_writes_no_event() {
        let s = install("export-recheck");
        add(&s, WARM);
        pass(&s);
        assert_eq!((events(&s, "export-started").len(), events(&s, "export-done").len()), (1, 1));
        add(&s, WARM);
        assert_eq!(state(&s, WARM), ExportState::Queued);
        pass(&s);
        assert_eq!(state(&s, WARM), ExportState::Done);
        assert_eq!((events(&s, "export-started").len(), events(&s, "export-done").len()), (1, 1), "no event");
        let log = testkit::log_text(&s.cfg.paths.logs);
        assert!(log.contains(&format!("checking {} in {NAME}", testkit::folder(WARM))), "{log}");
        assert!(log.contains("already there and checked"), "{log}");
        // A file deleted from the share: copied again, and said.
        let mag = shown(&s.cfg, NAME).join(testkit::folder(WARM));
        std::fs::remove_file(mag.join("A/C1.MP4")).unwrap();
        add(&s, WARM);
        pass(&s);
        assert_eq!(std::fs::read(mag.join("A/C1.MP4")).unwrap(), b"one");
        assert_eq!(events(&s, "export-done").len(), 2);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_copy_that_does_not_match_its_hashes_fails_and_shows_nothing() {
        let s = install("export-bad");
        add(&s, WARM);
        std::fs::write(s.cfg.paths.mags.join(testkit::folder(WARM)).join("A/C1.MP4"), b"0ne").unwrap();
        pass(&s);
        assert_eq!(state(&s, WARM), ExportState::Failed);
        let m = &store::mags(&s.db, X).unwrap()[0];
        assert!(m.error.contains("SHA-256 mismatch: A/C1.MP4"), "{}", m.error);
        assert!(!shown(&s.cfg, NAME).exists(), "never shown");
        assert!(events(&s, "problem")[0].contains("kind: copy-failed"));
        assert!(events(&s, "export-done").is_empty());
        // Added again once the cause is mended: copied.
        std::fs::write(s.cfg.paths.mags.join(testkit::folder(WARM)).join("A/C1.MP4"), b"one").unwrap();
        add(&s, WARM);
        assert_eq!(state(&s, WARM), ExportState::Queued);
        pass(&s);
        assert_eq!(state(&s, WARM), ExportState::Done);
        assert!(shown(&s.cfg, NAME).join(testkit::folder(WARM)).is_dir());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_cold_mag_waits_for_its_pull_and_fails_when_the_pull_ends_without_it() {
        let s = install("export-cold");
        add(&s, COLD);
        assert_eq!(state(&s, COLD), ExportState::Pulling);
        pass(&s);
        assert_eq!(state(&s, COLD), ExportState::Pulling, "waits while its pull is open");
        let pull = store::pulls_of(&s.db, X).unwrap()[0].id.clone();
        store::set_pull(&s.db, &pull, PullStatus::Cancelled, None, None, "t3").unwrap();
        pass(&s);
        assert_eq!(state(&s, COLD), ExportState::Failed);
        // A queued mag that went cold gets its pull.
        add(&s, OTHER);
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[OTHER.into()]).unwrap();
        pass(&s);
        assert_eq!(state(&s, OTHER), ExportState::Pulling);
        assert!(store::pulls_of(&s.db, X).unwrap().iter().any(|p| p.mag_id == OTHER && p.status.open()));
        // Pulled back: copied.
        s.db.execute("UPDATE mags SET status = 'online' WHERE id = ?1", &[OTHER.into()]).unwrap();
        pass(&s);
        assert_eq!(state(&s, OTHER), ExportState::Done);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_copy_cut_short_by_a_stop_is_queued_again_at_the_next_start() {
        let s = install("export-stop");
        add(&s, WARM);
        store::set_state(&s.db, X, WARM, ExportState::Copying, None, "t2").unwrap();
        let moved = store::requeue_copying(&s.db, "t3").unwrap();
        assert_eq!(moved.len(), 1);
        assert_eq!(state(&s, WARM), ExportState::Queued);
        let e = store::get(&s.db, X).unwrap().unwrap();
        let w = store::waiting(&s.db).unwrap().remove(0);
        assert!(copy_mag(&s.cfg, &s.db, &e, &w, &AtomicBool::new(true)).unwrap_err().msg().contains("stopping"));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
