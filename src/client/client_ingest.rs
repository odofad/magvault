//! Client ingest (PLAN.md "Client ingest and field backups", Phase 1).
//!
//! Routes (`--via`):
//! - `staging` (default): card → local staging → rsync to the server → server confirms.
//!   The staged copy is removed (autoclean) only once two backups exist: the server and a
//!   field set (`--mirror-set`). With the server alone it stays (PLAN.md "Client staging
//!   cache"); `magvault staging` lists and clears it.
//! - `set`: the field backup set is the staging location: card → master, master → slave
//!   (same mags on both, always), listed as pending; then sync to the server, and on
//!   confirmation the mag is marked synced on both drives (it stays on the set until Clean).
//! - `direct`: card → server; no local copy.
//!
//! `--mirror-set` adds a copy on the field set to the `staging` route. With `direct` it
//! makes the set the local copy, i.e. the same as `--via set`.
//!
//! Hashes come from the first read of the card; every copy (staging, master, slave, server)
//! is verified against them. If the server has not confirmed and no field-set copy exists,
//! a warning says so: the card is still the only other copy.

use crate::client::lately::{note, What};
use crate::client::{self, sync, Transport};
use crate::config::{self, ClientConfig};
use crate::error::{Context, Error, Result};
use crate::fieldset::{self, FieldSet};
use crate::ingest::{self, Args, FileEntry, Staged};
use crate::interrupt;
use crate::log::{Level, Log};
use crate::magcard;
use crate::mhl;
use crate::probe::{self, Probe};
use crate::ui::Ui;
use crate::util::{esc, human};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Staging,
    Set,
    Direct,
}

impl Via {
    pub fn parse(s: &str) -> Result<Via> {
        match s {
            "staging" => Ok(Via::Staging),
            "set" => Ok(Via::Set),
            "direct" => Ok(Via::Direct),
            other => Err(Error::new(format!("--via {other:?} must be staging, set or direct"))),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClientArgs {
    pub base: Args,
    pub via: Via,
    pub mirror_set: bool,
    pub set_label: Option<String>,
    pub no_sync: bool,
    pub scan_roots: Vec<PathBuf>,
}

/// A card this client already dumped is never ingested again silently (a second mag of the
/// same files). Warns "already dumped"; `--yes` refuses unless `--force`; interactive use
/// asks. Returns the earlier mag and the warning to log when the operator goes ahead
/// (recorded on the new mag card as `reingest_of`). The caller logs the warning only once
/// the whole ingest is confirmed: a later refusal ("confirmation needed", "cancelled")
/// forced nothing.
pub fn confirm_not_dumped(
    cc: &ClientConfig,
    a: &Args,
    fingerprint: &str,
    identity: &str,
    roots: &[PathBuf],
    ui: &dyn Ui,
) -> Result<Option<(String, String)>> {
    use crate::client::staging::{self, DumpStatus};
    let ledger = staging::dumps(cc);
    let sets = client::field_sets(cc, roots);
    let status = staging::card_status(&ledger, Some(fingerprint), Some(identity), &sets);
    let Some(earlier) = staging::matched_folder(&ledger, fingerprint, identity) else { return Ok(None) };
    let (msg, hint) = match &status {
        DumpStatus::NotDumped => return Ok(None),
        DumpStatus::Safe { server: true } => (format!("already dumped: this card was ingested here as mag {earlier} ({})", status.text()), String::new()),
        DumpStatus::Dumped | DumpStatus::Safe { server: false } => (
            format!("already dumped: this card was ingested here as mag {earlier} ({})", status.text()),
            " The first copy is sent by itself when the server answers.".to_string(),
        ),
        DumpStatus::Matches { .. } => (
            format!("already dumped: the files on this card match mag {earlier}, ingested from another volume (an image or copy of this card)"),
            String::new(),
        ),
    };
    ui.say(&format!("WARNING: {msg}."));
    let note = format!("re-ingest of an already dumped card (earlier mag {earlier})");
    if a.force {
        return Ok(Some((earlier, format!("{note}: forced (--force, or confirmed in the TUI)"))));
    }
    if a.yes {
        crate::bail!("{msg}. Nothing copied. Ingesting again makes a second mag of the same files; pass --force to do it anyway.{hint}");
    }
    if !ui.confirm("Ingest it again as a new mag?")? {
        crate::bail!("cancelled (already dumped); nothing was written");
    }
    Ok(Some((earlier, format!("{note}: confirmed by the operator"))))
}

/// What a client ingest did, for the operator: the result lines the command line prints on
/// stdout and the TUI shows in its job pane.
#[derive(Debug)]
pub struct Report {
    pub folder: String,
    pub route: String,
    /// The server has committed the mag.
    pub synced: bool,
    /// Via local staging: whether the staging copy is still there (it is removed once two
    /// backups exist).
    pub staging_kept: Option<bool>,
}

impl Report {
    pub fn lines(&self) -> Vec<String> {
        let mut v = vec![
            format!("ingested {}", self.folder),
            format!("  route   {}", self.route),
            format!("  server  {}", if self.synced { "committed" } else { "pending; sent when the server answers" }),
        ];
        if let Some(kept) = self.staging_kept {
            v.push(format!("  staging {}", if kept { "kept" } else { "removed (two backups)" }));
        }
        v
    }
}

/// Extra free space kept on client targets (staging, field drives).
const MARGIN: u64 = 16 << 20;

pub fn run(cc: &ClientConfig, mut a: ClientArgs, ui: &dyn Ui) -> Result<Report> {
    let log = Log::new(&cc.logs);
    ingest::require_tool("rsync", &["--version"], "rsync is required for every copy")?;
    config::check_not_tmp("staging", &cc.staging)?;
    if a.via == Via::Direct && a.mirror_set {
        a.via = Via::Set;
    }
    let src = ingest::check_source(&a.base.source, &[cc.staging.as_path(), cc.logs.as_path()])?;
    ingest::warn_stale_incoming(&cc.staging.join(".incoming"), &log, ui);

    let transport = Transport::new(cc);
    let online = if a.no_sync { false } else { transport.as_ref().map(|t| t.ping().is_ok()).unwrap_or(false) };
    if a.via == Via::Direct && !online {
        crate::bail!("--via direct needs the server, and it is not reachable; use --via staging or --via set");
    }
    if a.via == Via::Direct {
        // Nothing is copied before the server can commit: the card is the only copy.
        transport
            .as_ref()
            .expect("online implies a transport")
            .wait_ready(cc.committer_wait, "direct ingest", ui)
            .map_err(|e| Error::new(format!("{}; nothing copied", e.msg())))?;
    }
    let mut set: Option<FieldSet> = None;
    if a.via == Via::Set || a.mirror_set {
        let s = client::set_to_fill(cc, &a.scan_roots, a.set_label.as_deref())?;
        s.roots()?;
        set = Some(s);
    }

    let mut cams = ingest::load_cameras_logged(&cc.cameras, &log, ui);
    // The server's short names: a card named here says what the server's screens say (D2).
    client::with_server_short_names(cc, &mut cams);
    let probe = ingest::probe_source(&src, ui)?;
    for missing in crate::probe::missing_tools(Some(&probe)) {
        log.warn("ingest", missing);
        crate::client::queue_issue(cc, Level::Warn, missing);
    }
    let mut d = ingest::choose_details(&a.base, &probe, &cams, &src)?;
    let t_online = if online { transport.as_ref() } else { None };
    let lists = client::pick_lists(cc, t_online)?;
    ingest::choose_facts(&a.base, &lists, &mut d, ui)?;
    let known = client::projects(cc, t_online);
    let reqs = client::requirements(cc, t_online);
    let summary = crate::cardinfo::summarize(&probe);
    let project = client::choose_project(cc, &a.base, &known, &reqs, &summary)?.taking_rate_of(&summary);
    let req = project.with_rate_of(client::project_requirements(&project, &reqs), &summary);
    let check = req.check(&summary);
    let cam_note = server_cam_note(cc, t_online, &d)?;

    let route = route_line(cc, &a);
    let mut extra = vec![format!("route       {route}")];
    extra.extend(plan_lines(&a, set.as_ref(), transport.as_ref(), t_online));
    extra.extend(ingest::requirement_lines(&req, &summary, &check));
    extra.extend(cam_note);
    extra.extend(ingest::fact_lines(&d, &lists.people, ""));
    ingest::print_summary(&src, &probe, &a.base, &d, &project, &extra, ui);
    ingest::confirm_clips(&a.base, &probe, ui)?;
    ingest::confirm_mixed(&a.base, &d, ui)?;
    let fingerprint = crate::probe::card_fingerprint(&probe.files);
    let identity = crate::discover::identity_of_path(&src, &a.scan_roots);
    let reingest = confirm_not_dumped(cc, &a.base, &fingerprint, &identity, &a.scan_roots, ui)?;
    if !a.base.yes && !ui.confirm("Pull (verified copy) with these values?")? {
        crate::bail!("cancelled; nothing was written");
    }
    let mut extras = ingest::CardExtras::new(&d, &project, &check);
    if let Some((earlier, warning)) = reingest {
        // Confirmed: only now is the re-ingest forced.
        log.warn("ingest", &warning);
        client::queue_issue(cc, Level::Warn, &warning);
        extras.reingest_of = Some(earlier);
    }

    interrupt::install();
    client::remember_project(cc, &project)?;
    client::remember_place(cc, a.base.new_place.then_some(d.facts.location.as_str()), &log);
    let job = Ingest {
        cc,
        a: &a,
        log: &log,
        ui,
        src: &src,
        probe: &probe,
        d: &d,
        project: &project,
        check: &check,
        extras: &extras,
        server: t_online,
        fingerprint,
        identity,
    };
    let result = job.copy_and_send(&mut set);
    job.finish(set.as_ref(), route, result)
}

/// The server must accept these camera values: checked before anything is copied when
/// the server answers (refused here, not after a full upload). The line for the summary, if
/// any: the cached profile list does not accept them, or the server publishes none.
fn server_cam_note(cc: &ClientConfig, t_online: Option<&Transport>, d: &ingest::Details) -> Result<Option<String>> {
    let online = t_online.is_some();
    let server_cams = client::server_cameras(cc, t_online);
    let mut cam_note = None;
    if let Some(list) = &server_cams {
        if let Err(why) = client::check_server_camera(list, &d.cam.id, &d.file_format, &d.gamma, &d.gamut) {
            if online {
                crate::client::queue_issue(cc, Level::Error, &format!("ingest refused before copying: {why}"));
                crate::bail!("{why}. Nothing copied.");
            }
            cam_note = Some(format!(
                "WARNING     the server's profile list (cached) does not accept this mag: {why}. It will stay pending until the profiles agree."
            ));
        }
    } else if online {
        cam_note = Some(
            "note        the server does not publish its camera profiles yet; it checks them after the upload".into(),
        );
    }
    Ok(cam_note)
}

/// Where the mag's copies go, in order.
fn route_line(cc: &ClientConfig, a: &ClientArgs) -> String {
    match (a.via, a.mirror_set) {
        (Via::Staging, false) => format!("card → local staging {} → server", cc.staging.display()),
        (Via::Staging, true) => format!("card → local staging {} + field set → server", cc.staging.display()),
        (Via::Set, _) => "card → field set (both drives) → server".to_string(),
        (Via::Direct, _) => "card → server (no local copy)".to_string(),
    }
}

/// The summary's lines on the field set, the server, the backups and local staging.
fn plan_lines(
    a: &ClientArgs,
    set: Option<&FieldSet>,
    transport: Option<&Transport>,
    t_online: Option<&Transport>,
) -> Vec<String> {
    let online = t_online.is_some();
    let mut extra = Vec::new();
    if let Some(s) = set {
        extra.push(format!("field set   {}", s.line()));
    }
    extra.push(match (transport, online) {
        (Some(t), true) => format!("server      {} (reachable)", t.describe()),
        (Some(t), false) if a.no_sync => {
            format!("server      {} (not contacted: --no-sync; mag stays pending)", t.describe())
        }
        (Some(t), false) => {
            format!("server      {} NOT reachable: the mag is sent when it answers", t.describe())
        }
        (None, _) => "server      none configured: the mag stays pending".to_string(),
    });
    if set.is_none() {
        extra.push("backup      none: keep the card until the server confirms".into());
    }
    if a.via == Via::Staging {
        extra.push(if set.is_some() {
            "staging     removed once the server confirms (field set + server = two backups)".into()
        } else {
            "staging     kept after the server confirms (one backup; autoclean needs two)".into()
        });
    }
    extra
}

/// A confirmed client ingest: what was chosen and checked before anything is copied.
struct Ingest<'a> {
    cc: &'a ClientConfig,
    a: &'a ClientArgs,
    log: &'a Log,
    ui: &'a dyn Ui,
    src: &'a Path,
    probe: &'a Probe,
    d: &'a ingest::Details,
    project: &'a ingest::ProjectChoice,
    check: &'a crate::cardinfo::Check,
    extras: &'a ingest::CardExtras,
    /// The server, when it answered.
    server: Option<&'a Transport>,
    fingerprint: String,
    identity: String,
}

/// The new mag: its folder name, files, record and C4 ids.
struct NewMag {
    folder: String,
    entries: Vec<FileEntry>,
    rec: crate::catalog::MagRecord,
    c4s: Vec<String>,
}

impl Ingest<'_> {
    /// Hash the card, make the local copies, then send the mag to the server. (folder, the
    /// server has committed it).
    fn copy_and_send(&self, set: &mut Option<FieldSet>) -> Result<(String, bool)> {
        let (cc, log, probe, d, project) = (self.cc, self.log, self.probe, self.d, self.project);
        let hashes = ingest::hash_source(probe, self.ui)?;
        let (folder, mag_uuid) = (d.folder.clone(), d.mag_uuid.clone());
        let entries = ingest::file_entries(probe, &hashes);
        let rec = ingest::build_record(&folder, &mag_uuid, project, d, &entries);
        let c4s: Vec<String> = hashes.iter().map(|h| h.c4.clone()).collect();
        let m = NewMag { folder, entries, rec, c4s };
        let folder = &m.folder;

        // Local copies first.
        let local = self.copy_local(&m, set)?;
        if local.is_some() {
            crate::client::staging::record_dump(
                cc,
                &self.fingerprint,
                &self.identity,
                folder,
                set.as_ref().map(|s| s.label.as_str()),
            );
            // The mag exists: a local temp project is locked from now on.
            crate::client::temps::mark_mag(cc, project.id(), folder)?;
        }
        if !self.check.ok() {
            let msg =
                format!("project {}: {} Mag {folder}: {}", project.name(), crate::cardinfo::WARNING, self.check.line());
            log.warn("project", &msg);
            note(cc, What::NotAsAsked, folder, &self.check.line());
            crate::client::queue_issue(cc, Level::Warn, &msg);
        }
        if !d.mixed.is_empty() {
            log.warn(
                "ingest",
                &format!(
                    "Mag {folder}: card held clips of several cameras ({}); ingested as one mag",
                    d.mixed.join(", ")
                ),
            );
        }

        // Then the server.
        let synced = self.send(&m, set, local.as_deref())?;
        Ok((m.folder, synced))
    }

    /// Copy the card into a mag folder, verify it and write its cards.
    fn fill_from_card(&self, m: &NewMag, dir: &Path, list: &Path) -> Result<()> {
        let probe = self.probe;
        let rels: Vec<&str> = probe.files.iter().map(|f| f.rel.as_str()).collect();
        ingest::rsync_copy(&probe.root, &rels, dir, list, self.ui)?;
        ingest::verify_tree(dir, &ingest::expected_of(&m.entries), "verifying", self.ui)?;
        ingest::write_cards(dir, &m.rec, &self.d.cam, self.extras, &m.entries, &m.c4s)
    }

    /// The local copies the route asks for: local staging (and the field set when
    /// mirrored), or the field set. The folder the server is sent from; `None` on the direct
    /// route.
    fn copy_local(&self, m: &NewMag, set: &mut Option<FieldSet>) -> Result<Option<PathBuf>> {
        let (cc, log, ui, folder) = (self.cc, self.log, self.ui, &m.folder);
        let mut local: Option<PathBuf> = None;
        match self.a.via {
            Via::Staging => {
                ingest::check_space(&cc.staging, self.probe.total_bytes, MARGIN)?;
                let dir = put_in_staging(&cc.staging, folder, |dir, list| self.fill_from_card(m, dir, list))?;
                log.info(
                    "ingest",
                    &format!("Mag {folder} copied to local staging ({})", human(self.probe.total_bytes)),
                );
                note(cc, What::Dumped, folder, "");
                if let Some(s) = set.as_mut() {
                    put_on_set(s, folder, &m.entries, ui, |set_dir, list| {
                        copy_whole_mag(&dir, set_dir, list, &m.entries, ui)
                    })?;
                    log.info("fieldset", &format!("Mag {folder} mirrored to field set {} (pending)", s.label));
                    note(cc, What::OnSet, folder, "");
                }
                local = Some(dir);
            }
            Via::Set => {
                let s = set.as_mut().expect("set chosen");
                put_on_set(s, folder, &m.entries, ui, |dir, list| self.fill_from_card(m, dir, list))?;
                log.info("fieldset", &format!("Mag {folder} copied to both drives of field set {} (pending)", s.label));
                note(cc, What::DumpedToSet, folder, "");
                local = Some(s.roots()?.0.join(folder));
            }
            Via::Direct => {}
        }
        Ok(local)
    }

    /// Send the mag to the server when it answered: from the local copy, or straight from
    /// the card. Whether the server has committed it; a failure or an interrupt leaves it
    /// pending, except on the direct route.
    fn send(&self, m: &NewMag, set: &mut Option<FieldSet>, local: Option<&Path>) -> Result<bool> {
        let (cc, log, ui, folder) = (self.cc, self.log, self.ui, &m.folder);
        let mut synced = false;
        if let Some(t) = self.server {
            // Held until the mag is recorded as sent; the direct route has nothing in staging.
            let turn = if local.is_some() { sync::turn(cc)? } else { None };
            if local.is_some() && turn.is_none() {
                ui.say("another Magvault on this computer is sending mags now: this one waits and goes with the next");
                return Ok(false);
            }
            ingest::sending_begins(ui, self.probe.total_bytes);
            let sent = match local {
                // Sent by the other one between the copy and our turn.
                Some(_) if crate::client::staging::synced(&cc.staging).contains(folder) => Ok(()),
                Some(dir) => sync::send_fresh(t, cc, dir, folder, ui),
                None => send_direct(t, cc, self.probe, m, &self.d.cam, self.extras, ui),
            };
            match sent {
                Ok(()) => {
                    synced = true;
                    log.info("sync", &format!("Mag {folder} committed on the server ({})", t.describe()));
                    note(cc, What::OnServer, folder, "");
                    self.committed(folder, set, local)?;
                }
                Err(e) if self.a.via == Via::Direct => return Err(e),
                // The copy here is whole and checked: only its sending was stopped.
                Err(_) if interrupt::requested() => {
                    let msg = format!(
                        "Mag {folder} is safe on this computer; sending it was stopped, and it goes with the next"
                    );
                    ui.say(&msg);
                    log.warn("sync", &msg);
                    note(cc, What::Waits, folder, "");
                }
                Err(e) => {
                    let why = e.msg().lines().next().unwrap_or("").to_string();
                    ui.say(&format!("warning: server sync failed: {}", esc(&why)));
                    let issue = format!("ingest: Mag {folder} not synced, stays pending: {why}");
                    crate::client::queue_issue(cc, Level::Error, &issue);
                    note(cc, What::Waits, folder, "");
                    let line = format!("Mag {folder} not synced; stays pending");
                    log.write(Level::Warn, "sync", &line, std::slice::from_ref(&e.into_msg()));
                }
            }
        }
        Ok(synced)
    }

    /// The server has committed the mag: record it on the field set and in the dump ledger;
    /// via local staging, the staging copy is removed when two backups exist.
    fn committed(&self, folder: &str, set: &mut Option<FieldSet>, local: Option<&Path>) -> Result<()> {
        let cc = self.cc;
        if let Some(s) = set.as_mut() {
            client::mark_sent(cc, s, folder, self.log);
        }
        if local.is_none() {
            crate::client::staging::record_dump(cc, &self.fingerprint, &self.identity, folder, None);
            crate::client::temps::mark_mag(cc, self.project.id(), folder)?;
        }
        crate::client::staging::record_server(cc, folder, set.as_ref().map(|s| s.label.as_str()));
        if self.a.via == Via::Staging {
            crate::client::staging::mark_synced(&cc.staging, folder)?;
            let b = crate::client::staging::Backups { server: true, field_set: set.as_ref().map(|s| s.label.clone()) };
            match crate::client::staging::autoclean(cc, folder, &b, self.log)? {
                crate::client::staging::Clean::Removed => {
                    self.ui.say("local staging copy removed: two backups exist (server + field set)")
                }
                crate::client::staging::Clean::Kept(why) => self.ui.say(&format!("local staging copy kept: {why}")),
            }
        }
        Ok(())
    }

    /// Log the ingest's end and make its report; a failure is logged and queued as an issue
    /// (unless interrupted).
    fn finish(&self, set: Option<&FieldSet>, route: String, result: Result<(String, bool)>) -> Result<Report> {
        let (cc, log, probe) = (self.cc, self.log, self.probe);
        match result {
            Ok((folder, synced)) => {
                log.write(
                    Level::Info,
                    "ingest",
                    &format!(
                        "Mag {folder} ingested on client ({}) · {}, {} · project {}",
                        human(probe.total_bytes),
                        crate::util::count(probe.files.len(), "file"),
                        crate::cardinfo::summarize(probe).media(),
                        self.project.name()
                    ),
                    &[],
                );
                if !synced && set.is_none() {
                    let msg = format!(
                        "no field-set backup and the server has not confirmed {folder}: the only copies are {} and the card. Keep the card until the server has the mag.",
                        cc.staging.join(&folder).display()
                    );
                    self.ui.say(&format!("WARNING: {msg}"));
                    log.warn("ingest", &msg);
                }
                let staging_kept = (self.a.via == Via::Staging).then(|| cc.staging.join(&folder).is_dir());
                Ok(Report { folder, route, synced, staging_kept })
            }
            Err(e) => {
                ingest::log_failure(log, self.src, &e);
                if !interrupt::requested() {
                    crate::client::lately::card_not_dumped(cc, self.src);
                    crate::client::queue_issue(
                        cc,
                        Level::Error,
                        &format!("ingest failed: {}", e.msg().lines().next().unwrap_or("")),
                    );
                }
                Err(e)
            }
        }
    }
}
/// Write a new mag into `<root>/.incoming/<folder>` with `fill`, then rename it to
/// `<root>/<folder>`. Leftovers are removed on failure.
pub fn put_in_staging(root: &Path, folder: &str, fill: impl FnOnce(&Path, &Path) -> Result<()>) -> Result<PathBuf> {
    let st = Staged::create(&root.join(".incoming"), folder)?;
    let target = root.join(folder);
    let r = (|| -> Result<()> {
        if target.exists() {
            crate::bail!("{} already exists", target.display());
        }
        std::fs::create_dir(&st.dir).ctx(format!("cannot create {}", st.dir.display()))?;
        fill(&st.dir, &st.list)?;
        interrupt::check()?;
        crate::log::dbg(
            "ingest",
            &format!("rename {} → {}", esc(&st.dir.display().to_string()), esc(&target.display().to_string())),
        );
        std::fs::rename(&st.dir, &target).ctx(format!("cannot move into {}", root.display()))?;
        crate::textfile::sync_dir(root);
        Ok(())
    })();
    st.finish(r.is_ok());
    r.map(|_| target)
}

/// `magcard.txt` and every file under `ascmhl/` (relative paths).
pub fn internal_files(dir: &Path) -> Result<Vec<String>> {
    let mut v = vec![magcard::FILE_NAME.to_string()];
    let m = dir.join(mhl::DIR);
    if m.is_dir() {
        let files = probe::walk(&m)?;
        v.extend(files.into_iter().map(|f| format!("{}/{}", mhl::DIR, f.rel)));
    }
    Ok(v)
}

fn same_internal(a: &Path, b: &Path) -> Result<()> {
    let fa = internal_files(a)?;
    let fb = internal_files(b)?;
    if fa != fb {
        return Err(ingest::not_the_same("magcard.txt or ascmhl"));
    }
    for rel in fa {
        let ha = crate::hash::hash_file(&a.join(&rel), false, &mut |_| true)?.sha256;
        let hb = crate::hash::hash_file(&b.join(&rel), false, &mut |_| true)?.sha256;
        if ha != hb {
            return Err(ingest::not_the_same(&rel));
        }
    }
    Ok(())
}

/// Copy a complete mag folder (originals + magcard + MHL) and verify it.
fn copy_whole_mag(src: &Path, dir: &Path, list: &Path, entries: &[FileEntry], ui: &dyn Ui) -> Result<()> {
    let mut rels: Vec<String> = entries.iter().map(|e| e.rel.clone()).collect();
    rels.extend(internal_files(src)?);
    let refs: Vec<&str> = rels.iter().map(String::as_str).collect();
    ingest::rsync_copy(src, &refs, dir, list, ui)?;
    ingest::verify_tree(dir, &ingest::expected_of(entries), "verifying", ui)?;
    same_internal(src, dir)
}

/// Put a new mag on both drives of a field set: `fill` writes the master copy; the slave is
/// copied from the master and verified against the same SHA-256; then both are renamed into
/// place and the mag is listed as pending on both. A mag is never added to one drive
/// without the other.
pub fn put_on_set(
    set: &mut FieldSet,
    folder: &str,
    entries: &[FileEntry],
    ui: &dyn Ui,
    fill: impl FnOnce(&Path, &Path) -> Result<()>,
) -> Result<()> {
    let (m, s) = set.roots()?;
    let (m, s) = (m.to_path_buf(), s.to_path_buf());
    let total: u64 = entries.iter().map(|e| e.size).sum();
    ingest::check_space(&m, total, MARGIN)?;
    ingest::check_space(&s, total, MARGIN)?;
    let (mt, stt) = (m.join(folder), s.join(folder));
    if mt.exists() || stt.exists() {
        crate::bail!("{folder} already exists on the field set");
    }
    let sm = Staged::create(&m.join(".incoming"), folder)?;
    let ss = match Staged::create(&s.join(".incoming"), folder) {
        Ok(x) => x,
        Err(e) => {
            sm.finish(false);
            return Err(e);
        }
    };
    let r = (|| -> Result<()> {
        std::fs::create_dir(&sm.dir).ctx(format!("cannot create {}", sm.dir.display()))?;
        fill(&sm.dir, &sm.list)?;
        interrupt::check()?;
        std::fs::create_dir(&ss.dir).ctx(format!("cannot create {}", ss.dir.display()))?;
        copy_whole_mag(&sm.dir, &ss.dir, &ss.list, entries, ui)?;
        client::open_for_all(&[&sm.dir, &ss.dir])?;
        interrupt::check()?;
        std::fs::rename(&sm.dir, &mt).ctx("cannot move the mag into place on the first drive")?;
        if let Err(e) = std::fs::rename(&ss.dir, &stt) {
            // Undo on failure; the error below is reported, and leftovers are cleaned with incoming/.
            let _ = std::fs::rename(&mt, &sm.dir);
            return Err(Error::new(format!("cannot move the mag into place on the second drive: {e}")));
        }
        crate::textfile::sync_dir(&m);
        crate::textfile::sync_dir(&s);
        if let Err(e) = fieldset::add_pending(set, folder) {
            // Undo on failure; the error below is reported, and leftovers are cleaned with incoming/.
            let _ = std::fs::rename(&mt, &sm.dir);
            // Undo on failure; the error below is reported, and leftovers are cleaned with incoming/.
            let _ = std::fs::rename(&stt, &ss.dir);
            return Err(e);
        }
        Ok(())
    })();
    sm.finish(r.is_ok());
    ss.finish(r.is_ok());
    // A set drive keeps no empty incoming/ folder.
    crate::util::remove_if_empty(&m.join(".incoming"));
    crate::util::remove_if_empty(&s.join(".incoming"));
    r
}

/// Direct route: originals straight from the card, magcard + MHL from a small folder in
/// local staging, then commit.
fn send_direct(
    t: &Transport,
    cc: &ClientConfig,
    probe: &Probe,
    m: &NewMag,
    cam: &crate::profiles::CameraProfile,
    extras: &ingest::CardExtras,
    ui: &dyn Ui,
) -> Result<()> {
    let (folder, rec, entries, c4s) = (&m.folder, &m.rec, &m.entries, &m.c4s);
    let st = Staged::create(&cc.staging.join(".incoming"), folder)?;
    let r = (|| -> Result<()> {
        std::fs::create_dir(&st.dir).ctx(format!("cannot create {}", st.dir.display()))?;
        ingest::write_cards(&st.dir, rec, cam, extras, entries, c4s)?;
        let rels: Vec<&str> = probe.files.iter().map(|f| f.rel.as_str()).collect();
        t.upload(&probe.root, &rels, folder, &st.list, ui)?;
        let meta = internal_files(&st.dir)?;
        let meta: Vec<&str> = meta.iter().map(String::as_str).collect();
        t.upload(&st.dir, &meta, folder, &st.list, ui)?;
        t.commit(folder)?;
        t.wait_committed(folder, cc.committer_wait, ui)
    })();
    st.finish(false);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;
    use crate::ui::tests::Recorder;

    const EARLIER: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";

    fn client(name: &str) -> ClientConfig {
        let cc = ClientConfig::for_tests(&testkit::scratch(name));
        std::fs::create_dir_all(&cc.staging).unwrap();
        cc
    }

    #[test]
    fn an_already_dumped_card_needs_force_under_yes_and_nothing_is_logged_before_the_ingest_is_confirmed() {
        // Hardware test of 0faf4bb: "re-ingest forced" was logged although the ingest was then
        // refused; the caller logs the returned warning only once the whole ingest is confirmed.
        let cc = client("ci-dumped");
        let (fp, id) = ("d".repeat(64), "disk:AAAA-1111:64000");
        let yes = Args { yes: true, ..Default::default() };
        let ui = Recorder::default();
        assert_eq!(confirm_not_dumped(&cc, &yes, &fp, id, &[], &ui).unwrap(), None, "a card not dumped here");
        crate::client::staging::record_dump(&cc, &fp, id, EARLIER, None);
        assert!(confirm_not_dumped(&cc, &yes, &fp, id, &[], &ui).is_err(), "--yes alone refuses");
        let forced = Args { force: true, ..yes.clone() };
        let (earlier, warning) = confirm_not_dumped(&cc, &forced, &fp, id, &[], &ui).unwrap().unwrap();
        assert_eq!(earlier, EARLIER, "recorded on the new card as reingest_of");
        assert!(!warning.is_empty());
        assert_eq!(
            confirm_not_dumped(&cc, &forced, &fp, "image:AAAA-1111:64000", &[], &ui).unwrap().map(|r| r.0),
            Some(EARLIER.to_string()),
            "the same files from another volume name the mag too"
        );
        assert_eq!(testkit::log_text(&cc.logs), "", "nothing logged here");
        assert!(ui.questions.lock().unwrap().is_empty(), "--yes asks nothing");
        assert!(ui.lines.lock().unwrap().iter().all(|l| l.starts_with("WARNING: already dumped: ")));

        // Without --yes the operator is asked, and the answer decides.
        let asked = Args::default();
        for (answer, ok) in [(true, true), (false, false)] {
            let ui = Recorder { answer: Some(answer), ..Default::default() };
            let r = confirm_not_dumped(&cc, &asked, &fp, id, &[], &ui);
            assert_eq!(r.is_ok(), ok, "answered {answer}");
            assert_eq!(*ui.questions.lock().unwrap(), ["Ingest it again as a new mag?"]);
            if let Ok(Some((_, warning))) = r {
                assert!(warning.ends_with("confirmed by the operator"), "{warning}");
            }
        }
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn the_result_lines_name_the_route_and_where_the_copies_are() {
        let r =
            Report { folder: "20261201_a".into(), route: "card → server".into(), synced: false, staging_kept: None };
        assert_eq!(
            r.lines(),
            ["ingested 20261201_a", "  route   card → server", "  server  pending; sent when the server answers"]
        );
        let r = Report { synced: true, staging_kept: Some(false), ..r };
        assert_eq!(r.lines()[2..], ["  server  committed", "  staging removed (two backups)"]);
    }

    #[test]
    fn a_new_mag_appears_in_staging_whole_or_not_at_all() {
        let cc = client("ci-staging");
        let folder = "20261201_aaaaaaaa-bbbb-4ccc-8ddd-000000000001";
        let target = put_in_staging(&cc.staging, folder, |dir, _list| {
            std::fs::write(dir.join("C1.MP4"), b"one").ctx("test write")
        })
        .unwrap();
        assert_eq!(target, cc.staging.join(folder));
        assert!(target.join("C1.MP4").is_file());
        assert!(put_in_staging(&cc.staging, folder, |_, _| Ok(())).is_err(), "never over an existing mag");
        let other = "20261201_aaaaaaaa-bbbb-4ccc-8ddd-000000000002";
        let failed = put_in_staging(&cc.staging, other, |dir, _| {
            std::fs::write(dir.join("C1.MP4"), b"half").ctx("test write")?;
            crate::bail!("the copy failed")
        });
        assert!(failed.is_err());
        assert!(!cc.staging.join(other).exists());
        let leftovers: Vec<_> = std::fs::read_dir(cc.staging.join(".incoming")).unwrap().flatten().collect();
        assert!(leftovers.is_empty(), "no staging folder, list or lock left: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn magvaults_own_files_of_a_mag_are_its_card_and_every_mhl_file_and_both_copies_must_agree() {
        let dir = testkit::scratch("ci-internal");
        let (a, b) = (dir.join("a"), dir.join("b"));
        for d in [&a, &b] {
            std::fs::create_dir_all(d.join("ascmhl")).unwrap();
            std::fs::write(d.join(magcard::FILE_NAME), "card").unwrap();
            std::fs::write(d.join("ascmhl/0001_a.mhl"), "mhl").unwrap();
            std::fs::write(d.join("ascmhl/ascmhl_chain.xml"), "chain").unwrap();
            std::fs::write(d.join("C1.MP4"), "clip").unwrap();
        }
        let mut files = internal_files(&a).unwrap();
        files.sort();
        assert_eq!(files, ["ascmhl/0001_a.mhl", "ascmhl/ascmhl_chain.xml", magcard::FILE_NAME]);
        same_internal(&a, &b).unwrap();
        std::fs::write(b.join("ascmhl/0001_a.mhl"), "MHL").unwrap();
        assert!(same_internal(&a, &b).is_err(), "an MHL file differs");
        std::fs::remove_dir_all(b.join("ascmhl")).unwrap();
        assert!(same_internal(&a, &b).is_err(), "the MHL is missing on one copy");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
