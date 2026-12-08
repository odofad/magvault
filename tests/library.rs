//! The Library through serve's spool (PLAN.md "Library module", "exportcard.txt"): an export
//! created, clips added (the card follows, with its backup), and the export started, which
//! asks the Zmag manager to pull the cold mag.

#![allow(clippy::unwrap_used)]

mod common;
use common::*;
use magvault::ingest::Kind;
use magvault::library::card::ExportCard;
use magvault::library::store::{self as exports, PullStatus};
use magvault::projects::{self, RequestAction as A};

#[test]
fn add_clips_then_export_writes_the_card_and_asks_for_the_cold_mag() {
    let s = server("lib-spool");
    project(&s, &uuid(1), "Bamba", Kind::Real, Some(25));
    mag(&s, &uuid(20), &uuid(1), &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
    mag(&s, &uuid(21), &uuid(1), &[("B/C10.MP4", b"ten")]);
    s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[uuid(21).as_str().into()]).unwrap();
    let export = uuid(90);
    let create = request(A::ExportCreate, |r| {
        (r.export, r.name, r.project) = (export.clone(), "Bamba-Cutaways".into(), uuid(1));
    });
    let adds: Vec<_> = [clip_id(&uuid(20), 1), clip_id(&uuid(21), 0)]
        .into_iter()
        .map(|c| request(A::ExportAdd, |r| (r.export, r.clip) = (export.clone(), c)))
        .collect();
    let start = request(A::ExportStart, |r| r.export = export.clone());
    let all: Vec<_> = std::iter::once(&create).chain(&adds).chain(std::iter::once(&start)).collect();
    for (seq, r) in all.iter().enumerate() {
        let mut r = (*r).clone();
        r.seq = Some(seq as u64 + 1);
        queue(&s, &r);
    }
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 4);
    for r in &all {
        let o = projects::result(&s.cfg, &r.id).unwrap();
        assert!(o.ok, "{:?}: {}", r.action, o.message);
    }
    let dir = s.cfg.paths.bins.join("Bamba-Cutaways");
    let card = ExportCard::read(&dir).unwrap();
    let paths: Vec<&str> = card.clips.iter().map(|c| c.source_path.as_str()).collect();
    assert!(paths.len() == 2 && paths[0].ends_with("/A/C2.MP4") && paths[1].ends_with("/B/C10.MP4"), "{paths:?}");
    assert!(!card.started.is_empty());
    assert!(dir.join("exportcard.txt.backup").is_file());
    let pulls = exports::pulls_of(&s.db, &export).unwrap();
    assert_eq!((pulls.len(), pulls[0].mag_id.clone(), pulls[0].status), (1, uuid(21), PullStatus::Pending));
    assert!(log_lines(&s, "INFO", "library").iter().any(|l| l.contains("export-start by ")));
}
