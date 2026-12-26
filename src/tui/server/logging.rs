//! Logging in the server TUI (PLAN.md D39, D60): the shared screen (`tui::logging`) on the
//! database, its values sent to serve through the spool. `Esc` waits for serve's answers
//! before it goes back to the dashboard.

use super::view::{footer, header};
use super::{Action, App, Outcome, Popup, Screen};
use crate::tui::logging::{draw, keys_line, title, Ask, Do, SaveState};
use crate::tui::widgets::dim;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::time::Instant;

/// The Logging screen with its header, keys line and footer.
pub(super) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, &title(&app.log), app);
    draw(f, body, &app.log);
    f.render_widget(Paragraph::new(Line::styled(keys_line(keys.width), dim())), keys);
    footer(f, foot, app, "");
}

impl App {
    /// A key on the Logging screen (no popup open).
    pub fn logging_key(&mut self, k: KeyEvent) -> Option<Action> {
        match self.log.key(k)? {
            Do::Send(reqs, load) => Some(Action::LogSend(reqs, load)),
            Do::Submit(reqs) => Some(Action::Submit(reqs)),
            Do::Confirm { text, reqs } => {
                self.popup = Some(Popup::Confirm { text, reqs });
                None
            }
            Do::Leave(reqs) if reqs.is_empty() && !self.requests.unwaited_open() => {
                self.screen = Screen::Dashboard;
                Some(Action::Refresh)
            }
            // The server plays nothing.
            Do::Play(_) => None,
            Do::Leave(reqs) => {
                self.log.leaving = true;
                (!reqs.is_empty()).then_some(Action::LogSend(reqs, None))
            }
        }
    }

    /// Requests the Logging screen sent: tracked until serve answers, without waiting.
    pub fn log_sent(&mut self, ids: Vec<String>) {
        self.requests.sent_unwaited(ids, Instant::now());
        if self.requests.unwaited_open() {
            self.log.save = SaveState::Saving;
        }
    }

    /// serve answered some of them. A refusal is shown and the clips are read again (what
    /// serve has is what counts); when all are answered and `Esc` was pressed, the
    /// dashboard.
    pub fn log_answers(&mut self, answers: Vec<(String, Outcome)>) -> Option<Action> {
        if let Some((_, o)) = answers.iter().find(|(_, o)| !o.ok()) {
            self.log.save = SaveState::Failed(format!("not saved: {}", o.message));
            self.log.leaving = false;
            self.log.ask = Ask::Nothing;
            self.log.forget_undo();
            return Some(Action::LogLoad);
        }
        if self.requests.unwaited_open() {
            return None;
        }
        if !matches!(self.log.save, SaveState::Failed(_)) {
            self.log.save = SaveState::Saved;
        }
        if self.log.leaving {
            self.log.leaving = false;
            self.screen = Screen::Dashboard;
            return Some(Action::Refresh);
        }
        Some(Action::LogLoad)
    }

    /// No answer in time: the saves stay queued in serve's spool.
    pub fn log_timed_out(&mut self, secs: u64) {
        self.log.leaving = false;
        self.log.save = SaveState::Failed(format!("no answer from serve within {secs} s; the saves stay queued"));
    }
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::tui::logging::tests::*;

    #[test]
    fn another_mag_writes_this_ones_card_and_reads_its_clips() {
        let mut a = logging();
        press(&mut a, &[ch('b')]);
        a.log.pane = Pane::Mags;
        let acts = press(&mut a, &[key(KeyCode::Down)]);
        let [Action::LogSend(reqs, Some(mag))] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((actions(reqs), mag.as_str()), (vec![RequestAction::LogCard], OTHER));
        assert!(a.log.open.clips.is_empty());
        // The other mag's clips arrive; the first mag's are ignored when late.
        let one = |n| MagClips { clips: vec![clip_row(n, ClipLog::default())], ..MagClips::default() };
        a.log.set_clips(MAG, one(1), Fresh::Current);
        assert!(a.log.open.clips.is_empty());
        a.log.set_clips(OTHER, one(9), Fresh::Current);
        assert_eq!(a.log.open.clips.len(), 1);
        press(&mut a, &[key(KeyCode::Enter), ch('b')]);
        a.log.set_clips(OTHER, one(9), Fresh::Behind);
        assert_eq!(a.log.shown().kind, Some(ClipType::BRoll), "what is on its way is kept");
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
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.log.pane == Pane::Mags, "the mag list first");
        assert_eq!(press(&mut a, &[key(KeyCode::Esc)]), [Action::Refresh]);
        assert_eq!(a.screen, Screen::Dashboard);
        let mut a = logging();
        let save = sent(&press(&mut a, &[ch('3')]));
        a.log_sent(save.iter().map(|r| r.id.clone()).collect());
        let card = sent(&press(&mut a, &[key(KeyCode::Esc)]));
        assert_eq!(card[0].action, RequestAction::LogCard);
        a.log_sent(vec![card[0].id.clone()]);
        assert!(!a.log.leaving && press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert!(a.log.leaving && both(&a)[0].contains("saving … then back to the dashboard"));
        assert!(press(&mut a, &[ch('5')]).is_empty(), "keys wait");
        let ok = Outcome::done("saved size".into(), String::new());
        assert_eq!(answer(&mut a, &save[0].id, ok.clone()), None, "one still on its way");
        assert_eq!(answer(&mut a, &card[0].id, ok), Some(Action::Refresh));
        assert_eq!(a.screen, Screen::Dashboard);
        // A refusal: shown, and the clips are read again.
        let mut a = logging();
        let save = sent(&press(&mut a, &[ch('1')]));
        a.log_sent(vec![save[0].id.clone()]);
        let no = Outcome::refused("no clip x".into(), String::new());
        assert_eq!(answer(&mut a, &save[0].id, no), Some(Action::LogLoad));
        assert!(both(&a)[0].contains("not saved: no clip x"));
        a.log_timed_out(30);
        assert!(both(&a)[0].contains("no answer from serve within 30 s"));
    }
}
