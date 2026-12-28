//! The password for a Prepare or Clean step, asked in the TUI (shown as dots) and
//! handed to the step once; never logged. Esc or Ctrl-C cancels before anything is written.

use super::*;
use crate::tui::widgets::{dim, key_words};

pub(super) fn panel(op: &SudoOp, text: &str) -> Panel {
    let what = match op {
        SudoOp::PrepareMaster { label, .. } => format!("Prepare the first drive of {label}"),
        SudoOp::PrepareSlave { label, .. } => format!("Prepare the second drive of {label}"),
        SudoOp::Clean { label } => format!("Clean {label}"),
    };
    let l = vec![
        Line::raw(""),
        Line::raw(format!("  {what} needs your password.")),
        Line::raw(""),
        Line::raw(format!("  Password  {}▏", "•".repeat(text.chars().count()))),
        Line::raw(""),
        key_words("  Enter run · Esc or Ctrl-C cancel (nothing is written)"),
        Line::styled("  Your password is used once, and never kept or logged.", dim()),
    ];
    ("Your password".into(), l, 70)
}

impl App {
    pub(in crate::tui::client) fn password_key(&mut self, k: KeyEvent, ctrl_c: bool) -> Option<Action> {
        let Some(Popup::Password { op, mut text }) = self.popup.take() else { return None };
        match k.code {
            _ if ctrl_c => {}
            KeyCode::Esc => {}
            KeyCode::Enter => {
                return Some(op.into_action(Some(text)));
            }
            KeyCode::Backspace => {
                text.0.pop();
                self.popup = Some(Popup::Password { op, text });
                return None;
            }
            KeyCode::Char(c) if !c.is_control() => {
                text.0.push(c);
                self.popup = Some(Popup::Password { op, text });
                return None;
            }
            _ => {
                self.popup = Some(Popup::Password { op, text });
                return None;
            }
        }
        // Esc / Ctrl-C: cancelled before anything was written.
        let what = op.what();
        self.log(format!("cancelled  {what}; nothing was written"));
        Some(Action::SudoCancelled(what))
    }

    /// A Prepare / Clean step confirmed: ask for your password first (not as root).
    pub(in crate::tui::client) fn sudo_step(&mut self, op: SudoOp) -> Option<Action> {
        if self.needs_sudo {
            // Room for any password, so typing never moves it and leaves a copy behind.
            self.popup = Some(Popup::Password { op, text: Secret(String::with_capacity(256)) });
            None
        } else {
            Some(op.into_action(None))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;
    use ratatui::crossterm::event::KeyModifiers;

    fn asked() -> App {
        let mut app = in_ingest_with_card();
        app.needs_sudo = true;
        assert!(app.sudo_step(SudoOp::Clean { label: "FIELD-A".into() }).is_none(), "asked first");
        app
    }

    #[test]
    fn the_password_is_typed_as_dots_and_enter_hands_it_to_the_step_once() {
        let mut app = asked();
        press(&mut app, &[ch('s'), ch('3'), key(KeyCode::Backspace), ch('x')]);
        let Some(Popup::Password { op, text }) = &app.popup else { panic!("the password popup") };
        assert_eq!(format!("{text:?}"), "Secret(***)", "never shown in a debug print");
        let (title, lines, _) = panel(op, &text.0);
        assert_eq!(title, "Your password");
        assert!(lines.iter().any(|l| l.to_string() == "  Password  ••▏"), "{lines:?}");
        assert!(lines.iter().any(|l| l.to_string() == "  Clean FIELD-A needs your password."));
        let acts = press(&mut app, &[key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::Clean { label, password: Some(Secret(pw)) }] if label == "FIELD-A" && pw == "sx"),
            "{acts:?}"
        );
        assert!(app.popup.is_none());
        assert!(!app.log.iter().any(|l| l.contains("sx")), "never logged");
    }

    #[test]
    fn esc_or_ctrl_c_cancels_before_anything_is_written_and_as_root_nobody_is_asked() {
        for cancel in [key(KeyCode::Esc), KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)] {
            let mut app = asked();
            let acts = press(&mut app, &[ch('p'), cancel]);
            assert!(matches!(acts.as_slice(), [Action::SudoCancelled(w)] if w == "Clean FIELD-A"), "{acts:?}");
            assert_eq!(app.log.last().map(String::as_str), Some("cancelled  Clean FIELD-A; nothing was written"));
        }
        let mut root = in_ingest_with_card();
        root.needs_sudo = false;
        let act = root.sudo_step(SudoOp::Clean { label: "FIELD-A".into() });
        assert!(matches!(act, Some(Action::Clean { password: None, .. })) && root.popup.is_none());
    }
}
