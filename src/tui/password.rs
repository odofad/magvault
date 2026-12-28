//! The password asked for in Magvault's own popup (dots on the screen, never logged), for the
//! root helper or for the archive's account: as it is typed, and the popup's lines.

use super::look;
use super::widgets::{self, dim, needs_look_rows, popup_frame, show_keys};
use crate::error::Result;
use crate::fieldset::Secret;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::text::Line;
use ratatui::Frame;
use std::time::Duration;

/// The password as typed (shown as dots, never logged; handed to sudo once).
#[derive(Clone, PartialEq, Eq)]
pub struct Pw(pub String);

impl std::fmt::Debug for Pw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pw(***)")
    }
}

/// What a key did to the password being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PwKey {
    /// Typing goes on.
    On,
    Cancel,
    Run,
}

impl Pw {
    /// Room for any password, so typing never moves it and leaves a copy behind.
    pub fn empty() -> Pw {
        Pw(String::with_capacity(256))
    }

    /// A key in a password step: Enter runs, Esc and Ctrl+C cancel.
    pub fn key(&mut self, k: KeyEvent) -> PwKey {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Esc => return PwKey::Cancel,
            KeyCode::Char('c') if ctrl => return PwKey::Cancel,
            KeyCode::Enter => return PwKey::Run,
            KeyCode::Backspace => {
                self.0.pop();
            }
            KeyCode::Char(c) if !c.is_control() => self.0.push(c),
            _ => {}
        }
        PwKey::On
    }

    /// As sudo takes it.
    pub fn secret(mut self) -> Secret {
        Secret(std::mem::take(&mut self.0))
    }

    pub fn dots(&self) -> String {
        format!("{}▏", "•".repeat(self.0.chars().count()))
    }
}

/// The password step of a popup.
pub fn lines(what: &str, text: &Pw) -> Vec<Line<'static>> {
    vec![
        Line::raw(format!("  {what} needs your password.")),
        Line::raw(format!("  Password  {}", text.dots())),
        Line::styled("  Enter run · Esc cancel (nothing is run) · used once, never kept", dim()),
    ]
}

/// Ask on a screen of its own, for a program that is about to be opened: `why` it is asked,
/// and what was wrong with the last one. `None`: Esc, or the window was closed.
///
/// # Errors
/// The terminal cannot be drawn on or read.
pub fn ask(title: &str, why: &str, wrong: Option<&str>) -> Result<Option<Secret>> {
    crate::interrupt::install();
    let mut terminal = ratatui::init();
    let mut pw = Pw::empty();
    let res = (|| -> std::io::Result<Option<Secret>> {
        loop {
            terminal.draw(|f| look::frame(f, |f| draw_ask(f, title, why, wrong, &pw)))?;
            if crate::interrupt::closed() {
                return Ok(None);
            }
            if !super::event_within(Duration::from_millis(500))? {
                continue;
            }
            let Event::Key(k) = event::read()? else { continue };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            match pw.key(k) {
                PwKey::Cancel => return Ok(None),
                PwKey::Run if !pw.0.is_empty() => {
                    return Ok(Some(std::mem::replace(&mut pw, Pw::empty()).secret()));
                }
                _ => {}
            }
        }
    })();
    let mut answer = None;
    let res = res.map(|a| answer = a).map_err(super::terminal_error);
    super::leave(terminal, res)?;
    Ok(answer)
}

fn draw_ask(f: &mut Frame, title: &str, why: &str, wrong: Option<&str>, pw: &Pw) {
    let [top, body, last] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
    widgets::header(f, top, title, &crate::projects::person(), &widgets::State { mark: "", style: dim(), says: "" });
    popup_frame(f, body, "Your password", question(why, wrong, pw), QUESTION);
    show_keys(f, last, " Enter go on   Esc not now");
}

/// The width of the question's box.
pub const QUESTION: u16 = 74;

/// The question's lines: what was wrong, why it is asked, the dots.
pub fn question(why: &str, wrong: Option<&str>, pw: &Pw) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    if let Some(wrong) = wrong {
        l.extend(needs_look_rows(format!("  {wrong}"), usize::from(QUESTION) - 4));
        l.push(Line::raw(""));
    }
    let rows = widgets::wrap(why, usize::from(QUESTION) - 6);
    l.extend(rows.into_iter().map(|row| Line::raw(format!("  {row}"))));
    l.push(Line::raw(""));
    l.push(Line::raw(format!("  Password  {}", pw.dots())));
    l.push(Line::raw(""));
    l
}

/// The typed password is wiped when it is dropped, so it does not linger in memory
/// (security review 2026-12-12, S11).
impl Drop for Pw {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.iter_mut().for_each(|b| *b = 0);
        std::hint::black_box(&bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::testing::{ch, ctrl, key};

    #[test]
    fn a_password_is_dots_and_esc_or_ctrl_c_cancels() {
        let mut pw = Pw::empty();
        assert!("sx€".chars().all(|c| pw.key(ch(c)) == PwKey::On));
        assert_eq!((pw.key(key(KeyCode::Backspace)), pw.dots().as_str()), (PwKey::On, "••▏"));
        assert_eq!(pw.key(key(KeyCode::Enter)), PwKey::Run);
        assert_eq!((pw.key(ctrl('c')), pw.key(key(KeyCode::Esc))), (PwKey::Cancel, PwKey::Cancel));
        assert_eq!(format!("{pw:?} {:?}", pw.clone().secret()), "Pw(***) Secret(***)");
        assert_eq!(pw.secret().0, "sx");
    }
}
