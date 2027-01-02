//! Reconnect-and-sync (PLAN.md "Client ingest and field backups"): send every pending mag
//! (local staging and mounted field sets) to the server.
//!
//! For each mag: check its camera values against the server's profiles (nothing is
//! uploaded when the server would refuse them), re-verify the local copy against the
//! SHA-256 in its `magcard.txt`, upload it, ask the server to commit, wait for
//! `committed`. Only then: a field-set mag is marked synced on both drives; a local-staging
//! mag is marked on the server and removed once two backups exist (server + field set,
//! PLAN.md "Client staging cache"). Anything that fails stays pending.

use crate::catalog;
use crate::client::lately::{note, What};
use crate::client::staging;
use crate::client::{self, Transport};
use crate::config::ClientConfig;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::fieldset::{self, SetStatus};
use crate::ingest;
use crate::interrupt;
use crate::log::Log;
use crate::magcard::{self, MagCard};
use crate::ui::Ui;
use crate::util::esc;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Verify a local mag copy, upload it, commit, and wait for the server's confirmation.
fn send(t: &Transport, cc: &ClientConfig, mag_dir: &Path, folder: &str, ui: &dyn Ui) -> Result<()> {
    t.wait_ready(cc.committer_wait, "sync", ui)?;
    let rec = record(mag_dir, folder)?;
    let expected: Vec<(&str, u64, &str)> =
        rec.manifest.iter().map(|m| (m.rel.as_str(), m.size, m.sha256.as_str())).collect();
    ingest::verify_tree(mag_dir, &expected, "verifying local copy", ui)?;
    upload(t, cc, mag_dir, &rec, ui)
}

/// [`send`] for a copy whose hashes were read just now, after it was made: they are not read
/// again. The server reads what it got.
pub fn send_fresh(t: &Transport, cc: &ClientConfig, mag_dir: &Path, folder: &str, ui: &dyn Ui) -> Result<()> {
    t.wait_ready(cc.committer_wait, "sync", ui)?;
    upload(t, cc, mag_dir, &record(mag_dir, folder)?, ui)
}

/// Ask the server whether it has the files of this mag: only its cards are sent, and it
/// compares what they list with what it has. For a mag that another login or computer sent.
fn ask(t: &Transport, cc: &ClientConfig, mag_dir: &Path, folder: &str, ui: &dyn Ui) -> Result<()> {
    t.wait_ready(cc.committer_wait, "sync", ui)?;
    record(mag_dir, folder)?;
    hand_over(t, cc, mag_dir, (folder, crate::client::client_ingest::internal_files(mag_dir)?), ui)
}

/// What the card in `mag_dir` says of the mag, which must be `folder`.
fn record(mag_dir: &Path, folder: &str) -> Result<catalog::MagRecord> {
    let text = std::fs::read_to_string(mag_dir.join(magcard::FILE_NAME))
        .ctx(format!("{folder} has no readable magcard.txt"))?;
    let card = MagCard::parse(&text).map_err(|e| Error::new(format!("{folder}: magcard.txt: {e}")))?;
    let rec = catalog::record_from_card(&card)?;
    if rec.folder != folder {
        crate::bail!("{folder}: magcard belongs to {}", rec.folder);
    }
    Ok(rec)
}

/// Upload the mag, ask for its commit and wait for the answer.
fn upload(t: &Transport, cc: &ClientConfig, mag_dir: &Path, rec: &catalog::MagRecord, ui: &dyn Ui) -> Result<()> {
    let mut rels: Vec<String> = rec.manifest.iter().map(|m| m.rel.clone()).collect();
    rels.extend(crate::client::client_ingest::internal_files(mag_dir)?);
    hand_over(t, cc, mag_dir, (rec.folder.as_str(), rels), ui)
}

/// Send these files of the mag, and wait for the server's yes to it.
fn hand_over(t: &Transport, cc: &ClientConfig, dir: &Path, mag: (&str, Vec<String>), ui: &dyn Ui) -> Result<()> {
    let (folder, rels) = mag;
    let refs: Vec<&str> = rels.iter().map(String::as_str).collect();
    let tmp = cc.staging.join(".incoming");
    std::fs::create_dir_all(&tmp).ctx(format!("cannot create {}", tmp.display()))?;
    let list = tmp.join(format!(".{folder}.sync-files"));
    let r = (|| -> Result<()> {
        t.upload(dir, &refs, folder, &list, ui)?;
        t.commit(folder)?;
        t.wait_committed(folder, cc.committer_wait, ui)
    })();
    // Cleanup of the rsync file list; a leftover is harmless.
    let _ = std::fs::remove_file(&list);
    r
}

pub struct Report {
    pub synced: usize,
    pub failed: usize,
    pub waiting: Vec<String>,
}

/// The mag's camera values against the server's profiles, before any upload.
fn precheck(cams: Option<&[crate::published::ServerCamera]>, mag_dir: &Path, folder: &str) -> Result<()> {
    let Some(cams) = cams else { return Ok(()) };
    let text = std::fs::read_to_string(mag_dir.join(magcard::FILE_NAME))
        .ctx(format!("{folder} has no readable magcard.txt"))?;
    let card = MagCard::parse(&text).map_err(|e| Error::new(format!("{folder}: magcard.txt: {e}")))?;
    let g = |k: &str| card.get(k).unwrap_or("").to_string();
    client::check_server_camera(cams, &g("camera_profile_id"), &g("file_format"), &g("gamma"), &g("gamut"))
        .map_err(|why| Error::new(format!("not uploaded: {why}")))
}

/// This client's turn, until it is dropped.
#[derive(Debug)]
pub struct Turn(std::fs::File);

impl Drop for Turn {
    fn drop(&mut self) {
        // A program being started holds a copy of the open file for a moment: closing ours
        // alone would leave the lock held. Failing to unlock, the close still lets it go.
        let _ = self.0.unlock();
    }
}

/// This client's turn to send: one program at a time, as every open Magvault sends what
/// waits by itself. `None`: another one is sending now. The turn ends when it is dropped.
///
/// # Errors
/// The lock file in staging cannot be made or locked.
pub fn turn(cc: &ClientConfig) -> Result<Option<Turn>> {
    let dir = cc.staging.join(".magvault");
    std::fs::create_dir_all(&dir).ctx(format!("cannot create {}", dir.display()))?;
    let path = dir.join("sync.lock");
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path);
    let f = f.ctx(format!("cannot open {}", path.display()))?;
    match f.try_lock() {
        Ok(()) => Ok(Some(Turn(f))),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e).ctx(format!("cannot lock {}", path.display())),
    }
}

pub fn run(cc: &ClientConfig, scan_roots: &[PathBuf], set_label: Option<&str>) -> Result<Report> {
    let log = Log::new(&cc.logs);
    super::sweep_temps(cc, &log);
    let t = Transport::new(cc).ok_or_else(|| Error::new("no server configured (server_host in path.conf)".into()))?;
    t.ping().map_err(|e| {
        Error::new(format!("the server is not reachable; nothing synced, mags stay pending ({})", e.msg()))
    })?;
    let Some(_turn) = turn(cc)? else {
        return Err(Error::with(ErrorKind::Busy, "another Magvault on this computer is sending the waiting mags now"));
    };
    interrupt::install();
    let mut sets = client::field_sets(cc, scan_roots);
    let cams = client::server_cameras(cc, Some(&t));
    match client::locations(cc, Some(&t)) {
        Ok(client::Locations { refresh_failed: Some(e), .. }) => {
            log.warn("sync", &format!("the locations were not synced: {e}"))
        }
        Ok(l) => log.info("sync", &format!("locations synced: {} in use", l.in_use().count())),
        Err(e) => log.warn("sync", &format!("the locations were not synced: {}", e.msg())),
    }
    match client::people(cc, Some(&t)) {
        Ok(client::People { refresh_failed: Some(e), .. }) => {
            log.warn("sync", &format!("the people list was not synced: {e}"))
        }
        Ok(p) => log.info("sync", &format!("people synced: {}", p.list.len())),
        Err(e) => log.warn("sync", &format!("the people list was not synced: {}", e.msg())),
    }
    let mut pass = Pass {
        cc,
        t: &t,
        log: &log,
        cams: cams.as_deref(),
        rep: Report { synced: 0, failed: 0, waiting: Vec::new() },
        on_server: None,
        committer_down: false,
    };
    pass.staging(&mut sets)?;
    autoclean_staged(cc, &sets, &log)?;
    let confirmed = staging::synced(&cc.staging);
    pass.on_server = staging::server_mags(Some(&t));
    for set in sets.iter_mut().filter(|s| set_label.is_none_or(|l| l == s.label)) {
        pass.field_set(set, &confirmed)?;
    }
    forget_gone_temps(cc, &sets, &log);
    // The project lists the screens and ingest offer, as the server has them after this
    // sync's commits (a temp project that reached the server in it is listed).
    client::projects(cc, Some(&t));
    client::requirements(cc, Some(&t));
    // Assignment pull-back: cards in staging and on mounted sets follow the server's project
    // (a producer merged or approved a temp).
    let map = crate::projects::pullback::fetch(cc, Some(&t));
    for r in crate::projects::pullback::apply(cc, &map, scan_roots, &log) {
        crate::out!("assigned  {}  now in project {}  ({}; card rewritten)", r.folder, r.project, r.place);
    }
    Ok(pass.rep)
}

/// Local temps let go of mags no longer on this client (temps::forget_gone): in neither
/// staging nor a mounted field set. Logged one by one; a temps file that cannot be changed
/// is a WARN and waits for the next sync.
fn forget_gone_temps(cc: &ClientConfig, sets: &[fieldset::FieldSet], log: &Log) {
    let staged = staging::mags(&cc.staging);
    let here = |m: &str| staged.iter().any(|s| s == m) || sets.iter().any(|s| s.mags.iter().any(|x| x.folder == m));
    match crate::client::temps::forget_gone(cc, &here) {
        Ok(gone) => {
            for (temp, mag) in gone {
                log.info("sync", &format!("temp project {temp}: mag {mag} is no longer on this client; let go"));
            }
        }
        Err(e) => log.warn("sync", &format!("temp projects not checked: {}", e.msg())),
    }
}

/// One sync pass: what every mag's send needs, and what the pass found so far.
struct Pass<'a> {
    cc: &'a ClientConfig,
    t: &'a Transport,
    log: &'a Log,
    cams: Option<&'a [crate::published::ServerCamera]>,
    rep: Report,
    /// The mags the server says it has (their UUIDs), when it answers.
    on_server: Option<BTreeSet<String>>,
    /// A committer that stays down ends the whole sync (each mag would wait again).
    committer_down: bool,
}

impl Pass<'_> {
    /// Stop here: a stop signal, or the committer stayed down.
    fn stopped(&self) -> bool {
        interrupt::requested() || self.committer_down
    }

    /// The server lists a mag of this name: it is asked for its files before all of it is sent.
    fn has(&self, folder: &str) -> bool {
        let uuid = crate::shared::rules::mag_folder_uuid(folder).unwrap_or(folder);
        self.on_server.as_ref().is_some_and(|all| all.contains(uuid))
    }

    /// A mag that failed stays pending.
    fn failed(&mut self, folder: &str, e: &Error) {
        self.committer_down = e.kind() == ErrorKind::CommitterDown;
        fail(self.cc, self.log, &mut self.rep, folder, e);
    }

    /// Local staging: pending until the server confirms.
    fn staging(&mut self, sets: &mut [fieldset::FieldSet]) -> Result<()> {
        let (cc, log) = (self.cc, self.log);
        for folder in staging::pending(&cc.staging) {
            if self.stopped() {
                break;
            }
            let dir = cc.staging.join(&folder);
            crate::say!("sync {folder} (local staging) …");
            match precheck(self.cams, &dir, &folder).and_then(|_| send(self.t, cc, &dir, &folder, &crate::out::Out)) {
                Ok(()) => {
                    staging::mark_synced(&cc.staging, &folder)?;
                    // A mounted field set with the same mag: its copy is on the server too.
                    let mut on_set = None;
                    if let Some(s) = sets
                        .iter_mut()
                        .find(|s| s.status == SetStatus::Valid && s.mags.iter().any(|m| m.folder == folder))
                    {
                        if s.pending().iter().any(|m| m.folder == folder) {
                            client::mark_sent(cc, s, &folder, log);
                        }
                        on_set = Some(s.label.clone());
                    }
                    staging::record_server(cc, &folder, on_set.as_deref());
                    log.info("sync", &format!("Mag {folder} committed on the server (from local staging)"));
                    note(cc, What::OnServer, &folder, "");
                    crate::out!("synced    {folder}  (local staging)");
                    self.rep.synced += 1;
                }
                Err(e) => self.failed(&folder, &e),
            }
        }
        Ok(())
    }

    /// A field set: the master is the sync source; synced is recorded on both drives.
    fn field_set(&mut self, set: &mut fieldset::FieldSet, confirmed: &BTreeSet<String>) -> Result<()> {
        let list_closed = set.status == SetStatus::Incomplete(fieldset::LIST_CLOSED.into());
        if set.pending().is_empty() && !list_closed {
            return Ok(());
        }
        if let Some(why) = set.not_read() {
            crate::out!(
                "waiting   {why} Connect it once under that login, or run: magvault usb open --set {}",
                set.label
            );
            self.rep.waiting.push(set.label.clone());
            return Ok(());
        }
        let pending: Vec<String> = set.pending().iter().map(|m| m.folder.clone()).collect();
        if set.status != SetStatus::Valid {
            let why = match &set.status {
                SetStatus::Incomplete(r) | SetStatus::Inconsistent(r) => r.clone(),
                SetStatus::Valid => String::new(),
            };
            crate::out!(
                "waiting   set {}: {}, not synced: {why} (mount both drives)",
                set.label,
                crate::util::count(pending.len(), "pending mag")
            );
            self.rep.waiting.push(set.label.clone());
            return Ok(());
        }
        let master = set.roots()?.0.to_path_buf();
        for folder in pending {
            if self.stopped() {
                break;
            }
            crate::say!("sync {folder} (field set {}) …", set.label);
            let sent = if confirmed.contains(&folder) {
                // Already confirmed from its local staging copy: no second upload.
                Ok(())
            } else if self.has(&folder) {
                ask(self.t, self.cc, &master.join(&folder), &folder, &crate::out::Out)
            } else {
                precheck(self.cams, &master.join(&folder), &folder)
                    .and_then(|_| send(self.t, self.cc, &master.join(&folder), &folder, &crate::out::Out))
            };
            match sent {
                Ok(()) => self.set_mag_synced(set, &folder, confirmed)?,
                Err(e) => self.failed(&folder, &e),
            }
        }
        Ok(())
    }

    /// A field-set mag is on the server: marked synced on both drives, and its local staging
    /// copy cleaned once two backups exist.
    fn set_mag_synced(
        &mut self,
        set: &mut fieldset::FieldSet,
        folder: &str,
        confirmed: &BTreeSet<String>,
    ) -> Result<()> {
        client::mark_sent(self.cc, set, folder, self.log);
        staging::record_server(self.cc, folder, Some(&set.label));
        let marked = if set.access.other_login { "noted on this computer for" } else { "marked synced on" };
        self.log.info("sync", &format!("Mag {folder} committed on the server; {marked} field set {}", set.label));
        note(self.cc, What::OnServer, folder, "");
        crate::out!("synced    {folder}  (field set {})", set.label);
        self.rep.synced += 1;
        if confirmed.contains(folder) {
            let b = staging::Backups { server: true, field_set: Some(set.label.clone()) };
            if staging::autoclean(self.cc, folder, &b, self.log)? == staging::Clean::Removed {
                crate::out!("cleaned   {folder}  (local staging: two backups exist)");
            }
        }
        Ok(())
    }
}

/// Staged mags on the server: autoclean once two backups exist (server + a mounted field set
/// that holds the mag).
fn autoclean_staged(cc: &ClientConfig, sets: &[fieldset::FieldSet], log: &Log) -> Result<()> {
    for folder in staging::synced(&cc.staging) {
        let b =
            staging::Backups { server: true, field_set: staging::set_holding(sets, &folder).map(|s| s.label.clone()) };
        match staging::autoclean(cc, &folder, &b, log)? {
            staging::Clean::Removed => crate::out!("cleaned   {folder}  (local staging: two backups exist)"),
            staging::Clean::Kept(why) => crate::out!("kept      {folder}  (local staging: {why})"),
        }
    }
    Ok(())
}

fn fail(cc: &ClientConfig, log: &Log, rep: &mut Report, folder: &str, e: &Error) {
    if !interrupt::requested() {
        crate::client::queue_issue(
            cc,
            crate::log::Level::Error,
            &format!("sync: Mag {folder} failed, stays pending: {}", e.msg().lines().next().unwrap_or("")),
        );
    }
    note(cc, What::Waits, folder, "");
    crate::out!("FAILED    {folder}  {}", esc(e.msg().lines().next().unwrap_or("")));
    log.write(
        crate::log::Level::Error,
        "sync",
        &format!("Mag {folder} not synced; stays pending"),
        &e.msg().lines().map(String::from).collect::<Vec<_>>(),
    );
    rep.failed += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn one_program_sends_at_a_time() {
        let cc = ClientConfig::for_tests(&testkit::scratch("sync-turn"));
        let mine = turn(&cc).unwrap();
        assert!(mine.is_some());
        assert!(turn(&cc).unwrap().is_none(), "another one sends");
        drop(mine);
        assert!(turn(&cc).unwrap().is_some());
    }

    const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";

    fn fs5() -> crate::published::ServerCamera {
        crate::published::ServerCamera {
            id: "sony-pxw-fs5".into(),
            formats: vec!["XAVC HD".into()],
            gamma: vec!["Rec.709".into(), "S-Log2".into()],
            gamut: vec!["Rec.709".into(), "S-Gamut".into()],
            short_name: "FS5".into(),
        }
    }

    /// A staged mag folder whose card names these camera values.
    fn staged(dir: &Path, gamma: &str) -> PathBuf {
        let m = dir.join(F1);
        std::fs::create_dir_all(&m).unwrap();
        let mut card = MagCard::default();
        for (k, v) in [
            ("format", magcard::FORMAT),
            ("camera_profile_id", "sony-pxw-fs5"),
            ("file_format", "XAVC HD"),
            ("gamma", gamma),
            ("gamut", "S-Gamut"),
        ] {
            card.set(k, v);
        }
        std::fs::write(m.join(magcard::FILE_NAME), card.render().unwrap()).unwrap();
        m
    }

    #[test]
    fn nothing_is_uploaded_when_the_server_would_refuse_the_camera_values() {
        let dir = testkit::scratch("sync-precheck");
        let ok = staged(&dir.join("a"), "S-Log2");
        let cams = [fs5()];
        assert!(precheck(Some(&cams), &ok, F1).is_ok());
        assert!(precheck(None, &ok, F1).is_ok(), "no list from the server: the server's commit decides");
        let bad = staged(&dir.join("b"), "S-Log3");
        assert!(precheck(Some(&cams), &bad, F1).is_err(), "a gamma the server's profile does not offer");
        let other = crate::published::ServerCamera { id: "sony-ilme-fx6".into(), ..fs5() };
        assert!(precheck(Some(&[other]), &ok, F1).is_err(), "a profile the server does not have");
        std::fs::remove_file(ok.join(magcard::FILE_NAME)).unwrap();
        assert!(precheck(Some(&cams), &ok, F1).is_err(), "no card");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_mag_stays_pending_as_one_error_with_its_reason_under_it() {
        let dir = testkit::scratch("sync-fail");
        let log = Log::new(&dir);
        let mut cc = ClientConfig::for_tests(&dir);
        cc.issues = Some(client::Issues::new(&dir));
        let mut rep = Report { synced: 0, failed: 0, waiting: Vec::new() };
        fail(&cc, &log, &mut rep, F1, &Error::new("upload failed\nrsync: connection reset".into()));
        let queued = std::fs::read_to_string(dir.join("issues.pending")).unwrap();
        assert!(queued.starts_with("format: magvault-issues/1\nERROR ["), "{queued}");
        assert!(queued.ends_with(&format!("] sync: Mag {F1} failed, stays pending: upload failed\n")), "{queued}");
        assert_eq!(rep.failed, 1);
        let text = testkit::log_text(&dir);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].contains("  ERROR  sync ") && lines[0].contains(F1));
        assert!(lines[1..].iter().all(|l| l.starts_with("  ")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
