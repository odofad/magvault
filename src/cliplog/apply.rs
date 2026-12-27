//! serve's side of the Logging module: the Logging requests applied in serve's transaction
//! (PLAN.md "Logging module", "Logging on the mag card"). The database is the authority; the
//! mag card is rewritten from it, keeping the previous card as the single backup.

use super::values::Field;
use super::{check_text, ClipLog, Lists, MagLogging, Note, Value};
use crate::catalog;
use crate::claims::{self, Holder, Taken, Whose};
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mag::store;
use crate::projects::{Applied, ApplyCtx, LogBody, Request, RequestAction};
use crate::time;
use std::collections::BTreeSet;

/// Apply a Logging request: (serve's answer, the project it concerns).
///
/// # Errors
/// What makes serve refuse it: no such clip or mag, a value on no list, a mark that does not
/// fit, a card that cannot be written; or a database error.
pub fn apply_tx(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    apply(cx, r).map(|(message, project)| Applied::about(message, project))
}

fn apply(cx: &ApplyCtx, r: &Request) -> Result<(String, String)> {
    let ApplyCtx { cfg, db, by, now, .. } = *cx;
    let b = r.logging()?;
    match r.action {
        RequestAction::LogItems => save(cx, b, &Lists::load(cfg)?),
        RequestAction::NoteAdd => note(db, b, by, now),
        RequestAction::ProxyFault => proxy_fault(cx, b),
        RequestAction::LogImport => import(cx, b),
        RequestAction::LogMag => operator(cx, b, &Lists::load(cfg)?),
        RequestAction::LogCard => {
            let m = mag(db, &b.mag)?;
            write_card(cfg, db, &m)?;
            Ok((format!("the logging of {} is on its mag card", m.folder), m.project_id))
        }
        RequestAction::LogComplete => {
            let m = mag(db, &b.mag)?;
            complete(cfg, db, &m, by, now)?;
            Ok((format!("logging of {} marked complete", m.folder), m.project_id))
        }
        RequestAction::LogReopen => {
            let m = mag(db, &b.mag)?;
            store::mark_logging(db, &m.id, MagLogging::Open, now)?;
            Ok((format!("logging of {} marked open again", m.folder), m.project_id))
        }
        RequestAction::LogRelease => {
            let m = mag(db, &b.mag)?;
            let now = claims::folder(cfg).map(|d| claims::current(&d, time::now_secs())).unwrap_or_default();
            match now.iter().find(|c| c.mag == m.folder) {
                Some(c) if c.holder.id != cx.id => crate::bail!("{} is {}", m.folder, c.said()),
                Some(_) => Ok((format!("{} is free for another logger", m.folder), m.project_id)),
                None => Ok((format!("nobody is logging {}", m.folder), m.project_id)),
            }
        }
        other => crate::bail!("{other} is not a Logging request"),
    }
}

/// The file work of a Logging request, run by serve once its transaction has committed: the
/// card of a mag that got a note or another operator. A failed COMMIT never leaves the card
/// changed. The screen asks for the card of saved clips when the logger leaves them
/// (`log-card`), which writes the card and nothing else, so that stays in the request itself.
///
/// # Errors
/// The card cannot be written: serve logs it and says so; `magvault reconcile` repairs it.
pub fn after(cx: &ApplyCtx, r: &Request) -> Result<()> {
    let whose = match r.action {
        RequestAction::NoteAdd | RequestAction::LogMag => {
            return write_card(cx.cfg, cx.db, &mag_of(cx.db, r.logging()?)?)
        }
        RequestAction::LogImport => {
            let m = mag_of(cx.db, r.logging()?)?;
            crate::imports::apply::after(cx.cfg, r.logging()?, &m)?;
            return write_card(cx.cfg, cx.db, &m);
        }
        RequestAction::LogRelease => Whose::Id(cx.id),
        RequestAction::LogComplete => Whose::Any,
        _ => return Ok(()),
    };
    let Some(dir) = claims::folder(cx.cfg) else { return Ok(()) };
    claims::end(&dir, &mag(cx.db, &r.logging()?.mag)?.folder, whose, time::now_secs()).map(drop)
}

/// Only the logger a mag is reserved for changes its logging (D41). A free mag is claimed with
/// the first value; the claim is made last, when everything else about the request was right.
fn claim(cx: &ApplyCtx, m: &store::Mag) -> Result<()> {
    let Some(dir) = claims::folder(cx.cfg) else { return Ok(()) };
    let hours = crate::config::claim_hours(&cx.cfg.dir)?;
    match claims::take(&dir, &m.folder, &Holder::sender(cx.id, cx.by), hours, time::now_secs())? {
        Taken::Yes(_) => Ok(()),
        Taken::Held(c) => crate::bail!("the mag is {}; a note can be added all the same ({})", c.said(), m.folder),
    }
}

fn mag(db: &Db, id: &str) -> Result<store::Mag> {
    store::get(db, id)?.ok_or_else(|| Error::new(format!("no mag {id}")))
}

fn place(db: &Db, clip: &str) -> Result<store::ClipPlace> {
    store::clip_place(db, clip)?.ok_or_else(|| Error::new(format!("no clip {clip}")))
}

/// The mag a request is about: the one it names, or its first clip's.
fn mag_of(db: &Db, b: &LogBody) -> Result<store::Mag> {
    match b.items.first() {
        Some(clip) => mag(db, &place(db, clip)?.mag),
        None => mag(db, &b.mag),
    }
}

/// Store the values a request names on its clips, all or none; their other fields stay.
fn save(cx: &ApplyCtx, b: &LogBody, lists: &Lists) -> Result<(String, String)> {
    let ApplyCtx { db, by, now, .. } = *cx;
    let m = mag_of(db, b)?;
    let values: Vec<Value> =
        b.values.iter().map(|v| lists.check(v.clone()).map_err(Error::new)).collect::<Result<_>>()?;
    let signed_off = store::log_mags(db)?.iter().any(|l| l.id == m.id && l.complete);
    let mut changed: BTreeSet<&str> = BTreeSet::new();
    let mut rel = String::new();
    for clip in &b.items {
        let at = place(db, clip)?;
        if at.mag != m.id {
            crate::bail!("the clips are not all of one mag");
        }
        if let Some(why) = values.iter().find_map(|v| at.kind.takes(v).err()) {
            crate::bail!("{}: {why}", at.rel);
        }
        changed.extend(store::save_values(db, clip, &values, by, now)?.into_iter().map(Field::as_str));
        let log = store::clip_log(db, clip)?.unwrap_or_default();
        if let (true, Some(missing)) = (signed_off, log.missing()) {
            crate::bail!(
                "the logging of {} is complete: {} would need {missing}; open it again first",
                m.folder,
                at.rel
            );
        }
        rel = at.rel;
    }
    if !changed.is_empty() {
        store::logging_edited(db, &m.id)?;
    }
    claim(cx, &m)?;
    let who = if b.items.len() == 1 { rel } else { format!("{} clips", b.items.len()) };
    let names: Vec<&str> = Field::ALL.iter().map(|f| f.as_str()).filter(|f| changed.contains(f)).collect();
    let what = if names.is_empty() { "no change".to_string() } else { format!("saved {}", names.join(", ")) };
    Ok((format!("{who} in {}: {what}", m.folder), m.project_id))
}

/// What an outside tool offers for a mag, taken for the clips a person kept (D31).
fn import(cx: &ApplyCtx, b: &LogBody) -> Result<(String, String)> {
    let m = mag(cx.db, &b.mag)?;
    let (values, clips) = crate::imports::apply::apply(cx.cfg, cx.db, b, &m, (cx.by, cx.now))?;
    if values > 0 {
        store::logging_edited(cx.db, &m.id)?;
    }
    claim(cx, &m)?;
    let source = b.import.as_ref().map(|i| i.source.clone()).unwrap_or_default();
    Ok((
        format!(
            "import {source}: {values_n} added to {clips_n} of {}",
            m.folder,
            values_n = crate::util::count(values, "value"),
            clips_n = crate::util::count(clips, "clip")
        ),
        m.project_id,
    ))
}

/// A client fetched a proxy twice and it does not play: said to the admin, who can have it
/// encoded again (D56).
fn proxy_fault(cx: &ApplyCtx, b: &LogBody) -> Result<(String, String)> {
    let m = mag_of(cx.db, b)?;
    let clip = b.items.first().map(|c| place(cx.db, c)).transpose()?.map(|p| p.rel).unwrap_or_default();
    let what = format!("the proxy of {clip} in {} does not play: {}", m.folder, b.text);
    let place = [("mag", m.folder.clone()), ("mag_id", m.id.clone()), ("clip", clip.clone())];
    crate::events::problem(cx.db, cx.log, crate::events::Problem::ProxyBroken, &what, &place);
    cx.log.warn("logging", &format!("{what} (reported by {})", cx.by));
    Ok((format!("the proxy of {clip} is reported to the admin"), m.project_id))
}

/// Add a note to a clip or a mag. A complete mag takes one too.
fn note(db: &Db, b: &LogBody, by: &str, now: &str) -> Result<(String, String)> {
    check_text("note", &b.text).map_err(Error::new)?;
    let m = mag_of(db, b)?;
    let clip = b.items.first();
    let on = clip.map(|c| place(db, c)).transpose()?.map(|p| format!("{} in ", p.rel)).unwrap_or_default();
    let n = Note { at: now.into(), by: by.into(), text: b.text.clone() };
    store::add_note(db, &m.id, clip.map(String::as_str), &n)?;
    Ok((format!("note added to {on}{}", m.folder), m.project_id))
}

/// The mag's camera operator, as a logger corrects it.
fn operator(cx: &ApplyCtx, b: &LogBody, lists: &Lists) -> Result<(String, String)> {
    let ApplyCtx { db, now, .. } = *cx;
    let m = mag(db, &b.mag)?;
    let name = match (b.operator.as_str(), lists.person(&b.operator)) {
        ("", _) => "none",
        (_, Some(name)) => name,
        (id, None) => crate::bail!("no person with the id {id} on the people list"),
    };
    if m.facts.camera_operator != b.operator {
        store::set_operator(db, &m.id, &b.operator, now)?;
        store::logging_edited(db, &m.id)?;
    }
    claim(cx, &m)?;
    Ok((format!("camera operator of {}: {name}", m.folder), m.project_id))
}

/// Mark a mag's logging complete: only when every clip is logged (D39).
fn complete(cfg: &Config, db: &Db, m: &store::Mag, by: &str, now: &str) -> Result<()> {
    let open = store::mag_logs(db, &m.id)?.iter().filter(|(_, l): &&(_, ClipLog)| !l.is_logged()).count();
    if open > 0 {
        crate::bail!("{} still has {clips} to log", m.folder, clips = crate::util::count(open, "clip"));
    }
    store::mark_logging(db, &m.id, MagLogging::Complete, now)?;
    // For outside scripts, committed with the sign-off (PLAN.md D29).
    let f = [
        ("mag", m.folder.clone()),
        ("mag_id", m.id.clone()),
        ("mag_path", cfg.paths.mags.join(&m.folder).display().to_string()),
        ("by", by.to_string()),
    ];
    crate::events::record(db, crate::events::Event::MagLogged, &f)
}

/// Rewrite the mag's card from the database; the card it replaces becomes the backup.
fn write_card(cfg: &Config, db: &Db, m: &store::Mag) -> Result<()> {
    let rec =
        catalog::load_record(db, &Lists::load(cfg)?, &m.id)?.ok_or_else(|| Error::new(format!("no mag {}", m.id)))?;
    crate::reconcile::rewrite_from_db(cfg, &cfg.paths.mags.join(&m.folder), &rec)
        .map_err(|e| Error::with(e.kind(), format!("the mag card of {} cannot be written: {}", m.folder, e.msg())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipType, Size};
    use crate::magcard::MagCard;
    use crate::projects::Kind;
    use crate::testkit::animal;
    use crate::testkit::{self, Server};
    use std::path::{Path, PathBuf};

    /// As serve applies it: the transaction, then [`after`].
    fn run(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
        let log = crate::log::Log::new(&cfg.paths.logs);
        let out = db.transaction(|db| apply(&ApplyCtx { cfg, db, log: &log, by, id: by, now }, r))?;
        after(&ApplyCtx { cfg, db, log: &log, by, id: by, now }, r)?;
        Ok(out)
    }

    const P: &str = "cce28b9f-0000-4000-8000-0000000000d1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000d2";

    /// A mag on disk with two clips: (install, mag folder, clip ids by path).
    fn install(name: &str) -> (Server, PathBuf, Vec<String>) {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C1.XML", b"<x/>")]);
        let clips = store::clips_of(&s.db, M).unwrap().into_iter().map(|c| c.id).collect();
        (s, dir, clips)
    }

    fn req(action: RequestAction) -> Request {
        let mut r = Request::new(action).unwrap();
        r.logging_mut().mag = M.into();
        r
    }

    fn send(s: &Server, r: &Request) -> Result<(String, String)> {
        run(&s.cfg, &s.db, r, "op", "2026-12-08T10:00:00Z")
    }

    fn log(s: &Server, clips: &[String], values: Vec<Value>) -> Result<(String, String)> {
        send(s, &Request::log_items(clips.to_vec(), values).unwrap())
    }

    /// What makes a B-roll clip logged.
    fn broll() -> Vec<Value> {
        vec![Value::Type(Some(ClipType::BRoll)), Value::Size(Some(Size::Wide))]
    }

    fn card(dir: &Path) -> MagCard {
        MagCard::parse(&std::fs::read_to_string(dir.join(crate::magcard::FILE_NAME)).unwrap()).unwrap()
    }

    #[test]
    fn values_are_saved_on_all_the_clips_and_the_answer_says_what_changed() {
        let (s, _, clips) = install("log-apply-clip");
        let (msg, project) = log(&s, &clips, broll()).unwrap();
        assert_eq!(project, P);
        assert!(msg.starts_with("2 clips in ") && msg.ends_with("saved type, size"), "{msg}");
        let more = [broll(), vec![Value::Rating(Some(4))]].concat();
        let (msg, _) = log(&s, &clips[..1], more.clone()).unwrap();
        assert!(msg.starts_with("A/C1.MP4 in ") && msg.ends_with("saved rating"), "{msg}");
        assert!(log(&s, &clips[..1], more).unwrap().0.ends_with("no change"));
        let saved = |i: usize| store::clip_log(&s.db, &clips[i]).unwrap().unwrap();
        assert_eq!((saved(0).rating, saved(1).rating, saved(1).size), (Some(4), None, Some(Size::Wide)));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_value_on_no_list_or_a_clip_that_is_gone_saves_nothing() {
        let (s, _, clips) = install("log-apply-refused");
        let gone = "cce28b9f-0000-4000-8000-0000000000ff".to_string();
        let e = log(&s, &[clips[0].clone(), gone.clone()], broll()).unwrap_err();
        assert!(e.msg().contains("no clip"), "{}", e.msg());
        for v in [Value::People(vec![gone.clone()]), Value::Animals(vec![gone]), Value::Location("Nowhere".into())] {
            assert!(log(&s, &clips[..1], [broll(), vec![v]].concat()).is_err());
        }
        assert_eq!(store::clip_log(&s.db, &clips[0]).unwrap(), Some(ClipLog::default()), "all or none");
        let lion = animal(&Lists::load(&s.cfg).unwrap(), "Lion");
        log(&s, &clips[..1], vec![Value::Animals(vec![lion])]).unwrap();
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_proxy_that_does_not_play_is_a_problem_event_and_changes_nothing() {
        let (s, _, clips) = install("log-apply-fault");
        let (said, _) = send(&s, &Request::proxy_fault(&clips[0], "frame 90: no more frames").unwrap()).unwrap();
        assert_eq!(said, "the proxy of A/C1.MP4 is reported to the admin");
        let rows = s.db.query("SELECT event, body FROM event_outbox", &[]).unwrap();
        let (event, body) = (rows[0][0].s(), rows[0][1].s());
        assert!(event == "problem" && body.contains("kind: proxy-broken\n"), "{body}");
        assert!(body.contains("clip: A/C1.MP4\n") && body.contains("frame 90: no more frames"), "{body}");
        assert!(testkit::log_text(&s.cfg.paths.logs).contains("does not play: frame 90"));
        let gone = "cce28b9f-0000-4000-8000-0000000000ff";
        assert!(send(&s, &Request::proxy_fault(gone, "x").unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_mag_is_reserved_for_its_logger_until_it_is_let_go_or_complete() {
        let (s, _, clips) = install("log-apply-claim");
        let as_ = |who: &str, r: &Request| run(&s.cfg, &s.db, r, who, "2026-12-08T10:00:00Z");
        let value = |v| Request::log_items(clips.clone(), vec![v]).unwrap();
        // A refused request claims nothing.
        as_("key:dit-a", &value(Value::Location("Nowhere".into()))).unwrap_err();
        for v in broll() {
            as_("key:dit-b", &value(v)).unwrap();
        }
        let e = as_("key:dit-a", &value(Value::Rating(Some(1)))).unwrap_err();
        assert!(e.msg().contains("is being logged by dit-b, until "), "{}", e.msg());
        let mut op = req(RequestAction::LogMag);
        op.logging_mut().operator.clear();
        assert!(as_("key:dit-a", &op).is_err() && as_("key:dit-b", &op).is_ok());
        assert_eq!(store::clip_log(&s.db, &clips[0]).unwrap().unwrap().rating, None);
        as_("key:dit-a", &Request::note_on_mag(M, "wind").unwrap()).unwrap();
        // Let go by its logger only; then the next one has it, until the mag is complete.
        let go = req(RequestAction::LogRelease);
        assert!(as_("key:dit-a", &go).unwrap_err().msg().contains("being logged by dit-b"));
        assert!(as_("key:dit-b", &go).unwrap().0.ends_with("is free for another logger"));
        assert!(as_("key:dit-b", &go).unwrap().0.starts_with("nobody is logging "));
        as_("key:dit-a", &value(Value::Rating(Some(1)))).unwrap();
        as_("anna", &req(RequestAction::LogComplete)).unwrap();
        as_("key:dit-b", &value(Value::Rating(Some(2)))).unwrap();
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_card_gets_the_logging_and_keeps_one_backup() {
        let (s, dir, clips) = install("log-apply-card");
        log(&s, &clips[1..], broll()).unwrap();
        assert!(card(&dir).logging.is_empty(), "written when the logger leaves the clip");
        send(&s, &req(RequestAction::LogCard)).unwrap();
        let rows = card(&dir).logging;
        assert_eq!((rows.len(), rows[0].rel.as_str(), rows[0].name.as_str()), (1, "A/C2.MP4", "Broll_Wide_002"));
        assert_eq!((rows[0].kind.as_str(), rows[0].slow_motion.as_str()), ("b-roll", "no"));
        let backups = std::fs::read_dir(dir.join(crate::reconcile::BACKUP_DIR))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".backup"))
            .count();
        assert_eq!(backups, 1, "the card before it");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn notes_and_the_operator_are_on_the_card_at_once() {
        let (s, dir, clips) = install("log-apply-notes");
        let (msg, _) = send(&s, &Request::note_on_clip(&clips[0], "who is this ranger?").unwrap()).unwrap();
        assert!(msg.starts_with("note added to A/C1.MP4 in "), "{msg}");
        send(&s, &Request::note_on_mag(M, "wind all day").unwrap()).unwrap();
        let notes: Vec<_> = card(&dir).notes.into_iter().map(|n| (n.rel, n.by, n.text)).collect();
        let note = |rel: &str, text: &str| (rel.to_string(), "op".to_string(), text.to_string());
        assert_eq!(notes, [note("A/C1.MP4", "who is this ranger?"), note("", "wind all day")]);
        crate::lists::people::add_person(&s.cfg, "John Smith", "op", "t").unwrap();
        let john = crate::lists::people(&s.cfg).unwrap()[0].id.clone();
        send(&s, &Request::log_mag(M, &john).unwrap()).unwrap();
        assert_eq!(card(&dir).get("camera_operator"), Some(john.as_str()));
        send(&s, &Request::log_mag(M, "").unwrap()).unwrap();
        assert_eq!(card(&dir).get("camera_operator"), Some(""));
        assert!(send(&s, &Request::log_mag(M, P).unwrap()).unwrap_err().msg().contains("on the people list"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_complete_sign_off_is_an_event_file_for_outside_scripts() {
        let (s, dir, clips) = install("log-apply-event");
        log(&s, &clips, broll()).unwrap();
        run(&s.cfg, &s.db, &req(RequestAction::LogComplete), "op", "t").unwrap();
        run(&s.cfg, &s.db, &req(RequestAction::LogReopen), "op", "t").unwrap();
        let mut cfg = s.cfg.clone();
        let log = crate::log::Log::new(&cfg.paths.logs);
        let mut publisher = crate::events::Publisher::default();
        // No events folder: the recorded event is dropped, nothing is written.
        cfg.paths.events = None;
        assert_eq!(publisher.publish(&cfg, &s.db, &log), 0);
        assert!(s.db.query("SELECT seq FROM event_outbox", &[]).unwrap().is_empty());
        run(&s.cfg, &s.db, &req(RequestAction::LogComplete), "op", "t").unwrap();
        let events = s.root.join("events");
        std::fs::create_dir_all(&events).unwrap();
        cfg.paths.events = Some(events.clone());
        assert_eq!(publisher.publish(&cfg, &s.db, &log), 1, "reopening is no event");
        assert!(s.db.query("SELECT seq FROM event_outbox", &[]).unwrap().is_empty());
        let file = std::fs::read_dir(&events).unwrap().flatten().next().unwrap().path();
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with("-mag-logged.txt"), "{name}");
        let f: std::collections::BTreeMap<String, String> =
            crate::events::parse(&std::fs::read_to_string(&file).unwrap()).unwrap().into_iter().collect();
        assert_eq!(f["event"], "mag-logged");
        assert_eq!(f["mag_path"], dir.display().to_string());
        assert_eq!(f["by"], "op");
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o640);
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_mag_is_marked_complete_and_opened_again() {
        let (s, _, clips) = install("log-apply-complete");
        log(&s, &clips[..1], broll()).unwrap();
        let e = send(&s, &req(RequestAction::LogComplete)).unwrap_err();
        assert!(e.msg().ends_with(" still has 1 clip to log"), "{}", e.msg());
        log(&s, &clips, broll()).unwrap();
        let (msg, _) = run(&s.cfg, &s.db, &req(RequestAction::LogComplete), "op", "t").unwrap();
        assert!(msg.ends_with("marked complete"), "{msg}");
        let state = || store::log_mags(&s.db).unwrap().first().map(|m| (m.complete, m.edited)).unwrap();
        assert_eq!(state(), (true, false));
        // Nothing changed, or a note: still as it was signed off.
        log(&s, &clips[..1], broll()).unwrap();
        send(&s, &req(RequestAction::LogMag)).unwrap();
        send(&s, &Request::note_on_clip(&clips[0], "wind").unwrap()).unwrap();
        assert_eq!(state(), (true, false));
        // A signed-off mag takes corrections, but not one that leaves a clip unlogged.
        // It then says that it was edited after, until it is signed off again.
        log(&s, &clips[..1], vec![Value::Rating(Some(5))]).unwrap();
        assert_eq!(state(), (true, true));
        send(&s, &req(RequestAction::LogComplete)).unwrap();
        assert_eq!(state(), (true, false));
        crate::lists::people::add_person(&s.cfg, "John Smith", "op", "t").unwrap();
        let john = crate::lists::people(&s.cfg).unwrap()[0].id.clone();
        send(&s, &Request::log_mag(M, &john).unwrap()).unwrap();
        assert_eq!(state(), (true, true), "another camera operator is a change too");
        let e = log(&s, &clips[..1], vec![Value::Size(None)]).unwrap_err();
        assert!(e.msg().contains("would need a shot size; open it again first"), "{}", e.msg());
        run(&s.cfg, &s.db, &req(RequestAction::LogReopen), "op", "t").unwrap();
        assert_eq!(state(), (false, false));
        let mut other = req(RequestAction::LogComplete);
        other.logging_mut().mag = "cce28b9f-0000-4000-8000-0000000000ee".into();
        assert!(run(&s.cfg, &s.db, &other, "op", "t").unwrap_err().msg().contains("no mag"));
        let close = Request::on_project(RequestAction::Close, P).unwrap();
        let e = run(&s.cfg, &s.db, &close, "op", "t").unwrap_err();
        assert_eq!(e.msg(), "close is not a Logging request");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
