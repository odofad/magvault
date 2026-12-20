//! Job cards from client keys as serve applies them: `<spool>/<label>/jobcard/<id>.req`
//! written by the gate, answered in `<results>/<label>/jobcard-<id>.result` (PLAN.md
//! "Producer key"; rulebook §7, Wave 4).

// Setup helpers stop the test where a step fails (clippy.toml allows unwrap in #[test] fns).
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use magvault::projects::Kind;
use magvault::projects::{self, store, Outcome, Request, RequestAction as A};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The gate's spool and results folders for client keys (a test layout; serve passes its own).
fn gate_dirs(s: &Server) -> (PathBuf, PathBuf) {
    let (spool, results) = (s.root.join("gate/spool"), s.root.join("gate/results"));
    std::fs::create_dir_all(&results).unwrap();
    (spool, results)
}

fn producer_keys(s: &Server, labels: &str) {
    let conf = s.cfg.dir.join("magvault.conf");
    let text = std::fs::read_to_string(&conf).unwrap();
    std::fs::write(&conf, format!("{text}producer_keys: {labels}\n")).unwrap();
}

/// A Job card request from client key `label`, as the gate writes it.
fn job_card(spool: &Path, label: &str, r: &Request) {
    let dir = spool.join(label).join(magvault::layout::JOBCARD);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{}.req", r.id)), r.render()).unwrap();
}

fn answer(results: &Path, label: &str, r: &Request) -> Outcome {
    let text = std::fs::read_to_string(results.join(label).join(format!("jobcard-{}.result", r.id))).unwrap();
    Outcome {
        status: text.lines().find_map(|l| l.strip_prefix("status: ")).unwrap_or_default().parse().unwrap(),
        message: text.lines().find_map(|l| l.strip_prefix("message: ")).unwrap_or_default().into(),
        project: text.lines().find_map(|l| l.strip_prefix("project: ")).unwrap_or_default().into(),
    }
}

fn requirements(project: &str, f: u32) -> Request {
    request(A::Requirements, |r| {
        (r.project_mut().project, r.project_mut().requirements) = (project.into(), Some(fps(f)))
    })
}

#[test]
fn a_producer_keys_job_card_changes_an_open_projects_requirements_and_names_the_key() {
    let s = server("jc-producer");
    let (spool, results) = gate_dirs(&s);
    let p = uuid(1);
    project(&s, &p, "Night", Kind::Real, Some(25));
    producer_keys(&s, "dit-a, dit-b");
    let r = requirements(&p, 50);
    job_card(&spool, "dit-a", &r);
    assert_eq!(projects::apply_jobcards(&s.cfg, &s.db, &s.log, &spool, &results), 1);
    let o = answer(&results, "dit-a", &r);
    assert!(o.ok(), "{o:?}");
    assert_eq!(o.project, p);
    assert_eq!(store::get(&s.db, &p).unwrap().requirements, fps(50));
    assert!(
        store::all_log_lines(&s.db, &p).unwrap()[0].message.contains("client key dit-a"),
        "the project log names the key"
    );
    assert_eq!(log_lines(&s, "INFO", "project").len(), 1);
    assert!(!spool.join("dit-a/jobcard").join(format!("{}.req", r.id)).exists(), "the request is removed");
}

#[test]
fn a_normal_keys_job_card_is_refused_and_logged_and_changes_nothing() {
    let s = server("jc-normal");
    let (spool, results) = gate_dirs(&s);
    let p = uuid(1);
    project(&s, &p, "Night", Kind::Real, Some(25));
    producer_keys(&s, "dit-a");
    let r = requirements(&p, 50);
    job_card(&spool, "dit-c", &r);
    projects::apply_jobcards(&s.cfg, &s.db, &s.log, &spool, &results);
    assert!(!answer(&results, "dit-c", &r).ok());
    assert_eq!(store::get(&s.db, &p).unwrap().requirements, fps(25));
    assert_eq!(log_lines(&s, "WARN", "project").len(), 1, "a forged or read-only attempt is logged");
}

#[test]
fn the_job_card_only_changes_requirements_and_only_of_an_open_project() {
    let s = server("jc-scope");
    let (spool, results) = gate_dirs(&s);
    let (p, closed) = (uuid(1), uuid(2));
    project(&s, &p, "Night", Kind::Real, Some(25));
    project(&s, &closed, "Old", Kind::Real, Some(25));
    store::set_status(&s.db, &closed, store::ProjectStatus::Closed, NOW).unwrap();
    producer_keys(&s, "dit-a");
    let rename = request(A::Rename, |r| (r.project_mut().project, r.project_mut().name) = (p.clone(), "Day".into()));
    let no_fps = request(A::Requirements, |r| r.project_mut().project = p.clone());
    let on_closed = requirements(&closed, 50);
    for r in [&rename, &no_fps, &on_closed] {
        job_card(&spool, "dit-a", r);
    }
    assert_eq!(projects::apply_jobcards(&s.cfg, &s.db, &s.log, &spool, &results), 3);
    for r in [&rename, &no_fps, &on_closed] {
        assert!(!answer(&results, "dit-a", r).ok(), "{:?}", r.action);
    }
    let night = store::get(&s.db, &p).unwrap();
    assert_eq!((night.name.as_str(), night.requirements), ("Night", fps(25)));
}

#[test]
fn the_gate_numbers_a_keys_job_cards_and_serve_applies_them_in_that_order() {
    let s = server("jc-seq");
    let (spool, results) = gate_dirs(&s);
    let p = uuid(1);
    project(&s, &p, "Night", Kind::Real, Some(25));
    producer_keys(&s, "dit-a");
    // No serve: the gate gives up waiting, and its requests stay queued, numbered.
    let mine = spool.join("dit-a");
    for f in [30, 50] {
        assert!(projects::gate_jobcard(&mine, &results, "dit-a", &p, fps(f), Duration::ZERO).is_err());
    }
    let dir = mine.join(magvault::layout::JOBCARD);
    let mut seqs: Vec<(u64, Option<u32>)> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "req"))
        .map(|e| {
            let r = Request::parse(&std::fs::read_to_string(e.path()).unwrap()).unwrap();
            (r.seq.unwrap(), r.project_body().unwrap().requirements.unwrap().fps)
        })
        .collect();
    seqs.sort_unstable();
    assert_eq!(seqs, [(1, Some(30)), (2, Some(50))]);
    assert_eq!(projects::apply_jobcards(&s.cfg, &s.db, &s.log, &spool, &results), 2);
    assert_eq!(store::get(&s.db, &p).unwrap().requirements, fps(50), "seq 2 applied last");

    // Numbered against their file names: seq: decides, not the name.
    let numbered = |id: u32, seq: u64, f: u32| {
        let mut r = requirements(&p, f);
        (r.id, r.seq) = (uuid(id), Some(seq));
        r
    };
    let (early, late) = (numbered(9, 3, 24), numbered(2, 4, 60));
    job_card(&spool, "dit-a", &early);
    job_card(&spool, "dit-a", &late);
    assert_eq!(projects::apply_jobcards(&s.cfg, &s.db, &s.log, &spool, &results), 2);
    assert_eq!(store::get(&s.db, &p).unwrap().requirements, fps(60));
}

#[test]
fn folders_that_are_not_client_labels_are_never_read() {
    let s = server("jc-labels");
    let (spool, results) = gate_dirs(&s);
    project(&s, &uuid(1), "Night", Kind::Real, Some(25));
    producer_keys(&s, "dit-a");
    let r = requirements(&uuid(1), 50);
    for label in ["Bad Label", ".hidden", "UPPER"] {
        job_card(&spool, label, &r);
    }
    assert_eq!(projects::apply_jobcards(&s.cfg, &s.db, &s.log, &spool, &results), 0);
    assert_eq!(store::get(&s.db, &uuid(1)).unwrap().requirements, fps(25));
}

#[test]
fn the_gate_waits_for_serves_answer_to_its_job_card() {
    let s = server("jc-gate");
    let (spool, results) = gate_dirs(&s);
    let p = uuid(1);
    project(&s, &p, "Night", Kind::Real, Some(25));
    producer_keys(&s, "dit-a");
    let (mine, res, pid) = (spool.join("dit-a"), results.clone(), p.clone());
    let gate = std::thread::spawn(move || {
        projects::gate_jobcard(&mine, &res, "dit-a", &pid, fps(30), Duration::from_secs(20))
    });
    // serve's loop, polling until the gate's request has arrived.
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while projects::apply_jobcards(&s.cfg, &s.db, &s.log, &spool, &results) == 0 {
        assert!(std::time::Instant::now() < end, "the gate's request never arrived");
        std::thread::sleep(Duration::from_millis(50));
    }
    let o = gate.join().unwrap().unwrap();
    assert!(o.ok(), "{o:?}");
    assert_eq!(store::get(&s.db, &p).unwrap().requirements, fps(30));
}

#[test]
fn the_producer_list_for_the_gate_holds_the_labels_of_the_setting_and_a_bad_one_stops_it() {
    let s = server("jc-producers");
    let (_, results) = gate_dirs(&s);
    producer_keys(&s, "dit-a, dit-b");
    projects::export_producers(&s.cfg, &results).unwrap();
    let list = results.join(magvault::layout::List::Producers.file_name());
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "format: magvault-producers/1\ndit-a\ndit-b\n");
    // D50: a label that is not one stops the export, naming the line; the list stays as it was.
    producer_keys(&s, "Not Valid");
    assert!(projects::export_producers(&s.cfg, &results).unwrap_err().msg().contains("producer_keys must list"));
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "format: magvault-producers/1\ndit-a\ndit-b\n");
}
