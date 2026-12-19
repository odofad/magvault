//! Fixtures for the Logging screen's tests (a screen on a mag of four clips, keys, the
//! requests a key sent) and the test that spans keys, serve's answers and the screen.

pub(super) use super::super::tests::{app, ch, key, press, screen};
use super::*;
use crate::mag::store::{LogMag, ProxyStatus};
use crate::tui::server::Screen;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub(super) const MAG: &str = "cce28b9f-0000-4000-8000-0000000000a1";

pub(super) fn clip_row(n: u8, saved: ClipLog) -> ClipRow {
    ClipRow {
        id: format!("cce28b9f-0000-4000-8000-0000000000c{n}"),
        rel: format!("A001/A001_C00{n}.MP4"),
        proxy: ProxyStatus::Ready,
        info: "1920x1080 · 25 fps · 0:41".into(),
        saved,
    }
}

/// The Logging screen on a mag of four clips, the first two logged.
pub(super) fn logging() -> App {
    let mut a = app();
    press(&mut a, &[ch('g')]);
    let mag = LogMag {
        id: MAG.into(),
        folder: "20261201_a3f9c2".into(),
        project_id: "p".into(),
        logged: 2,
        clips: 4,
        complete: false,
    };
    a.log.set_data(LogData {
        mags: vec![MagRow { mag, project: "ACME".into() }],
        tags: vec!["crowd".into(), "sunrise".into(), "sunset".into()],
        people: vec!["Naledi".into(), "Thabo".into()],
        error: None,
    });
    let four = ClipLog { rating: Some(4), ..Default::default() };
    let slow = ClipLog { slow_motion: true, tags: vec!["crowd".into()], ..Default::default() };
    let rows =
        vec![clip_row(1, four), clip_row(2, slow), clip_row(3, ClipLog::default()), clip_row(4, ClipLog::default())];
    a.log.set_clips(MAG, rows, super::Draft::FromServe);
    a
}

pub(super) fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}

pub(super) fn typed(text: &str) -> Vec<KeyEvent> {
    text.chars().map(ch).collect()
}

/// The requests of the one `LogSend` the keys gave.
pub(super) fn sent(acts: &[Action]) -> Vec<Request> {
    match acts {
        [Action::LogSend(r, _)] => r.clone(),
        other => panic!("not one LogSend: {other:?}"),
    }
}

/// serve answers request `id` with `o`: the tracker takes it, then the screen.
fn answer(a: &mut App, id: &str, o: Outcome) -> Option<Action> {
    let now = std::time::Instant::now();
    match a.requests.unwaited_end(|r| (r == id).then(|| o.clone()), now, std::time::Duration::from_secs(30)) {
        Some(crate::tui::server::requests::UnwaitedEnd::Answers(got)) => a.log_answers(got),
        other => panic!("no answer to {id}: {other:?}"),
    }
}

#[test]
fn esc_waits_for_serve_and_a_refusal_keeps_the_operator_here() {
    let mut a = logging();
    // Nothing to save: the dashboard at once.
    assert_eq!(press(&mut a, &[key(KeyCode::Esc)]), [Action::Refresh]);
    assert_eq!(a.screen, Screen::Dashboard);
    let mut a = logging();
    let save = sent(&press(&mut a, &[ch('3')]));
    a.log_sent(save.iter().map(|r| r.id.clone()).collect());
    let card = sent(&press(&mut a, &[key(KeyCode::Esc)]));
    assert_eq!(card[0].action, RequestAction::LogCard);
    a.log_sent(vec![card[0].id.clone()]);
    assert!(a.log.leaving && screen(&a, 120, 36).contains("saving … then back to the dashboard"));
    assert!(press(&mut a, &[ch('5')]).is_empty(), "keys wait");
    let ok = Outcome { ok: true, message: "saved rating".into(), project: String::new() };
    assert_eq!(answer(&mut a, &save[0].id, ok.clone()), None, "one still on its way");
    assert_eq!(answer(&mut a, &card[0].id, ok), Some(Action::Refresh));
    assert_eq!(a.screen, Screen::Dashboard);
    // A refusal: shown, and the clips are read again.
    let mut a = logging();
    let save = sent(&press(&mut a, &[ch('1')]));
    a.log_sent(vec![save[0].id.clone()]);
    let no = Outcome { ok: false, message: "rating 9 is not 1-5".into(), project: String::new() };
    assert_eq!(answer(&mut a, &save[0].id, no), Some(Action::LogLoad));
    assert!(screen(&a, 120, 36).contains("not saved: rating 9 is not 1-5"));
    a.log_timed_out(30);
    assert!(screen(&a, 120, 36).contains("no answer from serve within 30 s"));
}
