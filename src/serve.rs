//! `magvault serve` — runs on the server as `magvault`, the one writer of the archive
//! (rulebook §13). Each pass it applies the request spools (the admin's, the producer's,
//! the clients' Job cards), commits the mags clients uploaded into
//! their spool (`<incoming>/.clients/<client>/<folder>/`) after the gate's `commit
//! <folder>`, publishes the lists clients read, and writes the event files and the health
//! file. It also runs the encoder and zmag workers, each on its own thread. Its start line
//! still reads "serve started (client commits)": log lines are a contract (§9).
//!
//! For each client commit: the uploaded folder must be exactly the files listed in its
//! `magcard.txt` manifest (plus `magcard.txt` and `ascmhl/`), every file must match its
//! stored SHA-256, the camera values must exist in the server's camera profile, the
//! project must be open (or unknown: a new temp project). Then the same database transaction
//! as a server ingest (mag, clips, files; a queued 320p job when it has clips) and an
//! atomic rename into `mags/` (the spool is on
//! the mags dataset). The result (`committed` or `error: …`) is written where the client's
//! gate can read it but the client cannot write it.

use crate::catalog;
use crate::config::{self, Config};
use crate::db::{self, Db};
use crate::error::{Context, Error, Result};
use crate::event_folder::mkdir_mode;
use crate::ingest::{self, expected_of, is_mag_folder, FileEntry, ProjectChoice};
use crate::interrupt;
use crate::layout::{ClientRequests, List};
use crate::log::Log;
use crate::magcard::{self, MagCard};
use crate::probe;
use crate::profiles;
use crate::projects::spool::{apply_clients, apply_local, apply_programs, Held};
use crate::published;
use crate::textfile::{atomic_write, version_line};
use crate::time;
use crate::util::{esc, human};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Heartbeat for clients (`gate::serve_state`): written every 2 s by a thread while serve
/// runs, with what it is doing; `stopped` when it ends.
struct Heartbeat {
    stop: Arc<AtomicBool>,
    state: Arc<Mutex<String>>,
    thread: Option<std::thread::JoinHandle<()>>,
    paths: Vec<PathBuf>,
}

impl Heartbeat {
    /// One heartbeat file per results folder: the clients' (gate) and the producer's (the
    /// Project manager), so neither needs to read the other's folder.
    fn start(results: &[&Path]) -> Heartbeat {
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new("idle".to_string()));
        let paths: Vec<PathBuf> = results.iter().map(|r| r.join(crate::layout::ALIVE_FILE)).collect();
        let (s2, st2, p2) = (stop.clone(), state.clone(), paths.clone());
        let thread = std::thread::spawn(move || {
            while !s2.load(Ordering::SeqCst) {
                let line = format!("alive {} {} {}\n", time::now_secs(), std::process::id(), crate::util::lock(&st2));
                for p in &p2 {
                    // The heartbeat is rewritten every 2 s; one missed beat is within its 10 s margin.
                    let _ = crate::textfile::replace_quickly(p, line.as_bytes(), crate::layout::SHARED_FILE);
                }
                for _ in 0..20 {
                    if s2.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Heartbeat { stop, state, thread: Some(thread), paths }
    }
    fn set(&self, s: &str) {
        *crate::util::lock(&self.state) = s.to_string();
    }
}

impl Drop for Heartbeat {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            // The heartbeat thread only writes files; a panic there has nothing to hand back.
            let _ = t.join();
        }
        for p in &self.paths {
            // Best effort at shutdown: without it the heartbeat goes stale and reads as down.
            let _ = crate::textfile::replace_quickly(
                p,
                format!("stopped {}\n", time::now_secs()).as_bytes(),
                crate::layout::SHARED_FILE,
            );
        }
    }
}

/// Per-client rate limits for lines written to the server log on a client's behalf:
/// operational lines (INFO / WARN / ERROR) and DEBUG lines have separate budgets, so a
/// burst of debug detail cannot crowd out a real problem.
const CLIENT_LINES_PER_MINUTE: usize = 30;
const CLIENT_DEBUG_PER_MINUTE: usize = 300;

#[derive(Default)]
struct ClientRate {
    window: i64,
    written: usize,
    debug_written: usize,
    dropped: usize,
}

/// Move queued client lines (gate `log` verb and gate verbs) into the server log:
/// `WARN  client  field1  server committer down; ingest waiting`. DEBUG lines only when
/// debug is on. At most CLIENT_LINES_PER_MINUTE (CLIENT_DEBUG_PER_MINUTE for DEBUG) per
/// client; the rest is counted and reported. `module`: `client`, or `reader` for the reader
/// keys' mailbox (D36).
fn drain_client_logs(module: &str, spool: &Path, log: &Log, rates: &mut BTreeMap<String, ClientRate>) {
    let Ok(clients) = std::fs::read_dir(spool) else { return };
    let now = time::now_secs();
    for c in clients.flatten() {
        let client = c.file_name().to_string_lossy().into_owned();
        if !crate::gate::client_label(&client) {
            continue;
        }
        let rate = rates.entry(client.clone()).or_default();
        if now / 60 != rate.window {
            if rate.dropped > 0 {
                log.warn(
                    module,
                    &format!(
                        "{client}  {lines} from this key dropped (rate limit)",
                        lines = crate::util::count(rate.dropped, "line")
                    ),
                );
            }
            *rate = ClientRate { window: now / 60, ..Default::default() };
        }
        let path = c.path().join(crate::layout::CLIENT_LOG);
        let reading = c.path().join(format!("{}.reading", crate::layout::CLIENT_LOG));
        if std::fs::rename(&path, &reading).is_err() {
            continue;
        }
        // Another account's folder: only a file is read, never a link or a pipe put there.
        let file = std::fs::symlink_metadata(&reading).is_ok_and(|m| m.is_file());
        let text = if file { std::fs::read_to_string(&reading).unwrap_or_default() } else { String::new() };
        // The lines were read; a leftover file would be read again and logged twice.
        let _ = std::fs::remove_file(&reading);
        for line in text.lines() {
            let mut w = line.splitn(3, ' ');
            let (_ts, lv, msg) = (w.next(), w.next(), w.next().unwrap_or(""));
            let Some(level) = lv.and_then(crate::log::Level::parse) else { continue };
            if level == crate::log::Level::Debug && !crate::log::debug_enabled() {
                continue;
            }
            let (used, cap) = if level == crate::log::Level::Debug {
                (&mut rate.debug_written, CLIENT_DEBUG_PER_MINUTE)
            } else {
                (&mut rate.written, CLIENT_LINES_PER_MINUTE)
            };
            if *used >= cap {
                rate.dropped += 1;
                continue;
            }
            *used += 1;
            log.write(level, module, &format!("{client}  {}", crate::gate::clean_line(msg)), &[]);
        }
    }
}

/// How often a running serve removes old day logs (and once when it starts).
const RETENTION_EVERY: Duration = Duration::from_secs(24 * 3600);

/// What an older Magvault left as it did it, once, before anything reads it.
fn bring_up_to_date(cfg: &Config, db: &Db, log: &Log) {
    crate::log::close_folder(&cfg.paths.logs, &cfg.paths.db_dir, log);
    // Mags committed before sealing (D36), before anything reads them.
    ingest::seal::seal_committed(cfg, db, log);
    // Clips stored with a half interlaced rate are probed again (D57).
    crate::mag::rerate::at_start(db, &cfg.paths.mags, log);
    // Installed profiles from before short names get the shipped ones (each save is logged).
    crate::profile_edit::add_shipped_short_names(cfg);
    tidy_config(cfg, log);
}

pub fn run(cfg: &Config, once: bool) -> Result<()> {
    let log = Log::new(&cfg.paths.logs);
    config::ensure_roots(&cfg.paths)?;
    config::check_incoming(&cfg.paths)?;
    // Log retention on startup, then every 24 h below (PLAN.md "Logs module").
    let retention = || crate::logretention::run(&cfg.paths.logs, cfg.settings.log_retention_days, &log);
    retention();
    let mut retained = std::time::Instant::now();
    let mut held = Held::default();
    let db = Db::open_existing(&cfg.paths.db_file()).inspect_err(|e| log.error("system", e.msg(), &[]))?;
    db::ensure_schema_logged(&db, &log)?;
    bring_up_to_date(cfg, &db, &log);
    let spool = crate::layout::CLIENT_SPOOL.at(cfg);
    let results = crate::layout::CLIENT_ANSWERS.at(cfg);
    // Every folder for requests, answers and events; the old ones move in (PLAN.md D42).
    crate::event_folder::prepare(cfg, &db, &log)?;
    let requests = ClientRequests::of(cfg);
    let mut events = crate::events::Publisher::default();
    let mut claims = crate::claims::Watch::start(cfg, crate::gate::last_beat(&results), &log);
    let mut imports = crate::imports::Watch::default();
    // The health file for outside monitors (PLAN.md D34); not for `--once`.
    let mut health = crate::health::Writer::default();
    // The daily copy of the database (PLAN.md D62); not for `--once`.
    let mut copies = db::backups::Daily::default();
    interrupt::install();
    if !once {
        crate::encoder::record_live(cfg, &db, &log);
    }
    let beat = Heartbeat::start(&[&results, &crate::layout::PRODUCER_ANSWERS.at(cfg)]);
    // The encoder worker (its own thread and database connection); not for `--once`.
    let worker = if once { None } else { Some(start_encoder(cfg, &log)?) };
    // The zmag worker (pools, auto-backup, whole-mag copies); not for `--once`.
    let zmags = (!once).then(|| crate::zmag::copy::start(cfg));
    // The export worker (whole mags into the bins); `--once` copies the queue after its pass.
    let exports = (!once).then(|| crate::library::export::start(cfg));
    // The catalogue for other programs (PLAN.md D36); `--once` builds it after its pass.
    let catalogue = if once { None } else { crate::catalogue::start(cfg, &health.catalogue) };
    let (mut rates, mut reader_rates) = (BTreeMap::new(), BTreeMap::new());
    let mut said_lists: Option<String> = None;
    if !once {
        say_started(cfg, &spool, &log);
    }
    loop {
        if retained.elapsed() >= RETENTION_EVERY {
            retention();
            tidy_shared(cfg);
            retained = std::time::Instant::now();
        }
        // The one spool pass; a request the database is busy for waits in `held`.
        let answered = answer_requests(cfg, &db, &log, (&requests, &results), &mut held);
        if answered > 0 {
            beat.set("idle");
        }
        claims.look(cfg, &db, &log);
        imports.look(cfg, &db, &log);
        say_once(&log, &mut said_lists, publish_lists(cfg, &db, &results));
        drain_client_logs("client", &spool, &log, &mut rates);
        if let Some(mailbox) = crate::layout::reader_mailbox(cfg) {
            drain_client_logs("reader", &mailbox, &log, &mut reader_rates);
            crate::keys::reader::tidy_mailbox(&cfg.dir, &mailbox);
        }
        crate::event_folder::client_inboxes(cfg, &log);
        for (client, folder) in ready_requests(&spool) {
            beat.set(&format!("committing {folder}"));
            log.debug("serve", &format!("accepted commit request {folder} from client {client}"));
            handle(cfg, &db, &log, &spool, &results, &client, &folder);
            beat.set("idle");
            if interrupt::requested() {
                break;
            }
        }
        events.publish(cfg, &db, &log);
        if !once {
            copies.look(&db, &cfg.paths.db_dir, &log);
            health.notice(&db, &log, events.take_problems());
            health.tick(cfg, &db, &log);
        }
        if once || interrupt::requested() {
            break;
        }
        wait_for_work(cfg, &spool);
    }
    if let Some(w) = worker {
        w.stop();
    }
    if let Some(w) = zmags {
        w.stop();
    }
    drop(exports);
    drop(catalogue);
    if once {
        crate::library::export::drain(cfg, &db, &log);
        crate::catalogue::once(cfg, &log);
    } else {
        log.info("system", "serve stopped");
    }
    Ok(())
}

fn say_started(cfg: &Config, spool: &Path, log: &Log) {
    eprintln!("serving client commits from {} (Ctrl+C to stop)", spool.display());
    log.info("system", "serve started (client commits)");
    if let Some(dir) = &cfg.paths.events {
        log.info("events", &format!("event files for outside scripts are written to {}", dir.display()));
    }
    if !crate::probe::ffprobe_available() {
        log.warn("system", crate::probe::FFPROBE_MISSING);
        crate::say!("WARNING: {}", crate::probe::FFPROBE_MISSING);
    }
}

/// Once a day: what is old in the folders shared with clients and other programs.
fn tidy_shared(cfg: &Config) {
    let now = crate::time::now_secs();
    crate::projects::askers::tidy(cfg, std::time::SystemTime::now());
    crate::claims::prune(cfg, now);
    crate::imports::prune(cfg, now);
    crate::projects::spool::prune_answers(cfg, now);
}

/// Every request waiting now, each queue in its order; how many were answered.
fn answer_requests(cfg: &Config, db: &Db, log: &Log, clients: (&ClientRequests, &Path), held: &mut Held) -> usize {
    let (local, theirs) = (apply_local(cfg, db, log, held), apply_clients(cfg, db, log, clients, held));
    local + theirs + apply_programs(cfg, db, log, held)
}

/// The encoder worker (its own thread and database connection), after saying which backend
/// it uses and what is missing.
fn start_encoder(cfg: &Config, log: &Log) -> Result<crate::encoder::Worker> {
    let s = crate::encoder::settings(cfg)?;
    match crate::encoder::backend(cfg) {
        // The same wording as `encoder status` and the TUI, with the reason the GPU is
        // not used on this line (D6).
        Ok(b) => log.info(
            "encoder",
            &format!(
                "encoder: {}{}",
                crate::encoder::backend_line(&b),
                if s.gpu { "" } else { " (encoder: cpu in magvault.conf)" }
            ),
        ),
        Err(e) => log.warn("encoder", &format!("encoder: {}; jobs fail until the profiles are fixed", e.msg())),
    }
    if crate::encoder::ffmpeg_path().is_none() {
        crate::say!("WARNING: {}", crate::encoder::FFMPEG_MISSING);
    }
    Ok(crate::encoder::start(cfg))
}

/// Open projects for clients: `uuid | name | kind` per line (kind `real` or `temp`; PLAN.md
/// "Producer key": the list includes open temps, marked as temp).
/// The lists clients read: producers, projects and requirements, assignments, cameras,
/// locations.
/// The config folder at start: temp files of writes killed before their rename (a list,
/// path.conf) are removed; the lists get the folder's group back.
fn tidy_config(cfg: &Config, log: &Log) {
    for name in crate::textfile::sweep_temps(&cfg.dir) {
        log.info("system", &format!("left-over temp file removed: {name}"));
    }
    if let Err(e) = crate::lists::keep_groups(cfg) {
        log.warn("system", &format!("the lists may not be readable by producers: {}", e.msg()));
    }
}

fn publish_lists(cfg: &Config, db: &Db, results: &Path) -> Result<()> {
    crate::projects::export_producers(cfg, results)?;
    export_projects(db, results)?;
    crate::projects::export_assignments(db, results)?;
    export_cameras(cfg, results)?;
    crate::lists::publish(cfg, results)
}

/// A list not published this pass is a WARN, said once until the reason changes, and
/// tried again next pass: it never stops serve, which skipped stopping the workers and cut
/// off a running encode or copy.
fn say_once(log: &Log, said: &mut Option<String>, r: Result<()>) {
    let failed = r.err().map(|e| e.into_msg());
    if let Some(why) = failed.as_ref().filter(|w| Some(*w) != said.as_ref()) {
        log.warn("serve", &format!("the lists for clients were not published: {why}"));
    }
    *said = failed;
}

fn export_projects(db: &Db, results: &Path) -> Result<()> {
    let rows: Vec<published::ProjectRow> = crate::projects::store::open_by_name(db)?
        .into_iter()
        .map(|p| published::ProjectRow { id: p.id, name: p.name, kind: p.kind })
        .collect();
    crate::textfile::publish(results, List::Projects.file_name(), &published::render_projects(&rows))?;
    let reqs = crate::projects::store::open_with_requirements(db)?
        .into_iter()
        .map(|p| (p.id, crate::cardinfo::Requirements::parse(&p.requirements)))
        .collect();
    crate::textfile::publish(results, List::Requirements.file_name(), &published::render_requirements(&reqs))
}

/// The server's camera profiles for clients (checked before an upload, PLAN.md "Camera
/// profiles": the server is authoritative).
fn export_cameras(cfg: &Config, results: &Path) -> Result<()> {
    let cams: Vec<published::ServerCamera> =
        profiles::load_cameras(&cfg.paths.cameras).profiles.iter().map(published::ServerCamera::from).collect();
    let text = published::render_cameras(&cams);
    crate::textfile::publish(results, List::Cameras.file_name(), &text)
}

/// How long serve rests between full passes.
const PASS_EVERY: Duration = Duration::from_secs(2);
/// How often it looks for a new request while it rests (maintainability audit 2026-12-19,
/// D11: a request waited up to 2 s, about 1 s on average, in the TUIs and the tests alike).
const LOOK_EVERY: Duration = Duration::from_millis(150);

/// Rest until the next pass: [`PASS_EVERY`], or sooner when a request or commit marker
/// arrives that was not there when the rest began. One left in place (a request waiting
/// for a busy database) does not end the rest.
fn wait_for_work(cfg: &Config, spool: &Path) {
    let seen = arrivals(cfg, spool);
    let until = std::time::Instant::now() + PASS_EVERY;
    while std::time::Instant::now() < until && !interrupt::requested() {
        std::thread::sleep(LOOK_EVERY);
        if arrivals(cfg, spool).difference(&seen).next().is_some() {
            return;
        }
    }
}

/// Every request file and commit marker waiting for serve: the admin's and the producers'
/// requests, each client key's Job card requests and its `.ready` markers, and the programs'.
fn arrivals(cfg: &Config, spool: &Path) -> std::collections::BTreeSet<PathBuf> {
    use crate::layout::{ADMIN_SPOOL, PRODUCER_SPOOL};
    let requests = |dir: &Path| -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "req")).collect()
    };
    let mut out: std::collections::BTreeSet<PathBuf> =
        [ADMIN_SPOOL.at(cfg), PRODUCER_SPOOL.at(cfg)].iter().flat_map(|d| requests(d)).collect();
    for (client, folder) in ready_requests(spool) {
        out.insert(spool.join(&client).join(format!(".{folder}.ready")));
    }
    out.extend(crate::projects::askers::waiting(cfg));
    let theirs = ClientRequests::of(cfg);
    let Ok(clients) = std::fs::read_dir(theirs.root()) else { return out };
    let labels = clients.flatten().map(|c| c.file_name().to_string_lossy().into_owned());
    for label in labels.filter(|l| crate::gate::client_label(l)) {
        out.extend(requests(&theirs.folder(&label)));
    }
    out
}

fn ready_requests(spool: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Ok(clients) = std::fs::read_dir(spool) else {
        return out;
    };
    for c in clients.flatten() {
        let client = c.file_name().to_string_lossy().into_owned();
        if !crate::gate::client_label(&client) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(c.path()) else {
            continue;
        };
        for e in entries.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if let Some(folder) = n.strip_prefix('.').and_then(|s| s.strip_suffix(".ready")) {
                if is_mag_folder(folder) {
                    out.push((client.clone(), folder.to_string()));
                }
            }
        }
    }
    out.sort();
    out
}

fn handle(cfg: &Config, db: &Db, log: &Log, spool: &Path, results: &Path, client: &str, folder: &str) {
    let dir = spool.join(client).join(folder);
    let marker = spool.join(client).join(format!(".{folder}.ready"));
    let rdir = results.join(client);
    let result_path = rdir.join(format!("{folder}.result"));
    // The client reads the result to know where its commit stands: a failed write is logged
    // (it would wait until its timeout without a word).
    let answer = |text: String| {
        let text = format!("{}{text}", version_line(crate::gate::COMMIT_RESULT_FORMAT));
        if let Err(e) = mkdir_mode(&rdir, crate::layout::CLIENT_ANSWERS_MODE).and_then(|()| {
            crate::textfile::atomic_write_mode(&result_path, text.as_bytes(), crate::layout::SHARED_FILE)
        }) {
            log.error("serve", &format!("cannot write the result of {folder} for client {client}: {}", e.msg()), &[]);
        }
    };
    answer(format!("{}\n", crate::gate::CommitAnswer::Verifying));
    match commit_upload(cfg, db, log, &dir, folder) {
        Ok(msg) => {
            crate::readers::let_in(cfg, log, folder);
            // The mapping and the lists first: a client reads them right after "committed"
            // (pull-back of a mag that named a merged temp; sync refreshes its projects
            // cache, which must list a temp this commit made). A list not published here is
            // published, or said once as a WARN, by the loop's next pass.
            let _ = crate::projects::export_assignments(db, results);
            if let Err(e) = publish_lists(cfg, db, results) {
                log.debug("serve", &format!("lists not published before the answer: {}", e.msg()));
            }
            answer(format!("{}\n", crate::gate::CommitAnswer::Committed));
            log.debug("serve", &format!("commit {folder} from client {client}: committed"));
            log.info("ingest", &format!("Mag {folder} committed from client {client} · {msg}"));
        }
        Err(_) if interrupt::requested() => {
            // Server stopping: leave the request queued; it is picked up again on restart.
            let _ = std::fs::remove_file(&result_path);
            return;
        }
        Err(e) => {
            let first = e.msg().lines().next().unwrap_or("").to_string();
            answer(format!("error: {}\n", esc(&first)));
            log.debug("serve", &format!("commit {folder} from client {client}: rejected: {}", esc(&first)));
            let context: Vec<String> =
                e.msg().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            log.error("ingest", &format!("Upload {folder} from client {client} refused; nothing committed"), &context);
            if dir.exists() {
                // The refused upload is dropped; a leftover is replaced by the client's next upload.
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }
    // The request was handled; a leftover marker is answered again from the result.
    let _ = std::fs::remove_file(&marker);
}

/// Verify an uploaded mag folder and commit it. Idempotent: a mag that is already committed
/// reports success again (the client may have missed the first answer).
pub fn commit_upload(cfg: &Config, db: &Db, log: &Log, dir: &Path, folder: &str) -> Result<String> {
    let final_dir = cfg.paths.mags.join(folder);
    if crate::mag::store::folder_exists(db, folder)? {
        if final_dir.is_dir() {
            if dir.exists() {
                // A duplicate upload of a committed mag; a leftover is replaced by the next one.
                let _ = std::fs::remove_dir_all(dir);
            }
            return Ok("already committed".into());
        }
        crate::bail!("{folder} is in the database but missing from mags/");
    }
    if final_dir.exists() {
        crate::bail!("mags/{folder} exists but is not in the database");
    }
    // Out of the upload account's reach before it is checked (D36): what is checked is what
    // is committed. A move an earlier serve did not finish goes on.
    let mags = &cfg.paths.mags;
    let sealed = if std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        ingest::seal::take_in(dir, mags, folder)?
    } else {
        ingest::seal::place(mags, folder)
    };
    if !sealed.is_dir() {
        crate::bail!("upload {folder} is missing");
    }
    let done = check_and_commit(cfg, db, log, &sealed, folder);
    if done.is_err() && !interrupt::requested() {
        // A refused upload is dropped, as its folder in the spool is; the client sends it again.
        let _ = std::fs::remove_dir_all(&sealed);
    }
    done
}

/// Check the sealed upload in `dir` and commit it.
fn check_and_commit(cfg: &Config, db: &Db, log: &Log, dir: &Path, folder: &str) -> Result<String> {
    let final_dir = cfg.paths.mags.join(folder);
    let text = std::fs::read_to_string(dir.join(magcard::FILE_NAME)).ctx("upload has no readable magcard.txt")?;
    let card = MagCard::parse(&text).map_err(|e| Error::new(format!("magcard.txt: {e}")))?;
    let rec = catalog::record_from_card(&card)?;
    if !catalog::card_names_folder(&rec, folder) {
        crate::bail!("magcard does not match the folder name {folder}");
    }
    if !dir.join(crate::mhl::DIR).is_dir() {
        crate::bail!("upload has no ascmhl/");
    }
    let expected: Vec<(&str, u64, &str)> =
        rec.manifest.iter().map(|m| (m.rel.as_str(), m.size, m.sha256.as_str())).collect();
    ingest::verify_tree(dir, &expected, "verifying upload", &crate::out::Out)?;

    // Camera values must exist in the server's profile (server is authoritative).
    let cams = profiles::load_cameras(&cfg.paths.cameras).profiles;
    let cam_id = rec.camera_profile_id.clone().unwrap_or_default();
    let cam = cams
        .iter()
        .find(|c| c.id == cam_id)
        .ok_or_else(|| Error::new(format!("camera profile {cam_id:?} is not on the server")))?;
    for (what, v, list) in [
        ("format", &rec.file_format, &cam.file_formats),
        ("gamma", &rec.gamma, &cam.gamma),
        ("gamut", &rec.gamut, &cam.gamut),
    ] {
        if !list.contains(v) {
            crate::bail!("{what} {v:?} is not offered by the server's camera profile {cam_id}");
        }
    }
    let project = project_for_upload(db, &card, &rec.project_uuid, &rec.project_name)?;
    let proxy = ingest::proxy_profile_id(cfg)?;

    let probe = probe::probe_mag(dir)?;
    let by_rel: BTreeMap<&str, &magcard::ManifestRow> = rec.manifest.iter().map(|m| (m.rel.as_str(), m)).collect();
    let mut entries = Vec::with_capacity(probe.files.len());
    for f in &probe.files {
        let m =
            by_rel.get(f.rel.as_str()).ok_or_else(|| Error::new(format!("{} is not in the manifest", esc(&f.rel))))?;
        entries.push(FileEntry {
            rel: f.rel.clone(),
            size: m.size,
            mtime: time::parse_iso(&m.mtime).unwrap_or(f.mtime),
            sha256: m.sha256.clone(),
            role: f.role,
            clip: f.clip,
        });
    }
    debug_assert_eq!(expected_of(&entries).len(), rec.manifest.len());
    let mut rec = rec;
    let kind = project.kind().as_str();
    if rec.project_uuid != project.id() || rec.project_name != project.name() || card.projects.len() != 1 {
        // The server's values win: a temp the producer renamed, approved or merged (the
        // UUID then is the real project's). Rewrite the uploaded magcard before it moves
        // into mags/ (magcard.txt is an MHL ignore pattern, so the ASC MHL history stays
        // valid). The commit puts the mag's number on it.
        let mut card = card;
        card.projects = catalog::one_project(project.id(), project.name());
        if project.kind() == crate::projects::Kind::Real {
            card.header.retain(|(k, _)| k != "project_requirements" && k != "project_notes");
        }
        atomic_write(&dir.join(magcard::FILE_NAME), card.render()?.as_bytes())?;
    }
    rec.project_uuid = project.id().to_string();
    rec.project_name = project.name().to_string();
    rec.projects = catalog::one_project(project.id(), project.name());
    rec.project_kind = kind.to_string();
    // The server's own requirements check (authoritative; the client showed the warning).
    let req = ingest::project_requirements(db, &project)?;
    let check = req.check(&crate::cardinfo::summarize(&probe));
    ingest::commit_db(db, &rec, &entries, &probe.clips, &proxy, &project, dir, &final_dir)?;
    if !check.ok() {
        ingest::log_to_project(db, log, &project, &rec.mag_uuid, folder, &check.line());
    }
    Ok(format!(
        "{} · {} files, {} clips · project {}",
        human(probe.total_bytes),
        entries.len(),
        probe.clips.len(),
        project.name()
    ))
}

/// The project named in a client's magcard (PLAN.md "Temp project names"): the project
/// with that UUID (must be open, real or temp); else a new temp project with the client's
/// UUID, name, requirements and notes. Never another project because the name matches
/// (no auto-merge): two clients may each upload a temp with the same name, and the
/// producer merges them in the Project manager.
pub fn project_for_upload(db: &Db, card: &MagCard, uuid: &str, name: &str) -> Result<ProjectChoice> {
    use crate::projects::store;
    let existing = ProjectChoice::from;
    match store::by_id(db, uuid)? {
        Some(p) if p.open => Ok(existing(p)),
        // A temp the producer merged: its mags went into the real project, and so does this
        // one (the merge is recorded in the temp's project log).
        Some(p) if p.kind == crate::projects::Kind::Temp => match store::merged_into(db, uuid)? {
            Some(target) => match store::by_id(db, &target)? {
                Some(t) if t.open => Ok(existing(t)),
                _ => Err(Error::new(format!("temp project {} was merged into a project that is now closed; closed projects do not receive new mags", p.name))),
            },
            None => Err(Error::new(format!("project {} is closed; closed projects do not receive new mags", p.name))),
        },
        Some(p) => Err(Error::new(format!("project {} is closed; closed projects do not receive new mags", p.name))),
        None => Ok(ProjectChoice::New {
            id: uuid.into(),
            name: name.into(),
            req: card.get("project_requirements").map(crate::cardinfo::Requirements::parse).unwrap_or_default(),
            notes: card.get("project_notes").unwrap_or("").to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serve_refuses_to_start_without_a_database() {
        let s = crate::testkit::server("serve-no-db");
        std::fs::remove_file(s.cfg.paths.db_file()).unwrap();
        let e = run(&s.cfg, true).unwrap_err();
        assert_eq!(e.kind(), crate::error::ErrorKind::NotSetUp, "its own exit status (78)");
        let e = e.into_msg();
        assert!(
            e.starts_with("no database at ")
                && e.contains("`magvault database restore`")
                && e.contains("`magvault init`"),
            "{e}"
        );
        assert!(!s.cfg.paths.db_file().exists(), "nothing made");
        let logged: String = std::fs::read_dir(&s.cfg.paths.logs)
            .unwrap()
            .flatten()
            .map(|f| std::fs::read_to_string(f.path()).unwrap_or_default())
            .collect();
        assert!(logged.contains("ERROR  system    no database at "), "{logged}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_list_that_cannot_be_published_is_said_once_and_tried_again() {
        let s = crate::testkit::server("serve-lists");
        let results = crate::layout::CLIENT_ANSWERS.at(&s.cfg);
        std::fs::create_dir_all(results.join("projects.txt")).unwrap();
        let log = Log::new(&s.cfg.paths.logs);
        let mut said = None;
        for _ in 0..3 {
            say_once(&log, &mut said, publish_lists(&s.cfg, &s.db, &results));
        }
        let text = crate::testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(text.matches("WARN   serve     the lists for clients were not published: ").count(), 1, "{text}");
        std::fs::remove_dir(results.join("projects.txt")).unwrap();
        say_once(&log, &mut said, publish_lists(&s.cfg, &s.db, &results));
        assert!(said.is_none() && results.join("projects.txt").is_file(), "published again next pass");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn exports_read_back_with_and_without_a_version_line() {
        use crate::projects::Kind;
        use crate::published::{parse_cameras, parse_projects, parse_requirements};
        use crate::published::{CAMERAS_FORMAT, PROJECTS_FORMAT, REQUIREMENTS_FORMAT};
        const REAL: &str = "cce28b9f-0000-4000-8000-0000000000c1";
        const TEMP: &str = "cce28b9f-0000-4000-8000-0000000000b1";
        const MAG: &str = "cce28b9f-0000-4000-8000-0000000000a1";
        let s = crate::testkit::server("exports");
        let results = s.root.join("results");
        std::fs::create_dir_all(&results).unwrap();
        crate::testkit::project(&s.db, REAL, "Night", Kind::Real, Some(25));
        crate::testkit::project(&s.db, TEMP, "Day", Kind::Temp, None);
        crate::testkit::mag(&s.db, MAG, REAL, &[("A001/C001.MP4", b"x")]);
        export_projects(&s.db, &results).unwrap();
        export_cameras(&s.cfg, &results).unwrap();
        crate::projects::export_assignments(&s.db, &results).unwrap();
        // As serve writes it (its version line first), and without the line (as written
        // before Wave 6).
        let both = |name: &str, format: &str| {
            let with = std::fs::read_to_string(results.join(name)).unwrap();
            let line = crate::textfile::version_line(format);
            assert!(with.starts_with(&line), "{name}: {with}");
            [with[line.len()..].to_string(), with]
        };
        let [now, with] = both("projects.txt", PROJECTS_FORMAT);
        assert_eq!(parse_projects(&now).len(), 2);
        assert_eq!(parse_projects(&with), parse_projects(&now));
        let [now, with] = both("requirements.txt", REQUIREMENTS_FORMAT);
        assert_eq!(parse_requirements(&now).len(), 1);
        assert_eq!(parse_requirements(&with), parse_requirements(&now));
        // cameras.txt has a version line since /2 (a list without one is /1-shaped).
        let [_, with] = both("cameras.txt", CAMERAS_FORMAT);
        assert!(parse_cameras(&with).iter().any(|c| c.id == "sony-ilme-fx6" && c.short_name == "FX6"));
        // assignments.txt has a version line since /2 (a list without one is /1-shaped).
        let [_, with] = both("assignments.txt", crate::published::ASSIGNMENTS_FORMAT);
        let a = &crate::published::parse_assignments(&with)[MAG];
        assert_eq!((a.len(), a[0].project.as_str(), a[0].number), (1, REAL, Some(1)));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn client_lines_rate_limited_and_debug_filtered() {
        let base = std::env::temp_dir().join(format!("mv-drain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (spool, logs) = (base.join("spool"), base.join("logs"));
        std::fs::create_dir_all(spool.join("field1")).unwrap();
        let mut text = String::from("1 DEBUG gate ping\n1 BOGUS not a level\n");
        for i in 0..50 {
            text.push_str(&format!("1 WARN [2026-11-27T08:00:00Z] server up, committer down #{i}\n"));
        }
        std::fs::write(spool.join("field1").join(crate::layout::CLIENT_LOG), text).unwrap();
        let log = Log::new(&logs);
        let mut rates = BTreeMap::new();
        drain_client_logs("client", &spool, &log, &mut rates);
        let all: String =
            std::fs::read_dir(&logs).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
        let lines: Vec<&str> = all.lines().collect();
        assert_eq!(lines.len(), CLIENT_LINES_PER_MINUTE, "{all}");
        assert!(
            lines[0].contains("WARN   client    field1  [2026-11-27T08:00:00Z] server up, committer down #0"),
            "{}",
            lines[0]
        );
        assert!(!all.contains("DEBUG") && !all.contains("BOGUS"), "DEBUG only with debug on; unknown levels dropped");
        assert_eq!(rates["field1"].dropped, 20);
        assert!(!spool.join("field1").join(crate::layout::CLIENT_LOG).exists(), "drained");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_new_request_ends_the_rest_and_one_left_in_place_does_not() {
        let s = crate::testkit::server("serve-wake");
        let spool = s.root.join("clients");
        let admin = crate::layout::ADMIN_SPOOL.at(&s.cfg);
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::write(admin.join("left.req"), "waiting for the database").unwrap();
        let t = std::time::Instant::now();
        wait_for_work(&s.cfg, &spool);
        assert!(t.elapsed() >= PASS_EVERY, "a file already there does not wake serve");
        let new = admin.join("new.req");
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            std::fs::write(new, "a request").unwrap();
        });
        let t = std::time::Instant::now();
        wait_for_work(&s.cfg, &spool);
        writer.join().unwrap();
        assert!(t.elapsed() < Duration::from_millis(1500), "woken by the new request: {:?}", t.elapsed());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
