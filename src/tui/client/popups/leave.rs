//! Leaving Magvault on a computer that has nothing behind it (PLAN.md D71): off, again, or
//! stay. On a desktop `q` leaves without a question.

use super::*;
use crate::util::count;
use crate::window::Kind;

impl App {
    /// `q` on the dashboard.
    pub(in crate::tui::client) fn leave(&mut self) -> Option<Action> {
        if self.window != Some(Kind::Alone) {
            return Some(Action::Quit);
        }
        self.popup = Some(Popup::Leave);
        None
    }

    pub(super) fn leave_key(&mut self, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Enter => Some(Action::Power("poweroff")),
            KeyCode::Char('r') => Some(Action::Power("reboot")),
            KeyCode::Esc => None,
            _ => {
                self.popup = Some(Popup::Leave);
                None
            }
        }
    }
}

pub(super) fn panel(app: &App) -> (String, Vec<Line<'static>>, u16) {
    let mut l = vec![
        Line::raw(""),
        Line::raw("  Enter  Shut down"),
        Line::raw("  r      Restart"),
        Line::raw("  Esc    Stay"),
        Line::raw(""),
    ];
    let waiting = app.snap.staging_pending.len();
    if waiting > 0 {
        let still = if waiting == 1 { "still waits" } else { "still wait" };
        l.push(Line::raw(format!("  {} {still} for the server: safe on this", count(waiting, "mag"))));
        l.push(Line::raw("  computer, and sent when it next starts."));
        l.push(Line::raw(""));
    }
    ("Leave Magvault".into(), l, 56)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::{ch, in_ingest_with_card, key, press, screen};

    #[test]
    fn a_computer_with_nothing_behind_magvault_is_switched_off_or_started_again() {
        let mut a = in_ingest_with_card();
        a.screen = Screen::Dashboard;
        assert!(matches!(press(&mut a, &[ch('q')]).as_slice(), [Action::Quit]), "on a desktop it just leaves");
        a.window = Some(Kind::Alone);
        assert!(press(&mut a, &[ch('q')]).is_empty());
        for s in [screen(&a, 120, 36, "leave-small"), screen(&a, 150, 42, "leave")] {
            assert!(s.contains("Leave Magvault") && s.contains("Enter  Shut down") && s.contains("Stay"), "{s}");
            assert_eq!(s.contains("safe on this"), !a.snap.staging_pending.is_empty(), "{s}");
        }
        assert!(press(&mut a, &[ch('z')]).is_empty() && a.popup.is_some(), "another key does nothing");
        assert!(matches!(press(&mut a, &[ch('r')]).as_slice(), [Action::Power("reboot")]));
        press(&mut a, &[ch('q')]);
        assert!(matches!(press(&mut a, &[key(KeyCode::Enter)]).as_slice(), [Action::Power("poweroff")]));
        press(&mut a, &[ch('q')]);
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none());
    }
}
