//! The Logging module through serve's spool (PLAN.md "Logging module"): a clip's autosave,
//! the mag card write and "logging complete", as the server TUI sends them.

#![allow(clippy::unwrap_used)]

mod common;
use common::*;
use magvault::cliplog::{ClipLog, ClipType, Movement, Size, Value};
use magvault::mag::store as mags;
use magvault::magcard::{self, MagCard};
use magvault::projects::Kind;
use magvault::projects::{self, Request, RequestAction as A};

const M: u32 = 30;

/// A real project with one mag of two clips on disk: (install, the mag's id and folder dir).
fn install(name: &str) -> (Server, String, std::path::PathBuf) {
    let s = server(name);
    project(&s, &uuid(1), "Night", Kind::Real, Some(25));
    let dir = mag(&s, &uuid(M), &uuid(1), &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C1.XML", b"<x/>")]);
    (s, uuid(M), dir)
}

/// What a B-roll clip gets, and what it then holds.
fn values() -> Vec<Value> {
    vec![
        Value::Type(Some(ClipType::BRoll)),
        Value::Size(Some(Size::Wide)),
        Value::Movements(vec![Movement::Pan]),
        Value::Description("Sun setting behind the stage".into()),
        Value::Rating(Some(4)),
    ]
}

fn logged() -> ClipLog {
    let mut log = ClipLog::default();
    values().into_iter().for_each(|v| log.set(v));
    log
}

#[test]
fn an_autosave_then_the_card_write_land_in_the_database_and_on_the_mag_card() {
    let (s, mag_id, dir) = install("log-spool");
    let clip = clip_id(&mag_id, 0);
    let both = vec![clip.clone(), clip_id(&mag_id, 1)];
    let save = Request::log_items(both, values()).unwrap();
    let card = request(A::LogCard, |r| r.logging_mut().mag = mag_id.clone());
    let complete = request(A::LogComplete, |r| r.logging_mut().mag = mag_id.clone());
    for (r, seq) in [(&save, 1), (&card, 2), (&complete, 3)] {
        let mut r = r.clone();
        r.seq = Some(seq);
        queue(&s, &r);
    }
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 3);
    for r in [&save, &card, &complete] {
        let o = projects::result(&s.cfg, &r.id).unwrap();
        assert!(o.ok(), "{:?}: {}", r.action, o.message);
    }
    assert_eq!(mags::clip_log(&s.db, &clip).unwrap(), Some(logged()));
    let on_card = MagCard::parse(&std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap()).unwrap();
    let rows: Vec<_> = on_card.logging.iter().map(|r| (r.rel.as_str(), r.name.as_str())).collect();
    assert_eq!(rows, [("A/C1.MP4", "Broll_Wide_001"), ("A/C2.MP4", "Broll_Wide_002")]);
    assert!(mags::log_mags(&s.db).unwrap()[0].complete);
    // The autosave is a debug line (one per value set); the card and the mark are logged.
    assert!(
        log_lines(&s, "INFO", "logging").iter().any(|l| l.contains("log-card by ")),
        "{:?}",
        log_text(&s.cfg.paths.logs)
    );
    assert!(log_lines(&s, "INFO", "logging").iter().any(|l| l.contains("marked complete")));
    assert!(!log_lines(&s, "INFO", "logging").iter().any(|l| l.contains("log-items")));
}

#[test]
fn what_serve_cannot_store_is_refused_and_logged() {
    let (s, mag_id, _) = install("log-refused");
    let nobody = vec![Value::People(vec![uuid(99)])];
    let bad = Request::log_items(vec![clip_id(&mag_id, 0)], nobody).unwrap();
    queue(&s, &bad);
    let complete = request(A::LogComplete, |r| r.logging_mut().mag = mag_id.clone());
    queue(&s, &complete);
    projects::apply_spool(&s.cfg, &s.db, &s.log);
    let o = projects::result(&s.cfg, &bad.id).unwrap();
    assert!(!o.ok() && o.message.contains("on the people list"), "{}", o.message);
    let o = projects::result(&s.cfg, &complete.id).unwrap();
    assert!(!o.ok() && o.message.contains("not logged yet"), "{}", o.message);
    assert!(log_lines(&s, "WARN", "logging").iter().any(|l| l.contains("log-complete by ")));
    assert_eq!(mags::clip_log(&s.db, &clip_id(&mag_id, 0)).unwrap(), Some(ClipLog::default()));
}
