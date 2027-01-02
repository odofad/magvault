//! The Profile editor on a test server: open, edit, blocked and real saves, new, duplicate,
//! delete, the discard question, the producer refused, and the screen at both sizes.

use super::*;
use crate::tui::server::tests::{admin, app, ch, key, press, screen};
use ratatui::crossterm::event::KeyModifiers;

/// The admin's Profile editor on a test server (its cameras and encoders from `init`).
fn editor(name: &str, kind: ProfileKind) -> (crate::testkit::Server, App) {
    let s = crate::testkit::server(name);
    let mut a = admin();
    let act = a.open_profiles(kind);
    assert_eq!(act, Some(Action::Profiles(ProfAct::Load)));
    perform(&s.cfg, &mut a, ProfAct::Load);
    (s, a)
}

/// Run the loop's work for the keys pressed; a request is applied as serve applies it
/// (PLAN.md D51), and its answer handed back as the loop does.
fn run(s: &crate::testkit::Server, a: &mut App, keys: &[KeyEvent]) {
    for act in press(a, keys) {
        match act {
            Action::Profiles(p) => perform(&s.cfg, a, p),
            Action::Submit(reqs) => {
                let answers = reqs
                    .iter()
                    .map(|r| match crate::projects::apply(&s.cfg, &s.db, &s.log, r, "magvault") {
                        Ok((said, p)) => crate::projects::Outcome::done(said, p),
                        Err(e) => crate::projects::Outcome::not_done(&e, String::new()),
                    })
                    .collect();
                if let Action::Profiles(p) = a.answered(answers, None) {
                    perform(&s.cfg, a, p);
                }
            }
            _ => {}
        }
    }
}

fn ctrl_s() -> KeyEvent {
    KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)
}

fn typed(text: &str) -> Vec<KeyEvent> {
    text.chars().map(ch).collect()
}

/// Select the edit row of `field`.
fn to_row(a: &mut App, field: &'static str) {
    let at = a.profiles.rows().iter().position(|r| *r == Row::Key(field)).unwrap();
    a.profiles.pane = Pane::Edit;
    a.profiles.row = at;
}

#[test]
fn a_camera_with_a_default_gamma_off_its_list_is_not_saved() {
    let (s, mut a) = editor("tui-prof-cam", ProfileKind::Camera);
    let first = a.profiles.files[0].id.clone();
    assert_eq!(a.profiles.draft.as_ref().map(Draft::id), Some(first.clone()));
    to_row(&mut a, "default_gamma");
    let mut keys = vec![key(KeyCode::Enter)];
    keys.extend(std::iter::repeat_n(key(KeyCode::Backspace), 40));
    keys.extend(typed("HLG"));
    keys.push(key(KeyCode::Enter));
    run(&s, &mut a, &keys);
    assert!(a.profiles.dirty());
    run(&s, &mut a, &[ctrl_s()]);
    let n = a.profiles.note.clone().unwrap();
    let (fine, note) = (n.ok(), n.text);
    assert!(!fine && note.starts_with("save blocked: default_gamma must be one of gamma"), "{note}");
    let shot = screen(&a, 150, 42);
    assert!(
        shot.contains("unsaved changes")
            && shot.contains("✖ default_gamma must be one of")
            && shot.contains("Save blocked until valid."),
        "{shot}"
    );
    assert!(screen(&a, 120, 36).contains("Edit"), "the minimum size draws");
    // Esc asks; Esc again keeps editing; Enter leaves.
    run(&s, &mut a, &[key(KeyCode::Esc)]);
    assert!(matches!(a.profiles.ask, Some(Ask::Discard(Then::Leave))));
    run(&s, &mut a, &[ch('n'), key(KeyCode::Esc)]);
    assert_eq!(a.screen, Screen::Profiles);
    run(&s, &mut a, &[key(KeyCode::Esc), key(KeyCode::Enter)]);
    assert_eq!(a.screen, Screen::Dashboard);
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn new_duplicate_save_and_delete_go_to_the_files_and_the_log() {
    let (s, mut a) = editor("tui-prof-enc", ProfileKind::Encoder);
    let mut keys = vec![ch('n'), key(KeyCode::Enter)];
    keys.extend(typed("review-540"));
    keys.push(key(KeyCode::Enter));
    run(&s, &mut a, &keys);
    assert!(a.profiles.draft.as_ref().is_some_and(|d| d.new && d.id() == "review-540"));
    to_row(&mut a, "height");
    let mut keys = vec![key(KeyCode::Enter), key(KeyCode::Backspace), key(KeyCode::Backspace), key(KeyCode::Backspace)];
    keys.extend(typed("540"));
    keys.extend([key(KeyCode::Enter), ctrl_s()]);
    run(&s, &mut a, &keys);
    let dir = s.cfg.paths.encoders.clone();
    assert!(std::fs::read_to_string(dir.join("review-540.enc")).unwrap().contains("height: 540"));
    assert!(!a.profiles.dirty(), "the saved file is open again");
    let mut keys = vec![ch('c')];
    keys.extend(typed("review-720"));
    keys.push(key(KeyCode::Enter));
    run(&s, &mut a, &keys);
    run(&s, &mut a, &[ctrl_s()]);
    assert!(dir.join("review-720.enc").is_file());
    run(&s, &mut a, &[ch('x'), key(KeyCode::Enter)]);
    assert!(!dir.join("review-720.enc").exists());
    let log = crate::testkit::log_text(&s.cfg.paths.logs);
    assert!(
        log.contains("encoder profile review-540 created by magvault")
            && log.contains("encoder profile review-720 deleted"),
        "{log}"
    );
    // The locked rows show, and are not edited.
    let at = a.profiles.rows().iter().position(|r| *r == Row::Locked("frame rate")).unwrap();
    a.profiles.row = at;
    run(&s, &mut a, &[key(KeyCode::Enter)]);
    assert!(a.profiles.editing.is_none());
    assert!(crate::tui::testing::row_has(&screen(&a, 150, 42), "frame rate          source (locked)"));
    for (w, h) in [(150, 42), (120, 36)] {
        let shot = screen(&a, w, h);
        assert!(shot.contains("frame rate is always the") && !shot.contains("enforced at e…"), "whole: {shot}");
        assert!(shot.contains("encode time"), "its last words too: {shot}");
    }
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_proxy_shows_its_format_as_facts_and_a_file_for_people_is_free() {
    let (s, mut a) = editor("tui-prof-lock", ProfileKind::Encoder);
    let is = |a: &App, words: &str| {
        for (w, h) in [(150, 42), (120, 36)] {
            let shot = screen(a, w, h);
            assert!(shot.contains(words), "no {words:?} in {shot}");
        }
    };
    for words in ["Proxies", "Proxy · played in Magvault · H.264, 8-bit", "colour sampling", "4:2:0"] {
        is(&a, words);
    }
    let at = a.profiles.rows().iter().position(|r| matches!(r, Row::Fact("container", _))).unwrap();
    a.profiles.pane = Pane::Edit;
    a.profiles.row = at;
    run(&s, &mut a, &[key(KeyCode::Enter)]);
    assert!(a.profiles.editing.is_none());
    assert_eq!(a.profiles.note.as_ref().unwrap().text, PROXY_LOCK);
    // A proxy in another codec: refused, with where to go.
    a.profiles.draft.as_mut().unwrap().set("codec", "prores_ks").unwrap();
    run(&s, &mut a, &[ctrl_s()]);
    assert!(a.profiles.note.as_ref().unwrap().text.ends_with(PROXY_LOCK));
    a.profiles.draft = None;
    perform(&s.cfg, &mut a, ProfAct::Load);
    // `n` asks which; a file for people first.
    run(&s, &mut a, &[ch('n')]);
    assert_eq!(a.profiles.ask, Some(Ask::Which(Group::People)));
    is(&a, "File for people");
    let mut keys = vec![key(KeyCode::Enter)];
    keys.extend(typed("edit"));
    keys.push(key(KeyCode::Enter));
    run(&s, &mut a, &keys);
    let d = a.profiles.draft.as_mut().unwrap();
    for (k, v) in [("codec", "prores_ks"), ("rate_control", ""), ("crf", ""), ("preset", ""), ("container", "mov")] {
        d.set(k, v).unwrap();
    }
    run(&s, &mut a, &[ctrl_s()]);
    assert!(s.cfg.paths.encoders.join("edit.enc").is_file(), "{:?}", a.profiles.note);
    is(&a, "File for people · not played in Magvault");
    is(&a, "Files for people");
    let mut keys = vec![ch('n'), key(KeyCode::Down), key(KeyCode::Enter)];
    keys.extend(typed("small"));
    keys.push(key(KeyCode::Enter));
    run(&s, &mut a, &keys);
    assert_eq!(a.profiles.draft.as_ref().unwrap().group(), Some(Group::Proxies));
    run(&s, &mut a, &[ctrl_s()]);
    let made = crate::profiles::load_encoders(&s.cfg.paths.encoders).profiles;
    assert!(made.iter().any(|p| p.id == "small" && p.library()));
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn the_producer_is_told_that_profiles_are_the_admins() {
    let mut p = app();
    assert!(p.open_module(crate::tui::server::Module::Profiles).is_none());
    assert!(matches!(&p.popup, Some(super::super::Popup::Notice(t, _)) if t == "Profile editor"));
}
