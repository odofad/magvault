//! Keys of the Library screen: the four panes, `a` add to the export list (with the name
//! prompt the first time), `e` export, `Esc` dashboard.

use crate::tui::library::Waiting;
use crate::tui::server::{Action, App, Popup, Screen};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

impl App {
    /// A key on the Library screen (no popup open).
    pub fn library_key(&mut self, k: KeyEvent) -> Option<Action> {
        if self.lib.naming.is_some() {
            let waiting = if self.pending.is_some() { Waiting::Yes } else { Waiting::No };
            return self.lib.name_key(k, waiting).map(Action::Submit);
        }
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                Some(Action::Refresh)
            }
            KeyCode::F(1) => {
                self.popup = Some(Popup::Help);
                None
            }
            KeyCode::Char('d') => {
                self.show_tech = !self.show_tech;
                None
            }
            KeyCode::Tab | KeyCode::Right | KeyCode::Enter => {
                self.lib.step_pane(1);
                None
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.lib.step_pane(-1);
                None
            }
            // Another project or mag is read from the database.
            KeyCode::Up => self.lib.move_sel(-1).then_some(Action::LibLoad),
            KeyCode::Down => self.lib.move_sel(1).then_some(Action::LibLoad),
            KeyCode::Char('r') => Some(Action::LibLoad),
            // A request: one at a time.
            KeyCode::Char('a' | 'e') if self.busy() => None,
            KeyCode::Char('a') => self.lib.add().map(Action::Submit),
            KeyCode::Char('e') => self.lib.start().map(Action::Submit),
            _ => None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::projects::{Request, RequestAction};
    use crate::tui::library::Pane;
    use std::time::Instant;

    #[test]
    fn the_dashboard_opens_the_library_and_esc_goes_back() {
        let mut a = app();
        assert_eq!(press(&mut a, &[ch('l')]), [Action::LibLoad]);
        assert_eq!(a.screen, Screen::Library);
        assert_eq!(press(&mut a, &[key(KeyCode::Esc)]), [Action::Refresh]);
        assert_eq!(a.screen, Screen::Dashboard);
    }

    #[test]
    fn the_panes_move_and_another_project_or_mag_is_read_again() {
        let mut a = library();
        assert_eq!(a.lib.pane(), Pane::Projects);
        assert_eq!(press(&mut a, &[key(KeyCode::Down)]), [Action::LibLoad]);
        assert!(a.lib.psel == 1 && a.lib.mags.is_empty() && a.lib.clips.is_empty());
        let mut a = library();
        press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(a.lib.pane(), Pane::Mags);
        assert_eq!(press(&mut a, &[key(KeyCode::Down)]), [Action::LibLoad]);
        assert_eq!(a.lib.msel, 1);
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Down), key(KeyCode::Down)]);
        assert_eq!((a.lib.pane(), a.lib.csel), (Pane::Clips, 0), "the clips were cleared for the new mag");
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Tab)]);
        assert_eq!(a.lib.pane(), Pane::Projects, "round");
        press(&mut a, &[key(KeyCode::BackTab)]);
        assert_eq!(a.lib.pane(), Pane::Export);
    }

    #[test]
    fn the_name_is_typed_into_its_prompt_and_esc_gives_up() {
        let mut a = library();
        assert!(press(&mut a, &[ch('a')]).is_empty());
        press(&mut a, &[ch('C'), ch('u'), ch('t'), ch('s')]);
        assert_eq!(a.lib.naming.as_ref().unwrap().text(), "Cuts");
        assert_eq!(a.screen, Screen::Library, "letters are the name's, not keys");
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r.len() == 2 && r[0].name == "Cuts"));
        press(&mut a, &[ch('a')]);
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.lib.naming.is_none() && a.screen == Screen::Library);
    }

    #[test]
    fn add_and_export_wait_for_serve_to_answer_the_last_request() {
        let mut a = library();
        with_export(&mut a);
        a.pending = Some(crate::tui::server::Pending {
            reqs: vec![Request::new(RequestAction::ExportAdd).unwrap()],
            since: Instant::now(),
        });
        assert!(press(&mut a, &[ch('a'), ch('e')]).is_empty());
        a.pending = None;
        let acts = press(&mut a, &[ch('e')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::ExportStart));
    }
}
