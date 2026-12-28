//! serve's zmag worker (its own thread and database connection, like the encoder's): every
//! few seconds it reads the pools, records each mounted zmag (and writes its manifest),
//! queues what auto-backup asks for, and runs the next copy.
//!
//! A copy is the whole mag directory with rsync (PLAN.md "Copy method") into
//! `<zmag>/mags/<folder>/`, then every file is checked against the SHA-256 stored at ingest.
//! Only then is the placement complete; a failed copy or check marks it failed.

use super::store::{self, CopyJob, CopyJobStatus, PlacementStatus};
use super::zfs::Pool;
use super::{manifest_text, MANIFEST};
use crate::config::Config;
use crate::db::Db;
use crate::error::{Context, ErrorKind, Result};
use crate::events;
use crate::log::Log;
use crate::time;
use crate::util::count;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The label of a copy's read-back, as [`Progress`] hears it.
const VERIFYING: &str = "verifying";

/// Who auto-backup's copies are requested by.
pub const AUTO_BY: &str = "auto-backup";

pub struct Worker {
    stop: Arc<AtomicBool>,
    handles: Vec<std::thread::JoinHandle<()>>,
}

impl Worker {
    pub fn stop(self) {
        drop(self);
    }
}

/// As the encoder's: stopped cleanly when it goes out of scope, also on an early return.
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for h in self.handles.drain(..) {
            // The threads log their own errors; a panic there has nothing to hand back.
            let _ = h.join();
        }
    }
}

/// Start the worker thread and the path watch (`paths`), which runs beside it so a long
/// copy does not hide a path that drops while it runs.
pub fn start(cfg: &Config) -> Worker {
    let stop = Arc::new(AtomicBool::new(false));
    let (c2, s2) = (cfg.clone(), stop.clone());
    let work = std::thread::spawn(move || worker(&c2, &s2));
    let (log, s3) = (Log::new(&cfg.paths.logs), stop.clone());
    let db_file = cfg.paths.db_file();
    // The watch's own connection, opened on its thread (a connection stays on one thread).
    let watch = std::thread::spawn(move || super::paths::watch(&log, Db::open(&db_file).ok(), &s3));
    Worker { stop, handles: vec![work, watch] }
}

fn worker(cfg: &Config, stop: &AtomicBool) {
    let log = Log::new(&cfg.paths.logs);
    let db = match Db::open_existing(&cfg.paths.db_file()) {
        Ok(d) => d,
        Err(e) => {
            log.error("zmag", &format!("zmag worker not started: {}", e.msg()), &[]);
            return;
        }
    };
    match store::requeue_interrupted(&db) {
        Ok(0) => {}
        Ok(n) => log.info("zmag", &format!("{} queued again: running when serve stopped", count(n, "copy"))),
        Err(e) => log.error("zmag", &format!("cannot queue the interrupted copies again: {}", e.msg()), &[]),
    }
    match super::pull::requeue_interrupted(&db) {
        Ok(0) => {}
        Ok(n) => log.info("zmag", &format!("{} waiting again: running when serve stopped", count(n, "cold pull"))),
        Err(e) => log.error("zmag", &format!("cannot reset the interrupted cold pulls: {}", e.msg()), &[]),
    }
    let mut said_no_zfs = false;
    let mut said_unreadable = None;
    let mut docked = super::check::Docked::default();
    while !stop.load(Ordering::SeqCst) {
        match super::zfs::pools() {
            Ok(p) => {
                said_no_zfs = false;
                docked.ask_for_the_old(&db, &log, &p.zmags);
                // Said once until it changes or reads again.
                let failed = tick(cfg, &db, &log, &p.zmags).err().map(|e| e.into_msg());
                if failed.is_some() && failed != said_unreadable {
                    log.warn("zmag", failed.as_deref().unwrap_or(""));
                }
                said_unreadable = failed;
            }
            // serve is stopping: its own signal ended the tool, which says nothing of ZFS. The
            // stop may reach the tool (systemd signals every process of the unit) a moment
            // before serve's flag is set: that moment is waited for.
            Err(_) if stopping(stop) => {}
            // No ZFS tools (or no module): nothing to do; said once. The package is named
            // only when a tool is missing.
            Err(e) if !said_no_zfs => {
                let hint = if e.kind() == crate::error::ErrorKind::ToolMissing {
                    " (the Zmag manager needs zfsutils-linux)"
                } else {
                    ""
                };
                log.warn("zmag", &format!("zmags not read: {}{hint}", e.msg()));
                said_no_zfs = true;
            }
            Err(_) => {}
        }
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Whether serve is stopping, given 2 s to say so: a tool ended by the unit's stop fails a
/// moment before the flag is set.
fn stopping(stop: &AtomicBool) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if stop.load(Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    stop.load(Ordering::SeqCst)
}

/// One pass: record the mounted zmags, queue auto-backup's copies, run the next copy, then
/// the next cold pull (`pull`), the next check asked for (`check`), and the next damaged mag
/// (`mend`): one mag's a pass, so a copy or a pull never waits for more than that.
///
/// # Errors
/// The copy queue could not be read, or a zmag did not take the
/// database's copy. The rest of the pass still runs; the caller says it once.
pub fn tick(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) -> crate::error::Result<()> {
    let now = time::iso_utc(time::now_secs());
    for p in pools {
        record(db, log, p, &now);
    }
    if let Err(e) = auto_queue(db, log, pools, &now) {
        log.error("zmag", &format!("auto-backup: {}", e.msg()), &[]);
    }
    let jobs = store::jobs(db, 0);
    // A mag with damaged files waits until they are put back; not knowing is no yes.
    let held = |mag: &str| super::mend::store::held(db, mag).map_or(true, |h| h.is_some());
    let next = jobs.as_ref().ok().and_then(|jobs| {
        jobs.iter()
            .find(|j| j.status == CopyJobStatus::Queued && mounted(pools, &j.zmag_id).is_some() && !held(&j.mag_id))
    });
    if let Some(job) = next {
        if let Some(pool) = mounted(pools, &job.zmag_id) {
            run(cfg, db, log, job, pool);
        }
    }
    super::pull::tick(cfg, db, log, pools);
    super::check::tick(cfg, db, log, pools);
    super::mend::tick(cfg, db, log, pools);
    jobs.ctx("the copy queue waits")?;
    database_copies(cfg, log, pools)
}

/// The database's newest daily copy on every mounted zmag (`dbcopy`).
///
/// # Errors
/// The first zmag that did not take it; the others are still tried.
fn database_copies(cfg: &Config, log: &Log, pools: &[Pool]) -> Result<()> {
    let from = cfg.paths.db_dir.join(crate::db::backups::DIR);
    let mut first = Ok(());
    for p in pools.iter().filter(|p| p.role.is_some()) {
        let Some(mount) = &p.mountpoint else { continue };
        match super::dbcopy::put(&from, mount) {
            Ok(Some(name)) => log.info("zmag", &format!("{}: the database copy {name} is on it", p.name)),
            Ok(None) => {}
            Err(e) => first = first.and(Err(e).ctx(p.name.clone())),
        }
    }
    first
}

/// The pool of this zmag when it is mounted.
pub(super) fn mounted<'a>(pools: &'a [Pool], zmag: &str) -> Option<&'a Pool> {
    pools.iter().find(|p| p.name == zmag && p.mountpoint.is_some())
}

/// A mounted zmag with a role is recorded; a new one gets its `mags/` folder and manifest.
fn record(db: &Db, log: &Log, p: &Pool, now: &str) {
    let (Some(role), Some(mount)) = (p.role, &p.mountpoint) else { return };
    match store::seen(db, &p.name, role, &p.guid, p.size, now) {
        Ok(store::Seen::New) => {
            log.info("zmag", &format!("{} ({role}) seen for the first time, mounted at {}", p.name, mount.display()))
        }
        Ok(store::Seen::Recreated) => log.warn(
            "zmag",
            &format!("{} is a new pool under a known name: the copies recorded on the old one no longer count", p.name),
        ),
        Ok(store::Seen::Known) => {}
        Err(e) => log.error("zmag", &format!("cannot record {}: {}", p.name, e.msg()), &[]),
    }
    if let Err(e) = check_folders(db, log, p, mount) {
        log.error("zmag", &format!("{}: copies not checked: {}", p.name, e.msg()), &[]);
    }
    if !mount.join(MANIFEST).exists() {
        if let Err(e) = write_manifest(db, &p.name, mount) {
            log.warn("zmag", &format!("{}: manifest not written: {}", p.name, e.msg()));
        }
    }
}

/// A complete copy whose folder is not on the mounted zmag no longer counts (suspect).
fn check_folders(db: &Db, log: &Log, p: &Pool, mount: &Path) -> Result<()> {
    let mags = crate::mag::store::sizes(db)?;
    for id in store::complete_on(db, &p.name)? {
        let Some(m) = mags.iter().find(|m| m.id == id) else { continue };
        if super::onzmag::folder(mount, Some(&m.folder)).is_err() {
            store::suspect(db, &p.name, Some(&id), "folder missing")?;
            log.warn("zmag", &format!("{}: {} is not on it; that copy no longer counts", p.name, m.folder));
        }
    }
    Ok(())
}

/// `<mount>/magvault-zmag.txt` from the database (id, role, created, the mags it holds).
fn write_manifest(db: &Db, zmag: &str, mount: &Path) -> Result<()> {
    let Some(z) = store::zmags(db)?.into_iter().find(|z| z.id == zmag) else { return Ok(()) };
    super::onzmag::mags(mount)?;
    let text = manifest_text(&z.id, z.role, &z.created_at, &store::complete_on(db, zmag)?);
    crate::textfile::atomic_write(&mount.join(MANIFEST), text.as_bytes())
}

/// Auto-backup tries a copy that failed again after a day.
const AGAIN_SECS: i64 = 86_400;

/// Auto-backup: each mounted zmag gets the online mags that have no copy on a zmag of its
/// role yet, none queued for that role, and no copy to it that failed in the last day (that
/// one is tried again by itself then, or by hand, `c`). A mag whose copy on this very zmag is
/// suspect is copied there again, whatever the others hold. A mag larger than the space left
/// waits.
fn auto_queue(db: &Db, log: &Log, pools: &[Pool], now: &str) -> Result<()> {
    let roles: Vec<(String, super::Role)> = store::zmags(db)?.into_iter().map(|z| (z.id, z.role)).collect();
    let role_of = |z: &str| roles.iter().find(|(id, _)| id == z).map(|(_, r)| *r);
    let placed = store::placements(db)?;
    let failed = store::failed_copies_since(db, &time::iso_utc(time::now_secs() - AGAIN_SECS))?;
    let mut open = store::jobs(db, 0)?;
    for pool in pools.iter().filter(|p| p.mountpoint.is_some()) {
        let Some(role) = role_of(&pool.name) else { continue };
        let mut free = pool.size.saturating_sub(pool.alloc);
        for m in crate::mag::store::sizes(db)?.into_iter().filter(|m| m.status == crate::mag::store::MagStatus::Online)
        {
            let has_role = placed.iter().any(|p| {
                p.mag_id == m.id && p.status == PlacementStatus::Complete && role_of(&p.zmag_id) == Some(role)
            });
            let suspect = placed
                .iter()
                .any(|p| p.mag_id == m.id && p.zmag_id == pool.name && p.status == PlacementStatus::Suspect);
            let queued = open.iter().any(|j| {
                j.mag_id == m.id && (j.zmag_id == pool.name || (!suspect && role_of(&j.zmag_id) == Some(role)))
            });
            let failed_here = failed.iter().any(|f| f.folder == m.folder && f.zmag == pool.name);
            // The suspect copy's files make way for the new ones.
            let there =
                suspect && pool.mountpoint.as_ref().is_some_and(|d| super::onzmag::folder(d, Some(&m.folder)).is_ok());
            let room = if there { free + m.size } else { free };
            if (has_role && !suspect)
                || queued
                || failed_here
                || m.size > room
                || super::mend::store::held(db, &m.id)?.is_some()
            {
                continue;
            }
            store::queue(db, &crate::util::uuid_v4()?, &m.id, &pool.name, m.size as i64, AUTO_BY, now)?;
            log.info("zmag", &format!("auto-backup: {} queued for {} ({role})", m.folder, pool.name));
            free = room - m.size;
            open = store::jobs(db, 0)?;
        }
    }
    Ok(())
}

/// Run one copy and record how it ended.
fn run(cfg: &Config, db: &Db, log: &Log, job: &CopyJob, pool: &Pool) {
    let now = || time::iso_utc(time::now_secs());
    let started = store::set_status(db, &job.id, CopyJobStatus::Running, None, &now())
        .and_then(|()| store::placement_copying(db, &crate::util::uuid_v4()?, &job.mag_id, &job.zmag_id));
    if let Err(e) = started {
        log.error("zmag", &format!("copy of {} to {} not started: {}", job.folder, job.zmag_id, e.msg()), &[]);
        return;
    }
    log.info("zmag", &format!("copy of {} to {} started (rsync, whole mag)", job.folder, job.zmag_id));
    let ended = copy_and_check(cfg, db, job, pool).and_then(|()| {
        let n = store::placement_complete(db, &job.mag_id, &job.zmag_id, &now())?;
        store::set_progress(db, &job.id, job.bytes_total.max(0) as u64)?;
        store::set_status(db, &job.id, CopyJobStatus::Done, None, &now())?;
        Ok(n)
    });
    match ended {
        Ok(n) => {
            log.info("zmag", &format!("{} copied to {} and verified (copy {n})", job.folder, job.zmag_id));
            let mut f = place(job);
            f.extend([
                ("zmag_path", pool.mountpoint.as_ref().map(|m| m.display().to_string()).unwrap_or_default()),
                ("copies", n.to_string()),
            ]);
            events::record_or_warn(db, log, events::Event::ZmagCopyDone, &f);
            if let Some(m) = &pool.mountpoint {
                if let Err(e) = write_manifest(db, &job.zmag_id, m) {
                    log.warn("zmag", &format!("{}: manifest not updated: {}", job.zmag_id, e.msg()));
                }
            }
        }
        // serve is stopping: the copy is queued again and starts over next time.
        Err(_) if crate::interrupt::requested() => {
            if let Err(e) = store::requeue_interrupted(db) {
                log.warn("zmag", &format!("the interrupted copy is queued again at the next start: {}", e.msg()));
            }
        }
        Err(e) => {
            let msg = e.into_msg().replace('\n', " ");
            let marked = store::placement_failed(db, &job.mag_id, &job.zmag_id, &msg)
                .and_then(|()| store::set_status(db, &job.id, CopyJobStatus::Failed, Some(&msg), &now()));
            log.error("zmag", &format!("copy of {} to {} failed: {msg}", job.folder, job.zmag_id), &[]);
            let what = format!("copy of {} to {} failed: {msg}", job.folder, job.zmag_id);
            events::problem(db, log, events::Problem::CopyFailed, &what, &place(job));
            if let Err(e) = marked {
                log.error("zmag", &format!("cannot record the failed copy: {}", e.msg()), &[]);
            }
        }
    }
}

/// Which mag and zmag a copy's event is about (PLAN.md D29).
fn place(job: &CopyJob) -> Vec<(&'static str, String)> {
    vec![("mag", job.folder.clone()), ("mag_id", job.mag_id.clone()), ("zmag", job.zmag_id.clone())]
}

/// rsync the mag folder to the zmag, then check every file against its stored SHA-256.
fn copy_and_check(cfg: &Config, db: &Db, job: &CopyJob, pool: &Pool) -> Result<()> {
    let src = cfg.paths.mags.join(&job.folder);
    let Some(mount) = &pool.mountpoint else { crate::bail!("{} is not mounted", job.zmag_id) };
    if job.folder.is_empty() || !src.is_dir() {
        crate::bail!("{} is not in the mags folder on the server", job.mag_id);
    }
    // A real folder on the zmag itself, never a link back to the server (S4).
    let dest = super::onzmag::copy_target(mount, &job.folder)?;
    let files = crate::probe::walk(&src)?;
    let rels: Vec<&str> = files.iter().map(|f| f.rel.as_str()).collect();
    let list = cfg.paths.incoming.join(format!(".zmag-copy-{}.list", job.id));
    let ui = Progress::new(&cfg.paths.db_file(), Some((&job.id, job.bytes_total.max(0) as u64)));
    let rsync = || {
        let copied = crate::ingest::rsync_copy(&src, &rels, &dest, &list, &ui);
        let _ = std::fs::remove_file(&list); // Only the file list; a leftover is rewritten next time.
        copied
    };
    let had_files = std::fs::read_dir(&dest)?.next().is_some();
    rsync()?;
    let stored = crate::mag::store::files_of(db, &job.mag_id)?;
    let expected: Vec<(&str, u64, &str)> = stored.iter().map(|f| (f.rel.as_str(), f.size, f.sha256.as_str())).collect();
    let first = crate::ingest::verify_tree(&dest, &expected, VERIFYING, &ui);
    // Damaged, or a file that cannot be read (a check marked it so).
    let damaged = first.as_ref().is_err_and(|e| matches!(e.kind(), ErrorKind::Integrity | ErrorKind::Io));
    if !(damaged && had_files) {
        return first;
    }
    // rsync leaves a file alone that has the same size and date, so an older copy that is
    // damaged inside stays so. It is copied whole again, once, and only when the server's own
    // files are right: else the zmag's may be the better ones.
    if crate::ingest::verify_tree(&src, &expected, VERIFYING, &ui).is_err() {
        return first;
    }
    crate::log::dbg("zmag", &format!("{}: the copy on {} is damaged; copied whole again", job.folder, job.zmag_id));
    std::fs::remove_dir_all(&dest)?;
    super::onzmag::copy_target(mount, &job.folder)?;
    rsync()?;
    crate::ingest::verify_tree(&dest, &expected, VERIFYING, &ui)
}

/// rsync's progress, written to the copy's row every second (through its own
/// connection: the copy runs on the worker's thread, the Ui must be `Sync`).
pub(super) struct Progress {
    db: PathBuf,
    /// The copy's row and its bytes; `None` (a cold pull) records nothing.
    job: Option<(String, u64)>,
    /// The mag and zmag of a check that may be stopped while it reads.
    check: Option<(String, String)>,
    stopped: AtomicBool,
    last: Mutex<Option<Instant>>,
}

impl Progress {
    pub(super) fn new(db: &Path, job: Option<(&str, u64)>) -> Progress {
        Progress {
            db: db.to_path_buf(),
            job: job.map(|(id, total)| (id.to_string(), total)),
            check: None,
            stopped: AtomicBool::new(false),
            last: Mutex::new(None),
        }
    }

    /// Of a check: it ends as soon as nobody asks for it any more.
    pub(super) fn of_check(db: &Path, mag: &str, zmag: &str) -> Progress {
        Progress { check: Some((mag.into(), zmag.into())), ..Progress::new(db, None) }
    }

    fn look_if_stopped(&self) {
        let Some((mag, zmag)) = &self.check else { return };
        match Db::open(&self.db).and_then(|db| store::check_asked(&db, mag, zmag)) {
            Ok(asked) => self.stopped.store(!asked, Ordering::SeqCst),
            Err(e) => crate::log::dbg("zmag", &format!("not known whether the check is still wanted: {}", e.msg())),
        }
    }
}

impl Progress {
    /// Progress only: a write that fails is said in the debug log, and the next one (or
    /// the end of the copy) brings the row up to date.
    ///
    /// What was read back is counted on after the whole mag ([`store::CopyJob::step`]).
    fn record(&self, label: &str, done: u64) {
        let Some((job, total)) = &self.job else { return };
        let done = match label {
            "copying" => done.min(*total),
            VERIFYING => total + done,
            _ => return,
        };
        if let Err(e) = Db::open(&self.db).and_then(|db| store::set_progress(&db, job, done)) {
            crate::log::dbg("zmag", &format!("copy progress not recorded: {}", e.msg()));
        }
    }
}

impl crate::ui::Ui for Progress {
    fn say(&self, line: &str) {
        crate::log::dbg("zmag", line);
    }
    fn progress_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }
    fn progress(&self, label: &str, done: u64, _total: u64) {
        let mut last = crate::util::lock(&self.last);
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(900)) {
            return;
        }
        *last = Some(Instant::now());
        self.record(label, done);
        self.look_if_stopped();
    }
    fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
    fn progress_end(&self, label: &str, done: u64, _total: u64) {
        self.record(label, done);
    }
    fn pass_through(&self, _raw: &[u8]) -> bool {
        false
    }
    fn confirm(&self, _question: &str) -> Result<bool> {
        crate::bail!("serve cannot ask")
    }
    fn choose(&self, _question: &str, _options: &[&str]) -> Result<Option<usize>> {
        crate::bail!("serve cannot ask")
    }
}

#[cfg(test)]
mod tests {
    use super::super::Role;
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000c1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000c2";
    const N: &str = "cce28b9f-0000-4000-8000-0000000000c3";

    fn pool(s: &testkit::Server, name: &str, role: Role) -> Pool {
        let mount = s.root.join("zmags").join(name);
        std::fs::create_dir_all(&mount).unwrap();
        Pool {
            name: name.into(),
            guid: format!("g-{name}"),
            size: 1 << 30,
            alloc: 0,
            health: "ONLINE".into(),
            role: Some(role),
            mountpoint: Some(mount),
        }
    }

    #[test]
    fn a_copy_says_when_its_files_are_being_checked_and_how_far_that_is() {
        use crate::ui::Ui;
        use store::CopyStep::{Checking, Copying};
        let s = testkit::server("zmag-progress");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one")]);
        store::seen(&s.db, "zmag-01", Role::Primary, "g1", 100, "t").unwrap();
        store::queue(&s.db, "j1", M, "zmag-01", 200, "op", "t").unwrap();
        store::set_status(&s.db, "j1", CopyJobStatus::Running, None, "t").unwrap();
        let ui = Progress::new(&s.cfg.paths.db_file(), Some(("j1", 200)));
        let step = || store::jobs(&s.db, 0).unwrap()[0].step();
        ui.progress_end("copying", 200, 200);
        assert_eq!((step(), step().percent(200)), (Copying(200), 100));
        ui.progress_end(VERIFYING, 50, 200);
        assert_eq!((step(), step().percent(200)), (Checking(50), 25));
        ui.progress_end("another", 7, 200);
        assert_eq!(step(), Checking(50));
        // Damaged and copied whole again.
        ui.progress_end("copying", 20, 200);
        assert_eq!(step(), Copying(20));
    }

    #[test]
    fn a_tool_failing_just_before_the_stop_flag_counts_as_stopping() {
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let later = std::sync::Arc::clone(&stop);
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            later.store(true, Ordering::SeqCst);
        });
        assert!(stopping(&stop), "the flag set 0.2 s after the failure");
        t.join().unwrap();
        assert!(!stopping(&AtomicBool::new(false)), "no stop: the failure is said");
    }

    #[test]
    fn a_queued_copy_runs_is_verified_and_the_manifest_lists_the_mag() {
        let s = testkit::server("zmag-copy");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        let log = Log::new(&s.cfg.paths.logs);
        let z1 = pool(&s, "zmag-01", Role::Primary);
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z1)).unwrap();
        let mount = z1.mountpoint.clone().unwrap();
        let manifest = std::fs::read_to_string(mount.join(MANIFEST)).unwrap();
        assert!(manifest.contains("id: zmag-01\nrole: primary\n"), "{manifest}");
        let copied = mount.join("mags").join(testkit::folder(M));
        assert_eq!(std::fs::read(copied.join("A/C1.MP4")).unwrap(), b"one");
        assert!(copied.join(crate::magcard::FILE_NAME).is_file(), "the whole folder, magcard included");
        let p = &store::placements(&s.db).unwrap()[0];
        assert_eq!((p.status, p.copy_number), (PlacementStatus::Complete, Some(1)));
        let j = &store::jobs(&s.db, 5).unwrap()[0];
        assert_eq!((j.status, j.bytes_done), (CopyJobStatus::Done, 7));
        let manifest = std::fs::read_to_string(mount.join(MANIFEST)).unwrap();
        assert!(manifest.ends_with(&format!("mag: {M}\n")), "{manifest}");
        // The copy's folder disappears from the zmag: it no longer counts, and is made again.
        std::fs::remove_dir_all(&copied).unwrap();
        check_folders(&s.db, &log, &z1, &mount).unwrap();
        let p = &store::placements(&s.db).unwrap()[0];
        assert_eq!((p.status, p.error.as_str()), (PlacementStatus::Suspect, "folder missing"));
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z1)).unwrap();
        assert_eq!(store::placements(&s.db).unwrap()[0].status, PlacementStatus::Complete);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_damaged_copy_of_the_same_size_and_date_is_put_right_by_copying_again() {
        let s = testkit::server("zmag-repair");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        let log = Log::new(&s.cfg.paths.logs);
        let z1 = pool(&s, "zmag-01", Role::Primary);
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z1)).unwrap();
        let state = || store::placements(&s.db).unwrap()[0].status;
        assert_eq!(state(), PlacementStatus::Complete);
        let copy = |t: &str| {
            super::super::apply::queue_copy(&s.cfg, &s.db, M, "zmag-01", "magvault", t).unwrap();
            tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z1)).unwrap();
            state()
        };
        // Damaged inside, its date kept: rsync would leave it as it is.
        let there = z1.mountpoint.clone().unwrap().join("mags").join(testkit::folder(M)).join("A/C1.MP4");
        let damage = |f: &Path| {
            let date = std::fs::metadata(f).unwrap().modified().unwrap();
            std::fs::write(f, b"0ne").unwrap();
            std::fs::File::options().write(true).open(f).unwrap().set_modified(date).unwrap();
        };
        damage(&there);
        store::suspect(&s.db, "zmag-01", Some(M), "test").unwrap();
        assert_eq!(copy("t2"), PlacementStatus::Complete);
        assert_eq!(std::fs::read(&there).unwrap(), b"one");
        // A file on the zmag that cannot be read: the copy counts no longer, and is made again.
        testkit::unreadable(Some(&there));
        store::suspect(&s.db, "zmag-01", Some(M), "test").unwrap();
        // Held open, so its number is not given to the new file.
        let held = std::fs::File::open(&there).unwrap();
        let old = held.metadata().unwrap();
        assert_eq!(copy("t2b"), PlacementStatus::Failed, "the drive still cannot read it");
        testkit::unreadable(None);
        {
            use std::os::unix::fs::MetadataExt;
            assert_ne!(old.ino(), std::fs::metadata(&there).unwrap().ino(), "it was copied whole again");
        }
        // The server's own file damaged too: the zmag's folder is not thrown away for it.
        let beside = there.with_file_name("kept");
        std::fs::write(&beside, b"x").unwrap();
        damage(&dir.join("A/C1.MP4"));
        store::suspect(&s.db, "zmag-01", Some(M), "test").unwrap();
        assert_eq!(copy("t3"), PlacementStatus::Failed);
        assert!(beside.is_file());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_suspect_copy_is_made_again_by_itself_though_another_zmag_has_the_role() {
        let s = testkit::server("zmag-suspect-again");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        let log = Log::new(&s.cfg.paths.logs);
        let (z1, mut z3) = (pool(&s, "zmag-01", Role::Primary), pool(&s, "zmag-03", Role::Primary));
        let state = |z: &str| store::placements(&s.db).unwrap().iter().find(|p| p.zmag_id == z).map(|p| p.status);
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z1)).unwrap();
        tick(&s.cfg, &s.db, &log, &[z1.clone(), z3.clone()]).unwrap();
        assert_eq!(state("zmag-03"), None, "the role has its copy");
        super::super::apply::queue_copy(&s.cfg, &s.db, M, "zmag-03", "magvault", "t").unwrap();
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z3)).unwrap();
        store::suspect(&s.db, "zmag-03", Some(M), "test").unwrap();
        tick(&s.cfg, &s.db, &log, std::slice::from_ref(&z1)).unwrap();
        assert_eq!(state("zmag-03"), Some(PlacementStatus::Suspect), "not docked: it waits");
        // Full, but for the room the bad copy takes.
        z3.alloc = z3.size;
        tick(&s.cfg, &s.db, &log, &[z1, z3]).unwrap();
        assert_eq!(state("zmag-03"), Some(PlacementStatus::Complete));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_failed_copy_is_tried_again_by_auto_backup_a_day_later() {
        let s = testkit::server("zmag-auto-again");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        std::fs::write(dir.join("A/C1.MP4"), b"0ne").unwrap();
        let log = Log::new(&s.cfg.paths.logs);
        let pools = [pool(&s, "zmag-01", Role::Primary)];
        let state = || store::placements(&s.db).unwrap()[0].status;
        for _ in 0..3 {
            tick(&s.cfg, &s.db, &log, &pools).unwrap();
        }
        assert_eq!((state(), store::jobs(&s.db, 9).unwrap().len()), (PlacementStatus::Failed, 1), "once a day");
        // The cause is gone (here: the file is right again), and a day has passed.
        std::fs::write(dir.join("A/C1.MP4"), b"one").unwrap();
        s.db.exec("UPDATE copy_jobs SET created_at = '2026-01-01T00:00:00Z', finished_at = '2026-01-01T00:00:01Z'")
            .unwrap();
        for _ in 0..3 {
            tick(&s.cfg, &s.db, &log, &pools).unwrap();
        }
        assert_eq!(state(), PlacementStatus::Complete);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_copy_that_does_not_match_its_hashes_fails_and_auto_backup_fills_each_role_once() {
        let s = testkit::server("zmag-auto-copy");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        testkit::mag_on_disk(&s, N, P, &[("A/C2.MP4", b"two")]);
        // A file changed on the server after ingest: the copy does not match the stored hash.
        std::fs::write(dir.join("A/C1.MP4"), b"0ne").unwrap();
        let log = Log::new(&s.cfg.paths.logs);
        let (z1, z2) = (pool(&s, "zmag-01", Role::Primary), pool(&s, "zmag-02", Role::Backup));
        let pools = [z1.clone(), z2.clone()];
        // Each pass records the zmags, queues what each role needs, and runs one copy.
        for _ in 0..6 {
            tick(&s.cfg, &s.db, &log, &pools).unwrap();
        }
        let placed = store::placements(&s.db).unwrap();
        let state = |m: &str, z: &str| placed.iter().find(|p| p.mag_id == m && p.zmag_id == z).map(|p| p.status);
        assert_eq!(state(N, "zmag-01"), Some(PlacementStatus::Complete));
        assert_eq!(state(N, "zmag-02"), Some(PlacementStatus::Complete));
        assert_eq!(state(M, "zmag-01"), Some(PlacementStatus::Failed));
        assert_eq!(state(M, "zmag-02"), Some(PlacementStatus::Failed));
        let failed = placed.iter().find(|p| p.mag_id == M).unwrap();
        assert!(failed.error.contains("SHA-256 mismatch"), "{}", failed.error);
        // A failed copy is not queued again at once by auto-backup; c (queue_copy) can retry it.
        tick(&s.cfg, &s.db, &log, &pools).unwrap();
        assert!(store::jobs(&s.db, 0).unwrap().is_empty());
        assert_eq!(store::jobs(&s.db, 10).unwrap().iter().filter(|j| j.requested_by == AUTO_BY).count(), 4);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
