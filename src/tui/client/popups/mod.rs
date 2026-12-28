//! The client TUI's popups: their keys (popup_key) and their drawing (draw). A popup
//! takes the keys while it is open; Esc closes it (and logs what was cancelled).

mod clean;
mod confirm;
mod jobcard;
mod leave;
mod message;
mod password;
mod pickers;
mod places;
mod prepare;
mod project;

use super::app::*;
use super::data::DriveRow;
use super::view::*;
use crate::tui::manual::Manual;
use crate::tui::widgets::{popup_frame, sel};
use crate::util::human;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::Frame;

/// A popup's title, lines and width.
type Panel = (String, Vec<Line<'static>>, u16);

impl App {
    pub(in crate::tui::client) fn popup_key(&mut self, k: KeyEvent) -> Option<Action> {
        let popup = self.popup.take().expect("popup");
        match popup {
            Popup::Help(_) if k.code == ratatui::crossterm::event::KeyCode::F(2) => {
                self.popup = Some(Popup::About);
                None
            }
            Popup::Help(screen) if k.code == KeyCode::F(3) => {
                self.popup = Some(Popup::Manual(Manual::at(screen.page())));
                None
            }
            Popup::Manual(m) => {
                self.popup = m.key(k).map(Popup::Manual);
                None
            }
            Popup::Message(_) | Popup::Help(_) | Popup::Log | Popup::About => None, // any key closes
            Popup::Password { .. } => None,                                         // handled in password_key
            Popup::Redump { args, text } => self.redump_key(args, text, k),
            Popup::Mixed { args, models } => self.mixed_key(args, models, k),
            Popup::Empty { args } => self.empty_key(args, k),
            Popup::Confirm(ask) => self.reopen_key(ask, k),
            Popup::Leave => self.leave_key(k),
            Popup::Refused => self.refused_key(k),
            Popup::ProjectForm(f) => self.project_form_key(f, k),
            Popup::JobCard { project, req, row, .. } => self.jobcard_popup_key(project, req, row, k),
            Popup::DeleteTemp { id, label } => self.delete_temp_key(id, label, k),
            Popup::Input { kind, text } => self.input_key(kind, text, k),
            Popup::Picker { field, items, sel } => self.picker_key(field, items, sel, k),
            Popup::Places { typed, sel } => self.places_key(typed, sel, k),
            Popup::Clean { label, mags } => self.clean_key(label, mags, k),
            Popup::Prepare(p) => self.prepare_key(p, k),
        }
    }
}

pub(in crate::tui::client) fn draw(f: &mut Frame, area: Rect, app: &App, p: &Popup) {
    let (title, lines, w) = match p {
        Popup::Help(screen) => crate::tui::widgets::screen_help(message::help_panel(*screen)),
        Popup::About => crate::tui::widgets::about_panel(),
        Popup::Manual(m) => m.panel(area.height),
        Popup::Log => message::log_panel(app),
        Popup::ProjectForm(fm) => project::form_panel(fm),
        Popup::JobCard { project, req, row, error } => jobcard::panel(project, req, *row, error.as_deref()),
        Popup::DeleteTemp { label, .. } => project::delete_panel(label),
        Popup::Redump { text, .. } => confirm::redump_panel(text),
        Popup::Mixed { models, args } => confirm::mixed_panel(models, args),
        Popup::Empty { .. } => confirm::empty_panel(),
        Popup::Confirm(ask) => ask.panel(),
        Popup::Leave => leave::panel(app),
        Popup::Refused => super::refused::panel(&app.refused.changes),
        Popup::Message(m) => message::message_panel(app, m),
        Popup::Password { op, text } => password::panel(op, &text.0),
        Popup::Input { kind, text } => pickers::input_panel(*kind, text),
        Popup::Picker { field, items, sel: s } => pickers::picker_panel(*field, items, *s, &app.snap.lists.why_short),
        Popup::Places { typed, sel } => {
            places::panel(&app.snap.lists.locations, typed, *sel, &app.snap.lists.why_short)
        }
        Popup::Clean { label, mags } => clean::panel(label, *mags),
        Popup::Prepare(ps) => prepare::panel(app, ps),
    };
    popup_frame(f, area, &title, lines, w);
}

/// Next / previous value of a fixed list with no "none" (FPS is required).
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

    #[test]
    fn f2_in_the_help_opens_the_about_page_and_any_key_closes_it() {
        let mut app = in_ingest_with_card();
        app.popup = Some(Popup::Help(Screen::Ingest));
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&app, w, h, "help-about-hint");
            assert!(s.contains("F2 About Magvault: version, licence, third-party software"), "{w}x{h}\n{s}");
        }
        assert!(press(&mut app, &[key(KeyCode::F(2))]).is_empty());
        assert!(matches!(app.popup, Some(Popup::About)));
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&app, w, h, "about");
            for want in ["<     o", "M A G V A U L T", "Apache License 2.0", "Rust crates", "any key closes"] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h} misses {want:?}\n{s}");
            }
        }
        assert!(press(&mut app, &[ch('x')]).is_empty());
        assert!(app.popup.is_none());
    }
}
