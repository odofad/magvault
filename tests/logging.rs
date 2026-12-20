//! The Logging module through serve's spool (PLAN.md "Logging module"): a clip's autosave,
//! the mag card write, "logging complete" and revert, as the server TUI sends them.

#![allow(clippy::unwrap_used)]

mod common;
use common::*;
use magvault::cliplog::{ClipLog, ShotType};
use magvault::mag::store as mags;
use magvault::magcard::{self, MagCard};
use magvault::projects::Kind;
use magvault::projects::{self, RequestAction as A};

const M: u32 = 30;

/// A real project with one mag of two clips on disk: (install, the mag's id and folder dir).
fn install(name: &str) -> (Server, String, std::path::PathBuf) {
    let s = server(name);
    project(&s, &uuid(1), "Night", Kind::Real, Some(25));
    let dir = mag(&s, &uuid(M), &uuid(1), &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C1.XML", b"<x/>")]);
    (s, uuid(M), dir)
}

fn logged() -> ClipLog {
    ClipLog {
        description: "Sun setting behind the stage".into(),
        rating: Some(4),
        slow_motion: true,
        shot_type: Some(ShotType::Wide),
        tags: vec!["sunset".into()],
        camera_operators: vec!["Thabo".into()],
        directors: vec!["Naledi".into()],
        ..Default::default()
    }
}

#[test]
fn an_autosave_then_the_card_write_land_in_the_database_and_on_the_mag_card() {
    let (s, mag_id, dir) = install("log-spool");
    let clip = clip_id(&mag_id, 0);
    let save = request(A::LogClip, |r| (r.logging_mut().clip, r.logging_mut().log) = (clip.clone(), logged()));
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
    assert_eq!(on_card.logging, vec![logged().to_row("A/C1.MP4")]);
    assert!(mags::log_mags(&s.db).unwrap()[0].complete);
    // The autosave is a debug line (one per field left); the card and the mark are logged.
    assert!(
        log_lines(&s, "INFO", "logging").iter().any(|l| l.contains("log-card by ")),
        "{:?}",
        log_text(&s.cfg.paths.logs)
    );
    assert!(log_lines(&s, "INFO", "logging").iter().any(|l| l.contains("marked complete")));
    assert!(!log_lines(&s, "INFO", "logging").iter().any(|l| l.contains("log-clip")));
}

#[test]
fn what_serve_cannot_store_is_refused_and_logged() {
    let (s, mag_id, _) = install("log-refused");
    let bad = request(A::LogClip, |r| {
        r.logging_mut().clip = clip_id(&mag_id, 0);
        r.logging_mut().log = ClipLog { tags: vec!["a; b".into()], ..Default::default() };
    });
    queue(&s, &bad);
    let revert = request(A::LogRevert, |r| r.logging_mut().mag = mag_id.clone());
    queue(&s, &revert);
    projects::apply_spool(&s.cfg, &s.db, &s.log);
    let o = projects::result(&s.cfg, &bad.id).unwrap();
    assert!(!o.ok() && o.message.contains("';'"), "{}", o.message);
    let o = projects::result(&s.cfg, &revert.id).unwrap();
    assert!(!o.ok() && o.message.contains("no mag card backup"), "{}", o.message);
    assert!(log_lines(&s, "WARN", "logging").iter().any(|l| l.contains("log-revert by ")));
    assert_eq!(mags::clip_log(&s.db, &clip_id(&mag_id, 0)).unwrap(), Some(ClipLog::default()));
}
