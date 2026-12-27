//! A question, as every one in Magvault is answered (PLAN.md D65): Enter does the thing
//! asked, Esc leaves everything as it is, and the last line says what Enter does. No other
//! key answers it.

use super::widgets::key_words;
use crate::projects::Request;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Line;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// Any other key: the question stays.
    NotYet,
}

pub fn answer(k: KeyEvent) -> Answer {
    match k.code {
        KeyCode::Enter => Answer::Yes,
        KeyCode::Esc => Answer::No,
        _ => Answer::NotYet,
    }
}

/// The question's last line: `Enter delete it   Esc keep it`.
pub fn keys(yes: &str, no: &str) -> Line<'static> {
    key_words(&format!("  Enter {yes} · Esc {no}"))
}

/// A question whose yes sends requests to serve.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub text: Vec<String>,
    /// What Enter does, as the last line says it: `put them back`.
    pub yes: &'static str,
    pub reqs: Vec<Request>,
}

impl Question {
    pub fn panel(&self) -> (String, Vec<Line<'static>>, u16) {
        let mut l = vec![Line::raw("")];
        l.extend(self.text.iter().map(|s| Line::raw(format!("  {s}"))));
        l.push(Line::raw(""));
        l.push(keys(self.yes, "not now"));
        ("Confirm".into(), l, 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_enter_says_yes_and_only_esc_says_no() {
        let of = |c| answer(KeyEvent::from(c));
        assert_eq!((of(KeyCode::Enter), of(KeyCode::Esc)), (Answer::Yes, Answer::No));
        for c in ['y', 'n', ' ', 'q'] {
            assert_eq!(of(KeyCode::Char(c)), Answer::NotYet, "{c}");
        }
        assert_eq!(keys("delete it", "keep it").to_string(), "  Enter delete it   Esc keep it");
    }
}
