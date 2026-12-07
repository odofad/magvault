//! The client TUI's popups: their keys (popup_key) and their drawing (draw). A popup
//! takes the keys while it is open; Esc closes it (and logs what was cancelled).

mod clean;
mod confirm;
mod jobcard;
mod password;
mod pickers;
mod prepare;
mod project;

use super::app::*;
use super::data::DriveRow;
use super::view::*;
use crate::tui::widgets::{dim, popup_frame, sel, warn};
use crate::util::human;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::Frame;

/// A popup's title, lines and width.
type Panel = (String, Vec<Line<'static>>, u16);

impl App {
    pub(in crate::tui::client) fn popup_key(&mut self, k: KeyEvent) -> Option<Action> {
        let popup = self.popup.take().expect("popup");
        match popup {
            Popup::Message(_) | Popup::Help(_) | Popup::Log => None, // any key closes
            Popup::Password { .. } => None,                          // handled in password_key
            Popup::Redump { args, text } => self.redump_key(args, text, k),
            Popup::Mixed { args, models } => self.mixed_key(args, models, k),
            Popup::ProjectForm(f) => self.project_form_key(f, k),
            Popup::JobCard { project, req, row, .. } => self.jobcard_popup_key(project, req, row, k),
            Popup::DeleteTemp { id, label } => self.delete_temp_key(id, &label, k),
            Popup::Input { kind, text } => self.input_key(kind, text, k),
            Popup::Picker { field, items, sel } => self.picker_key(field, items, sel, k),
            Popup::Clean { label, mags } => self.clean_key(label, mags, k),
            Popup::Prepare(p) => self.prepare_key(p, k),
        }
    }
}

pub(in crate::tui::client) fn draw(f: &mut Frame, area: Rect, app: &App, p: &Popup) {
    let tech = app.show_tech;
    let (title, lines, w): (String, Vec<Line>, u16) = match p {
        Popup::Help(screen) => {
            let (t, h) = help_lines(*screen);
            let mut l: Vec<Line> = vec![Line::raw("")];
            l.extend(h.into_iter().map(Line::raw));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            (t, l, 96)
        }
        Popup::Log => {
            let mut l: Vec<Line> = vec![Line::raw("")];
            if app.log.is_empty() {
                l.push(Line::styled("  nothing logged yet", dim()));
            }
            l.extend(app.log.iter().rev().take(24).rev().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            ("Ingest log".into(), l, 110)
        }
        Popup::ProjectForm(fm) => project::form_panel(fm),
        Popup::JobCard { project, req, row, error } => jobcard::panel(project, req, *row, error.as_deref()),
        Popup::DeleteTemp { label, .. } => project::delete_panel(label),
        Popup::Redump { text, .. } => confirm::redump_panel(text),
        Popup::Mixed { models, args } => confirm::mixed_panel(models, args),
        Popup::Message(m) => {
            let mut l: Vec<Line> = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            ("Magvault".into(), l, 84)
        }
        Popup::Password { op, text } => password::panel(op, text),
        Popup::Input { kind, text } => pickers::input_panel(*kind, text),
        Popup::Picker { field, items, sel: s } => pickers::picker_panel(*field, items, *s),
        Popup::Clean { label, mags } => clean::panel(label, *mags),
        Popup::Prepare(ps) => prepare::panel(app, ps),
    };
    popup_frame(f, area, &title, lines, w);
}

/// Next / previous value of a fixed list with no "none" (FPS is required).
fn cycle_some<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    match cur.and_then(|c| list.iter().position(|x| *x == c)) {
        None => Some(if fwd { list[0] } else { list[list.len() - 1] }),
        Some(i) => Some(list[if fwd { (i + 1) % list.len() } else { (i + list.len() - 1) % list.len() }]),
    }
}

/// Next / previous value of a fixed list, with "none" before the first.
fn cycle<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    let pos = cur.and_then(|c| list.iter().position(|x| *x == c));
    let n = list.len() + 1; // slot 0 = none
    let i = pos.map(|p| p + 1).unwrap_or(0);
    let j = if fwd { (i + 1) % n } else { (i + n - 1) % n };
    if j == 0 {
        None
    } else {
        Some(list[j - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;

    #[test]
    fn any_key_closes_a_message_the_log_and_the_help_and_does_nothing_else() {
        for p in [Popup::Message(vec!["Pick the camera first.".into()]), Popup::Log, Popup::Help(Screen::Ingest)] {
            let mut app = in_ingest_with_card();
            let before = (app.pane, app.card_sel, app.log.len());
            app.popup = Some(p);
            assert!(press(&mut app, &[ch('p')]).is_empty(), "p does not pull while a popup is open");
            assert!(app.popup.is_none());
            assert_eq!((app.pane, app.card_sel, app.log.len()), before);
        }
    }
}
