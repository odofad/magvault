//! serve's side of the Project manager: the spool pass (oldest request first, the admin rule
//! for Encoder actions, one answer per request) and each action in one transaction, with its
//! project log lines, 320p jobs, requirement re-checks and rewritten magcards.

use super::action::{Group, RequestAction};
use super::request::{render_outcome, Outcome, Request};
use super::store::{self, Kind, Project, ProjectStatus};
use super::{is_admin, own_uid, user_name};
use crate::cardinfo::{self, Requirements};
use crate::catalog;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::layout::{ADMIN_SPOOL, PRODUCER_ANSWERS, PRODUCER_SPOOL};
use crate::log::{Level, Log};
use crate::textfile::{atomic_write_mode, check_card_field};
use crate::time;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

/// Which spool a request came from: only the admin's own spool (0700) carries admin-only
/// actions; the shared producer spool never does, whoever owns the file (S2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum From {
    Admin,
    Producer,
}

/// `serve`: apply every queued request, the admin's spool first, each oldest first. Each
/// gets a result file; the request file is removed. Returns how many were handled.
pub fn apply_spool(cfg: &Config, db: &Db, log: &Log) -> usize {
    [(ADMIN_SPOOL.at(cfg), From::Admin), (PRODUCER_SPOOL.at(cfg), From::Producer)]
        .into_iter()
        .map(|(dir, from)| apply_dir(cfg, db, log, &dir, from))
        .sum()
}

/// A request file read safely: a plain file with one link (not a symlink, not a hard link
/// to someone else's file), its owner from the file that was opened.
fn read_request(path: &std::path::Path) -> std::result::Result<(u32, String), String> {
    use std::io::Read;
    let named = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let open = f.metadata().map_err(|e| e.to_string())?;
    let same = (named.dev(), named.ino()) == (open.dev(), open.ino());
    if !named.file_type().is_file() || !same || open.nlink() != 1 {
        return Err("not a plain request file (a link); refused".into());
    }
    let mut text = String::new();
    f.read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok((open.uid(), text))
}

/// One spool's requests, oldest first.
fn apply_dir(cfg: &Config, db: &Db, log: &Log, spool: &std::path::Path, from: From) -> usize {
    let results = PRODUCER_ANSWERS.at(cfg);
    let Ok(rd) = std::fs::read_dir(spool) else { return 0 };
    let reqs: Vec<(i64, PathBuf)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "req"))
        .filter_map(|p| std::fs::symlink_metadata(&p).ok().map(|m| (m.mtime(), p)))
        .collect();
    // By seq: (D2), then oldest first.
    let mut n = 0;
    for path in super::request::in_seq_order(reqs) {
        let read = read_request(&path);
        let (owner, text) = read.clone().unwrap_or((u32::MAX, String::new()));
        let by = user_name(owner);
        let admin = from == From::Admin && is_admin(owner, own_uid());
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let outcome = match (read, Request::parse(&text)) {
            (Err(why), _) => {
                log.warn("project", &format!("request {stem} refused: {why}"));
                Outcome { ok: false, message: why, project: String::new() }
            }
            (_, Err(e)) => Outcome { ok: false, message: format!("bad request: {e}"), project: String::new() },
            (_, Ok(r)) if r.id != stem => {
                Outcome { ok: false, message: "request_id does not match the file name".into(), project: String::new() }
            }
            // Encoder actions are the admin's (the account serve runs as); the producer only
            // has the Project manager (PLAN.md "Producer key").
            (_, Ok(r)) if r.action.is_admin_only() && !admin => {
                // The whole reason, as the caller sees it (hardware test 2026-12-03: the log
                // kept only its first clause).
                let why = not_admin(r.action);
                log.warn(r.action.module(), &format!("{} by {by} refused: {why}", r.action));
                Outcome { ok: false, message: why.into(), project: String::new() }
            }
            (_, Ok(r)) => match apply(cfg, db, log, &r, &by) {
                Ok((message, project)) => {
                    let line = format!("{} by {by}: {message}", r.action);
                    // A clip's autosave comes at every field the operator leaves: debug only.
                    if r.action == RequestAction::LogClip {
                        log.debug(r.action.module(), &line);
                    } else {
                        log.info(r.action.module(), &line);
                    }
                    Outcome { ok: true, message, project }
                }
                Err(e) => {
                    log.warn(r.action.module(), &format!("{} by {by} refused: {}", r.action, e.msg()));
                    Outcome { ok: false, message: e.into_msg(), project: r.project_id().to_string() }
                }
            },
        };
        answer(&results, &stem, &outcome, log);
        let _ = std::fs::remove_file(&path); // Answered; a leftover is answered again, the same.
        n += 1;
    }
    n
}

/// serve's answer to request `stem`, which the TUI waits for (a failed write is logged).
fn answer(results: &std::path::Path, stem: &str, outcome: &Outcome, log: &Log) {
    if !crate::util::uuid_ok(stem) {
        return;
    }
    let path = results.join(format!("{stem}.result"));
    if let Err(e) = atomic_write_mode(&path, render_outcome(outcome).as_bytes(), crate::layout::SHARED_FILE) {
        log.error("project", &format!("cannot write the answer to request {stem}: {}", e.msg()), &[]);
    }
}

/// Why another account may not ask for an admin-only action.
fn not_admin(a: RequestAction) -> &'static str {
    match a.group() {
        Group::Settings => NOT_ADMIN_SETTINGS,
        Group::Keys => NOT_ADMIN_KEYS,
        Group::Zmag => crate::zmag::apply::NOT_ADMIN,
        // Never asked: these are open to any account that may send requests.
        Group::Encoder | Group::Project | Group::Logging | Group::Library => crate::encoder::NOT_ADMIN,
    }
}

/// Why a Settings change from another account is refused.
pub const NOT_ADMIN_SETTINGS: &str =
    "Settings are the admin's (the account serve runs as); this account cannot change path.conf";

/// A client key added to or revoked from the managed keys file (sshd reads it through
/// `magvault authorized-keys`; nothing edits authorized_keys).
fn key_apply(cfg: &Config, r: &Request) -> Result<String> {
    let b = r.keys()?;
    if r.action == RequestAction::KeyAdd {
        let fp = crate::keys::add(&cfg.dir, &b.label, &b.public_key)?;
        Ok(format!("client key {} added ({fp})", b.label))
    } else {
        let fp = crate::keys::revoke(&cfg.dir, &b.label)?;
        Ok(format!("client key {} revoked ({fp}); it can no longer log in", b.label))
    }
}

/// Why a Key module change from another account is refused.
pub const NOT_ADMIN_KEYS: &str =
    "client keys are the admin's (the account serve runs as); this account cannot grant or revoke access";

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

/// What every module's apply gets: the config, the database (inside the request's
/// transaction, or after it for the file work), the log, the account that sent the request,
/// and the time it is applied (maintainability audit 2026-12-19, C1).
#[derive(Clone, Copy)]
pub struct ApplyCtx<'a> {
    pub cfg: &'a Config,
    pub db: &'a Db,
    pub log: &'a Log,
    pub by: &'a str,
    pub now: &'a str,
}

/// What applying a request did, whatever its module.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    /// serve's answer.
    pub message: String,
    /// The project it concerns; empty for none.
    pub project: String,
    /// The mags (id, folder) whose cards are rewritten from the database after the commit.
    pub cards: Vec<(String, String)>,
}

impl Applied {
    /// An answer about no project.
    pub fn said(message: String) -> Applied {
        Applied { message, ..Applied::default() }
    }

    /// An answer about this project.
    pub fn about(message: String, project: String) -> Applied {
        Applied { message, project, cards: Vec::new() }
    }
}

/// Apply one request. Returns the message and the project it concerns.
pub fn apply(cfg: &Config, db: &Db, log: &Log, r: &Request, by: &str) -> Result<(String, String)> {
    let now = time::iso_utc(time::now_secs());
    let now = now.as_str();
    // Rolled back on any error, a failed COMMIT included (E1: serve's connection stayed in
    // the transaction and every later request failed until serve restarted).
    let applied = db.transaction(|db| apply_tx(&ApplyCtx { cfg, db, log, by, now }, r))?;
    rewrite_cards(cfg, db, log, &applied.cards);
    Ok((after_commit(&ApplyCtx { cfg, db, log, by, now }, r, applied.message), applied.project))
}

/// The file work of a request, once its transaction has committed (audit 2026-12-19, C3).
/// A failure is logged as an ERROR and added to the answer: the change itself is done.
fn after_commit(cx: &ApplyCtx, r: &Request, msg: String) -> String {
    let done = match r.action.group() {
        Group::Library => crate::library::apply::after(cx, r),
        Group::Logging => crate::cliplog::apply::after(cx, r),
        Group::Project | Group::Encoder | Group::Settings | Group::Keys | Group::Zmag => return msg,
    };
    let module = r.action.module();
    match done {
        Ok(()) => msg,
        Err(e) => {
            cx.log.error(module, &format!("{}: done, but its files were not written: {}", r.action, e.msg()), &[]);
            format!("{msg}; but its files were not written: {}", e.msg())
        }
    }
}

/// A Project manager change: the answer, the project, the mags whose cards are rewritten.
type Done = (String, String, Vec<(String, String)>);

/// The actions of the other modules (Encoder, Logging, Library, Settings); `None` for the
/// Project manager's own.
fn module_apply(cx: &ApplyCtx, r: &Request) -> Option<Result<Applied>> {
    Some(match r.action.group() {
        Group::Encoder => crate::encoder::apply_tx(cx, r),
        Group::Logging => crate::cliplog::apply::apply_tx(cx, r),
        Group::Library => crate::library::apply::apply_tx(cx, r),
        Group::Keys => key_apply(cx.cfg, r).map(Applied::said),
        Group::Zmag => crate::zmag::apply::apply_tx(cx, r),
        Group::Settings => r.settings().and_then(|b| crate::config::roots::save(&cx.cfg.dir, &b.roots)).map(|said| {
            Applied::said(format!("path.conf saved ({}); restart serve to use the new roots", said.join("; ")))
        }),
        Group::Project => return None,
    })
}

fn apply_tx(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    if let Some(applied) = module_apply(cx, r) {
        return applied;
    }
    let ApplyCtx { cfg, db, log, by, now } = *cx;
    project_apply(cfg, db, log, r, by, now).map(|(message, project, cards)| Applied { message, project, cards })
}

/// The Project manager's own actions.
fn project_apply(cfg: &Config, db: &Db, log: &Log, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    match r.action {
        RequestAction::Create => create(db, r, by, now),
        RequestAction::Merge => merge(cfg, db, log, r, by, now),
        RequestAction::Approve => approve(cfg, db, r, by, now),
        RequestAction::Rename => {
            let p = open_project(db, &b.project)?;
            let name = check_name(&b.name)?;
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
            let p = open_project(db, &b.project)?;
            let req = need_fps(&b.requirements)?;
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
            let p = open_project(db, &b.project)?;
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
        RequestAction::Reopen => reopen(db, r, by, now),
        // Encoder actions went to encoder::apply_tx above.
        a => Err(Error::new(format!("unknown action {:?}", a.as_str()))),
    }
}

/// A new real project (frame rate required, the name not used by another real project).
fn create(db: &Db, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    let name = check_name(&b.name)?;
    let req = need_fps(&b.requirements)?;
    real_name_free(db, &name, "")?;
    let id = crate::util::uuid_v4()?;
    store::create(
        db,
        &store::NewProject {
            id: &id,
            name: &name,
            kind: Kind::Real,
            notes: b.notes.trim(),
            requirements: &req,
            seq: store::next_seq(db)?,
            now,
            approved_by: Some(by),
        },
    )?;
    info_log(db, &id, &format!("Real project created by {by} (requires {})", req.display()), now)?;
    Ok((format!("real project {name} created (requires {})", req.display()), id, Vec::new()))
}

/// A temp's mags move to an open real project (320p jobs queued, requirements checked);
/// the temp is closed.
fn merge(cfg: &Config, db: &Db, log: &Log, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    let t = open_project(db, &b.project)?;
    if t.kind != Kind::Temp {
        crate::bail!("{} is a real project; only a temp project is merged", t.label());
    }
    let target = open_project(db, &b.target)?;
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

/// A temp becomes a real project (optionally renamed); its 320p jobs are queued.
fn approve(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    let t = open_project(db, &b.project)?;
    if t.kind != Kind::Temp {
        crate::bail!("{} is already a real project", t.label());
    }
    if t.requirements.fps.is_none() {
        crate::bail!("{} has no frame rate; set its requirements first (a real project needs a frame rate)", t.label());
    }
    let name = if b.name.trim().is_empty() { t.name.clone() } else { check_name(&b.name)? };
    real_name_free(db, &name, &t.id)?;
    store::approve(db, &t.id, &name, now, by)?;
    let mags = mags_of(db, &t.id)?;
    let jobs = queue_jobs(cfg, db, &mags, by, now)?;
    let renamed = if name != t.name { format!(" (renamed from {})", t.name) } else { String::new() };
    info_log(
        db,
        &t.id,
        &format!("Approved as a real project by {by}{renamed}: {} mag(s), {jobs} 320p job(s) queued", mags.len()),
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

/// Reopen a closed project (not a merged temp; a real project's name must be free).
fn reopen(db: &Db, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    let p = store::get(db, &b.project)?;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
