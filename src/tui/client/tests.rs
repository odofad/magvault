//! Key-script tests on ratatui's TestBackend: keys go into `App::on_key`, the screen is
//! drawn into a test buffer and searched. No terminal, no drives, no sudo.
//! `MAGVAULT_TUI_DUMP=<dir>` writes every checked screen as text for review.

use super::app::{Action, App, Pane, Popup, Screen};
use super::data::{DriveRow, Preview, ServerState, Snapshot};
use super::view;
use crate::cardinfo::Requirements;
use crate::client::client_ingest::Via;
use crate::client::temps::{Known, Lock, Temp};
use crate::discover::{Card, Volume};
use crate::fieldset::{Candidate, Disk, FieldSet, MagEntry, MagState, SetStatus};
use crate::ingest::Kind;
use crate::profiles::parse_camera;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use std::path::{Path, PathBuf};

pub(super) const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
pub(super) const GB: u64 = 1_000_000_000;

pub(super) fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}

pub(super) fn ch(c: char) -> KeyEvent {
    key(KeyCode::Char(c))
}

pub(super) fn press(app: &mut App, keys: &[KeyEvent]) -> Vec<Action> {
    keys.iter().filter_map(|k| app.on_key(*k)).collect()
}

pub(super) fn screen(app: &App, w: u16, h: u16, name: &str) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| view::draw(f, app)).unwrap();
    let buf = t.backend().buffer();
    let mut out = String::new();
    for y in 0..h {
        for x in 0..w {
            out.push_str(buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "));
        }
        out.push('\n');
    }
    if let Ok(dir) = std::env::var("MAGVAULT_TUI_DUMP") {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(Path::new(&dir).join(format!("{name}-{w}x{h}.txt")), &out);
    }
    out
}

pub(super) fn camera() -> crate::profiles::CameraProfile {
    parse_camera(
        Path::new("sony-a7siii.cam"),
        "name: Sony A7S III\nid: sony-a7siii\nvendor: Sony\ncard_layout: DCIM, PRIVATE\nfile_formats: XAVC S, ProRes RAW\n\
         default_format: XAVC S\ngamma: S-Log3, Rec.709\ndefault_gamma: S-Log3\ngamut: S-Gamut3.Cine\ndefault_gamut: S-Gamut3.Cine\n",
    )
    .unwrap()
}

pub(super) fn card(name: &str) -> Card {
    Card {
        volume: Volume {
            mount: PathBuf::from(format!("/media/op/{name}")),
            device: "/dev/sdd1".into(),
            fstype: "exfat".into(),
        },
        layout: "Sony XAVC (PRIVATE/M4ROOT)".into(),
        camera: Some(("sony-a7siii".into(), "Sony A7S III".into())),
        model_hint: None,
        files: 22,
        bytes: 106_800_000,
        problem: None,
        fingerprint: Some("f".repeat(64)),
        identity: Some(format!("disk:{name}-UUID:64000000000")),
    }
}

pub(super) fn disk(path: &str, size: u64, label: &str) -> DriveRow {
    DriveRow::Disk(Candidate {
        path: path.into(),
        disk: Ok(Disk {
            path: path.into(),
            size,
            label: label.into(),
            model: "ST500LM021".into(),
            mounts: vec![PathBuf::from(format!("/media/op/{label}"))],
            backup: None,
        }),
    })
}

pub(super) fn set(label: &str, state: Option<MagState>) -> FieldSet {
    FieldSet {
        set_id: "11111111-2222-4333-8444-555555555555".into(),
        label: label.into(),
        set_size: 320 * GB,
        master: Some(PathBuf::from(format!("/media/op/{label}_M"))),
        slave: Some(PathBuf::from(format!("/media/op/{label}_S"))),
        mags: state
            .map(|s| vec![MagEntry { folder: F1.into(), state: s, updated: "2026-11-27T00:00:00Z".into() }])
            .unwrap_or_default(),
        status: SetStatus::Valid,
    }
}

pub(super) fn real(id: &str, name: &str) -> Known {
    Known { id: id.into(), name: name.into(), kind: Kind::Real, lock: Lock::Real }
}

pub(super) const TEMP_ID: &str = "cce28b9f-0000-4000-8000-00000000000f";

/// What the TUI's main loop does with `SaveTemp`: the store creates it with this id.
pub(super) fn saved(name: &str, req: Requirements, notes: &str) -> Temp {
    Temp {
        id: TEMP_ID.into(),
        name: name.into(),
        req,
        created_at: "2026-12-02T10:00:00Z".into(),
        mags: Vec::new(),
        notes: notes.into(),
    }
}

pub(super) fn snapshot() -> Snapshot {
    let mut s = Snapshot::empty(PathBuf::from("/home/op/mvclient/staging"));
    s.server = ServerState::Ready("magvaultclient@courage".into());
    s.cards = vec![card("A7SIII_128")];
    s.dump = vec![crate::client::staging::DumpStatus::NotDumped];
    s.cameras = vec![camera()];
    s.projects = vec![real("cce28b9f-0000-4000-8000-000000000001", "CardTestFix")];
    s.drives = vec![
        disk("/dev/sdb", 64 * GB, "NEW_64"),
        disk("/dev/sdc", 128 * GB, "NEW_128"),
        disk("/dev/sde", 32 * GB, "NEW_32"),
        DriveRow::Disk(Candidate {
            path: "/dev/sdf".into(),
            disk: Err("/dev/sdf has an existing ZFS signature; wipe it first (wipefs), then Prepare".into()),
        }),
    ];
    s
}

/// Two 25 fps UHD XAVC clips, 11:30 and 15:43 local time on 30/04/2011.
pub(super) fn summary() -> crate::cardinfo::Summary {
    use crate::probe::{Clip, MediaInfo, Probe, ProbedFile, Role};
    let local = |h: i64, m: i64| {
        // 2011-04-30 hh:mm in the machine's zone (the test reads it back in local time).
        let utc = crate::time::days_from_civil(2011, 4, 30) * 86_400 + h * 3600 + m * 60;
        let (_, _, _, lh, lm, _) = crate::time::local(utc);
        utc - ((lh as i64 * 60 + lm as i64) - (h * 60 + m)) * 60
    };
    let info = || MediaInfo {
        fps: Some("25/1".into()),
        width: Some(3840),
        height: Some(2160),
        codec: Some("h264".into()),
        profile: Some("High".into()),
        ..Default::default()
    };
    let f = |rel: &str, t: i64, clip: usize| ProbedFile {
        rel: rel.into(),
        abs: PathBuf::new(),
        size: 25_001_000,
        mtime: t,
        role: Role::Media,
        clip: Some(clip),
    };
    let p = Probe {
        root: PathBuf::new(),
        files: vec![
            f("PRIVATE/M4ROOT/CLIP/C0001.MP4", local(11, 30), 0),
            f("PRIVATE/M4ROOT/CLIP/C0002.MP4", local(15, 43), 1),
        ],
        clips: vec![Clip { file: 0, info: info() }, Clip { file: 1, info: info() }],
        total_bytes: 50_002_000,
    };
    crate::cardinfo::summarize(&p)
}

pub(super) fn preview(path: &Path) -> Preview {
    let _ = path;
    Preview {
        summary: summary(),
        total: 50_002_000,
        camera: Ok("sony-a7siii".into()),
        shoot: Some(("2011-04-30".into(), "earliest file modification time".into())),
        model_hint: Some("ILCE-7M3 (clip sidecar XML)".into()),
        mixed: Vec::new(),
        ffprobe: true,
    }
}

/// Dashboard → Ingest, the card picked and probed.
pub(super) fn in_ingest_with_card() -> App {
    let mut app = App::new(snapshot(), Vec::new());
    press(&mut app, &[ch('i')]);
    let acts = press(&mut app, &[key(KeyCode::Enter)]);
    let path = PathBuf::from("/media/op/A7SIII_128");
    assert!(matches!(acts.as_slice(), [Action::Probe(p)] if *p == path), "{acts:?}");
    app.set_preview(path.clone(), Ok(preview(&path)));
    app
}

pub(super) fn to_targets_row(app: &mut App, row: usize) {
    while app.pane != Pane::Targets {
        press(app, &[key(KeyCode::Tab)]);
    }
    for _ in 0..10 {
        press(app, &[key(KeyCode::Up)]);
    }
    for _ in 0..row {
        press(app, &[key(KeyCode::Down)]);
    }
}

#[test]
fn targets_map_to_ingest_routes_and_warn_without_backup() {
    let mut s = snapshot();
    s.sets = vec![set("TESTSET1", None)];
    let mut app = App::new(s, Vec::new());
    press(&mut app, &[ch('i')]);
    assert!(screen(&app, 150, 42, "targets")
        .contains("[!] No field backup selected: keep the card until the server confirms."));
    to_targets_row(&mut app, 2); // the set row
    press(&mut app, &[key(KeyCode::Enter)]);
    assert_eq!(app.use_set.as_deref(), Some("TESTSET1"));
    assert!(app.target_warning().is_none());
    assert_eq!(app.route().unwrap(), (Via::Staging, true), "staging + set = --mirror-set");
    to_targets_row(&mut app, 0);
    press(&mut app, &[key(KeyCode::Enter)]); // staging off
    assert_eq!(app.route().unwrap(), (Via::Set, false), "set only = --via set");
    to_targets_row(&mut app, 2);
    press(&mut app, &[key(KeyCode::Enter)]); // set off
    assert_eq!(app.route().unwrap(), (Via::Direct, false), "server only = --via direct");
    to_targets_row(&mut app, 1);
    press(&mut app, &[key(KeyCode::Enter)]); // server off
    assert!(app.route().is_err());
    assert!(app.missing().iter().any(|m| m.contains("no target")));
}

#[test]
fn small_terminal_asks_to_resize() {
    let app = App::new(snapshot(), Vec::new());
    assert!(screen(&app, 100, 30, "small").contains("Resize the terminal"));
}

#[test]
fn running_step_shows_progress_and_ctrl_c_cancels() {
    use crate::out::Msg;
    let mut app = in_ingest_with_card();
    app.start_job("Pull A7SIII_128");
    app.job_msg(Msg::Line {
        err: true,
        text: format!("copying with rsync → /home/op/mvclient/staging/.incoming/{F1}/"),
    });
    app.job_msg(Msg::Progress { label: "copying".into(), done: 25_000_000, total: 50_000_000 });
    let s = screen(&app, 150, 42, "job-progress");
    for want in [
        "Pull A7SIII_128",
        " copying",
        "25.0 MB / 50.0 MB  (50 %)",
        "copying with rsync → mag 2026-11-26",
        "Ctrl-C cancels",
    ] {
        assert!(s.contains(want), "job popup misses {want:?}\n{s}");
    }
    assert!(!s.contains("/home/op") && !s.contains("aaaaaaaa-bbbb"), "paths and UUIDs only with d\n{s}");
    // While it runs, other keys do nothing; Ctrl-C asks once to stop.
    assert!(press(&mut app, &[ch('p'), key(KeyCode::Esc), ch('o')]).is_empty());
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(matches!(press(&mut app, &[ctrl_c]).as_slice(), [Action::Cancel]));
    assert!(press(&mut app, &[ctrl_c]).is_empty());
    assert!(screen(&app, 150, 42, "job-cancelling").contains("cancelling…"));
    // The step ends: back on Ingest (no "press Enter"), the failure in a popup.
    app.job_done(Err("interrupted by SIGINT; nothing committed".into()));
    assert!(app.job.is_none());
    assert_eq!(app.screen, Screen::Ingest);
    assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0] == "Pull A7SIII_128 failed:"));
}

#[test]
fn committer_down_is_never_shown_as_reachable() {
    let mut s = snapshot();
    s.server = ServerState::CommitterDown("magvaultclient@courage".into(), "no heartbeat for 40 s".into());
    s.staging_pending = vec![F1.into()];
    let mut app = App::new(s, Vec::new());
    let d = screen(&app, 150, 42, "dashboard-committer-down");
    for want in [
        "◐ server up, committer down",
        "1 mag(s) wait for the server. Its committer is down",
        "The server answers but does not commit",
    ] {
        assert!(d.contains(want), "dashboard misses {want:?}\n{d}");
    }
    assert!(!d.contains("reachable") && !d.contains("● server ready"), "{d}");
    press(&mut app, &[ch('i')]);
    let i = screen(&app, 150, 42, "ingest-committer-down");
    assert!(i.contains("Server          server up, committer down — the mag waits locally"), "{i}");
    assert!(i.contains("[!] No backup and server sync not confirmed"), "{i}");
    assert!(!i.contains("reachable"), "{i}");
    press(&mut app, &[ch('d')]);
    assert!(screen(&app, 150, 42, "ingest-committer-down-details").contains("(magvaultclient@courage)"));
}

#[test]
fn plain_wording_hides_paths_uuids_devices() {
    use super::view::scrub;
    let raw = format!("Mag {F1} copied to /home/op/mvclient/staging/{F1} from /dev/sdd1 (project cce28b9f-0000-4000-8000-000000000001).");
    assert_eq!(scrub(&raw, false), "Mag mag 2026-11-26 copied to mag 2026-11-26 from drive (project …).");
    assert_eq!(scrub(&raw, true), raw);
}

#[test]
fn dump_colours_staging_bar_and_clock() {
    use crate::client::staging::DumpStatus;
    let mut s = snapshot();
    s.cards = vec![card("A7SIII_128"), card("RED_256"), card("GENERIC_64")];
    s.dump =
        vec![DumpStatus::Safe { copies: 2 }, DumpStatus::Dumped { copies: 1, server: false }, DumpStatus::NotDumped];
    s.staging_usage = (122_000_000_000, 258_000_000_000);
    s.staging_synced = vec![F1.into()];
    let mut app = App::new(s, Vec::new());
    app.clock = Some(crate::time::days_from_civil(2026, 11, 28) * 86_400 + 12 * 3600);
    press(&mut app, &[ch('i')]);
    let sc = screen(&app, 150, 42, "dump-colours");
    for want in ["● 2 copies · on server", "● dumped · not yet safe", "● not dumped", "122.0 GB used / 258.0 GB free", "1 on server, kept", "No field backup selected: keep the card until the server confirms.  ·  Staging auto-cleans after two backups (can be disabled).", "28/11/2026"] {
        assert!(sc.contains(want), "misses {want:?}\n{sc}");
    }
    assert!(sc.contains("██████"), "space bar\n{sc}");
    // Colours: red, yellow, green dots.
    let mut t = Terminal::new(TestBackend::new(150, 42)).unwrap();
    t.draw(|f| view::draw(f, &app)).unwrap();
    let buf = t.backend().buffer();
    let mut dots = Vec::new();
    for y in 0..42 {
        for x in 0..34 {
            let c = buf.cell((x, y)).unwrap();
            if c.symbol() == "●" {
                dots.push(c.fg);
            }
        }
    }
    use ratatui::style::Color;
    assert_eq!(dots, vec![Color::Green, Color::Yellow, Color::Red], "{dots:?}");
    app.snap.autoclean = false;
    assert!(screen(&app, 150, 42, "autoclean-off").contains("Staging auto-clean is off."));
    app.snap.autoclean = true;
    app.use_set = Some("X".into()); // a set target: no warning, the full rule
    app.snap.sets = vec![set("X", None)];
    app.snap.drives.truncate(1);
    assert!(screen(&app, 150, 42, "autoclean-note").contains(
        "Staging auto-cleans once two backups exist. Can be disabled. Never cleaned if it is the only copy."
    ));
    assert!(screen(&app, 150, 42, "log-visible").contains("┌ Log"), "the Log fits at 150x42 with four targets");
}

#[test]
fn missing_ffprobe_is_said_on_screen() {
    let mut app = in_ingest_with_card();
    let path = PathBuf::from("/media/op/A7SIII_128");
    let mut p = preview(&path);
    p.ffprobe = false;
    app.set_preview(path, Ok(p));
    let s = screen(&app, 150, 42, "no-ffprobe");
    assert!(s.contains("⚠ ffprobe not found: frame rate, resolution, GOP and") && s.contains("set ffprobe: in"), "{s}");
    assert!(app.log.iter().any(|l| l.contains("ffprobe not found")));
}

#[test]
fn recent_activity_reads_daily_logs_only_and_keeps_context_with_its_entry() {
    // Wave 2 item H (Wave 1 retest): a non-Magvault *.log in the logs folder sorted after the
    // dated logs and was shown raw (df output, "…img: OK"); context lines showed on their own.
    let dir = std::env::temp_dir().join(format!("magvault-h-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("2026-12-02.log"), "2026-12-02T09:00:00Z  INFO   ingest    older day\n").unwrap();
    std::fs::write(
        dir.join("2026-12-03.log"),
        "2026-12-03T10:00:00Z  INFO   ingest    Mag A ingested\n\
         Filesystem 1K-blocks Used Available\n\
         2026-12-03T10:05:00Z  ERROR  ingest    Ingest of /media/op/CARD failed; nothing committed\n  \
         rsync: connection unexpectedly closed\n\
         2026-12-03T10:06:00Z  WARN   usb       prepare cancelled\n",
    )
    .unwrap();
    std::fs::write(dir.join("check.log"), "Sony-PXW-FS7.img: OK\n/dev/sda1 100G 50G 50G 50% /\n").unwrap();
    let entries = super::data::recent_log(&dir, 12);
    let lines: Vec<&str> = entries.iter().map(|e| e.line.as_str()).collect();
    assert_eq!(
        lines,
        vec![
            "2026-12-03T10:06:00Z  WARN   usb       prepare cancelled",
            "2026-12-03T10:05:00Z  ERROR  ingest    Ingest of /media/op/CARD failed; nothing committed",
            "2026-12-03T10:00:00Z  INFO   ingest    Mag A ingested",
        ],
        "the dated log only, entries only (the stray line is dropped)"
    );
    assert_eq!(entries[1].context, vec!["rsync: connection unexpectedly closed".to_string()]);
    assert!(super::data::is_daily_log("2026-12-03.log") && !super::data::is_daily_log("check.log"));
    assert!(!super::data::is_daily_log("2026-12-03.log.1") && !super::data::is_daily_log("2026-1-03.log"));
    // On screen: the context line sits right under its entry, indented, never on its own.
    let mut s = snapshot();
    s.activity = entries;
    let app = App::new(s, Vec::new());
    let sc = screen(&app, 150, 42, "activity-context");
    let rows: Vec<&str> = sc.lines().collect();
    let at = rows.iter().position(|r| r.contains("10:05  ✖ Ingest of CARD failed; nothing committed")).expect(&sc);
    assert!(rows[at + 1].contains("          rsync: connection unexpectedly closed"), "{sc}");
    for raw in ["Sony-PXW-FS7.img: OK", "Filesystem 1K-blocks", "older day"] {
        assert!(!sc.contains(raw), "{raw} shown\n{sc}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
