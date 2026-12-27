//! The gate as an SSH forced command runs it (`SSH_ORIGINAL_COMMAND`, the built `magvault`
//! binary): refusals a client key gets are queued for the server log (rulebook §7, Wave 4;
//! regression tests for hardware-test bugs that only the e2e covered).

// Setup helpers stop the test where a step fails (clippy.toml allows unwrap in #[test] fns).
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Output;

const PROJECT: &str = "cce28b9f-0000-4000-8000-000000000001";

/// The gate's spool and results folders, as serve sets them up.
fn gate_dirs(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (spool, results) = (root.join("clients"), root.join("results"));
    std::fs::create_dir_all(&spool).unwrap();
    std::fs::create_dir_all(&results).unwrap();
    std::fs::write(results.join("projects.txt"), format!("{PROJECT} | Night | real\n")).unwrap();
    (root, spool, results)
}

fn gate(spool: &Path, results: &Path, client: &str, command: &str) -> Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_magvault"))
        .args(["gate", "--spool"])
        .arg(spool)
        .arg("--results")
        .arg(results)
        .args(["--client", client])
        .env("SSH_ORIGINAL_COMMAND", command)
        .output()
        .unwrap()
}

/// serve's heartbeat, fresh: it runs and answers from `results`.
fn serve_runs(results: &Path) {
    let beat = format!("alive {} 1 idle\n", magvault::time::now_secs());
    std::fs::write(results.join(magvault::layout::ALIVE_FILE), beat).unwrap();
}

/// The WARN lines the gate queued for the server log.
fn queued_warnings(spool: &Path, client: &str) -> Vec<String> {
    std::fs::read_to_string(spool.join(client).join(magvault::layout::CLIENT_LOG))
        .unwrap_or_default()
        .lines()
        .filter(|l| l.split(' ').nth(1) == Some("WARN"))
        .map(String::from)
        .collect()
}

#[test]
fn an_encoder_command_from_a_client_key_is_refused_and_queued_for_the_server_log() {
    // Hardware test of 5d6f535: the refusal left no line anywhere.
    let (root, spool, results) = gate_dirs("gate-encoder");
    let out = gate(&spool, &results, "dit-a", "magvault encoder pause");
    assert_eq!(out.status.code(), Some(i32::from(magvault::gate::REFUSED_EXIT)));
    let w = queued_warnings(&spool, "dit-a");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("Encoder by client key dit-a refused: "), "{}", w[0]);
    std::fs::write(results.join(magvault::layout::List::Producers.file_name()), "dit-b\n").unwrap();
    assert!(!gate(&spool, &results, "dit-b", "encoder status").status.success(), "a producer key too");
    assert!(queued_warnings(&spool, "dit-b")[0].contains("Encoder by client producer key dit-b refused: "));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_normal_keys_job_card_is_refused_at_the_gate_and_queued_with_the_project_name() {
    // Hardware test of c044c85: a normal key's attempt was not logged.
    let (root, spool, results) = gate_dirs("gate-jobcard");
    serve_runs(&results);
    let out = gate(&spool, &results, "dit-a", &format!("jobcard {PROJECT} fps=50"));
    assert!(!out.status.success());
    let w = queued_warnings(&spool, "dit-a");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("Job card by client key dit-a refused: ") && w[0].ends_with(" (project Night)"), "{}", w[0]);
    let jobcards = spool.join("dit-a").join(magvault::layout::JOBCARD);
    assert!(!jobcards.exists(), "nothing reaches serve");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_producer_keys_job_card_is_refused_at_the_gate_without_a_frame_rate_or_with_serve_down() {
    let (root, spool, results) = gate_dirs("gate-jobcard-producer");
    std::fs::write(results.join(magvault::layout::List::Producers.file_name()), "dit-a\n").unwrap();
    for command in
        [format!("jobcard {PROJECT} res=HD"), format!("jobcard {PROJECT} fps=50"), "jobcard ../x fps=25".into()]
    {
        assert!(!gate(&spool, &results, "dit-a", &command).status.success(), "{command}");
    }
    assert_eq!(queued_warnings(&spool, "dit-a").len(), 3, "each refusal is queued");
    assert!(!spool.join("dit-a").join(magvault::layout::JOBCARD).exists(), "serve is down: nothing sent");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn ping_answers_with_the_committers_state() {
    let (root, spool, results) = gate_dirs("gate-ping");
    let out = gate(&spool, &results, "dit-a", "ping");
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[..2], ["magvault-gate ok dit-a", "serve down: not running"]);
    let clock = lines[2].strip_prefix("time ").and_then(magvault::time::parse_iso).expect("the server's clock");
    assert!((magvault::time::now_secs() - clock).abs() < 10, "{text}");
    assert!(!gate(&spool, &results, "../x", "ping").status.success(), "a bad client label");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_picker_lists_are_served_as_serve_published_them() {
    let (root, spool, results) = gate_dirs("gate-locations");
    let out = gate(&spool, &results, "dit-a", "locations");
    assert!(!out.status.success(), "serve is down: an empty list would empty the client's copy");
    serve_runs(&results);
    let out = gate(&spool, &results, "dit-a", "locations");
    assert!(out.status.success() && out.stdout.is_empty(), "not published yet: nothing, not a refusal");
    let list = "format: magvault-locations/1\nMara | in use | 2026-12-21T09:00:00Z | anna\n";
    std::fs::write(results.join(magvault::lists::LOCATIONS_FILE), list).unwrap();
    let out = gate(&spool, &results, "dit-a", "locations");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), list);
    let people = "format: magvault-people/1\ncce28b9f-0000-4000-8000-000000000001 | Anna Kirui | t | anna\n";
    std::fs::write(results.join(magvault::lists::people::PEOPLE_FILE), people).unwrap();
    assert_eq!(String::from_utf8(gate(&spool, &results, "dit-a", "people").stdout).unwrap(), people);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_unknown_command_is_refused_with_the_protocols_word_on_stderr() {
    let (root, spool, results) = gate_dirs("gate-unknown");
    for command in ["cameras-v9", "rm -rf /"] {
        let out = gate(&spool, &results, "dit-a", command);
        assert_eq!(out.status.code(), Some(i32::from(magvault::gate::REFUSED_EXIT)), "{command}: refused, not failed");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(stderr.contains(magvault::gate::REFUSED), "{command}: {stderr}");
        assert!(out.stdout.is_empty(), "{command}");
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_upload_is_handed_to_rrsync_write_only_into_the_clients_spool() {
    let (root, spool, results) = gate_dirs("gate-rrsync");
    // A stand-in rrsync: says what it was given, and reads the upload from stdin.
    let rrsync = root.join("rrsync");
    std::fs::write(&rrsync, "#!/bin/sh\necho \"rrsync $*\"\ncat\n").unwrap();
    std::fs::set_permissions(&rrsync, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let upload = || {
        let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_magvault"))
            .args(["gate", "--spool"])
            .arg(&spool)
            .arg("--results")
            .arg(&results)
            .args(["--client", "dit-a", "--rrsync"])
            .arg(&rrsync)
            .env("SSH_ORIGINAL_COMMAND", "rsync --server -tre.iLsfxCIvu . 20261201_x/")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        child.stdin.take().unwrap().write_all(b"the upload\n").unwrap();
        child.wait_with_output().unwrap()
    };
    // The stand-in was just written: a process another test forked at that moment may hold
    // it open until it execs ("Text file busy"); that clears at once.
    let mut out = upload();
    for _ in 0..5 {
        if !String::from_utf8_lossy(&out.stderr).contains("Text file busy") {
            break;
        }
        out = upload();
    }
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("rrsync -wo {}\nthe upload\n", spool.join("dit-a").display()),
        "the gate became rrsync: its arguments, and the SSH channel's stdin and stdout"
    );
    let refused = gate(&spool, &results, "dit-a", "rsync --server --sender . x/");
    assert!(!refused.status.success(), "a download is refused before rrsync");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("add --config"), "without the server config");

    // With the server config (Library `p`): read-only, and only the 320p proxies.
    let config = root.join("server/config");
    let init = std::process::Command::new(env!("CARGO_BIN_EXE_magvault"))
        .arg("--config")
        .arg(&config)
        .args(["init", "--root"])
        .arg(root.join("server"))
        .output()
        .unwrap();
    assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_magvault"))
        .arg("--config")
        .arg(&config)
        .args(["gate", "--spool"])
        .arg(&spool)
        .arg("--results")
        .arg(&results)
        .args(["--client", "dit-a", "--rrsync"])
        .arg(&rrsync)
        .env("SSH_ORIGINAL_COMMAND", "rsync --server --sender -tre.iLsfxCIvu --from0 --files-from=- . 20261201_x/")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let proxies = magvault::config::load(&config).unwrap().paths.proxies.join("db");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("rrsync -ro {}\n", proxies.display()));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_command_that_fails_is_not_a_refusal() {
    let (root, spool, results) = gate_dirs("gate-failed");
    let out = gate(&spool, &results, "dit-a", "commit 20261201_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee");
    assert_eq!(out.status.code(), Some(1), "failed (not uploaded), not refused");
    assert!(String::from_utf8(out.stderr).unwrap().contains("has not been uploaded"));
    let _ = std::fs::remove_dir_all(root);
}

/// `gate --reader cuda …`: its status, and what it said on stdout and stderr.
fn reader_gate(root: &std::path::Path, command: &str) -> (Option<i32>, String, String) {
    let run = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_magvault"))
            .args(["gate", "--reader", "cuda", "--kbps", "500", "--mailbox"])
            .arg(root.join("mailbox"))
            .arg("--read")
            .arg(format!("mags={0}/mags,catalogue={0}/readers", root.display()))
            .arg("--rrsync")
            .arg(root.join("rrsync"))
            .env("SSH_ORIGINAL_COMMAND", command)
            .env("PLANTED", "by the client")
            .output()
            .unwrap()
    };
    let mut out = run();
    for _ in 0..5 {
        if !String::from_utf8_lossy(&out.stderr).contains("Text file busy") {
            break;
        }
        out = run();
    }
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code(), text(out.stdout), text(out.stderr))
}

#[test]
fn a_reader_key_copies_its_folders_only_one_at_a_time_and_leaves_its_lines() {
    let (root, ..) = gate_dirs("gate-reader");
    std::fs::create_dir_all(root.join("mailbox")).unwrap();
    for mag in ["Mag18", "Mag19", "broken", "slow", "option"] {
        std::fs::create_dir_all(root.join("mags").join(mag)).unwrap();
    }
    // A stand-in rrsync: says what it was given; a path `slow` takes a while, `broken` fails.
    let script = "#!/bin/sh\necho \"$* | $SSH_ORIGINAL_COMMAND | $PLANTED\"\n\
                  case \"$SSH_ORIGINAL_COMMAND\" in *slow*) sleep 2;; *broken*) exit 23;; *option*) exit 1;; esac\n";
    std::fs::write(root.join("rrsync"), script).unwrap();
    std::fs::set_permissions(root.join("rrsync"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let asked = |path: &str| reader_gate(&root, &format!("rsync --server --sender -te.L . {path}"));
    let (code, out, err) = asked("mags/Mag18/");
    let mags = root.join("mags");
    let want =
        format!("-ro {} | rsync --server --sender -te.L --bwlimit=500 --timeout=1800 . Mag18/ | \n", mags.display());
    assert_eq!((code, out.as_str(), err.as_str()), (Some(0), want.as_str(), ""), "nothing of the client's environment");
    let (code, _, err) = asked("mags/broken");
    assert!(code == Some(23) && err.contains("--exclude=.magvault"), "rsync's own status, and what may be the cause");
    assert_eq!(asked("mags/option").0, Some(1));
    assert!(asked("mags/Mag99").2.contains("mags/Mag99 is not on the server"));
    assert_eq!(reader_gate(&root, "").0, Some(1), "no command");
    let (code, out, err) = asked("proxies/db/");
    assert_eq!((code, out.as_str()), (Some(i32::from(magvault::gate::REFUSED_EXIT)), ""));
    assert!(err.contains(magvault::gate::REFUSED) && err.contains("(mags/, catalogue/)"), "{err}");
    std::thread::scope(|s| {
        let slow = s.spawn(|| asked("mags/slow"));
        std::thread::sleep(std::time::Duration::from_millis(700));
        let (code, _, err) = asked("mags/Mag19");
        assert!(code == Some(1) && err.contains("one transfer at a time"), "{code:?} {err}");
        assert_eq!(reader_gate(&root, "folders").0, Some(0), "asking is no transfer");
        assert_eq!(slow.join().unwrap().0, Some(0));
    });
    let lines = std::fs::read_to_string(root.join("mailbox/cuda").join(magvault::layout::CLIENT_LOG)).unwrap();
    for want in [
        "INFO read mags/Mag18/ (0 s)",
        "WARN reading mags/broken ended with status 23",
        "WARN reading mags/option refused by rrsync, an option it does not allow (command: rsync --server",
        "WARN command refused by",
        "WARN mags/Mag99 is not on the server (command:",
        "one transfer at a time, try again later (command:",
        "WARN this key only runs the Magvault gate (command: none)",
    ] {
        assert!(lines.contains(want), "{want}\n{lines}");
    }
    let _ = std::fs::remove_dir_all(root);
}
