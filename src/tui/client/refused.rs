//! The Logging changes serve refused, on the screen (PLAN.md D63): each with its reason, to
//! send again or to drop. They stay in the outbox until a person has done one of the two.

use super::app::{Action, App, Popup};
use super::logging::{read as read_again, LogAct};
use crate::client::logging::{refused, Refused};
use crate::client::outbox::{Outbox, State};
use crate::config::ClientConfig;
use crate::error::Result;
use crate::tui::logging::SaveState;
use crate::tui::widgets::{dim, key_words, needs_look};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Line;

#[derive(Debug, Clone, Default)]
pub struct Refusals {
    /// The oldest first.
    pub changes: Vec<Refused>,
    /// The popup opens by itself at the next reading.
    pub due: bool,
}

impl Refusals {
    /// The line at the screen's foot.
    pub(super) fn line(&self) -> String {
        match self.changes.len() {
            1 => " The server refused a change · f shows it".into(),
            n => format!(" The server refused {n} changes · f shows them"),
        }
    }
}

/// Read them again. The popup opens when it is due, but never over what a person is typing:
/// the line at the foot names them until then.
pub(super) fn read(cc: &ClientConfig, app: &mut App) {
    match refused(cc, &app.logbook.data.mags) {
        Ok(v) => app.refused.changes = v,
        Err(e) => crate::log::dbg("logging", e.msg()),
    }
    let due = std::mem::take(&mut app.refused.due);
    if due && !app.refused.changes.is_empty() && app.popup.is_none() && app.logbook.at_rest() {
        app.popup = Some(Popup::Refused);
    }
}

/// One was dealt with: the next is shown, if there is one.
pub(super) fn settle(cc: &ClientConfig, app: &mut App, act: impl Fn(&Outbox) -> Result<()>) {
    let outbox = Outbox::of(cc);
    app.logbook.save = match act(&outbox).and_then(|()| outbox.entries()) {
        Ok(v) if v.iter().any(|e| e.state == State::Waiting) => SaveState::Kept,
        Ok(_) => SaveState::Saved,
        Err(e) => SaveState::Failed(e.into_msg()),
    };
    app.refused.due = true;
    read_again(cc, app);
}

impl App {
    /// `Enter` sends the change shown again, `x` drops it, `Esc` leaves it for later.
    pub(super) fn refused_key(&mut self, k: KeyEvent) -> Option<Action> {
        let first = self.refused.changes.first()?;
        let act = match k.code {
            KeyCode::Enter => LogAct::Again(Box::new(first.entry.clone())),
            KeyCode::Char('x') => LogAct::Drop(first.entry.seq),
            KeyCode::Esc => return None,
            _ => {
                self.popup = Some(Popup::Refused);
                return None;
            }
        };
        Some(Action::Logging(act))
    }
}

pub(super) fn panel(changes: &[Refused]) -> (String, Vec<Line<'static>>, u16) {
    let Some(first) = changes.first() else { return ("Not saved".into(), Vec::new(), 84) };
    let mut l = vec![
        Line::raw(""),
        Line::raw(format!("  {}", first.what)),
        needs_look(format!("  {}", crate::tui::words::on_screen(&first.why))),
        Line::raw(""),
        key_words("  Enter  Send it again"),
        Line::raw("  x    Drop it: the change is lost"),
        key_words("  Esc  Later · it is kept on this client"),
    ];
    if changes.len() > 1 {
        l.push(Line::styled(format!("  {} more after this one", changes.len() - 1), dim()));
    }
    ("The server refused a change".into(), l, 84)
}

#[cfg(test)]
mod tests {
    use super::super::logging::perform;
    use super::*;
    use crate::cliplog::{ClipType, Value};
    use crate::mag::store::LogMag;
    use crate::projects::Request;
    use crate::tui::client::tests::{ch, key, logging, press, screen};
    use crate::tui::logging::tests::{clip_id, MAG};

    fn both(a: &App) -> [String; 2] {
        [screen(a, 120, 36, "refused-small"), screen(a, 150, 42, "refused")]
    }

    /// The Logging screen after serve refused `n` changes.
    fn after(name: &str, n: i64) -> (ClientConfig, App) {
        let cc = ClientConfig::for_tests(&crate::testkit::scratch(name));
        let outbox = Outbox::of(&cc);
        let mag = LogMag { id: MAG.into(), folder: "20261201_a3f9c2".into(), ..LogMag::default() };
        for i in 1..=n {
            let r = Request::log_items(vec![clip_id(i)], vec![Value::Type(Some(ClipType::BRoll))]).unwrap();
            outbox.add(&mag, &r).unwrap();
        }
        for e in outbox.entries().unwrap() {
            let state = State::Refused("the mag is being logged by dit-b".into());
            outbox.put(&crate::client::outbox::Entry { state, ..e }).unwrap();
        }
        let mut a = logging();
        a.refused.due = true;
        read(&cc, &mut a);
        (cc, a)
    }

    fn did(cc: &ClientConfig, a: &mut App, k: KeyEvent) {
        let acts = press(a, &[k]);
        let [Action::Logging(act)] = acts.as_slice() else { panic!("{acts:?}") };
        perform(cc, a, None, act.clone());
    }

    #[test]
    fn a_refused_change_is_shown_with_its_reason_and_sent_again_or_dropped() {
        let (cc, mut a) = after("tui-refused", 2);
        for s in both(&a) {
            for want in ["type", "being logged by dit-b", "Send it again", "x    Drop it", "1 more after this one"] {
                assert!(s.contains(want), "{want}\n{s}");
            }
        }
        assert!(press(&mut a, &[ch('q')]).is_empty() && a.popup.is_some(), "another key does nothing");
        did(&cc, &mut a, key(KeyCode::Enter));
        let states: Vec<State> = Outbox::of(&cc).entries().unwrap().into_iter().map(|e| e.state).collect();
        assert!(states.contains(&State::Waiting) && states.len() == 2, "{states:?}");
        assert_eq!(a.logbook.save, SaveState::Kept);
        assert!(matches!(a.popup, Some(Popup::Refused)), "the next one");
        did(&cc, &mut a, ch('x'));
        assert_eq!(Outbox::of(&cc).entries().unwrap().len(), 1);
        assert!(a.popup.is_none() && a.refused.changes.is_empty());
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn it_waits_while_a_person_types_and_f_brings_it_back() {
        let (cc, mut a) = after("tui-refused-later", 1);
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none());
        for s in both(&a) {
            assert!(s.contains("The server refused a change · f shows it"), "{s}");
        }
        press(&mut a, &[ch('d')]);
        a.refused.due = true;
        read(&cc, &mut a);
        assert!(a.popup.is_none());
        press(&mut a, &[ch('f')]);
        assert!(a.popup.is_none(), "a letter of the description");
        press(&mut a, &[key(KeyCode::Esc), ch('x')]);
        press(&mut a, &[ch('f')]);
        assert!(matches!(a.popup, Some(Popup::Refused)));
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
