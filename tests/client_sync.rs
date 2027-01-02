//! The client's sync, run in Rust against a real server install (maintainability audit
//! 2026-12-19, B14): the local test transport runs the real gate (`local_exe`), and a real
//! `magvault serve` commits. Until then only the shell e2e (`tests/e2e-server-client.sh`) covered these paths.
//!
//! Covered: the committer down, then back; a camera the server refuses; an upload that fails
//! and stays pending; and a list the gate cannot read, which leaves the client's cache as it
//! was (B1).
// Test setup: a failed step stops the test where it happened.
#![allow(clippy::unwrap_used)]

mod common;

use common::{project, server, Server};
use magvault::config::ClientConfig;
use magvault::projects::Kind;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_magvault");
const FIELD: &str = "cce28b9f-0000-4000-8000-0000000000f1";
const MAG: &str = "cce28b9f-0000-4000-8000-0000000000e1";
const FILES: &[(&str, &[u8])] = &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")];

/// rsync's test double (`tests/fake-bin/rsync`) first on PATH, as the e2e scripts have it:
/// the build machine may have no rsync.
fn fake_rsync() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fake-bin");
        let path = std::env::var_os("PATH").unwrap_or_default();
        let joined = std::env::join_paths(std::iter::once(fake).chain(std::env::split_paths(&path))).unwrap();
        std::env::set_var("PATH", joined);
    });
}

/// A running `magvault serve` for the install, stopped when the test ends.
struct Serve(Child);

impl Serve {
    fn start(s: &Server) -> Serve {
        let child = Command::new(BIN)
            .arg("--config")
            .arg(&s.cfg.dir)
            .arg("serve")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // Alive, and its first pass has published the lists (the heartbeat starts before it).
        let answers = magvault::layout::CLIENT_ANSWERS.at(&s.cfg);
        let alive = answers.join(magvault::layout::ALIVE_FILE);
        let cameras = answers.join(magvault::layout::List::Cameras.file_name());
        let end = Instant::now() + Duration::from_secs(10);
        while !(std::fs::read_to_string(&alive).is_ok_and(|t| t.starts_with("alive")) && cameras.is_file()) {
            assert!(Instant::now() < end, "serve did not start");
            std::thread::sleep(Duration::from_millis(50));
        }
        Serve(child)
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        // The test's own serve; it may have stopped already.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A client of the install over the local test transport, as key `dit-a`, that waits
/// `wait` seconds for a committer that is down.
fn client(s: &Server, wait: u64) -> ClientConfig {
    let dir = s.root.join("client");
    let st = Command::new(BIN)
        .arg("--config")
        .arg(&dir)
        .args(["init", "--mode", "client", "--root"])
        .arg(s.root.join("cli"))
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "client init");
    let path_conf = dir.join("path.conf");
    let mut text = std::fs::read_to_string(&path_conf).unwrap();
    text.push_str(&format!(
        "server_transport: local\nlocal_spool: {}\nlocal_results: {}\nlocal_label: dit-a\nlocal_config: {}\nlocal_exe: {BIN}\n",
        magvault::layout::CLIENT_SPOOL.at(&s.cfg).display(),
        magvault::layout::CLIENT_ANSWERS.at(&s.cfg).display(),
        s.cfg.dir.display(),
    ));
    std::fs::write(&path_conf, text).unwrap();
    let conf = dir.join("magvault.conf");
    let text: String = std::fs::read_to_string(&conf)
        .unwrap()
        .lines()
        .map(|l| if l.starts_with("committer_wait:") { format!("committer_wait: {wait}\n") } else { format!("{l}\n") })
        .collect();
    std::fs::write(&conf, text).unwrap();
    magvault::config::load_client(&dir).unwrap()
}

/// The mag MAG of project FIELD, staged on the client as a client ingest leaves it: its
/// files and `magcard.txt`. It is made by a second install, so the server has never seen it.
fn staged_mag(s: &Server, cc: &ClientConfig) -> PathBuf {
    let made = server("client-sync-maker");
    project(&made, FIELD, "Field", Kind::Real, None);
    let src = magvault::testkit::mag_on_disk(&made, MAG, FIELD, FILES);
    let dst = cc.staging.join(magvault::testkit::folder(MAG));
    copy_tree(&src, &dst);
    // The ASC MHL a client ingest writes beside the files.
    let files: Vec<(String, u64, i64, String)> = FILES
        .iter()
        .map(|(rel, bytes)| {
            let mtime = std::fs::metadata(dst.join(rel)).unwrap().modified().unwrap();
            let mtime = mtime.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
            (rel.to_string(), bytes.len() as u64, mtime, magvault::hash::c4_of_bytes(bytes))
        })
        .collect();
    let entries: Vec<magvault::mhl::Entry> = files
        .iter()
        .map(|(rel, size, mtime, c4)| magvault::mhl::Entry { rel, size: *size, mtime: *mtime, c4 })
        .collect();
    let now = magvault::time::now_secs();
    magvault::mhl::write_initial(&dst, &magvault::testkit::folder(MAG), &entries, now, now, "test-host").unwrap();
    project(s, FIELD, "Field", Kind::Real, None);
    dst
}

fn copy_tree(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), &to).unwrap();
        }
    }
}

fn on_server(s: &Server) -> bool {
    magvault::mag::store::all(&s.db).unwrap().iter().any(|m| m.id == MAG)
}

fn pending(cc: &ClientConfig) -> Vec<String> {
    magvault::client::staging::pending(&cc.staging)
}

#[test]
fn a_mag_waits_while_the_committer_is_down_and_is_committed_once_it_is_back() {
    fake_rsync();
    let s = server("client-sync-down");
    let cc = client(&s, 1);
    staged_mag(&s, &cc);
    let r = magvault::client::sync::run(&cc, &[], None).unwrap();
    assert_eq!((r.synced, r.failed), (0, 1), "the committer is down");
    assert_eq!(pending(&cc), [magvault::testkit::folder(MAG)], "it stays pending");
    assert!(!on_server(&s));
    let _serve = Serve::start(&s);
    let r = magvault::client::sync::run(&cc, &[], None).unwrap();
    assert_eq!((r.synced, r.failed), (1, 0));
    assert!(pending(&cc).is_empty(), "the server confirmed it");
    assert!(on_server(&s), "committed into the database");
}

/// A field set of two folders that holds the mag, which waits on it.
fn field_set(s: &Server, mag: &Path) -> PathBuf {
    use magvault::fieldset::{BackupFile, MagEntry, MagState, Role};
    let roots = s.root.join("drives");
    for (role, name) in [(Role::Master, "FIELD-A_M"), (Role::Slave, "FIELD-A_S")] {
        let folder = magvault::testkit::folder(MAG);
        copy_tree(mag, &roots.join(name).join(&folder));
        let list = BackupFile {
            role,
            set_id: "11111111-2222-4333-8444-555555555555".into(),
            set_size: 1 << 30,
            label: "FIELD-A".into(),
            created: "2026-12-30T10:00:00Z".into(),
            host: "field1".into(),
            mags: vec![MagEntry { folder, state: MagState::Pending, updated: "2026-12-30T10:00:00Z".into() }],
        };
        list.save(&roots.join(name)).unwrap();
    }
    roots
}

fn waits_on_drives(roots: &Path) -> bool {
    let list = |d: &str| magvault::fieldset::BackupFile::load(&roots.join(d)).unwrap().unwrap().pending();
    list("FIELD-A_M") + list("FIELD-A_S") > 0
}

#[test]
fn a_mag_that_another_login_sent_is_marked_after_the_server_compared_its_files() {
    fake_rsync();
    let s = server("client-sync-asked");
    let cc = client(&s, 60);
    let mag = staged_mag(&s, &cc);
    let roots = field_set(&s, &mag);
    let _serve = Serve::start(&s);
    // Sent from somewhere that cannot write these drives: here, from staging alone.
    assert_eq!(magvault::client::sync::run(&cc, &[], None).unwrap().synced, 1);
    std::fs::remove_dir_all(&mag).unwrap();
    assert!(waits_on_drives(&roots));

    // Another file by that name on the drives: no yes from the server, and it waits.
    let folder = magvault::testkit::folder(MAG);
    let card = roots.join("FIELD-A_M").join(&folder).join("magcard.txt");
    let right = std::fs::read_to_string(&card).unwrap();
    let hash = magvault::magcard::MagCard::parse(&right).unwrap().manifest[0].sha256.clone();
    std::fs::write(&card, right.replace(&hash, &"0".repeat(64))).unwrap();
    let r = magvault::client::sync::run(&cc, std::slice::from_ref(&roots), None).unwrap();
    assert_eq!((r.synced, r.failed), (0, 1), "the files are not the server's");
    assert!(waits_on_drives(&roots));

    // The same files: marked, and only the cards went over.
    std::fs::write(&card, right).unwrap();
    let clip =
        magvault::magcard::MagCard::parse(&std::fs::read_to_string(&card).unwrap()).unwrap().manifest[0].rel.clone();
    std::fs::remove_file(roots.join("FIELD-A_M").join(&folder).join(clip)).unwrap();
    let r = magvault::client::sync::run(&cc, std::slice::from_ref(&roots), None).unwrap();
    assert_eq!((r.synced, r.failed), (1, 0));
    assert!(!waits_on_drives(&roots));
}

#[test]
fn a_camera_the_server_refuses_is_not_uploaded_and_stays_pending() {
    fake_rsync();
    let s = server("client-sync-camera");
    let cc = client(&s, 1);
    let dir = staged_mag(&s, &cc);
    let card = dir.join(magvault::magcard::FILE_NAME);
    let text = std::fs::read_to_string(&card).unwrap().replace("gamma: S-Log2", "gamma: HLG");
    std::fs::write(&card, text).unwrap();
    let _serve = Serve::start(&s);
    let r = magvault::client::sync::run(&cc, &[], None).unwrap();
    assert_eq!((r.synced, r.failed), (0, 1));
    assert_eq!(pending(&cc).len(), 1);
    let upload = magvault::layout::CLIENT_SPOOL.at(&s.cfg).join("dit-a").join(magvault::testkit::folder(MAG));
    assert!(!upload.exists(), "nothing uploaded");
    let log = common::log_text(&cc.logs);
    assert!(log.contains("not uploaded: gamma \"HLG\""), "{log}");
}

#[test]
fn an_upload_that_fails_stays_pending_and_is_sent_by_the_next_sync() {
    fake_rsync();
    let s = server("client-sync-upload");
    let cc = client(&s, 1);
    staged_mag(&s, &cc);
    let _serve = Serve::start(&s);
    // The key's upload folder cannot be made: a file stands in its place.
    let mine = magvault::layout::CLIENT_SPOOL.at(&s.cfg).join("dit-a");
    let _ = std::fs::remove_dir_all(&mine);
    std::fs::write(&mine, "in the way").unwrap();
    let r = magvault::client::sync::run(&cc, &[], None).unwrap();
    assert_eq!((r.synced, r.failed), (0, 1));
    assert_eq!(pending(&cc).len(), 1);
    std::fs::remove_file(&mine).unwrap();
    let r = magvault::client::sync::run(&cc, &[], None).unwrap();
    assert_eq!((r.synced, r.failed), (1, 0));
    assert!(on_server(&s));
}

#[test]
fn a_list_the_gate_cannot_read_leaves_the_clients_cache_as_it_was() {
    fake_rsync();
    let s = server("client-sync-list");
    let cc = client(&s, 1);
    project(&s, FIELD, "Field", Kind::Real, None);
    let _serve = Serve::start(&s);
    let projects = magvault::layout::CLIENT_ANSWERS.at(&s.cfg).join(magvault::layout::List::Projects.file_name());
    let end = Instant::now() + Duration::from_secs(10);
    while !std::fs::read_to_string(&projects).is_ok_and(|t| t.contains(FIELD)) {
        assert!(Instant::now() < end, "serve did not publish the project");
        std::thread::sleep(Duration::from_millis(50));
    }
    let t = magvault::client::Transport::new(&cc).unwrap();
    let names = |cc: &ClientConfig| -> Vec<String> {
        magvault::client::projects(cc, Some(&t)).into_iter().map(|k| k.name).collect()
    };
    assert_eq!(names(&cc), ["Field"], "read and cached");
    drop(_serve);
    // The list is there but cannot be read (a folder in its place: the tests may run as root).
    std::fs::remove_file(&projects).unwrap();
    std::fs::create_dir(&projects).unwrap();
    assert!(t.projects().is_err(), "the gate refuses, it does not answer an empty list");
    assert_eq!(names(&cc), ["Field"], "the cache is kept, so no duplicate temp is made");
}

/// The client's sender until serve has answered everything.
fn deliver(cc: &ClientConfig, t: &magvault::client::Transport) -> Vec<String> {
    let (outbox, mut sender) = (magvault::client::outbox::Outbox::of(cc), magvault::client::outbox::Sender::default());
    let mut refused = Vec::new();
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let turn = sender.turn(t, &outbox).unwrap();
        refused.extend(turn.refused);
        if turn.waiting == 0 {
            return refused;
        }
        assert!(Instant::now() < end, "serve did not answer");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Fetch the catalogue until `ready`.
fn fetch_until(cc: &ClientConfig, t: &magvault::client::Transport, ready: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        // Not published yet: tried again.
        let _ = magvault::client::logging::fetch(cc, t);
        if ready() {
            return;
        }
        assert!(Instant::now() < end, "the catalogue did not come");
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[test]
fn what_is_logged_without_a_server_reaches_it_later_unless_another_logger_has_the_mag() {
    use magvault::claims::{self, Holder, Whose};
    use magvault::client::logging::load;
    use magvault::client::outbox::{Outbox, State};
    use magvault::cliplog::{Size, Value};
    fake_rsync();
    let s = server("client-logging-sync");
    project(&s, FIELD, "Field", Kind::Real, None);
    magvault::testkit::mag_on_disk(&s, MAG, FIELD, FILES);
    let cc = client(&s, 1);
    let t = magvault::client::Transport::new(&cc).unwrap();
    let clip = magvault::testkit::clip_id(MAG, 0);
    let size = |v| magvault::projects::Request::log_items(vec![clip.clone()], vec![Value::Size(Some(v))]).unwrap();
    let on_server = || magvault::mag::store::clip_log(&s.db, &clip).unwrap().unwrap().size;
    let shown = || {
        let mag = load(&cc).mags[0].mag.clone();
        magvault::client::logging::load_clips(&cc, &mag).unwrap().clips[0].saved.size
    };
    let mut serve = Serve::start(&s);
    // The key's first call makes its upload folder; serve then makes its inbox.
    t.ping().unwrap();
    std::fs::create_dir_all(magvault::layout::CLIENT_SPOOL.at(&s.cfg).join("dit-a")).unwrap();
    fetch_until(&cc, &t, || load(&cc).mags.len() == 1);
    let inbox = magvault::layout::ClientRequests::of(&s.cfg).folder("dit-a");
    let end = Instant::now() + Duration::from_secs(10);
    while !inbox.is_dir() {
        assert!(Instant::now() < end, "serve made no inbox");
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(serve);
    let (outbox, mag) = (Outbox::of(&cc), load(&cc).mags[0].mag.clone());
    outbox.add(&mag, &size(Size::Wide)).unwrap();
    outbox.add(&mag, &size(Size::Tight)).unwrap();
    assert_eq!((shown(), on_server()), (Some(Size::Tight), None), "here at once");
    serve = Serve::start(&s);
    assert_eq!(deliver(&cc, &t), [""; 0]);
    assert_eq!((shown(), on_server()), (Some(Size::Tight), Some(Size::Tight)));
    fetch_until(&cc, &t, || outbox.entries().unwrap().is_empty());
    assert_eq!(shown(), Some(Size::Tight), "from the copy now");
    assert_eq!(load(&cc).mags[0].claim.as_ref().map(|c| c.holder.name.clone()).as_deref(), Some("dit-a"));
    // Its claim ran out and another logger took the mag: refused, kept, and sent again later.
    let (box_, folder, now) =
        (claims::folder(&s.cfg).unwrap(), magvault::testkit::folder(MAG), magvault::time::now_secs());
    claims::end(&box_, &folder, Whose::Any, now).unwrap();
    claims::take(&box_, &folder, &Holder::key("dit-b"), 4, now).unwrap();
    outbox.add(&mag, &size(Size::Wide)).unwrap();
    let refused = deliver(&cc, &t);
    assert!(refused.len() == 1 && refused[0].contains("being logged by dit-b"), "{refused:?}");
    let kept = outbox.entries().unwrap();
    assert!(matches!(&kept[0].state, State::Refused(_)) && shown() == Some(Size::Tight));
    claims::end(&box_, &folder, Whose::Any, now).unwrap();
    outbox.again(&kept[0]).unwrap();
    assert_eq!(deliver(&cc, &t), [""; 0]);
    assert_eq!(on_server(), Some(Size::Wide));
    drop(serve);
}
