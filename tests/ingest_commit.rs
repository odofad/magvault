//! The ingest commit with a stand-in for rsync: hash the card, copy it into a staging folder
//! in `incoming/`, verify the copy, write the cards, then one transaction that publishes the
//! folder into `mags/` (PLAN.md "Ingest flow"; rulebook §7, Wave 4). The rsync copy itself
//! and the operator prompts are in the e2e.

// Setup helpers stop the test where a step fails (clippy.toml allows unwrap in #[test] fns).
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use magvault::catalog;
use magvault::encoder::queue::{self, JobType};
use magvault::error::Result;
use magvault::ingest::{self, Details, ProjectChoice, Staged};
use magvault::mag::store as mags;
use magvault::projects::store;
use magvault::projects::Kind;
use std::path::{Path, PathBuf};

/// A small FS5-style card under the test's root: two clips and a sidecar.
fn card(s: &Server) -> PathBuf {
    let card = s.root.join("CARD");
    let clips = card.join("PRIVATE/XDROOT/Clip");
    std::fs::create_dir_all(&clips).unwrap();
    std::fs::write(clips.join("Clip0001.MXF"), b"first clip").unwrap();
    std::fs::write(clips.join("Clip0002.MXF"), b"second clip").unwrap();
    std::fs::write(clips.join("Clip0001M01.XML"), b"<NonRealTimeMeta/>").unwrap();
    card
}

fn details(s: &Server) -> Details {
    let cam = magvault::profiles::load_cameras(&s.cfg.paths.cameras)
        .profiles
        .into_iter()
        .find(|c| c.id == "sony-pxw-fs5")
        .unwrap();
    Details {
        cam,
        file_format: "XAVC HD".into(),
        gamma: "S-Log2".into(),
        gamut: "S-Gamut".into(),
        known: [magvault::ingest::picture::Known::Given; 3],
        shoot_date: "2026-12-01".into(),
        shoot_src: "given",
        notes: String::new(),
        source_label: "CARD".into(),
        model_hint: None,
        mixed: Vec::new(),
        facts: magvault::mag::store::MagFacts { kind: "video".into(), ..Default::default() },
        folder: String::new(),
        mag_uuid: String::new(),
    }
}

/// FakeRsync: the stand-in for `ingest::rsync_copy`, a plain copy of every listed file.
fn fake_rsync(src: &Path, rels: &[&str], dest: &Path) {
    for rel in rels {
        std::fs::create_dir_all(dest.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(src.join(rel), dest.join(rel)).unwrap();
    }
}

/// FakeRsync that damages the first file it copies (one byte changed, same size).
fn fake_rsync_damaging(src: &Path, rels: &[&str], dest: &Path) {
    fake_rsync(src, rels, dest);
    let p = dest.join(rels[0]);
    let mut bytes = std::fs::read(&p).unwrap();
    bytes[0] ^= 0xff;
    std::fs::write(&p, bytes).unwrap();
}

struct Ingested {
    folder: String,
    mag_uuid: String,
    result: Result<bool>,
}

/// One ingest of the card into `project`, from the first read to the commit, with `copy`
/// in rsync's place; `final_dir` is where the folder is published (normally `mags/<folder>`).
fn ingest_card(
    s: &Server,
    project: &ProjectChoice,
    copy: fn(&Path, &[&str], &Path),
    final_dir: impl Fn(&str) -> PathBuf,
) -> Ingested {
    let d = details(s);
    let ui = Recorder::default();
    let probe = magvault::probe::probe(&card(s), false).unwrap();
    let hashes = ingest::hash_source(&probe, &ui).unwrap();
    let (folder, mag_uuid) = ingest::new_folder_name(&d.shoot_date).unwrap();
    let st = Staged::create(&s.cfg.paths.incoming, &folder).unwrap();
    std::fs::create_dir(&st.dir).unwrap();
    let result = (|| -> Result<bool> {
        let rels: Vec<&str> = probe.files.iter().map(|f| f.rel.as_str()).collect();
        copy(&probe.root, &rels, &st.dir);
        let entries = ingest::file_entries(&probe, &hashes);
        ingest::verify_tree(&st.dir, &ingest::expected_of(&entries), "verifying", &ui)?;
        let rec = ingest::build_record(&folder, &mag_uuid, project, &d, &entries);
        let c4s: Vec<String> = hashes.iter().map(|h| h.c4.clone()).collect();
        let check = magvault::cardinfo::Check::default();
        ingest::write_cards(&st.dir, &rec, &d.cam, &ingest::CardExtras::new(&d, project, &check), &entries, &c4s)?;
        ingest::commit_db(&s.db, &rec, &entries, &probe.clips, "default-320p", project, &st.dir, &final_dir(&folder))
    })();
    st.finish(result.is_ok());
    // What the operator was shown: hashing and verifying progress over every byte, no lines.
    let ended = ui.ended.lock().unwrap().clone();
    let all = probe.total_bytes;
    assert_eq!(ended.first(), Some(&("hashing ".to_string(), all, all)), "{ended:?}");
    if result.is_ok() {
        assert_eq!(ended.get(1), Some(&("verifying".to_string(), all, all)), "{ended:?}");
    }
    assert!(ui.lines.lock().unwrap().is_empty());
    Ingested { folder, mag_uuid, result }
}

fn into_mags(s: &Server) -> impl Fn(&str) -> PathBuf + '_ {
    |folder| s.cfg.paths.mags.join(folder)
}

fn existing_real(s: &Server) -> ProjectChoice {
    project(s, &uuid(1), "Night", Kind::Real, Some(25));
    ProjectChoice::Existing {
        id: uuid(1),
        name: "Night".into(),
        status: magvault::projects::store::ProjectStatus::Open,
        kind: Kind::Real,
    }
}

fn new_temp() -> ProjectChoice {
    ProjectChoice::New { id: uuid(2), name: "B cam".into(), req: fps(25), notes: "second unit".into() }
}

/// Nothing of this ingest is left in `incoming/`: folder, `.files` list, `.lock` (serve's
/// spool folders live there too).
fn nothing_left_of(s: &Server, folder: &str) -> bool {
    std::fs::read_dir(&s.cfg.paths.incoming)
        .map(|rd| rd.flatten().all(|e| !e.file_name().to_string_lossy().contains(folder)))
        .unwrap_or(true)
}

#[test]
fn a_verified_copy_is_committed_as_one_mag_of_a_real_project_with_its_320p_job() {
    let s = server("ic-real");
    let project = existing_real(&s);
    let i = ingest_card(&s, &project, fake_rsync, into_mags(&s));
    assert!(i.result.unwrap(), "a 320p job is queued for a real project's clips");
    let dir = s.cfg.paths.mags.join(&i.folder);
    assert!(dir.join("PRIVATE/XDROOT/Clip/Clip0002.MXF").is_file());
    assert!(dir.join("magcard.txt").is_file() && dir.join("ascmhl").is_dir(), "the cards are written");
    assert!(nothing_left_of(&s, &i.folder), "staging folder, file list and lock are gone");
    assert_eq!(mags::get(&s.db, &i.mag_uuid).unwrap().unwrap().project_id, uuid(1));
    assert_eq!(mags::files_of(&s.db, &i.mag_uuid).unwrap().len(), 3);
    let clips = mags::clips_of(&s.db, &i.mag_uuid).unwrap();
    assert_eq!(clips.len(), 2);
    assert!(queue::has_job(&s.db, &i.mag_uuid, JobType::P320).unwrap());
    let job = queue::jobs(&s.db, 10).unwrap().pop().unwrap();
    assert_eq!((job.kind, job.clips_total), (JobType::P320, 2), "every clip of the mag");
    // The committed mag is what reconcile expects: files, card and database agree.
    let rec =
        catalog::load_record(&s.db, &magvault::cliplog::Lists::load(&s.cfg).unwrap(), &i.mag_uuid).unwrap().unwrap();
    let rep = magvault::reconcile::check_one(&s.cfg, &rec, Some(&details(&s).cam), true).unwrap();
    assert!(rep.integrity.is_empty() && rep.rewritten.is_empty(), "{rep:?}");
    // The card in mags/ has the mag's number in its project (PLAN.md D2), from the commit.
    let card = magvault::magcard::MagCard::parse(&std::fs::read_to_string(dir.join("magcard.txt")).unwrap()).unwrap();
    let p = card.first_project().unwrap();
    assert_eq!((p.number, p.display_name.ends_with("_FS5_Mag01")), (Some(1), true), "{p:?}");
}

#[test]
fn a_card_for_a_new_temp_project_creates_the_temp_and_queues_its_320p_job() {
    // A proxy belongs to the mag (PLAN.md D5): a temp mag gets its job at commit too. What
    // commit_db reports is what was created (hardware test of 0faf4bb: a temp mag once
    // logged a queued job that was never created).
    let s = server("ic-temp");
    let i = ingest_card(&s, &new_temp(), fake_rsync, into_mags(&s));
    assert!(i.result.unwrap(), "commit_db reports the job it queued");
    let p = store::get(&s.db, &uuid(2)).unwrap();
    assert_eq!(
        (p.kind, p.name.as_str(), p.requirements, p.notes.as_str()),
        (Kind::Temp, "B cam", fps(25), "second unit")
    );
    assert_eq!(store::all_log_lines(&s.db, &uuid(2)).unwrap().len(), 1, "created with this mag");
    assert!(queue::has_job(&s.db, &i.mag_uuid, JobType::P320).unwrap());
    assert_eq!(queue::jobs(&s.db, 10).unwrap().len(), 1);
    assert_eq!(mags::clips_of(&s.db, &i.mag_uuid).unwrap().len(), 2);
}

#[test]
fn a_copy_that_does_not_match_the_card_commits_nothing() {
    let s = server("ic-damaged");
    let i = ingest_card(&s, &new_temp(), fake_rsync_damaging, into_mags(&s));
    assert!(i.result.is_err());
    assert!(mags::get(&s.db, &i.mag_uuid).unwrap().is_none());
    assert!(store::by_id(&s.db, &uuid(2)).unwrap().is_none(), "no temp project either");
    assert!(!s.cfg.paths.mags.join(&i.folder).exists());
    assert!(nothing_left_of(&s, &i.folder), "the failed staging folder is removed");
}

#[test]
fn a_commit_that_cannot_publish_the_folder_rolls_back_every_row() {
    let s = server("ic-rollback");
    let project = existing_real(&s);
    let nowhere = |folder: &str| s.root.join("no-such-dir").join(folder);
    let i = ingest_card(&s, &project, fake_rsync, nowhere);
    assert!(i.result.is_err());
    assert!(mags::get(&s.db, &i.mag_uuid).unwrap().is_none(), "the mag row is rolled back");
    assert!(mags::files_of(&s.db, &i.mag_uuid).unwrap().is_empty());
    assert!(queue::jobs(&s.db, 10).unwrap().is_empty(), "and its job");
    assert!(nothing_left_of(&s, &i.folder));
    let i = ingest_card(&s, &new_temp(), fake_rsync, |f| s.root.join("no-such-dir").join(f));
    assert!(i.result.is_err());
    assert!(store::by_id(&s.db, &uuid(2)).unwrap().is_none(), "a new temp project is rolled back too");
}
