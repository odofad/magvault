//! Keys of the Library screen: the four panes, `a` add to the export list (with the name
//! prompt the first time), `e` export, `Esc` dashboard.

use super::Pane;
use crate::tui::server::{Action, App, Popup, Screen};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

const PANES: [Pane; 4] = [Pane::Projects, Pane::Mags, Pane::Clips, Pane::Export];

impl App {
    /// A key on the Library screen (no popup open).
    pub fn library_key(&mut self, k: KeyEvent) -> Option<Action> {
        if self.lib.naming.is_some() {
            return self.lib_name_key(k);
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
            KeyCode::Tab | KeyCode::Right => self.lib_pane(1),
            KeyCode::BackTab | KeyCode::Left => self.lib_pane(-1),
            KeyCode::Up => self.lib_move(-1),
            KeyCode::Down => self.lib_move(1),
            KeyCode::Enter => self.lib_pane(1),
            KeyCode::Char('r') => Some(Action::LibLoad),
            // A request: one at a time.
            KeyCode::Char('a' | 'e') if self.busy() => None,
            KeyCode::Char('a') => self.lib.add(),
            KeyCode::Char('e') => self.lib.start(),
            _ => None,
        }
    }

    fn lib_pane(&mut self, d: i32) -> Option<Action> {
        let i = PANES.iter().position(|&p| p == self.lib.pane()).unwrap_or(0) as i32;
        self.lib.pane = Some(PANES[(i + d).rem_euclid(PANES.len() as i32) as usize]);
        None
    }

    /// Up / Down in the pane; another project or mag is read from the database.
    fn lib_move(&mut self, d: i32) -> Option<Action> {
        let l = &mut self.lib;
        let step = |at: usize, len: usize| (at as i32 + d).clamp(0, len.saturating_sub(1) as i32) as usize;
        l.note = None;
        match l.pane() {
            Pane::Projects => {
                let i = step(l.psel, l.projects.len());
                (i != l.psel).then(|| {
                    (l.psel, l.msel, l.csel) = (i, 0, 0);
                    l.mags.clear();
                    l.clips.clear();
                    Action::LibLoad
                })
            }
            Pane::Mags => {
                let i = step(l.msel, l.mags.len());
                (i != l.msel).then(|| {
                    (l.msel, l.csel) = (i, 0);
                    l.clips.clear();
                    Action::LibLoad
                })
            }
            Pane::Clips => {
                l.csel = step(l.csel, l.clips.len());
                None
            }
            Pane::Export => None,
        }
    }

    /// The export's name being typed: Enter creates it, Esc gives up.
    fn lib_name_key(&mut self, k: KeyEvent) -> Option<Action> {
        let l = &mut self.lib;
        match k.code {
            KeyCode::Esc => {
                l.naming = None;
                l.note = None;
            }
            KeyCode::Enter if self.pending.is_some() => {}
            KeyCode::Enter => return l.name_entered(),
            _ => {
                l.naming.as_mut()?.key(&k);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::projects::{Request, RequestAction};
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
