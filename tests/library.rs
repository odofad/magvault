//! The Library through serve's spool (PLAN.md "Library module", "exportcard.txt"): an export
//! created, clips added (the card follows, with its backup), and the export started, which
//! asks the Zmag manager to pull the cold mag.

#![allow(clippy::unwrap_used)]

mod common;
use common::*;
use magvault::library::card::ExportCard;
use magvault::library::store::{self as exports, PullStatus};
use magvault::projects::Kind;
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
        (r.library_mut().export, r.library_mut().name, r.library_mut().project) =
            (export.clone(), "Bamba-Cutaways".into(), uuid(1));
    });
    let adds: Vec<_> = [clip_id(&uuid(20), 1), clip_id(&uuid(21), 0)]
        .into_iter()
        .map(|c| request(A::ExportAdd, |r| (r.library_mut().export, r.library_mut().clip) = (export.clone(), c)))
        .collect();
    let start = request(A::ExportStart, |r| r.library_mut().export = export.clone());
    let all: Vec<_> = std::iter::once(&create).chain(&adds).chain(std::iter::once(&start)).collect();
    for (seq, r) in all.iter().enumerate() {
        let mut r = (*r).clone();
        r.seq = Some(seq as u64 + 1);
        queue(&s, &r);
    }
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 4);
    for r in &all {
        let o = projects::result(&s.cfg, &r.id).unwrap();
        assert!(o.ok(), "{:?}: {}", r.action, o.message);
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

/// The gate as a client key runs it (`magvault --config <server> gate …`), with
/// `SSH_ORIGINAL_COMMAND`.
fn gate(s: &Server, client: &str, command: &str) -> std::process::Output {
    let (spool, results) = (s.root.join("gate/clients"), s.root.join("gate/results"));
    std::process::Command::new(env!("CARGO_BIN_EXE_magvault"))
        .arg("--config")
        .arg(&s.cfg.dir)
        .args(["gate", "--spool"])
        .arg(&spool)
        .arg("--results")
        .arg(&results)
        .args(["--client", client])
        .env("SSH_ORIGINAL_COMMAND", command)
        .output()
        .unwrap()
}

fn answer(o: &std::process::Output) -> String {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_client_key_browses_the_library_and_its_export_requests_are_applied_by_serve() {
    use magvault::library::gate as lib;
    let s = server("lib-client");
    project(&s, &uuid(1), "Bamba", Kind::Real, Some(25));
    let dir = mag(&s, &uuid(20), &uuid(1), &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
    mag(&s, &uuid(21), &uuid(1), &[("B/C10.MP4", b"ten")]);
    s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[uuid(21).as_str().into()]).unwrap();
    let folder = dir.file_name().unwrap().to_string_lossy().into_owned();
    let px = s.cfg.paths.proxies.join("db").join(&folder).join("A");
    std::fs::create_dir_all(&px).unwrap();
    std::fs::write(px.join("C1.MP4.mp4"), b"proxy").unwrap();

    // Browsing: projects, mags with their state, clips with their proxy.
    let ps = lib::parse_projects(&answer(&gate(&s, "dit-a", "library-projects")));
    assert_eq!(ps.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Bamba"]);
    let ms = lib::parse_mags(&answer(&gate(&s, "dit-a", &format!("library-mags {}", uuid(1)))));
    let states: Vec<_> = ms.iter().map(|m| (m.mag.id.clone(), m.mag.status.as_str(), m.on_server)).collect();
    // The cold mag's folder is still on the server: hot & cold.
    assert!(states.contains(&(uuid(21), "cold", true)) && states.contains(&(uuid(20), "online", true)), "{states:?}");
    let names = lib::parse_exports(&answer(&gate(&s, "dit-a", "library-exports")));
    assert!(names.is_empty(), "no export yet: {names:?}");
    let cs = lib::parse_clips(&answer(&gate(&s, "dit-a", &format!("library-clips {}", uuid(20)))));
    assert_eq!(cs.iter().map(|c| c.proxy_rel()).collect::<Vec<_>>(), [Some("A/C1.MP4.mp4".into()), None]);

    // Export requests wait for serve's answer: serve runs beside the gate here.
    let (spool, results) = (s.root.join("gate/clients"), s.root.join("gate/results"));
    std::fs::create_dir_all(&results).unwrap();
    std::fs::write(results.join(magvault::layout::ALIVE_FILE), format!("alive {} 1 idle\n", now_secs())).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let serve = {
        let (cfg, stop, spool, results) = (s.cfg.clone(), stop.clone(), spool.clone(), results.clone());
        std::thread::spawn(move || {
            let db = magvault::db::Db::open(&cfg.paths.db_file()).unwrap();
            let log = magvault::log::Log::new(&cfg.paths.logs);
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                magvault::library::apply::apply_client_requests(&cfg, &db, &log, &spool, &results);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        })
    };
    let x = uuid(90);
    let out = answer(&gate(&s, "dit-a", &format!("export-create {x} {} Bamba-Cuts", uuid(1))));
    assert!(out.starts_with("ok "), "{out}");
    for c in [clip_id(&uuid(20), 0), clip_id(&uuid(21), 0)] {
        answer(&gate(&s, "dit-a", &format!("export-add {x} {c}")));
    }
    answer(&gate(&s, "dit-a", &format!("export-start {x}")));
    let refused = gate(&s, "dit-a", &format!("export-add {x} {}", clip_id(&uuid(20), 0)));
    assert!(!refused.status.success(), "a clip is on the card once");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    serve.join().unwrap();

    let e = lib::parse_export(&answer(&gate(&s, "dit-a", &format!("library-export {x}")))).unwrap();
    assert_eq!((e.name.as_str(), e.clips.len(), e.pulls.len()), ("Bamba-Cuts", 2, 1));
    assert!(!e.started.is_empty(), "started");
    assert_eq!(ExportCard::read(&s.cfg.paths.bins.join("Bamba-Cuts")).unwrap().clips.len(), 2);
    let pulls = exports::pulls_of(&s.db, &x).unwrap();
    assert_eq!((pulls.len(), pulls[0].status), (1, PullStatus::Pending));
    let lines = log_lines(&s, "INFO", "library");
    assert!(lines.iter().any(|l| l.contains("by client key dit-a")), "{lines:?}");
    // The requests were numbered in the key's queue, as the Project manager's (D2).
    assert_eq!(
        std::fs::read_to_string(spool.join("dit-a/library/seq")).unwrap().lines().last(),
        Some("5"),
        "five requests, the refused one too"
    );
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}
