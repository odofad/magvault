//! The Project manager as serve applies it: one request in the producer spool, one answer in
//! the answers folders, the database, the project logs, the daily log and the mag cards
//! (PLAN.md "Project manager"; rulebook §7, Wave 4).

// Setup helpers stop the test where a step fails (clippy.toml allows unwrap in #[test] fns).
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use magvault::encoder::queue::{self, JobType};
use magvault::mag::store as mags;
use magvault::projects::Kind;
use magvault::projects::{self, store, RequestAction as A};
use std::os::unix::fs::MetadataExt;

fn named(name: &str, req: Option<u32>) -> impl FnOnce(&mut projects::Request) + '_ {
    move |r| {
        r.project_mut().name = name.into();
        r.project_mut().requirements = req.map(fps);
    }
}

fn on(project: &str) -> impl FnOnce(&mut projects::Request) + '_ {
    move |r| r.project_mut().project = project.into()
}

/// The projects there are, the fixed Unassigned one aside (PLAN.md D4).
fn projects_made(s: &Server) -> usize {
    store::list(&s.db).unwrap().iter().filter(|p| p.kind != Kind::Unassigned).count()
}

#[test]
fn create_makes_an_open_real_project_with_its_requirements_and_a_log_line() {
    let s = server("pm-create");
    let o = apply(&s, &request(A::Create, named("Night", Some(25))));
    assert!(o.ok(), "{o:?}");
    let p = store::get(&s.db, &o.project).unwrap();
    assert_eq!((p.name.as_str(), p.kind, p.open, p.requirements), ("Night", Kind::Real, true, fps(25)));
    assert_eq!(store::all_log_lines(&s.db, &p.id).unwrap().len(), 1, "the project log says who created it");
    assert_eq!(log_lines(&s, "INFO", "project").len(), 1);
}

#[test]
fn create_is_refused_without_a_name_or_with_an_open_real_projects_name() {
    let s = server("pm-create-refused");
    project(&s, &uuid(1), "Night", Kind::Real, Some(25));
    for fill in [named("  ", Some(25)), named("night", Some(25))] {
        let o = apply(&s, &request(A::Create, fill));
        assert!(!o.ok(), "{o:?}");
    }
    assert_eq!(projects_made(&s), 1, "nothing created");
    assert_eq!(log_lines(&s, "WARN", "project").len(), 2, "each refusal is logged");
    // Without a frame rate it is made: its first card with video sets it (issue 81).
    let o = apply(&s, &request(A::Create, named("Day", None)));
    assert!(o.ok() && store::get(&s.db, &o.project).unwrap().requirements.fps.is_none(), "{o:?}");
}

#[test]
fn merging_a_temp_moves_its_mags_queues_their_jobs_closes_it_and_rewrites_their_cards() {
    let s = server("pm-merge");
    let (real, temp, with_clips, no_clips) = (uuid(1), uuid(2), uuid(11), uuid(12));
    project(&s, &real, "Night", Kind::Real, Some(25));
    project(&s, &temp, "Night B cam", Kind::Temp, Some(25));
    let dir = mag(&s, &with_clips, &temp, &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
    mag(&s, &no_clips, &temp, &[("NOTES.TXT", b"no clips")]);
    let o = apply(
        &s,
        &request(A::Merge, |r| (r.project_mut().project, r.project_mut().target) = (temp.clone(), real.clone())),
    );
    assert!(o.ok(), "{o:?}");
    assert_eq!(o.project, real);
    assert_eq!(mags::of_project(&s.db, &real).unwrap().len(), 2);
    assert!(mags::of_project(&s.db, &temp).unwrap().is_empty());
    assert!(!store::get(&s.db, &temp).unwrap().open, "the temp is closed");
    let merged = store::get(&s.db, &temp).unwrap();
    assert_eq!(merged.merged_into, store::get(&s.db, &real).unwrap().name, "shown as merged, not approved");
    assert!(store::get(&s.db, &real).unwrap().merged_into.is_empty());
    assert_eq!(store::merged_into(&s.db, &temp).unwrap(), Some(real.clone()));
    assert!(queue::has_job(&s.db, &with_clips, JobType::P320).unwrap(), "a 320p job for the mag with clips");
    assert!(!queue::has_job(&s.db, &no_clips, JobType::P320).unwrap(), "none for a mag without clips");
    let card = magvault::magcard::MagCard::parse(&std::fs::read_to_string(dir.join("magcard.txt")).unwrap()).unwrap();
    let projects: Vec<_> = card.projects.iter().map(|p| (p.uuid.as_str(), p.number.is_some())).collect();
    assert_eq!(projects, [(real.as_str(), true)], "the card follows the database: the real project, numbered");
    assert!(dir.join(".magvault").is_dir(), "the previous card is backed up");
    assert_eq!(store::all_log_lines(&s.db, &temp).unwrap().len(), 1);
    assert_eq!(store::all_log_lines(&s.db, &real).unwrap().len(), 1);
}

#[test]
fn a_merged_mag_that_misses_the_targets_requirements_is_warned_in_the_targets_log() {
    let s = server("pm-merge-recheck");
    let (real, temp) = (uuid(1), uuid(2));
    project(&s, &real, "Night", Kind::Real, Some(50));
    project(&s, &temp, "B cam", Kind::Temp, Some(25));
    mag(&s, &uuid(11), &temp, &[("A/C1.MP4", b"one")]);
    let o = apply(
        &s,
        &request(A::Merge, |r| (r.project_mut().project, r.project_mut().target) = (temp.clone(), real.clone())),
    );
    assert!(o.ok(), "a mismatch warns, it does not refuse: {o:?}");
    assert_eq!(store::warning_count(&s.db, &real).unwrap(), 1);
}

#[test]
fn merge_takes_an_open_temp_into_an_open_real_project_only() {
    let s = server("pm-merge-refused");
    let (real, temp, other_temp, closed) = (uuid(1), uuid(2), uuid(3), uuid(4));
    project(&s, &real, "Night", Kind::Real, Some(25));
    project(&s, &temp, "B cam", Kind::Temp, Some(25));
    project(&s, &other_temp, "C cam", Kind::Temp, Some(25));
    project(&s, &closed, "Old", Kind::Real, Some(25));
    store::set_status(&s.db, &closed, store::ProjectStatus::Closed, NOW).unwrap();
    for (from, into) in [(&real, &real), (&temp, &other_temp), (&temp, &closed), (&temp, &uuid(9))] {
        let o = apply(
            &s,
            &request(A::Merge, |r| (r.project_mut().project, r.project_mut().target) = (from.clone(), into.clone())),
        );
        assert!(!o.ok(), "{from} into {into}: {o:?}");
    }
    assert!(store::get(&s.db, &temp).unwrap().open, "nothing changed");
}

#[test]
fn approving_a_temp_makes_it_real_under_an_optional_new_name_and_queues_its_jobs() {
    let s = server("pm-approve");
    let temp = uuid(2);
    project(&s, &temp, "B cam", Kind::Temp, Some(25));
    mag(&s, &uuid(11), &temp, &[("A/C1.MP4", b"one")]);
    let o = apply(
        &s,
        &request(A::Approve, |r| (r.project_mut().project, r.project_mut().name) = (temp.clone(), "Night".into())),
    );
    assert!(o.ok(), "{o:?}");
    let p = store::get(&s.db, &temp).unwrap();
    assert_eq!((p.kind, p.name.as_str(), p.open), (Kind::Real, "Night", true));
    assert!(!p.approved_by.is_empty(), "who approved it is kept");
    assert!(queue::has_job(&s.db, &uuid(11), JobType::P320).unwrap());
}

#[test]
fn approve_needs_a_temp_and_a_free_name_and_no_frame_rate() {
    let s = server("pm-approve-refused");
    let (real, no_fps, temp) = (uuid(1), uuid(2), uuid(3));
    project(&s, &real, "Night", Kind::Real, Some(25));
    project(&s, &no_fps, "B cam", Kind::Temp, None);
    project(&s, &temp, "C cam", Kind::Temp, Some(25));
    for (id, name) in [(&real, ""), (&temp, "NIGHT")] {
        let o = apply(
            &s,
            &request(A::Approve, |r| (r.project_mut().project, r.project_mut().name) = (id.clone(), name.into())),
        );
        assert!(!o.ok(), "{id} as {name:?}: {o:?}");
    }
    assert_eq!(store::get(&s.db, &temp).unwrap().kind, Kind::Temp);
    assert!(apply(&s, &request(A::Approve, |r| r.project_mut().project = no_fps.clone())).ok(), "photos only so far");
}

#[test]
fn rename_and_requirements_change_one_project_and_refuse_a_change_that_changes_nothing() {
    let s = server("pm-rename");
    let p = uuid(1);
    project(&s, &p, "Night", Kind::Real, Some(25));
    assert!(!apply(
        &s,
        &request(A::Rename, |r| (r.project_mut().project, r.project_mut().name) = (p.clone(), "Night".into()))
    )
    .ok());
    assert!(apply(
        &s,
        &request(A::Rename, |r| (r.project_mut().project, r.project_mut().name) = (p.clone(), "Day".into()))
    )
    .ok());
    assert_eq!(store::get(&s.db, &p).unwrap().name, "Day");
    let set = |f: Option<u32>| {
        request(A::Requirements, |r| (r.project_mut().project, r.project_mut().requirements) = (p.clone(), f.map(fps)))
    };
    assert!(!apply(&s, &set(Some(25))).ok(), "the same requirements");
    assert!(!apply(&s, &set(None)).ok(), "no frame rate");
    assert!(apply(&s, &set(Some(50))).ok());
    assert_eq!(store::get(&s.db, &p).unwrap().requirements, fps(50));
}

#[test]
fn close_and_reopen_toggle_a_project_and_a_temp_with_mags_is_not_closed() {
    let s = server("pm-close");
    let (real, temp) = (uuid(1), uuid(2));
    project(&s, &real, "Night", Kind::Real, Some(25));
    project(&s, &temp, "B cam", Kind::Temp, Some(25));
    mag(&s, &uuid(11), &temp, &[("A/C1.MP4", b"one")]);
    assert!(!apply(&s, &request(A::Reopen, on(&real))).ok(), "already open");
    assert!(apply(&s, &request(A::Close, on(&real))).ok());
    assert!(!store::get(&s.db, &real).unwrap().open);
    assert!(!apply(&s, &request(A::Close, on(&real))).ok(), "already closed");
    assert!(apply(&s, &request(A::Reopen, on(&real))).ok());
    assert!(store::get(&s.db, &real).unwrap().open);
    assert!(!apply(&s, &request(A::Close, on(&temp))).ok(), "a temp with mags is merged or approved");
}

#[test]
fn a_merged_temp_is_not_reopened_nor_a_real_project_whose_name_is_taken_again() {
    let s = server("pm-reopen");
    let (real, temp, old) = (uuid(1), uuid(2), uuid(3));
    project(&s, &real, "Night", Kind::Real, Some(25));
    project(&s, &temp, "B cam", Kind::Temp, Some(25));
    assert!(apply(
        &s,
        &request(A::Merge, |r| (r.project_mut().project, r.project_mut().target) = (temp.clone(), real.clone()))
    )
    .ok());
    assert!(!apply(&s, &request(A::Reopen, on(&temp))).ok(), "merged");
    project(&s, &old, "Day", Kind::Real, Some(25));
    assert!(apply(&s, &request(A::Close, on(&old))).ok());
    assert!(apply(&s, &request(A::Create, named("day", Some(25)))).ok());
    assert!(!apply(&s, &request(A::Reopen, on(&old))).ok(), "an open real project has its name now");
}

/// The answer in the producers' folder (this test's own account is the admin).
fn producers_answer(s: &Server, id: &str) -> projects::Outcome {
    let answers = magvault::layout::PRODUCER_ANSWERS.at(&s.cfg);
    projects::parse_outcome(&std::fs::read_to_string(answers.join(format!("{id}.result"))).unwrap())
}

#[test]
fn every_request_is_answered_and_removed_even_a_malformed_one() {
    let s = server("pm-malformed");
    let spool = magvault::layout::PRODUCER_SPOOL.at(&s.cfg);
    let garbage = uuid(7);
    std::fs::write(spool.join(format!("{garbage}.req")), "not a request\n").unwrap();
    let r = request(A::Create, named("Night", Some(25)));
    std::fs::write(spool.join(format!("{}.req", uuid(8))), r.render()).unwrap();
    std::fs::write(spool.join("not-a-uuid.req"), r.render()).unwrap();
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 3);
    assert!(!producers_answer(&s, &garbage).ok(), "a malformed file");
    assert!(!producers_answer(&s, &uuid(8)).ok(), "a request under another request's name");
    assert_eq!(std::fs::read_dir(&spool).unwrap().count(), 0, "every file is removed");
    assert_eq!(projects_made(&s), 0, "nothing applied");
}

#[test]
fn submitted_requests_carry_the_spools_next_seq_and_are_applied_in_that_order() {
    let s = server("pm-seq");
    let now = std::time::SystemTime::now();
    let secs = now.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let results = magvault::layout::PRODUCER_ANSWERS.at(&s.cfg);
    std::fs::create_dir_all(&results).unwrap();
    std::fs::write(results.join(magvault::layout::ALIVE_FILE), format!("alive {secs} 1 idle\n")).unwrap();
    let first = request(A::Create, named("Night", Some(25)));
    let second = request(A::Create, named("NIGHT", Some(50)));
    let third = request(A::Create, named("DAY", Some(25)));
    for r in [&first, &second, &third] {
        projects::submit(&s.cfg, r).unwrap();
    }
    let spool = projects::my_spool(&s.cfg);
    let req_file = |r: &projects::Request| spool.join(format!("{}.req", r.id));
    let seq =
        |r: &projects::Request| projects::Request::parse(&std::fs::read_to_string(req_file(r)).unwrap()).unwrap().seq;
    assert_eq!([seq(&first), seq(&second), seq(&third)], [Some(1), Some(2), Some(3)]);
    // A request without seq: (written before D2), older than all of them by the clock.
    let unnumbered = request(A::Create, named("Day", Some(25)));
    queue(&s, &unnumbered);
    // The clock says second, then unnumbered, then the rest; seq: decides.
    let ago = |n| now - std::time::Duration::from_secs(n);
    for (r, age) in [(&second, 60), (&unnumbered, 120)] {
        std::fs::File::options().write(true).open(req_file(r)).unwrap().set_modified(ago(age)).unwrap();
    }
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 4);
    let ok = |r: &projects::Request| projects::result(&s.cfg, &r.id).unwrap().ok();
    assert!(ok(&first), "seq 1 first");
    assert!(!ok(&second), "seq 2 after it: the name is taken by then");
    assert!(ok(&third), "seq 3");
    assert!(!ok(&unnumbered), "a request without seq: after those with one");
}

#[test]
fn requests_are_applied_oldest_first() {
    let s = server("pm-order");
    let first = request(A::Create, named("Night", Some(25)));
    let second = request(A::Create, named("NIGHT", Some(50)));
    let older = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(queue(&s, &first)).unwrap().set_modified(older).unwrap();
    queue(&s, &second);
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 2);
    assert!(projects::result(&s.cfg, &first.id).unwrap().ok());
    assert!(!projects::result(&s.cfg, &second.id).unwrap().ok(), "the name is taken by then");
}

#[test]
fn encoder_requests_are_applied_only_for_the_account_serve_runs_as() {
    let s = server("pm-admin");
    assert!(apply(&s, &request(A::EncoderPause, |_| ())).ok(), "the account serve runs as is the admin");
    assert!(magvault::encoder::paused(&s.db).unwrap());
    let me = std::fs::metadata("/proc/self").unwrap().uid();
    if me != 0 {
        eprintln!("note: the other-account half needs root (to give a request another owner); skipped");
        return;
    }
    let nobody = 65534;
    let other = |r: &projects::Request| {
        let p = queue(&s, r);
        std::os::unix::fs::chown(&p, Some(nobody), Some(nobody)).unwrap();
        assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 1);
        projects::result(&s.cfg, &r.id).unwrap()
    };
    let o = other(&request(A::EncoderResume, |_| ()));
    assert!(!o.ok(), "{o:?}");
    assert!(magvault::encoder::paused(&s.db).unwrap(), "still paused");
    assert_eq!(log_lines(&s, "WARN", "encoder").len(), 1, "the refusal is logged");
    let o = other(&request(A::Create, named("Night", Some(25))));
    assert!(o.ok(), "the producer still has the Project manager: {o:?}");
    let by = projects::user_name(nobody);
    assert!(
        log_lines(&s, "INFO", "project").iter().any(|l| l.contains(&format!(" by {by}: "))),
        "logged with its account"
    );
}

#[test]
fn admin_only_requests_come_only_from_the_admins_spool_and_only_as_plain_files() {
    // Security review 2026-12-12, S2: the producer spool is shared, so who owns a file there
    // decides nothing. This test runs as the admin (the account that owns the database).
    let s = server("pm-admin-spool");
    let producer = magvault::layout::PRODUCER_SPOOL.at(&s.cfg);
    let forget = |n| request(A::ZmagForget, |r| r.zmag_mut().zmag = format!("zmag-0{n}"));
    // An admin-only action in the producer spool is refused, even in a file the admin owns.
    let r = forget(1);
    std::fs::write(producer.join(format!("{}.req", r.id)), r.render()).unwrap();
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 1);
    let o = producers_answer(&s, &r.id);
    assert!(!o.ok() && o.message.contains("admin"), "{}", o.message);
    // In the admin's spool: a symlink or a second hard link to an admin file is refused.
    let admin = magvault::layout::ADMIN_SPOOL.at(&s.cfg);
    let real = forget(2);
    let kept = s.root.join("kept.req");
    std::fs::write(&kept, real.render()).unwrap();
    std::os::unix::fs::symlink(&kept, admin.join(format!("{}.req", real.id))).unwrap();
    let linked = forget(3);
    let elsewhere = s.root.join("elsewhere.req");
    std::fs::write(&elsewhere, linked.render()).unwrap();
    std::fs::hard_link(&elsewhere, admin.join(format!("{}.req", linked.id))).unwrap();
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 2);
    for id in [&real.id, &linked.id] {
        let o = projects::result(&s.cfg, id).unwrap();
        assert!(!o.ok() && o.message.contains("not a plain request file"), "{}", o.message);
    }
    assert!(log_lines(&s, "INFO", "zmag").is_empty(), "nothing was forgotten");
    // A plain file in the admin's spool is the admin's: past the admin check, it is applied
    // (and answered on its own merits: there is no zmag-04 here).
    let ok = forget(4);
    assert_eq!(apply(&s, &ok).message, "no zmag zmag-04");
}
