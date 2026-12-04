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

use crate::cardinfo::{self, Requirements};
use crate::catalog;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::log::Level;

pub mod pullback;
pub mod store;
use crate::log::Log;
use crate::textfile::{atomic_write, check_card_field, parse_config};
use crate::time;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;
use store::{Kind, Project, ProjectStatus};

crate::text_enum! {
    /// A request's `action:`. The Project manager's actions (a Job card change is
    /// `requirements` too), then the admin's Encoder actions; serve applies both. A request
    /// built in code starts as `create` (`Request::default()`).
    #[derive(Default)]
    pub enum RequestAction {
        #[default]
        Create = "create",
        Merge = "merge",
        Approve = "approve",
        Rename = "rename",
        Requirements = "requirements",
        Close = "close",
        Reopen = "reopen",
        EncoderOpen = "encoder-open",
        EncoderPause = "encoder-pause",
        EncoderResume = "encoder-resume",
        JobRetry = "job-retry",
        JobCancel = "job-cancel",
        JobRequeue = "job-requeue",
        JobPriority = "job-priority",
        JobNew = "job-new",
    }
}

impl RequestAction {
    /// An Encoder action (admin only).
    pub fn is_encoder(self) -> bool {
        matches!(
            self,
            RequestAction::EncoderOpen
                | RequestAction::EncoderPause
                | RequestAction::EncoderResume
                | RequestAction::JobRetry
                | RequestAction::JobCancel
                | RequestAction::JobRequeue
                | RequestAction::JobPriority
                | RequestAction::JobNew
        )
    }
}

pub fn spool_dir(cfg: &Config) -> PathBuf {
    cfg.paths.incoming.join(".producer")
}

pub fn results_dir(cfg: &Config) -> PathBuf {
    cfg.paths.incoming.join(".producer-results")
}

/// Give a file the mode its readers need (`0o640`: serve's group; `0o660`: a request).
fn set_mode(path: &Path, mode: u32) {
    // The umask's mode applies when this fails; the file itself is written.
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

/// One Project manager request.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    pub id: String,
    pub action: RequestAction,
    /// The project acted on (all actions but `create`).
    pub project: String,
    /// `merge`: the real project the temp goes into.
    pub target: String,
    /// `create`, `rename`, `approve` (optional there).
    pub name: String,
    /// `create`, `requirements`.
    pub requirements: Option<Requirements>,
    /// `create`.
    pub notes: String,
    /// Encoder actions (admin only, [`RequestAction::is_encoder`]): the job, a priority, and for
    /// `job-new` the mag, the profile and the files (none = the whole mag).
    pub job: String,
    pub priority: Option<i64>,
    pub mag: String,
    pub profile: String,
    pub files: Vec<String>,
}

impl Request {
    pub fn new(action: RequestAction) -> Result<Request> {
        Ok(Request { id: crate::util::uuid_v4()?, action, ..Default::default() })
    }

    pub fn render(&self) -> String {
        let mut s = format!("format: magvault-request/1\nrequest_id: {}\naction: {}\n", self.id, self.action);
        for (k, v) in
            [("project", &self.project), ("target", &self.target), ("name", &self.name), ("notes", &self.notes)]
        {
            if !v.is_empty() {
                s.push_str(&format!("{k}: {v}\n"));
            }
        }
        if let Some(r) = &self.requirements {
            s.push_str(&format!("requirements: {}\n", r.render()));
        }
        for (k, v) in [("job", &self.job), ("mag", &self.mag), ("profile", &self.profile)] {
            if !v.is_empty() {
                s.push_str(&format!("{k}: {v}\n"));
            }
        }
        if let Some(p) = self.priority {
            s.push_str(&format!("priority: {p}\n"));
        }
        for f in &self.files {
            s.push_str(&format!("file: {f}\n"));
        }
        s
    }

    pub fn parse(text: &str) -> Result<Request> {
        let kv = parse_config(text);
        let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
        if get("format") != "magvault-request/1" {
            crate::bail!("not a magvault-request/1 file");
        }
        // The action is checked after the other fields, as it always was (the same first error).
        let action = get("action");
        let mut r = Request {
            id: get("request_id"),
            action: RequestAction::Create,
            project: get("project"),
            target: get("target"),
            name: get("name"),
            // §14 allowed: the request file's `requirements:` key, not the action.
            requirements: kv.iter().find(|(k, _)| k == "requirements").map(|(_, v)| Requirements::parse(v)),
            notes: get("notes"),
            job: get("job"),
            priority: match get("priority").as_str() {
                "" => None,
                p => Some(p.parse::<i64>().map_err(|_| Error::new(format!("priority {p:?} is not a number")))?),
            },
            mag: get("mag"),
            profile: get("profile"),
            files: kv.iter().filter(|(k, _)| k == "file").map(|(_, v)| v.clone()).collect(),
        };
        if !crate::util::uuid_ok(&r.id) {
            crate::bail!("bad request_id");
        }
        if !crate::util::uuid_ok(&r.job) && !r.job.is_empty() {
            crate::bail!("job is not a job UUID");
        }
        for f in &r.files {
            crate::catalog::safe_rel(f)?;
        }
        check_card_field("mag", &r.mag)?;
        check_card_field("profile", &r.profile)?;
        r.action = action.parse().map_err(|_| Error::new(format!("unknown action {action:?}")))?;
        for (what, v) in [("project", &r.project), ("target", &r.target)] {
            if !v.is_empty() && !crate::util::uuid_ok(v) {
                crate::bail!("{what} is not a project UUID");
            }
        }
        check_card_field("project name", &r.name)?;
        check_card_field("project notes", &r.notes)?;
        Ok(r)
    }
}

/// What `serve` answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub ok: bool,
    pub message: String,
    pub project: String,
}

fn render_outcome(o: &Outcome) -> String {
    format!(
        "status: {}\nproject: {}\nmessage: {}\n",
        if o.ok { "ok" } else { "refused" },
        o.project,
        o.message.replace('\n', " ")
    )
}

fn parse_outcome(text: &str) -> Outcome {
    let kv = parse_config(text);
    let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    Outcome { ok: get("status") == "ok", message: get("message"), project: get("project") }
}

/// Is `serve` running (its heartbeat is fresh)?
pub fn serve_alive(cfg: &Config) -> std::result::Result<(), String> {
    let st = crate::gate::serve_state(&results_dir(cfg));
    if st == "serve alive" {
        Ok(())
    } else {
        Err(st)
    }
}

/// Write the request into the spool (refused, with nothing written, when serve is down: a
/// request that waits for a later start would surprise the producer).
pub fn submit(cfg: &Config, req: &Request) -> Result<()> {
    if let Err(st) = serve_alive(cfg) {
        crate::bail!("{st}; the Project manager needs serve running (nothing was sent)");
    }
    let dir = spool_dir(cfg);
    if !dir.is_dir() {
        crate::bail!("the producer spool {} does not exist; start serve once as the magvault user", dir.display());
    }
    let tmp = dir.join(format!("{}.tmp", req.id));
    std::fs::write(&tmp, req.render()).map_err(|e| {
        Error::new(format!("cannot write {}: {e} (is this account in group magvault-producer?)", tmp.display()))
    })?;
    set_mode(&tmp, 0o660);
    std::fs::rename(&tmp, dir.join(format!("{}.req", req.id)))
        .map_err(|e| Error::new(format!("cannot queue the request: {e}")))?;
    Ok(())
}

/// The result of a request, if serve has written it.
pub fn result(cfg: &Config, id: &str) -> Option<Outcome> {
    std::fs::read_to_string(results_dir(cfg).join(format!("{id}.result"))).ok().map(|t| parse_outcome(&t))
}

/// Wait for serve's answer.
pub fn wait(cfg: &Config, id: &str, timeout: Duration) -> Result<Outcome> {
    let end = std::time::Instant::now() + timeout;
    loop {
        if let Some(o) = result(cfg, id) {
            return Ok(o);
        }
        if std::time::Instant::now() > end {
            crate::bail!(
                "no answer from serve within {} s; the request stays queued and is applied when serve gets to it",
                timeout.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Submit and wait: the request's outcome as a result (refused → error).
pub fn run(cfg: &Config, req: &Request, timeout: Duration) -> Result<Outcome> {
    submit(cfg, req)?;
    let o = wait(cfg, &req.id, timeout)?;
    if !o.ok {
        crate::bail!("refused by serve: {}", o.message);
    }
    Ok(o)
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

/// `serve`: apply every queued request, oldest first. Each gets a result file; the request
/// file is removed. Returns how many were handled.
pub fn apply_spool(cfg: &Config, db: &Db, log: &Log) -> usize {
    let spool = spool_dir(cfg);
    let results = results_dir(cfg);
    let Ok(rd) = std::fs::read_dir(&spool) else { return 0 };
    let mut reqs: Vec<(i64, PathBuf)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "req"))
        .filter_map(|p| std::fs::metadata(&p).ok().map(|m| (m.mtime(), p)))
        .collect();
    reqs.sort();
    let mut n = 0;
    for (_, path) in reqs {
        let owner = std::fs::metadata(&path).map(|m| m.uid()).unwrap_or(u32::MAX);
        let by = user_name(owner);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let outcome = match Request::parse(&text) {
            Err(e) => Outcome { ok: false, message: format!("bad request: {e}"), project: String::new() },
            Ok(r) if r.id != stem => {
                Outcome { ok: false, message: "request_id does not match the file name".into(), project: String::new() }
            }
            // Encoder actions are the admin's (the account serve runs as); the producer only
            // has the Project manager (PLAN.md "Producer key").
            Ok(r) if r.action.is_encoder() && !is_admin(owner, own_uid()) => {
                // The whole reason, as the caller sees it (hardware test 2026-12-03: the log
                // kept only its first clause).
                log.warn("encoder", &format!("{} by {by} refused: {}", r.action, crate::encoder::NOT_ADMIN));
                Outcome { ok: false, message: crate::encoder::NOT_ADMIN.into(), project: String::new() }
            }
            Ok(r) => match apply(cfg, db, log, &r, &by) {
                Ok((message, project)) => {
                    let module = if r.action.is_encoder() { "encoder" } else { "project" };
                    log.info(module, &format!("{} by {by}: {message}", r.action));
                    Outcome { ok: true, message, project }
                }
                Err(e) => {
                    let module = if r.action.is_encoder() { "encoder" } else { "project" };
                    log.warn(module, &format!("{} by {by} refused: {}", r.action, e.msg()));
                    Outcome { ok: false, message: e.into_msg(), project: r.project.clone() }
                }
            },
        };
        if crate::util::uuid_ok(&stem) {
            // The TUI waits for this answer: a failed write is logged, not ignored.
            if let Err(e) = atomic_write(&results.join(format!("{stem}.result")), render_outcome(&outcome).as_bytes()) {
                log.error("project", &format!("cannot write the answer to request {stem}: {}", e.msg()), &[]);
            }
            set_mode(&results.join(format!("{stem}.result")), 0o640);
        }
        let _ = std::fs::remove_file(&path); // Answered; a leftover is answered again, the same.
        n += 1;
    }
    n
}

/// An INFO line in a project's log (the Project manager's actions).
fn info_log(db: &Db, project: &str, msg: &str, now: &str) -> Result<()> {
    store::add_log(db, project, None, Level::Info, msg, now)
}

/// Refuse a real-project name that an open real project already uses (any letter case).
fn real_name_free(db: &Db, name: &str, except: &str) -> Result<()> {
    if let Some(p) = store::list(db)?
        .into_iter()
        .find(|p| p.open && p.kind == Kind::Real && p.id != except && p.name.to_lowercase() == name.to_lowercase())
    {
        crate::bail!(
            "an open real project is already named {:?} ({}); pick another name, or merge into it",
            p.name,
            p.id
        );
    }
    Ok(())
}

fn check_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        crate::bail!("a project needs a name");
    }
    check_card_field("project name", n)?;
    Ok(n.to_string())
}

fn need_fps(r: &Option<Requirements>) -> Result<Requirements> {
    match r {
        Some(r) if r.fps.is_some() => Ok(*r),
        _ => Err(Error::new("a frame rate is required (24, 25, 30, 50 or 60); resolution and GOP are optional".into())),
    }
}

fn open_project(db: &Db, id: &str) -> Result<Project> {
    let p = store::get(db, id)?;
    if !p.open {
        crate::bail!("{} is closed", p.label());
    }
    Ok(p)
}

/// The mags (id, folder) of a project.
fn mags_of(db: &Db, project: &str) -> Result<Vec<(String, String)>> {
    Ok(crate::mag::store::of_project(db, project)?.into_iter().map(|m| (m.id, m.folder)).collect())
}

/// Assign mags to a real project: queue a 320p job for each mag with clips that has none yet.
/// Returns how many jobs were queued. Inside the caller's transaction.
fn queue_jobs(cfg: &Config, db: &Db, mags: &[(String, String)], by: &str, now: &str) -> Result<usize> {
    let mut n = 0;
    let mut profile: Option<String> = None;
    for (id, folder) in mags {
        if crate::encoder::queue::has_job(db, id, crate::encoder::queue::JobType::P320)? {
            continue;
        }
        let clips: Vec<String> = crate::mag::store::clips_of(db, id)?.into_iter().map(|c| c.id).collect();
        if clips.is_empty() {
            continue;
        }
        if profile.is_none() {
            profile = Some(crate::ingest::proxy_profile_id(cfg)?);
        }
        crate::mag::store::set_mag_proxy_status(db, id, crate::mag::store::ProxyStatus::Pending, now)?;
        crate::encoder::queue::create_proxy_job(
            db,
            id,
            folder,
            profile.as_deref().unwrap_or_default(),
            by,
            now,
            &clips,
        )?;
        n += 1;
    }
    Ok(n)
}

/// Re-check moved mags against the target's requirements (frame rate and resolution from
/// the stored clips; GOP is not stored). Mismatches go to the target's project log.
fn recheck(db: &Db, log: &Log, target: &Project, mags: &[(String, String)], now: &str) -> Result<usize> {
    if target.requirements.is_empty() {
        return Ok(0);
    }
    let mut warned = 0;
    for (id, folder) in mags {
        let clips: Vec<(Option<String>, Option<i64>, Option<i64>)> =
            crate::mag::store::clips_of(db, id)?.into_iter().map(|c| (c.fps, c.width, c.height)).collect();
        let check = target.requirements.check(&cardinfo::summarize_stored(&clips));
        if !check.ok() {
            let msg = format!("{} Mag {folder}: {}", cardinfo::WARNING, check.line());
            store::add_log(db, &target.id, Some(id), Level::Warn, &msg, now)?;
            log.warn("project", &format!("project {}: {msg}", target.name));
            warned += 1;
        }
    }
    Ok(warned)
}

/// Rewrite the magcards of these mags from the database (after the transaction committed).
/// A failure is logged; the database is the authority and `reconcile` repairs the card.
fn rewrite_cards(cfg: &Config, db: &Db, log: &Log, mags: &[(String, String)]) {
    for (id, folder) in mags {
        let r = catalog::load_record(db, id)
            .and_then(|rec| rec.ok_or_else(|| Error::new("not in the database".into())))
            .and_then(|rec| crate::reconcile::rewrite_from_db(&cfg.paths.mags.join(folder), &rec));
        if let Err(e) = r {
            log.warn(
                "project",
                &format!("magcard of {folder} not rewritten ({}); run `magvault reconcile {folder}`", e.msg()),
            );
        }
    }
}

/// Apply one request. Returns the message and the project it concerns.
pub fn apply(cfg: &Config, db: &Db, log: &Log, r: &Request, by: &str) -> Result<(String, String)> {
    let now = time::iso_utc(time::now_secs());
    let now = now.as_str();
    // Rolled back on any error, a failed COMMIT included (E1: serve's connection stayed in
    // the transaction and every later request failed until serve restarted).
    let (msg, project, cards) = db.transaction(|db| apply_tx(cfg, db, log, r, by, now))?;
    rewrite_cards(cfg, db, log, &cards);
    Ok((msg, project))
}

type Applied = (String, String, Vec<(String, String)>);

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
fn apply_tx(cfg: &Config, db: &Db, log: &Log, r: &Request, by: &str, now: &str) -> Result<Applied> {
    if r.action.is_encoder() {
        return crate::encoder::apply_tx(cfg, db, r, by, now).map(|m| (m, String::new(), Vec::new()));
    }
    match r.action {
        RequestAction::Create => {
            let name = check_name(&r.name)?;
            let req = need_fps(&r.requirements)?;
            real_name_free(db, &name, "")?;
            let id = crate::util::uuid_v4()?;
            store::create(
                db,
                &store::NewProject {
                    id: &id,
                    name: &name,
                    kind: Kind::Real,
                    notes: r.notes.trim(),
                    requirements: &req,
                    seq: store::next_seq(db)?,
                    now,
                    approved_by: Some(by),
                },
            )?;
            info_log(db, &id, &format!("Real project created by {by} (requires {})", req.display()), now)?;
            Ok((format!("real project {name} created (requires {})", req.display()), id, Vec::new()))
        }
        RequestAction::Merge => {
            let t = open_project(db, &r.project)?;
            if t.kind != Kind::Temp {
                crate::bail!("{} is a real project; only a temp project is merged", t.label());
            }
            let target = open_project(db, &r.target)?;
            if target.kind != Kind::Real {
                crate::bail!(
                    "{} is not a real project; merge into an open real project (approve a temp to make it real)",
                    target.label()
                );
            }
            let mags = mags_of(db, &t.id)?;
            crate::mag::store::move_project(db, &t.id, &target.id, now)?;
            let jobs = queue_jobs(cfg, db, &mags, by, now)?;
            let warned = recheck(db, log, &target, &mags, now)?;
            store::close_merged(db, &t.id, now, by)?;
            let n = mags.len();
            info_log(db, &t.id, &format!("Merged into {} [{}] by {by}: {n} mag(s)", target.name, target.id), now)?;
            info_log(
                db,
                &target.id,
                &format!("Temp {} [{}] merged in by {by}: {n} mag(s), {jobs} 320p job(s) queued", t.name, t.id),
                now,
            )?;
            let warn = if warned > 0 {
                format!("; {warned} mag(s) do not meet its requirements (project log)")
            } else {
                String::new()
            };
            Ok((
                format!("{} merged into {}: {n} mag(s), {jobs} 320p job(s) queued{warn}", t.label(), target.name),
                target.id,
                mags,
            ))
        }
        RequestAction::Approve => {
            let t = open_project(db, &r.project)?;
            if t.kind != Kind::Temp {
                crate::bail!("{} is already a real project", t.label());
            }
            if t.requirements.fps.is_none() {
                crate::bail!(
                    "{} has no frame rate; set its requirements first (a real project needs a frame rate)",
                    t.label()
                );
            }
            let name = if r.name.trim().is_empty() { t.name.clone() } else { check_name(&r.name)? };
            real_name_free(db, &name, &t.id)?;
            store::approve(db, &t.id, &name, now, by)?;
            let mags = mags_of(db, &t.id)?;
            let jobs = queue_jobs(cfg, db, &mags, by, now)?;
            let renamed = if name != t.name { format!(" (renamed from {})", t.name) } else { String::new() };
            info_log(
                db,
                &t.id,
                &format!(
                    "Approved as a real project by {by}{renamed}: {} mag(s), {jobs} 320p job(s) queued",
                    mags.len()
                ),
                now,
            )?;
            Ok((
                format!(
                    "{} approved as real project {name}{renamed}: {} mag(s), {jobs} 320p job(s) queued",
                    t.label(),
                    mags.len()
                ),
                t.id,
                mags,
            ))
        }
        RequestAction::Rename => {
            let p = open_project(db, &r.project)?;
            let name = check_name(&r.name)?;
            if name == p.name {
                crate::bail!("{} already has that name", p.label());
            }
            real_name_free(db, &name, &p.id)?;
            store::rename(db, &p.id, &name, now)?;
            info_log(db, &p.id, &format!("Renamed from {} to {name} by {by}", p.name), now)?;
            let mags = mags_of(db, &p.id)?;
            Ok((format!("{} renamed to {name}{}", p.label(), p.kind.suffix()), p.id, mags))
        }
        RequestAction::Requirements => {
            let p = open_project(db, &r.project)?;
            let req = need_fps(&r.requirements)?;
            if req == p.requirements {
                crate::bail!("{} already requires {}", p.label(), req.display());
            }
            store::set_requirements(db, &p.id, &req, now)?;
            info_log(db, &p.id,
                &format!("Requirements changed from {} to {} by {by}; later ingests are checked against them, old mags are not rewritten", p.requirements.display(), req.display()),
                now,
            )?;
            Ok((format!("{} now requires {}", p.label(), req.display()), p.id, Vec::new()))
        }
        RequestAction::Close => {
            let p = open_project(db, &r.project)?;
            if p.kind == Kind::Temp && p.mags > 0 {
                crate::bail!(
                    "{} holds {} mag(s); a temp with mags is merged or approved, not closed",
                    p.label(),
                    p.mags
                );
            }
            store::set_status(db, &p.id, ProjectStatus::Closed, now)?;
            info_log(db, &p.id, &format!("Closed by {by}"), now)?;
            Ok((format!("{} closed (hidden from ingest)", p.label()), p.id, Vec::new()))
        }
        RequestAction::Reopen => {
            let p = store::get(db, &r.project)?;
            if p.open {
                crate::bail!("{} is already open", p.label());
            }
            if let Some(into) = store::merged_into(db, &p.id)? {
                crate::bail!("{} was merged into {into}; a merged temp is not reopened", p.label());
            }
            if p.kind == Kind::Real {
                real_name_free(db, &p.name, &p.id)?;
            }
            store::set_status(db, &p.id, ProjectStatus::Open, now)?;
            info_log(db, &p.id, &format!("Reopened by {by}"), now)?;
            Ok((format!("{} reopened", p.label()), p.id, Vec::new()))
        }
        // Encoder actions went to encoder::apply_tx above.
        a => Err(Error::new(format!("unknown action {:?}", a.as_str()))),
    }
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
    fn request_actions_are_the_words_of_the_request_format() {
        // `action:` in magvault-request/1 files (rulebook §8): never renamed.
        let words: Vec<&str> = RequestAction::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(
            words,
            [
                "create",
                "merge",
                "approve",
                "rename",
                "requirements",
                "close",
                "reopen",
                "encoder-open",
                "encoder-pause",
                "encoder-resume",
                "job-retry",
                "job-cancel",
                "job-requeue",
                "job-priority",
                "job-new"
            ]
        );
        let encoder: Vec<&str> = RequestAction::ALL.iter().filter(|a| a.is_encoder()).map(|a| a.as_str()).collect();
        assert_eq!(encoder.len(), 8);
        assert!(encoder.iter().all(|a| a.starts_with("encoder-") || a.starts_with("job-")));
    }

    #[test]
    fn request_roundtrip_and_validation() {
        let mut r = Request::new(RequestAction::Create).unwrap();
        r.name = "Night unit".into();
        r.notes = "B cam".into();
        r.requirements = Some(Requirements { fps: Some(25), ..Default::default() });
        assert_eq!(Request::parse(&r.render()).unwrap(), r);
        let bad = r.render().replace("action: create", "action: drop");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("unknown action"));
        let bad = r.render() + "project: ../etc\n";
        assert!(Request::parse(&bad).is_err());
        let bad = r.render().replace("Night unit", "Night | unit");
        assert!(Request::parse(&bad).is_err());
        assert!(Request::parse("action: create\n").unwrap_err().msg().contains("magvault-request/1"));
    }

    #[test]
    fn outcome_roundtrip() {
        let o = Outcome { ok: false, message: "x\ny".into(), project: "p".into() };
        let back = parse_outcome(&render_outcome(&o));
        assert_eq!((back.ok, back.message.as_str(), back.project.as_str()), (false, "x y", "p"));
    }

    #[test]
    fn merge_line_names_the_target() {
        let dir = std::env::temp_dir().join(format!("mv-merged-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite");
        let _ = std::fs::remove_file(&path);
        let db = Db::open(&path).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        let (t, r) = ("cce28b9f-0000-4000-8000-0000000000d1", "cce28b9f-0000-4000-8000-0000000000d2");
        for (id, kind) in [(t, Kind::Temp), (r, Kind::Real)] {
            let req = Requirements::default();
            let p = store::NewProject {
                id,
                name: "x",
                kind,
                notes: "",
                requirements: &req,
                seq: 1,
                now: "t",
                approved_by: None,
            };
            store::create(&db, &p).unwrap();
        }
        assert_eq!(store::merged_into(&db, t).unwrap(), None);
        info_log(&db, t, "Temp project created with mag x (by a@b)", "2026-12-02T10:00:00Z").unwrap();
        assert_eq!(store::merged_into(&db, t).unwrap(), None);
        info_log(&db, t, &format!("Merged into Night [B] [{r}] by wium: 2 mag(s)"), "2026-12-02T12:00:00Z").unwrap();
        assert_eq!(store::merged_into(&db, t).unwrap().as_deref(), Some(r), "a name with brackets");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn root_is_a_user() {
        assert_eq!(user_name(0), "root");
        assert_eq!(user_name(4_000_000_000), "uid 4000000000");
    }
}
