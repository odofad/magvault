//! serve's side of the Project manager: each action in one transaction, with its project
//! log lines, 320p jobs, requirement re-checks and rewritten magcards. The spool pass that
//! reads, checks and answers the requests is `spool.rs`.

use super::action::{Group, RequestAction};
use super::request::Request;
use super::store::{self, Kind, Project, ProjectStatus};
use crate::cardinfo::{self, Requirements};
use crate::catalog;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::log::{Level, Log};
use crate::textfile::check_card_field;
use crate::time;

/// Apply every queued request of the admin's spool, then the producers' (the one spool
/// pass, `spool.rs`), once: a request the database is busy for waits in its spool. serve
/// calls `spool::apply_local` with the requests it holds from pass to pass. Returns how
/// many were answered.
pub fn apply_spool(cfg: &Config, db: &Db, log: &Log) -> usize {
    super::spool::apply_local(cfg, db, log, &mut super::spool::Held::default())
}

/// Why another account may not ask for an admin-only action.
pub(super) fn not_admin(a: RequestAction) -> &'static str {
    match a.group() {
        Group::Settings => NOT_ADMIN_SETTINGS,
        Group::Keys => NOT_ADMIN_KEYS,
        Group::Zmag => crate::zmag::apply::NOT_ADMIN,
        Group::Profiles => crate::profile_edit::NOT_ADMIN,
        Group::Library => crate::library::apply::NOT_ADMIN,
        // Never asked: these are open to any account that may send requests.
        Group::Encoder | Group::Project | Group::Logging | Group::Lists => crate::encoder::NOT_ADMIN,
    }
}

/// Why a Settings change from another account is refused.
pub const NOT_ADMIN_SETTINGS: &str =
    "Settings are the admin's (the account serve runs as); this account cannot change path.conf";

/// A location added to or retired from the list (PLAN.md D37), one from the field answered, a person added or renamed
/// (D39); serve publishes the lists for clients on its next pass.
fn list_apply(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    let b = r.list()?;
    let said = match r.action {
        RequestAction::LocationMerge => return crate::lists::places::merge(cx, &b.name, &b.into),
        RequestAction::LocationConfirm => crate::lists::places::confirm(cx.cfg, &b.name),
        RequestAction::LocationAdd => crate::lists::add_location(cx.cfg, &b.name, cx.by, cx.now),
        RequestAction::LocationRetire => crate::lists::retire_location(cx.cfg, &b.name),
        RequestAction::PersonAdd => crate::lists::people::add_person(cx.cfg, &b.name, cx.by, cx.now),
        RequestAction::PersonRename => crate::lists::people::rename_person(cx.cfg, &b.person, &b.name),
        a => crate::bail!("{a} is not a list request"),
    };
    said.map(Applied::said)
}

/// A key added to or revoked from the managed keys files, or what a reader key may read
/// changed (sshd reads them through `magvault authorized-keys`; nothing edits
/// authorized_keys).
fn key_apply(cfg: &Config, r: &Request) -> Result<String> {
    use crate::keys::{self, reader};
    let b = r.keys()?;
    let (dir, label) = (&cfg.dir, &b.label);
    if r.action.keys().contains(&super::action::Slot::PublicKey) {
        let inbox = cfg.paths.event_folder.as_ref().map(|e| e.join(crate::layout::INBOX).join(label));
        if inbox.is_some_and(|dir| super::askers::is_programs(&dir)) {
            crate::bail!("{label} is a program on this server that asks for mags; choose another label");
        }
    }
    if matches!(r.action, RequestAction::AccessKeep | RequestAction::AccessEnd | RequestAction::ComputerAdd) {
        return access_apply(cfg, r);
    }
    let reads = || b.reads.as_ref().ok_or_else(|| crate::error::Error::new(format!("{} names no folders", r.action)));
    match r.action {
        RequestAction::KeyAdd => {
            let fp = keys::add(dir, label, &b.public_key)?;
            Ok(format!("client key {label} added ({fp})"))
        }
        RequestAction::ReaderKeyAdd => {
            let reads = reads()?;
            let fp = reader::add(dir, label, &b.public_key, reads)?;
            Ok(format!("reader key {label} added ({fp}); it may read {reads}"))
        }
        RequestAction::ReaderKeySet => {
            let reads = reads()?;
            reader::set(dir, label, reads)?;
            Ok(format!("reader key {label} may read {reads}"))
        }
        _ => {
            let kind = if reader::read(dir)?.iter().any(|k| k.label == *label) { "reader" } else { "client" };
            let fp = keys::revoke(dir, label)?;
            Ok(format!("{kind} key {label} revoked ({fp}); it can no longer log in"))
        }
    }
}

/// Who has access (PLAN.md D72). The accounts themselves are the root helper's; this is the
/// record of them, and the keys that log in as them.
fn access_apply(cfg: &Config, r: &Request) -> Result<String> {
    use crate::{access, keys};
    let b = r.keys()?;
    match (r.action, &b.user) {
        (RequestAction::AccessKeep, Some(u)) => {
            access::keep(cfg, u)?;
            Ok(format!("{} has access as {}, and {}", u.name, u.account, access::may(u)))
        }
        (RequestAction::ComputerAdd, _) => {
            let fp = keys::add_of(&cfg.dir, &b.account, &b.label, &b.public_key)?;
            Ok(format!("computer {} of {} let in ({fp})", b.label, b.account))
        }
        _ => {
            let u = access::end(cfg, &b.account)?;
            let gone = keys::revoke_of(&cfg.dir, &b.account)?;
            let computers = crate::util::count(gone, "computer");
            Ok(format!("{} ({}) has no access any more; {computers} can no longer log in", u.name, u.account))
        }
    }
}

/// Why a change of the keys from another account is refused.
pub const NOT_ADMIN_KEYS: &str =
    "the keys are the admin's (the account serve runs as); this account cannot grant or revoke access";

/// An INFO line in a project's log (the Project manager's actions).
fn info_log(db: &Db, project: &str, msg: &str, now: &str) -> Result<()> {
    store::add_log(db, project, None, Level::Info, msg, now)
}

/// Refuse a real-project name that an open real project already uses (any letter case).
fn real_name_free(db: &Db, name: &str, except: &str) -> Result<()> {
    if let Some(p) = store::list(db)?
        .into_iter()
        .find(|p| p.open && p.kind == Kind::Real && p.id != except && super::same_name(&p.name, name))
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
    if super::same_name(n, store::UNASSIGNED_NAME) {
        crate::bail!("\"{}\" is the fixed project for mags not sorted yet; pick another name", store::UNASSIGNED_NAME);
    }
    Ok(n.to_string())
}

/// The new requirements of a project: a frame rate once set can be changed, not dropped.
fn new_requirements(r: &Option<Requirements>, now: &Requirements) -> Result<Requirements> {
    match r.unwrap_or_default() {
        r if r.fps.is_some() || now.fps.is_none() => Ok(r),
        _ => Err(Error::new(format!(
            "a frame rate is required ({}); resolution and GOP are optional",
            crate::cardinfo::fps_choices()
        ))),
    }
}

/// A project with no frame rate yet takes the one of `card`, which `mag` (id, folder) holds;
/// the project's log says so. Photos give none, and Unassigned asks for none.
pub fn take_rate(
    db: &Db,
    project: &str,
    card: &cardinfo::Summary,
    (mag, folder): (&str, &str),
    now: &str,
) -> Result<()> {
    let Some(fps) = card.rate() else { return Ok(()) };
    let Some(p) = store::by_id(db, project)? else { return Ok(()) };
    if p.kind == Kind::Unassigned || p.requirements.fps.is_some() {
        return Ok(());
    }
    store::set_requirements(db, project, &p.requirements.or_rate_of(card), now)?;
    let line = format!("Frame rate set to {fps} fps by Mag {folder}, the first with video");
    store::add_log(db, project, Some(mag), Level::Info, &line, now)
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

/// The jobs [`queue_jobs`] queued, as said after a merge or approve: nothing when none (every
/// mag committed since D5 has its job).
fn jobs_said(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!(", {} queued", crate::util::count(n, "320p job"))
    }
}

/// Assign mags to a real project: queue a 320p job for each mag with clips that has none yet
/// (a mag committed before PLAN.md D5, when temp mags were not encoded).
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

/// What the database knows of a mag's clips; its photos are nobody's requirement (D40).
fn stored_summary(db: &Db, mag: &str) -> Result<cardinfo::Summary> {
    let clips: Vec<(Option<String>, Option<i64>, Option<i64>)> = crate::mag::store::clips_of(db, mag)?
        .into_iter()
        .filter(|c| c.photo.is_none())
        .map(|c| (c.fps, c.width, c.height))
        .collect();
    Ok(cardinfo::summarize_stored(&clips))
}

/// Re-check moved mags against the target's requirements (frame rate and resolution from
/// the stored clips; GOP is not stored); a target with no frame rate yet takes theirs.
/// Mismatches go to the target's project log.
pub fn recheck(db: &Db, log: &Log, target: &Project, mags: &[(String, String)], now: &str) -> Result<usize> {
    for (id, folder) in mags {
        take_rate(db, &target.id, &stored_summary(db, id)?, (id, folder), now)?;
    }
    let target = store::get(db, &target.id)?;
    let mut warned = 0;
    for (id, folder) in mags {
        let check = target.requirements.check(&stored_summary(db, id)?);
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
        let r = crate::cliplog::Lists::load(cfg)
            .and_then(|lists| catalog::load_record(db, &lists, id))
            .and_then(|rec| rec.ok_or_else(|| Error::new("not in the database".into())))
            .and_then(|rec| crate::reconcile::rewrite_from_db(cfg, &cfg.paths.mags.join(folder), &rec));
        if let Err(e) = r {
            log.warn(
                "project",
                &format!("magcard of {folder} not written again ({}); the database has it right", e.msg()),
            );
        }
    }
}

/// What every module's apply gets: the config, the database (inside the request's
/// transaction, or after it for the file work), the log, the account that sent the request,
/// and the time it is applied.
#[derive(Clone, Copy)]
pub struct ApplyCtx<'a> {
    pub cfg: &'a Config,
    pub db: &'a Db,
    pub log: &'a Log,
    pub by: &'a str,
    /// The sender's stable id ([`super::sender::Sender::id`]), for the claims.
    pub id: &'a str,
    pub now: &'a str,
}

/// Who a request comes from: the name kept with what it changes, and the sender's stable id.
#[derive(Debug, Clone, Copy)]
pub struct Who<'a> {
    pub by: &'a str,
    pub id: &'a str,
}

/// serve itself, or a test: its name is its id.
impl<'a> From<&'a str> for Who<'a> {
    fn from(by: &'a str) -> Who<'a> {
        Who { by, id: by }
    }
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
pub fn apply<'a>(cfg: &Config, db: &Db, log: &Log, r: &Request, from: impl Into<Who<'a>>) -> Result<(String, String)> {
    let Who { by, id } = from.into();
    let now = time::iso_utc(time::now_secs());
    let now = now.as_str();
    // Rolled back on any error, a failed COMMIT included (E1: serve's connection stayed in
    // the transaction and every later request failed until serve restarted).
    let applied = db.transaction(|db| apply_tx(&ApplyCtx { cfg, db, log, by, id, now }, r))?;
    rewrite_cards(cfg, db, log, &applied.cards);
    Ok((after_commit(&ApplyCtx { cfg, db, log, by, id, now }, r, applied.message), applied.project))
}

/// The file work of a request, once its transaction has committed.
/// A failure is logged as an ERROR and added to the answer: the change itself is done.
fn after_commit(cx: &ApplyCtx, r: &Request, msg: String) -> String {
    let done = match r.action.group() {
        Group::Library => crate::library::apply::after(cx, r),
        Group::Logging => crate::cliplog::apply::after(cx, r),
        Group::Project
        | Group::Encoder
        | Group::Settings
        | Group::Keys
        | Group::Zmag
        | Group::Profiles
        | Group::Lists => return msg,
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
        Group::Profiles => crate::profile_edit::apply_tx(cx, r),
        Group::Lists => list_apply(cx, r),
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
    let ApplyCtx { cfg, db, log, by, now, .. } = *cx;
    project_apply(cfg, db, log, r, by, now).map(|(message, project, cards)| Applied { message, project, cards })
}

/// Why the Unassigned project is refused (PLAN.md D4).
pub const UNASSIGNED_FIXED: &str = "Unassigned is fixed: it is never renamed, closed, approved or merged";

/// The Project manager's own actions.
fn project_apply(cfg: &Config, db: &Db, log: &Log, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    if b.project == store::UNASSIGNED_ID {
        crate::bail!("{UNASSIGNED_FIXED}");
    }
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
            let req = new_requirements(&b.requirements, &p.requirements)?;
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
                    "{} holds {mags}; a temp with mags is merged or approved, not closed",
                    p.label(),
                    mags = crate::util::count(p.mags, "mag")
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

/// A new real project (the name not used by another real project). With no frame rate it
/// takes the one of its first card with video.
fn create(db: &Db, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    let name = check_name(&b.name)?;
    let req = b.requirements.unwrap_or_default();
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
            order: store::next_order(db)?,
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
    crate::mag::store::move_project(db, &t.id, &target.id, now, by)?;
    let jobs = jobs_said(queue_jobs(cfg, db, &mags, by, now)?);
    let warned = recheck(db, log, &target, &mags, now)?;
    store::close_merged(db, &t.id, &target.id, now, by)?;
    let n = mags.len();
    info_log(
        db,
        &t.id,
        &format!("Merged into {} [{}] by {by}: {mags}", target.name, target.id, mags = crate::util::count(n, "mag")),
        now,
    )?;
    info_log(
        db,
        &target.id,
        &format!("Temp {} [{}] merged in by {by}: {mags}{jobs}", t.name, t.id, mags = crate::util::count(n, "mag")),
        now,
    )?;
    let warn = if warned > 0 {
        format!("; not as the project asks: {mags} (project log)", mags = crate::util::count(warned, "mag"))
    } else {
        String::new()
    };
    Ok((
        format!("{} merged into {}: {mags}{jobs}{warn}", t.label(), target.name, mags = crate::util::count(n, "mag")),
        target.id,
        mags,
    ))
}

/// A temp becomes a real project (optionally renamed). Its mags have their 320p jobs from
/// their commit (PLAN.md D5); a mag committed before D5 gets its job here.
fn approve(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<Done> {
    let b = r.project_body()?;
    let t = open_project(db, &b.project)?;
    if t.kind != Kind::Temp {
        crate::bail!("{} is already a real project", t.label());
    }
    let name = if b.name.trim().is_empty() { t.name.clone() } else { check_name(&b.name)? };
    real_name_free(db, &name, &t.id)?;
    store::approve(db, &t.id, &name, now, by)?;
    let mags = mags_of(db, &t.id)?;
    let jobs = jobs_said(queue_jobs(cfg, db, &mags, by, now)?);
    let renamed = if name != t.name { format!(" (renamed from {})", t.name) } else { String::new() };
    info_log(
        db,
        &t.id,
        &format!(
            "Approved as a real project by {by}{renamed}: {mags}{jobs}",
            mags = crate::util::count(mags.len(), "mag")
        ),
        now,
    )?;
    Ok((
        format!(
            "{} approved as real project {name}{renamed}: {mags}{jobs}",
            t.label(),
            mags = crate::util::count(mags.len(), "mag")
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
    use crate::testkit;

    #[test]
    fn a_merged_temp_keeps_its_target_and_is_not_reopened() {
        let s = testkit::server("apply-merge");
        let (t, r) = ("cce28b9f-0000-4000-8000-0000000000d1", "cce28b9f-0000-4000-8000-0000000000d2");
        testkit::project(&s.db, t, "Night", Kind::Temp, Some(25));
        testkit::project(&s.db, r, "Field", Kind::Real, Some(25));
        apply(&s.cfg, &s.db, &s.log, &Request::merge(t, r).unwrap(), "anna").unwrap();
        assert_eq!(store::merged_into(&s.db, t).unwrap().as_deref(), Some(r), "D48: kept in its own column");
        let err =
            apply(&s.cfg, &s.db, &s.log, &Request::on_project(RequestAction::Reopen, t).unwrap(), "anna").unwrap_err();
        assert!(err.msg().contains("a merged temp is not reopened"), "{}", err.msg());
    }

    #[test]
    fn a_project_without_a_frame_rate_takes_it_from_the_first_mag_with_video() {
        let s = testkit::server("apply-rate");
        let id = |n: u8| format!("cce28b9f-0000-4000-8000-0000000000e{n}");
        let (temp, real) = (id(1), id(2));
        testkit::project(&s.db, &temp, "Night", Kind::Temp, None);
        let run = |r: Request| apply(&s.cfg, &s.db, &s.log, &r, "anna");
        let rate = |p: &str| store::get(&s.db, p).unwrap().requirements.fps;
        // Made and approved with none; Unassigned never gets one.
        let none = Requirements::default();
        run(Request::create("Stills", Some(none), "").unwrap()).unwrap();
        testkit::project(&s.db, &real, "Field", Kind::Real, None);
        testkit::mag(&s.db, &id(3), &temp, &[("DCIM/100/DSC1.JPG", b"photo")]);
        let video = cardinfo::summarize_stored(&[(Some("50".into()), None, None)]);
        take_rate(&s.db, store::UNASSIGNED_ID, &video, (&id(3), "F"), "t").unwrap();
        assert_eq!(rate(store::UNASSIGNED_ID), None);
        // Photos merged in give none, a mag with video does, and the log says which.
        run(Request::merge(&temp, &real).unwrap()).unwrap();
        assert_eq!(rate(&real), None);
        testkit::mag(&s.db, &id(4), &real, &[("CLIP/C1.MP4", b"video")]);
        let mags = mags_of(&s.db, &real).unwrap();
        let target = store::get(&s.db, &real).unwrap();
        assert_eq!(recheck(&s.db, &s.log, &target, &mags, "t").unwrap(), 0);
        assert_eq!(rate(&real), Some(25));
        let log = store::all_log_lines(&s.db, &real).unwrap();
        assert!(format!("{log:?}").contains("Frame rate set to 25 fps by Mag "), "{log:?}");
        // The next one at another rate changes nothing, and a set rate is not dropped.
        take_rate(&s.db, &real, &video, (&id(4), "F"), "t").unwrap();
        assert_eq!(rate(&real), Some(25));
        let e = run(Request::requirements(&real, Requirements::parse("res=SD")).unwrap()).unwrap_err();
        assert!(e.msg().starts_with("a frame rate is required"), "{}", e.msg());
    }

    #[test]
    fn unassigned_is_never_changed_and_its_name_is_not_taken() {
        // PLAN.md D4.
        let s = testkit::server("apply-unassigned");
        let u = store::UNASSIGNED_ID;
        for r in [
            Request::named(RequestAction::Rename, u, "Sorted").unwrap(),
            Request::on_project(RequestAction::Close, u).unwrap(),
            Request::named(RequestAction::Approve, u, "").unwrap(),
        ] {
            assert_eq!(apply(&s.cfg, &s.db, &s.log, &r, "anna").unwrap_err().msg(), UNASSIGNED_FIXED, "{}", r.action);
        }
        let req = Some(crate::cardinfo::Requirements::parse("fps=25"));
        let e = apply(&s.cfg, &s.db, &s.log, &Request::create("unassigned", req, "").unwrap(), "anna").unwrap_err();
        assert!(e.msg().contains("is the fixed project for mags not sorted yet"), "{}", e.msg());
    }
}
