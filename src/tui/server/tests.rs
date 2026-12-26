//! Fixtures for the server TUI's tests (an app with projects, an admin app with jobs, keys,
//! the drawn screen as text) and the tests that span keys and screens.

use super::*;
use crate::projects::Counts;

pub(in crate::tui) use crate::tui::testing::{ch, key};
pub(in crate::tui) fn press(app: &mut App, keys: &[KeyEvent]) -> Vec<Action> {
    keys.iter().filter_map(|k| app.on_key(*k)).collect()
}
pub(in crate::tui) fn screen(app: &App, w: u16, h: u16) -> String {
    crate::tui::testing::render(w, h, "server", |f| draw(f, app))
}
pub(super) fn project(id: u8, name: &str, kind: Kind, open: bool, fps: Option<u32>, mags: i64) -> Project {
    Project {
        id: format!("cce28b9f-0000-4000-8000-0000000000{id:02x}"),
        name: name.into(),
        kind,
        open,
        requirements: Requirements { fps, ..Default::default() },
        notes: String::new(),
        created_at: "2026-12-02T10:00:00Z".into(),
        approved_at: String::new(),
        approved_by: String::new(),
        merged_into: String::new(),
        mags,
    }
}
pub(in crate::tui) fn app() -> App {
    let mut a = App::new("magvault-producer", true);
    a.set_data(Data {
        projects: vec![
            project(1, "ACME", Kind::Real, true, Some(25), 3),
            project(2, "Night", Kind::Temp, true, Some(25), 2),
            project(3, "Old", Kind::Real, false, None, 1),
        ],
        serve: Some(crate::gate::ServeState::Alive),
        counts: Counts { open_real: 1, temps: 1, temp_mags: 2, closed: 1, queued_jobs: 3 },
        ..Default::default()
    });
    a
}

pub(super) fn job(n: u8, kind: &str, status: &str, folder: &str) -> crate::encoder::queue::Job {
    crate::encoder::queue::Job {
        id: format!("aa{n:02x}0000-0000-4000-8000-000000000000"),
        kind: kind.parse().unwrap(),
        status: status.parse().unwrap(),
        folder: folder.into(),
        mag_id: format!("cc{n:02x}0000-0000-4000-8000-000000000000"),
        name: folder.into(),
        project: "ACME".into(),
        profile: if kind == "320p" { "default-320p".into() } else { "prores-lt".into() },
        clips_total: 4,
        clips_done: if status == "running" { 1 } else { 0 },
        progress: if status == "running" { 37 } else { 0 },
        error: if status == "failed" {
            "1 of 4 clip(s) failed; first: A001.mov: Unknown encoder 'nope'".into()
        } else {
            String::new()
        },
        output_root: format!("proxies/db/{folder}"),
        ..Default::default()
    }
}
pub(super) fn admin() -> App {
    let mut a = App::new("magvault", false);
    a.set_data(Data {
        jobs: vec![
            job(1, "320p", "running", "2026-12-02_A001"),
            job(2, "320p", "queued", "2026-12-02_A002"),
            job(3, "custom", "failed", "2026-12-02_A003"),
            job(4, "320p", "done", "2026-12-01_A009"),
        ],
        backend: "CPU · default-320p (GPU not usable: /dev/dri/renderD128: No such file or directory)".into(),
        defaults: vec!["320p CPU  default-320p".into(), "320p GPU  default-320p-gpu".into()],
        profiles: vec![
            ("default-320p".into(), "proxy".into(), "libx264 · 320p · crf 23 · mp4".into()),
            ("prores-lt".into(), "delivery".into(), "prores_ks · mov".into()),
        ],
        mags: vec![super::app::JobMag {
            id: "m1".into(),
            folder: "2026-12-02_A001".into(),
            name: "2026_12_02_ACME_FS5_Mag01".into(),
            project: "ACME".into(),
            clips: 3,
        }],
        serve: Some(crate::gate::ServeState::Alive),
        ..Default::default()
    });
    a
}

#[test]
fn encoder_queue_and_actions() {
    let mut a = admin();
    press(&mut a, &[ch('t')]);
    let s = screen(&a, 150, 42);
    for want in [
        "Queue · running · depth 1",
        "Active",
        "37%  1/4 clip(s)",
        "Waiting",
        "2026-12-02_A002",
        "prio +0",
        "Failed",
        "Unknown encoder 'nope'",
        "Finished (latest)",
        "GPU not usable",
        "320p GPU  default-320p-gpu",
        "no audio downmix",
    ] {
        assert!(s.contains(want), "encoder misses {want:?}\n{s}");
    }
    // Retry is refused on a running job; priority goes up on it.
    assert_eq!(press(&mut a, &[ch('r')]), [Action::Refresh], "r refreshes, as on every screen");
    press(&mut a, &[ch('R')]);
    assert!(matches!(&a.popup, Some(Popup::Message(m)) if m[0].contains("retry is for a failed or cancelled job")));
    press(&mut a, &[key(KeyCode::Esc)]);
    let acts = press(&mut a, &[ch('+')]);
    let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
    assert_eq!((r[0].action.as_str(), r[0].encoder().unwrap().priority), ("job-priority", Some(1)));
    // Cancel the waiting job: confirm first.
    press(&mut a, &[key(KeyCode::Down), ch('c')]);
    assert!(matches!(&a.popup, Some(Popup::Confirm { .. })));
    let acts = press(&mut a, &[ch('y')]);
    let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
    assert_eq!(
        (r[0].action.as_str(), r[0].encoder().unwrap().job.as_str()),
        ("job-cancel", a.data.jobs[1].id.as_str())
    );
    // Retry the failed one; re-queue the done one.
    a.requests = Default::default();
    assert!(press(&mut a, &[key(KeyCode::Down), ch('R')]).is_empty(), "retry asks first");
    assert!(matches!(&a.popup, Some(Popup::Confirm { text, .. }) if text[0].starts_with("Retry ")));
    let acts = press(&mut a, &[ch('y')]);
    assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::JobRetry));
    a.requests = Default::default();
    press(&mut a, &[key(KeyCode::Down), ch('u')]);
    assert!(
        matches!(&a.popup, Some(Popup::Confirm { text, .. }) if text[1].contains("All 4 clip(s) are encoded again"))
    );
    press(&mut a, &[key(KeyCode::Esc)]);
    let acts = press(&mut a, &[ch('p')]);
    assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::EncoderPause));
    a.requests = Default::default();
    let acts = press(&mut a, &[ch('e')]);
    assert!(
        matches!(acts.as_slice(), [Action::Profiles(super::profiles::ProfAct::Load)]),
        "e opens the encoder profiles"
    );
    assert_eq!(a.screen, Screen::Profiles);
}

const SCREENS: [Screen; 11] = [
    Screen::Dashboard,
    Screen::Projects,
    Screen::Encoder,
    Screen::Logging,
    Screen::Library,
    Screen::Bins,
    Screen::Settings,
    Screen::Logs,
    Screen::Keys,
    Screen::Zmag,
    Screen::Profiles,
];

/// PLAN.md D8: a shared key does its one thing on a screen, or nothing. In Logging only, `[`
/// and `]` jump in the clip, as `Space` plays and the digits set the shot (D60).
#[test]
fn no_screen_gives_a_shared_key_another_meaning() {
    for s in SCREENS {
        let mut a = admin();
        a.screen = s;
        assert!(press(&mut a, &[ch('?')]).is_empty());
        assert!(matches!(a.popup, Some(Popup::Help)), "? is the help on {s:?}");
        a.popup = None;
        let theirs = |c| match c {
            'q' => s == Screen::Dashboard,
            '/' => s == Screen::Library,
            _ => s == Screen::Logging,
        };
        for c in ['q', '/', '[', ']'].into_iter().filter(|c| !theirs(*c)) {
            let before = screen(&a, 150, 42);
            assert!(press(&mut a, &[ch(c)]).is_empty(), "{c} on {s:?}");
            assert_eq!(screen(&a, 150, 42), before, "{c} on {s:?}");
        }
    }
}

#[test]
fn a_list_is_walked_by_pages_and_to_its_ends() {
    let mut a = admin();
    a.screen = Screen::Encoder;
    press(&mut a, &[key(KeyCode::End)]);
    assert_eq!(a.jsel, 3);
    press(&mut a, &[key(KeyCode::Up), key(KeyCode::Home)]);
    assert_eq!(a.jsel, 0);
    press(&mut a, &[key(KeyCode::PageDown)]);
    assert_eq!(a.jsel, 3);
}

#[test]
fn every_help_offers_the_about_page_and_f2_opens_it() {
    let mut a = admin();
    for s in SCREENS {
        a.screen = s;
        a.popup = Some(Popup::Help);
        let txt = screen(&a, 120, 36);
        assert!(txt.contains("F2 About Magvault: version, licence, third-party software"), "{s:?}\n{txt}");
        // One closing line, last, from the popup (a help text has none of its own).
        let (_, lines, _) = crate::tui::widgets::help_popup(super::view::screen_help(&a));
        let words: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        assert_eq!(words.iter().filter(|l| l.contains("any key closes")).count(), 1, "{s:?}: {words:?}");
        assert_eq!(words.last().map(String::as_str), Some("  any key closes"), "{s:?}");
    }
    a.screen = Screen::Dashboard;
    a.popup = Some(Popup::Help);
    assert!(press(&mut a, &[key(KeyCode::F(2))]).is_empty());
    assert!(matches!(a.popup, Some(Popup::About)));
    for (w, h) in [(150, 42), (120, 36)] {
        let txt = screen(&a, w, h);
        for want in ["<     o", "M A G V A U L T", "Copyright  © 2026 Painted Dog TV", "Rust crates", "any key closes"]
        {
            assert!(crate::tui::testing::row_has(&txt, want), "{w}x{h} misses {want:?}\n{txt}");
        }
    }
    assert!(press(&mut a, &[ch('q')]).is_empty(), "q closes the page, it does not quit");
    assert!(a.popup.is_none());
}

#[test]
fn the_header_says_server_and_tells_unknown_from_down() {
    use super::view::server_state;
    use crate::gate::ServeState;
    assert_eq!(server_state(None), "server ?");
    assert_eq!(server_state(Some(&ServeState::Alive)), "server running");
    assert_eq!(server_state(Some(&ServeState::Down("not running".into()))), "server not running: not running");
    let line = "serve state unknown: cannot read .producer-results/serve.alive: Permission denied";
    assert_eq!(
        server_state(ServeState::parse(line).as_ref()),
        "server state unknown: cannot read .producer-results/serve.alive: Permission denied"
    );
}

#[test]
fn one_module_table_gives_the_menu_the_letters_the_keys_line_and_the_admin_rule() {
    use super::{Module, MODULES};
    let letters: std::collections::BTreeSet<char> = MODULES.iter().map(|m| m.key).collect();
    assert_eq!(letters.len(), MODULES.len(), "one letter per module");
    assert!(!letters.contains(&'r') && !letters.contains(&'d') && !letters.contains(&'q'), "not a shared key");
    assert!(!letters.contains(&'f'), "the snapshots");
    let mut p = app();
    assert_eq!(p.menu().len(), 5, "the producer's own five");
    // The keys lines, word for word as they were when written by hand.
    use super::view::dashboard_keys;
    assert_eq!(
        dashboard_keys(&p, 150),
        " m Project manager · g Logging · l Library · e Export bins · v Logs · r refresh · d details · F1 help · q quit"
    );
    let mut a = admin();
    // The admin's ten modules do not fit at 150: the shared keys only, F1 and q kept.
    let k = dashboard_keys(&a, 150);
    assert_eq!(
        k,
        " ↑↓ Enter open · a module's letter opens it · f snapshots · r refresh · d details · F1 help · q quit"
    );
    assert_eq!(dashboard_keys(&a, 200).matches(" · ").count(), 14, "all of it where it fits");
    assert_eq!(dashboard_keys(&p, 100), k.replace("f snapshots · ", ""), "the producer's too, below 107");
    for m in MODULES.iter() {
        // Every admin module is refused to the producer with the table's words.
        if !m.admin_only.is_empty() {
            p.popup = None;
            let act = p.open_module(m.module);
            assert!(
                matches!(&p.popup, Some(Popup::Notice(t, l)) if t == m.name && l[0] == m.admin_only[0]),
                "{}",
                m.name
            );
            assert_eq!(act.is_some(), m.module == Module::Encoder, "only the Encoder tells serve");
        }
        // The admin opens every module by its letter.
        a.screen = Screen::Dashboard;
        a.popup = None;
        press(&mut a, &[ch(m.key)]);
        assert_ne!(a.screen, Screen::Dashboard, "{} opens", m.name);
    }
}
