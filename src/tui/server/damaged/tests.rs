//! The tests of the damaged-mag screen, as the server TUI draws it.

use super::super::tests::{admin, ch, key, press, screen};
use super::*;
use crate::zmag::mend::fixtures;
use crate::zmag::mend::shown::View;

pub(super) fn with(m: Damaged) -> App {
    let mut a = admin();
    a.data.damaged = View { mags: vec![m], drives: None };
    press(&mut a, &[ch('h')]);
    a
}

#[test]
fn the_dashboard_says_it_in_plain_words_and_h_shows_the_copies() {
    let mut a = admin();
    press(&mut a, &[ch('h')]);
    assert_eq!((a.screen, a.status.as_ref().unwrap().ok()), (Screen::Dashboard, true));
    let m = fixtures::damaged();
    a.data.damaged = View { mags: vec![m.clone()], drives: None };
    let line = crate::health::in_mag(&m.folder);
    a.data.health = Some(crate::health::Check::Problems(vec![line, "zmag-02 pool DEGRADED".into()]));
    let s = screen(&a, 120, 36);
    for want in [
        "! 2 problems",
        "Lions At Home · FX6 · Mag 02 has 2 damaged files",
        "h shows its copies",
        "a drive of zmag-02 failed",
    ] {
        assert!(s.contains(want), "misses {want:?}\n{s}");
    }
    assert!(!s.contains("integrity problem in mag"), "said once\n{s}");
    press(&mut a, &[ch('h')]);
    assert_eq!(a.screen, Screen::Damaged);
}

#[test]
fn enter_puts_the_files_back_from_the_copy_under_the_cursor() {
    let mut a = with(fixtures::damaged());
    for (w, h) in [(150, 42), (120, 36)] {
        let s = screen(&a, w, h);
        for want in [
            "A001C004_261126XY.MXF",
            "does not match the card",
            "missing",
            "20 other files match",
            "▶ Snapshot of 25 Dec 2026",
            "both files good",
            "not docked · good on 2 Dec 2026",
            "A snapshot is on the same drives",
            "Enter put the files back",
        ] {
            assert!(s.contains(want), "{w}x{h} misses {want:?}\n{s}");
        }
    }
    assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
    let s = screen(&a, 120, 36);
    assert!(s.contains("Put 2 files back from the snapshot of 25 Dec 2026?"), "{s}");
    let acts = press(&mut a, &[key(KeyCode::Enter)]);
    let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
    let b = r[0].zmag().unwrap();
    assert_eq!((r[0].action, b.mag.as_str(), b.zmag.as_str()), (RequestAction::MagMend, fixtures::MAG, "auto-1225"));
    // A zmag instead: without the words about snapshots.
    press(&mut a, &[key(KeyCode::Down)]);
    let s = screen(&a, 120, 36);
    assert!(s.contains("▶ zmag-03") && !s.contains("A snapshot is on the same drives"), "{s}");
    // One that is not docked, and one with the same damage, are refused with the reason.
    press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter)]);
    assert!(a.popup.is_none() && a.status.as_ref().unwrap().text.contains("zmag-07 is not docked"));
    press(&mut a, &[key(KeyCode::Home), key(KeyCode::Enter)]);
    assert!(a.popup.is_none() && a.status.as_ref().unwrap().text.contains("pick a good one"));
    let acts = press(&mut a, &[ch('v')]);
    assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::MagLook));
    press(&mut a, &[key(KeyCode::Esc)]);
    assert_eq!(a.screen, Screen::Dashboard);
}

#[test]
fn a_failing_drive_is_said_first_and_the_cursor_is_on_a_zmag() {
    let mut a = with(fixtures::damaged());
    a.data.damaged.drives = Some("A drive of this server is failing (sda).".into());
    let s = screen(&a, 120, 36);
    assert!(s.contains("▶ zmag-03") && s.contains("A drive of this server is failing (sda)."), "{s}");
    assert!(s.find("is failing").unwrap() < s.find("zmag-03").unwrap(), "above the copies\n{s}");
}
