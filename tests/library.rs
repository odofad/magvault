//! The Library through serve's spool (PLAN.md "Library module", "exportcard.txt", D35): an
//! export created and whole mags added (the card follows, with its backup); a cold mag asks
//! the Zmag manager to pull it; the export worker copies the warm one in. A client key browses read-only through the gate; its export
//! requests are refused.

#![allow(clippy::unwrap_used)]

mod common;
use common::*;
use magvault::library::card::ExportCard;
use magvault::library::export;
use magvault::library::store::{self as exports, PullStatus};
use magvault::projects::Kind;
use magvault::projects::{self, RequestAction as A};

#[test]
fn whole_mags_added_through_the_spool_write_the_card_and_ask_for_the_cold_mag() {
    let s = server("lib-spool");
    project(&s, &uuid(1), "Bamba", Kind::Real, Some(25));
    let warm = mag(&s, &uuid(20), &uuid(1), &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
    let cold = mag(&s, &uuid(21), &uuid(1), &[("B/C10.MP4", b"ten")]);
    s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[uuid(21).as_str().into()]).unwrap();
    let export = uuid(90);
    let create = request(A::ExportCreate, |r| {
        (r.library_mut().export, r.library_mut().name, r.library_mut().project) =
            (export.clone(), "Bamba-Cutaways".into(), uuid(1));
    });
    let adds: Vec<_> = [uuid(20), uuid(21)]
        .into_iter()
        .map(|m| request(A::ExportAdd, |r| (r.library_mut().export, r.library_mut().mag) = (export.clone(), m)))
        .collect();
    let all: Vec<_> = std::iter::once(&create).chain(&adds).collect();
    for (seq, r) in all.iter().enumerate() {
        let mut r = (*r).clone();
        r.seq = Some(seq as u64 + 1);
        queue(&s, &r);
    }
    assert_eq!(projects::apply_spool(&s.cfg, &s.db, &s.log), 3);
    for r in &all {
        let o = projects::result(&s.cfg, &r.id).unwrap();
        assert!(o.ok(), "{:?}: {}", r.action, o.message);
    }
    // Hidden until every mag on it is copied and checked (D35, D38).
    let dir = export::hidden(&s.cfg, "Bamba-Cutaways");
    let card = ExportCard::read(&dir).unwrap();
    let name = |p: &std::path::Path| p.file_name().unwrap().to_string_lossy().into_owned();
    let got: Vec<(String, String)> = card.mags.iter().map(|m| (m.folder.clone(), m.state.clone())).collect();
    let mut want = vec![(name(&warm), "queued".to_string()), (name(&cold), "pulling".to_string())];
    want.sort();
    assert_eq!(got, want);
    assert!(dir.join("exportcard.txt.backup").is_file());
    let pulls = exports::pulls_of(&s.db, &export).unwrap();
    assert_eq!((pulls.len(), pulls[0].mag_id.clone(), pulls[0].status), (1, uuid(21), PullStatus::Pending));
    assert!(log_lines(&s, "INFO", "library").iter().any(|l| l.contains("export-add by ")));
    // serve's export worker copies the warm mag in and checks it; the export is shown once
    // the cold one is in too.
    export::drain(&s.cfg, &s.db, &s.log);
    assert!(!export::shown(&s.cfg, "Bamba-Cutaways").exists());
    assert_eq!(std::fs::read(dir.join(name(&warm)).join("A/C2.MP4")).unwrap(), b"two");
    let states: Vec<String> = ExportCard::read(&dir).unwrap().mags.into_iter().map(|m| m.state).collect();
    assert!(states.contains(&"done".to_string()) && states.contains(&"pulling".to_string()), "{states:?}");
    assert!(log_lines(&s, "INFO", "export").iter().any(|l| l.contains("copied and checked (2 files, 6 bytes)")));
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

#[test]
fn a_client_sees_the_library_in_its_catalogue_and_its_export_requests_are_refused() {
    use magvault::library::source::{Copy, Database, Source};
    let s = server("lib-client");
    project(&s, &uuid(1), "Bamba", Kind::Real, Some(25));
    let dir = mag(&s, &uuid(20), &uuid(1), &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
    mag(&s, &uuid(21), &uuid(1), &[("B/C10.MP4", b"ten")]);
    s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[uuid(21).as_str().into()]).unwrap();
    let folder = dir.file_name().unwrap().to_string_lossy().into_owned();
    let px = s.cfg.paths.proxies.join("db").join(&folder).join("A");
    std::fs::create_dir_all(&px).unwrap();
    std::fs::write(px.join("C1.MP4.mp4"), b"proxy").unwrap();

    let ready = magvault::mag::store::ProxyStatus::Ready;
    for c in magvault::mag::store::clips_of(&s.db, &uuid(20)).unwrap().iter().take(1) {
        magvault::mag::store::set_proxy_status(&s.db, &c.id, ready, "2026-12-01T10:00:00Z").unwrap();
    }

    // Browsing is in the client's copy of the catalogue, and says what the server's screens say.
    magvault::catalogue::once(&s.cfg, &s.log);
    let published = magvault::catalogue::places(&s.cfg).unwrap().clients;
    let theirs = Copy::open(&published.join(magvault::catalogue::build::FILE)).unwrap();
    let ours = Database::open(&s.cfg).unwrap();
    let ps = theirs.projects().unwrap();
    assert_eq!(ps.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Unassigned", "Bamba"]);
    assert_eq!(ps, ours.projects().unwrap());
    let ms = theirs.mags(&uuid(1)).unwrap();
    let states: Vec<_> = ms.iter().map(|m| (m.mag.id.clone(), m.mag.status.as_str(), m.on_server)).collect();
    // The cold mag's folder is still on the server: warm & cold.
    assert!(states.contains(&(uuid(21), "cold", true)) && states.contains(&(uuid(20), "online", true)), "{states:?}");
    assert_eq!(ms, ours.mags(&uuid(1)).unwrap());
    let cs = theirs.clips(&uuid(20)).unwrap();
    assert_eq!(cs.iter().map(|c| c.proxy_rel()).collect::<Vec<_>>(), [Some("A/C1.MP4.mp4".into()), None]);
    assert_eq!(cs, ours.clips(&uuid(20)).unwrap());
    assert!(theirs.exports().is_err() && theirs.export(&uuid(90)).is_err(), "the server admin's");
    // The gate has no answer of its own about them: it opens no database.
    let old = gate(&s, "dit-a", "library-projects");
    assert_eq!((old.status.code(), old.stdout.len()), (Some(i32::from(magvault::gate::REFUSED_EXIT)), 0));

    // Exports are the server admin's (D35): a client key's request is refused at the gate,
    // nothing is queued, and the server log says so.
    let x = uuid(90);
    let refused = gate(&s, "dit-a", &format!("export-create {x} {} Bamba-Cuts", uuid(1)));
    assert!(!refused.status.success());
    let err = String::from_utf8_lossy(&refused.stderr);
    assert!(err.contains("exports are the server admin's"), "{err}");
    assert!(!s.root.join("gate/clients/dit-a/library").exists(), "nothing queued");
    // Queued for serve's log, as every refusal the gate makes for a key.
    let queued = std::fs::read_to_string(s.root.join("gate/clients/dit-a").join(magvault::layout::CLIENT_LOG)).unwrap();
    assert!(queued.contains("WARN export-create by client key dit-a refused"), "{queued}");
}
