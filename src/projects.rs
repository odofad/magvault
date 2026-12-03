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
use crate::db::{Db, Value};
use crate::error::{Error, Result};
use crate::ingest::Kind;
use crate::log::Log;
use crate::textfile::{atomic_write, check_card_field, parse_config};
use crate::time;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const ACTIONS: &[&str] = &["create", "merge", "approve", "rename", "requirements", "close", "reopen"];

pub fn spool_dir(cfg: &Config) -> PathBuf {
    cfg.paths.incoming.join(".producer")
}

pub fn results_dir(cfg: &Config) -> PathBuf {
    cfg.paths.incoming.join(".producer-results")
}

/// One Project manager request.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    pub id: String,
    pub action: String,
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
    /// Encoder actions (admin only, `encoder::ACTIONS`): the job, a priority, and for
    /// `job-new` the mag, the profile and the files (none = the whole mag).
    pub job: String,
    pub priority: Option<i64>,
    pub mag: String,
    pub profile: String,
    pub files: Vec<String>,
}

impl Request {
    pub fn new(action: &str) -> Result<Request> {
        Ok(Request { id: crate::util::uuid_v4()?, action: action.into(), ..Default::default() })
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
        let r = Request {
            id: get("request_id"),
            action: get("action"),
            project: get("project"),
            target: get("target"),
            name: get("name"),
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
        if !ACTIONS.contains(&r.action.as_str()) && !crate::encoder::ACTIONS.contains(&r.action.as_str()) {
            crate::bail!("unknown action {:?}", r.action);
        }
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
    let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o660));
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
            Ok(r) if crate::encoder::ACTIONS.contains(&r.action.as_str()) && !is_admin(owner, own_uid()) => {
                // The whole reason, as the caller sees it (hardware test 2026-12-03: the log
                // kept only its first clause).
                log.warn("encoder", &format!("{} by {by} refused: {}", r.action, crate::encoder::NOT_ADMIN));
                Outcome { ok: false, message: crate::encoder::NOT_ADMIN.into(), project: String::new() }
            }
            Ok(r) => match apply(cfg, db, log, &r, &by) {
                Ok((message, project)) => {
                    let module =
                        if crate::encoder::ACTIONS.contains(&r.action.as_str()) { "encoder" } else { "project" };
                    log.info(module, &format!("{} by {by}: {message}", r.action));
                    Outcome { ok: true, message, project }
                }
                Err(e) => {
                    let module =
                        if crate::encoder::ACTIONS.contains(&r.action.as_str()) { "encoder" } else { "project" };
                    log.warn(module, &format!("{} by {by} refused: {}", r.action, e.msg()));
                    Outcome { ok: false, message: e.into_msg(), project: r.project.clone() }
                }
            },
        };
        if crate::util::uuid_ok(&stem) {
            let _ = atomic_write(&results.join(format!("{stem}.result")), render_outcome(&outcome).as_bytes());
            if let Ok(m) = std::fs::metadata(results.join(format!("{stem}.result"))) {
                let mut p = m.permissions();
                p.set_mode(0o640);
                let _ = std::fs::set_permissions(results.join(format!("{stem}.result")), p);
            }
        }
        let _ = std::fs::remove_file(&path);
        n += 1;
    }
    n
}

/// A project row.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub open: bool,
    pub requirements: Requirements,
    pub notes: String,
    pub created_at: String,
    pub approved_at: String,
    pub approved_by: String,
    pub mags: i64,
}

impl Project {
    pub fn label(&self) -> String {
        format!("{}{}", self.name, self.kind.suffix())
    }
}

/// Every project, open real first, then temps, then closed; by name.
pub fn list(db: &Db) -> Result<Vec<Project>> {
    let rows = db.query(
        "SELECT p.id, p.name, p.kind, p.status, p.requirements, p.notes, p.created_at, p.approved_at, p.approved_by,
                (SELECT COUNT(*) FROM mags m WHERE m.project_id = p.id)
         FROM projects p ORDER BY p.status <> 'open', p.kind <> 'real', p.name, p.created_at",
        &[],
    )?;
    Ok(rows
        .into_iter()
        .map(|r| Project {
            id: r[0].s(),
            name: r[1].s(),
            kind: Kind::parse(&r[2].s()).unwrap_or(Kind::Temp),
            open: r[3].s() == "open",
            requirements: Requirements::parse(&r[4].s()),
            notes: r[5].s(),
            created_at: r[6].s(),
            approved_at: r[7].s(),
            approved_by: r[8].s(),
            mags: r[9].int().unwrap_or(0),
        })
        .collect())
}

pub fn get(db: &Db, id: &str) -> Result<Project> {
    list(db)?.into_iter().find(|p| p.id == id).ok_or_else(|| Error::new(format!("project {id} not found")))
}

/// A project by UUID or exact name (one match).
pub fn find(db: &Db, key: &str) -> Result<Project> {
    let all = list(db)?;
    if let Some(p) = all.iter().find(|p| p.id == key) {
        return Ok(p.clone());
    }
    let named: Vec<&Project> = all.iter().filter(|p| p.name == key).collect();
    match named.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(Error::new(format!("no project {key:?}"))),
        many => {
            // An open one is what is meant when only one of them is open.
            let open: Vec<&&Project> = many.iter().filter(|p| p.open).collect();
            match open.as_slice() {
                [one] => Ok((**one).clone()),
                _ => Err(Error::new(format!(
                    "{} projects are named {key:?}; use the UUID ({})",
                    many.len(),
                    many.iter().map(|p| format!("{} {}", p.id, p.label())).collect::<Vec<_>>().join(", ")
                ))),
            }
        }
    }
}

/// The last `n` project log lines (newest last).
pub fn log_lines(db: &Db, id: &str, n: usize) -> Result<Vec<(String, String, String)>> {
    let mut rows: Vec<(String, String, String)> = db
        .query(
            "SELECT at, level, message FROM project_log WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2",
            &[id.into(), (n as i64).into()],
        )?
        .into_iter()
        .map(|r| (r[0].s(), r[1].s(), r[2].s()))
        .collect();
    rows.reverse();
    Ok(rows)
}

/// The real project a merged temp went into (from its `project_log` merge line).
pub fn merged_into(db: &Db, temp: &str) -> Result<Option<String>> {
    let row = db.query_one(
        "SELECT message FROM project_log WHERE project_id = ?1 AND message LIKE 'Merged into %' ORDER BY id DESC LIMIT 1",
        &[temp.into()],
    )?;
    Ok(row.and_then(|r| {
        // "Merged into <name> [<uuid>] by <account>: …": the UUID ends at the last "] by "
        // (a name may hold brackets; an account name does not hold "] by ").
        let m = r[0].s();
        let end = m.rfind("] by ")?;
        let id = m.get(end.checked_sub(36)?..end)?.to_string();
        crate::util::uuid_ok(&id).then_some(id)
    }))
}

fn add_log(db: &Db, project: &str, level: &str, msg: &str, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO project_log(project_id, mag_id, at, level, message) VALUES (?1, NULL, ?2, ?3, ?4)",
        &[project.into(), now.into(), level.into(), msg.into()],
    )?;
    Ok(())
}

/// Refuse a real-project name that an open real project already uses (any letter case).
fn real_name_free(db: &Db, name: &str, except: &str) -> Result<()> {
    if let Some(p) = list(db)?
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
    let p = get(db, id)?;
    if !p.open {
        crate::bail!("{} is closed", p.label());
    }
    Ok(p)
}

/// The mags (id, folder) of a project.
fn mags_of(db: &Db, project: &str) -> Result<Vec<(String, String)>> {
    Ok(db
        .query("SELECT id, folder FROM mags WHERE project_id = ?1 ORDER BY folder", &[project.into()])?
        .into_iter()
        .map(|r| (r[0].s(), r[1].s()))
        .collect())
}

/// Assign mags to a real project: queue a 320p job for each mag with clips that has none yet.
/// Returns how many jobs were queued. Inside the caller's transaction.
fn queue_jobs(cfg: &Config, db: &Db, mags: &[(String, String)], by: &str, now: &str) -> Result<usize> {
    let mut n = 0;
    let mut profile: Option<String> = None;
    for (id, folder) in mags {
        let has = db.query_one(
            "SELECT COUNT(*) FROM encoder_jobs WHERE mag_id = ?1 AND type = '320p'",
            &[id.as_str().into()],
        )?;
        if has.and_then(|r| r[0].int()).unwrap_or(0) > 0 {
            continue;
        }
        let clips: Vec<String> = db
            .query("SELECT id FROM clips WHERE mag_id = ?1 ORDER BY relative_path", &[id.as_str().into()])?
            .into_iter()
            .map(|r| r[0].s())
            .collect();
        if clips.is_empty() {
            continue;
        }
        if profile.is_none() {
            profile = Some(crate::ingest::proxy_profile_id(cfg)?);
        }
        db.execute(
            "UPDATE clips SET proxy_status = 'pending', updated_at = ?2 WHERE mag_id = ?1",
            &[id.as_str().into(), now.into()],
        )?;
        crate::ingest::insert_proxy_job(db, id, folder, profile.as_deref().unwrap_or_default(), by, now, &clips)?;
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
        let clips: Vec<(Option<String>, Option<i64>, Option<i64>)> = db
            .query("SELECT fps, width, height FROM clips WHERE mag_id = ?1", &[id.as_str().into()])?
            .into_iter()
            .map(|r| (r[0].text().map(str::to_string), r[1].int(), r[2].int()))
            .collect();
        let check = target.requirements.check(&cardinfo::summarize_stored(&clips));
        if !check.ok() {
            let msg = format!("{} Mag {folder}: {}", cardinfo::WARNING, check.line());
            db.execute(
                "INSERT INTO project_log(project_id, mag_id, at, level, message) VALUES (?1, ?2, ?3, 'WARN', ?4)",
                &[target.id.as_str().into(), id.as_str().into(), now.into(), msg.as_str().into()],
            )?;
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
    let seq = || -> Result<i64> {
        Ok(db.query_one("SELECT COALESCE(MAX(seq), 0) + 1 FROM projects", &[])?.and_then(|r| r[0].int()).unwrap_or(1))
    };
    if crate::encoder::ACTIONS.contains(&r.action.as_str()) {
        return crate::encoder::apply_tx(cfg, db, r, by, now).map(|m| (m, String::new(), Vec::new()));
    }
    match r.action.as_str() {
        "create" => {
            let name = check_name(&r.name)?;
            let req = need_fps(&r.requirements)?;
            real_name_free(db, &name, "")?;
            let id = crate::util::uuid_v4()?;
            db.execute(
                "INSERT INTO projects(id, name, notes, status, kind, created_at, updated_at, seq, requirements, approved_at, approved_by)
                 VALUES (?1, ?2, ?3, 'open', 'real', ?4, ?4, ?5, ?6, ?4, ?7)",
                &[
                    id.as_str().into(),
                    name.as_str().into(),
                    Value::from(Some(r.notes.trim()).filter(|n| !n.is_empty())),
                    now.into(),
                    seq()?.into(),
                    req.render().into(),
                    by.into(),
                ],
            )?;
            add_log(db, &id, "INFO", &format!("Real project created by {by} (requires {})", req.display()), now)?;
            Ok((format!("real project {name} created (requires {})", req.display()), id, Vec::new()))
        }
        "merge" => {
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
            db.execute(
                "UPDATE mags SET project_id = ?2, updated_at = ?3 WHERE project_id = ?1",
                &[t.id.as_str().into(), target.id.as_str().into(), now.into()],
            )?;
            let jobs = queue_jobs(cfg, db, &mags, by, now)?;
            let warned = recheck(db, log, &target, &mags, now)?;
            db.execute(
                "UPDATE projects SET status = 'closed', approved_at = ?2, approved_by = ?3, updated_at = ?2 WHERE id = ?1",
                &[t.id.as_str().into(), now.into(), by.into()],
            )?;
            let n = mags.len();
            add_log(
                db,
                &t.id,
                "INFO",
                &format!("Merged into {} [{}] by {by}: {n} mag(s)", target.name, target.id),
                now,
            )?;
            add_log(
                db,
                &target.id,
                "INFO",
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
        "approve" => {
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
            db.execute(
                "UPDATE projects SET kind = 'real', name = ?2, approved_at = ?3, approved_by = ?4, updated_at = ?3 WHERE id = ?1",
                &[t.id.as_str().into(), name.as_str().into(), now.into(), by.into()],
            )?;
            let mags = mags_of(db, &t.id)?;
            let jobs = queue_jobs(cfg, db, &mags, by, now)?;
            let renamed = if name != t.name { format!(" (renamed from {})", t.name) } else { String::new() };
            add_log(
                db,
                &t.id,
                "INFO",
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
        "rename" => {
            let p = open_project(db, &r.project)?;
            let name = check_name(&r.name)?;
            if name == p.name {
                crate::bail!("{} already has that name", p.label());
            }
            real_name_free(db, &name, &p.id)?;
            db.execute(
                "UPDATE projects SET name = ?2, updated_at = ?3 WHERE id = ?1",
                &[p.id.as_str().into(), name.as_str().into(), now.into()],
            )?;
            add_log(db, &p.id, "INFO", &format!("Renamed from {} to {name} by {by}", p.name), now)?;
            let mags = mags_of(db, &p.id)?;
            Ok((format!("{} renamed to {name}{}", p.label(), p.kind.suffix()), p.id, mags))
        }
        "requirements" => {
            let p = open_project(db, &r.project)?;
            let req = need_fps(&r.requirements)?;
            if req == p.requirements {
                crate::bail!("{} already requires {}", p.label(), req.display());
            }
            db.execute(
                "UPDATE projects SET requirements = ?2, updated_at = ?3 WHERE id = ?1",
                &[p.id.as_str().into(), req.render().into(), now.into()],
            )?;
            add_log(
                db,
                &p.id,
                "INFO",
                &format!("Requirements changed from {} to {} by {by}; later ingests are checked against them, old mags are not rewritten", p.requirements.display(), req.display()),
                now,
            )?;
            Ok((format!("{} now requires {}", p.label(), req.display()), p.id, Vec::new()))
        }
        "close" => {
            let p = open_project(db, &r.project)?;
            if p.kind == Kind::Temp && p.mags > 0 {
                crate::bail!(
                    "{} holds {} mag(s); a temp with mags is merged or approved, not closed",
                    p.label(),
                    p.mags
                );
            }
            db.execute(
                "UPDATE projects SET status = 'closed', updated_at = ?2 WHERE id = ?1",
                &[p.id.as_str().into(), now.into()],
            )?;
            add_log(db, &p.id, "INFO", &format!("Closed by {by}"), now)?;
            Ok((format!("{} closed (hidden from ingest)", p.label()), p.id, Vec::new()))
        }
        "reopen" => {
            let p = get(db, &r.project)?;
            if p.open {
                crate::bail!("{} is already open", p.label());
            }
            if let Some(into) = merged_into(db, &p.id)? {
                crate::bail!("{} was merged into {into}; a merged temp is not reopened", p.label());
            }
            if p.kind == Kind::Real {
                real_name_free(db, &p.name, &p.id)?;
            }
            db.execute(
                "UPDATE projects SET status = 'open', updated_at = ?2 WHERE id = ?1",
                &[p.id.as_str().into(), now.into()],
            )?;
            add_log(db, &p.id, "INFO", &format!("Reopened by {by}"), now)?;
            Ok((format!("{} reopened", p.label()), p.id, Vec::new()))
        }
        a => Err(Error::new(format!("unknown action {a:?}"))),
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
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640));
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
                Ok(r) if r.action != "requirements" => {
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
                let _ = std::fs::create_dir_all(&dir);
                let out = dir.join(format!("jobcard-{stem}.result"));
                if atomic_write(&out, render_outcome(&outcome).as_bytes()).is_ok() {
                    let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o640));
                }
            }
            let _ = std::fs::remove_file(&path);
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
    let mut r = Request::new("requirements")?;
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
    let rows = db.query(
        "SELECT m.id, p.id, p.name, p.kind FROM mags m JOIN projects p ON p.id = m.project_id ORDER BY m.folder",
        &[],
    )?;
    let text: String =
        rows.iter().map(|r| format!("{} | {} | {} | {}\n", r[0].s(), r[1].s(), r[2].s(), r[3].s())).collect();
    let path = results.join("assignments.txt");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        atomic_write(&path, text.as_bytes())?;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640));
    }
    Ok(())
}

crate::text_enum! {
    /// `projects.status`. The kind (temp / real) is [`crate::ingest::Kind`] (it moves here
    /// in wave 3 of the compliance rework).
    pub enum ProjectStatus {
        Open = "open",
        Closed = "closed",
    }
}

crate::text_enum! {
    /// Project manager requests applied by serve; [`ACTIONS`] lists the same names. A Job
    /// card change is `requirements` too.
    pub enum ProjectAction {
        Create = "create",
        Merge = "merge",
        Approve = "approve",
        Rename = "rename",
        Requirements = "requirements",
        Close = "close",
        Reopen = "reopen",
    }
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
    fn project_action_names_match_the_action_list() {
        let names: Vec<&str> = ProjectAction::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(names, ACTIONS);
    }

    #[test]
    fn request_roundtrip_and_validation() {
        let mut r = Request::new("create").unwrap();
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
        for (id, kind) in [(t, "temp"), (r, "real")] {
            db.execute("INSERT INTO projects(id, name, status, kind, created_at, updated_at) VALUES (?1, 'x', 'open', ?2, 't', 't')", &[id.into(), kind.into()]).unwrap();
        }
        assert_eq!(merged_into(&db, t).unwrap(), None);
        add_log(&db, t, "INFO", "Temp project created with mag x (by a@b)", "2026-12-02T10:00:00Z").unwrap();
        assert_eq!(merged_into(&db, t).unwrap(), None);
        add_log(&db, t, "INFO", &format!("Merged into Night [B] [{r}] by wium: 2 mag(s)"), "2026-12-02T12:00:00Z")
            .unwrap();
        assert_eq!(merged_into(&db, t).unwrap().as_deref(), Some(r), "a name with brackets");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn root_is_a_user() {
        assert_eq!(user_name(0), "root");
        assert_eq!(user_name(4_000_000_000), "uid 4000000000");
    }
}
