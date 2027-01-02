//! Fixtures for the client TUI's tests (each file holds the tests of its own code): key
//! scripts on ratatui's TestBackend go into `App::on_key`, the screen is drawn into a test
//! buffer and searched. No terminal, no drives, no sudo.
//! `MAGVAULT_TUI_DUMP=<dir>` writes every checked screen as text for review.

use super::app::{Action, App, Pane};
use super::data::{DriveRow, Preview, ServerState, Snapshot};
use super::view;
use crate::cardinfo::Requirements;
use crate::client::temps::{Known, Lock, Temp};
use crate::discover::{Card, Volume};
use crate::fieldset::{Candidate, Disk, FieldSet, MagEntry, MagState, SetStatus};
use crate::profiles::parse_camera;
use crate::projects::Kind;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::path::{Path, PathBuf};

pub(super) const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
pub(super) const GB: u64 = 1_000_000_000;

pub(super) use crate::tui::testing::{ch, key};

pub(super) fn press(app: &mut App, keys: &[KeyEvent]) -> Vec<Action> {
    keys.iter().filter_map(|k| app.on_key(*k)).collect()
}

pub(super) fn screen(app: &App, w: u16, h: u16, name: &str) -> String {
    crate::tui::testing::render(w, h, name, |f| view::draw(f, app))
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
        unread_set: false,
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
        access: crate::fieldset::Access::default(),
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
    s.server = ServerState::Ready("magvaultclient@archive".into());
    s.staging_usage = (0, 258 * GB);
    s.cards = vec![card("A7SIII_128")];
    s.dump = vec![crate::client::staging::DumpStatus::NotDumped];
    s.cameras = vec![camera()];
    s.projects = vec![real("cce28b9f-0000-4000-8000-000000000001", "CardTestFix")];
    s.lists = crate::ingest::PickLists {
        locations: vec![crate::lists::Location {
            name: "Maasai-Mara".into(),
            state: crate::lists::State::InUse,
            added_at: "t".into(),
            added_by: "w".into(),
        }],
        people: vec![crate::lists::Person {
            id: "cce28b9f-0000-4000-8000-0000000000b1".into(),
            name: "Anna Kirui".into(),
            added_at: "t".into(),
            added_by: "w".into(),
        }],
        why_short: String::new(),
        synced: None,
    };
    s.drives = vec![
        disk("/dev/sdb", 64 * GB, "NEW_64"),
        disk("/dev/sdc", 128 * GB, "NEW_128"),
        disk("/dev/sde", 32 * GB, "NEW_32"),
        DriveRow::Disk(Candidate {
            path: "/dev/sdf".into(),
            disk: Err("/dev/sdf already holds ZFS data. Magvault will not erase it. Use another drive.".into()),
            unread_set: false,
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
        clips: vec![Clip { file: 0, info: info(), photo: None }, Clip { file: 1, info: info(), photo: None }],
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
        missing: Vec::new(),
        kind: "video".into(),
        says: Default::default(),
        dump: None,
        fingerprint: String::new(),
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
    // Where it was shot: picked in Details (D37); the pickers have their own test.
    app.details.location = Some("Maasai-Mara".into());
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

/// The screen on a mag with two clips that are not logged.
pub(super) fn logging() -> App {
    use crate::cliplog::view::{LogData, MagClips};
    use crate::tui::logging::tests::{clip_row, mag_row, MAG, OTHER};
    use crate::tui::logging::Fresh;
    let mut a = App::new(snapshot(), Vec::new());
    assert!(matches!(press(&mut a, &[ch('g')]).as_slice(), [Action::Logging(super::logging::LogAct::Open)]));
    let mags = vec![mag_row(MAG, "2026_12_01_ACME_FX6_Mag01", 2), mag_row(OTHER, "2026_11_30_ACME_FX6_Mag02", 1)];
    a.logbook.set_data(LogData { mags, lists: crate::testkit::lists(), error: None });
    let clips = (1..=2).map(|n| clip_row(n, Default::default())).collect();
    a.logbook.set_clips(MAG, MagClips { clips, ..MagClips::default() }, Fresh::Current);
    press(&mut a, &[key(KeyCode::Enter)]);
    a
}

/// PLAN.md D8: `?` is the help where no text is typed.
#[test]
fn the_question_mark_is_the_help_unless_a_text_is_typed() {
    use super::app::{Popup, Screen};
    let mut a = logging();
    press(&mut a, &[ch('?')]);
    assert!(matches!(a.popup, Some(Popup::Help(Screen::Logging))));
    a.popup = None;
    press(&mut a, &[ch('d'), ch('?')]);
    assert!(a.popup.is_none(), "it is part of the description");
    for s in [Screen::Dashboard, Screen::Ingest, Screen::JobCard] {
        let mut a = App::new(snapshot(), Vec::new());
        a.screen = s;
        press(&mut a, &[ch('?')]);
        assert!(matches!(a.popup, Some(Popup::Help(on)) if on == s), "{s:?}");
    }
}

/// Ingest and the job card; the Dashboard's letters are its modules' own.
#[test]
fn the_clients_keys_lines_are_in_the_table_of_letters() {
    for s in [super::app::Screen::Ingest, super::app::Screen::JobCard] {
        let mut a = App::new(snapshot(), Vec::new());
        a.screen = s;
        for (w, h) in [(150, 42), (120, 36)] {
            let shot = screen(&a, w, h, "letters");
            for keys in shot.lines().rev().take(2) {
                assert_eq!(crate::tui::testing::unlisted_letters(keys), Vec::<String>::new(), "{s:?} {w}x{h}");
            }
        }
    }
}
