//! Keys of the Library screen: the four panes, `Space` and `Shift+↑↓` mark mags, `e` export
//! the marked mags or the selected one, and in the projects pane the whole project (with the
//! name prompt; serve queues the copies), `Esc` dashboard.

use crate::projects::Request;
use crate::tui::library::{Back, Pane, Sort, Waiting};
use crate::tui::nav;
use crate::tui::server::{Action, App, Popup, Screen};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

impl App {
    /// A key on the Library screen (no popup of the App open).
    pub fn library_key(&mut self, k: KeyEvent) -> Option<Action> {
        if let Some(taken) = self.library_popup_key(k) {
            return taken;
        }
        if let Some(taken) = self.library_mark_key(k) {
            return taken;
        }
        if let Some(taken) = self.library_back_key(k) {
            return taken;
        }
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                Some(Action::Refresh)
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
            c if nav::moves(c) => self.lib.move_sel(nav::by(c)).then_some(Action::LibLoad),
            KeyCode::Char('r') => Some(Action::LibLoad),
            KeyCode::Char('/') => {
                self.lib.search_open();
                None
            }
            KeyCode::Char('e' | 'm' | 'c' | 'x') if self.producer => {
                self.lib.note = Some("admin only: you can browse".into());
                None
            }
            // A request: one at a time.
            KeyCode::Char('e' | 'm' | 'c' | 'x') if self.busy() => None,
            KeyCode::Char('m') => {
                self.lib.pick(Sort::Move);
                None
            }
            KeyCode::Char('c') => {
                self.lib.pick(Sort::Copy);
                None
            }
            KeyCode::Char('x') => {
                let (text, reqs) = self.lib.remove_ask()?;
                self.popup = Some(Popup::Confirm { text, reqs });
                None
            }
            KeyCode::Char('e') => {
                match self.lib.pane() {
                    Pane::Projects if self.lib.marked.is_empty() => self.lib.export_project(),
                    _ => self.lib.export_mag(),
                }
                None
            }
            _ => None,
        }
    }

    /// `u`, and `x` on a mag that is coming back (it stays cold); `None` for any other key.
    fn library_back_key(&mut self, k: KeyEvent) -> Option<Option<Action>> {
        let cancel = if k.code == KeyCode::Char('x') { self.lib.cancel_ask() } else { None };
        if k.code != KeyCode::Char('u') && cancel.is_none() {
            return None;
        }
        if self.busy() {
            return Some(None);
        }
        if let Some((text, reqs)) = cancel {
            self.popup = Some(Popup::Confirm { text, reqs });
            return Some(None);
        }
        Some(self.bring_back())
    }

    /// `u`: a mag in the recycle bin comes back at once; for one on its zmags the question is
    /// read first (what it needs).
    fn bring_back(&mut self) -> Option<Action> {
        let (mags, name) = self.lib.back()?;
        if !self.lib.in_bin(&mags) {
            return Some(Action::LibNeeds(mags, name));
        }
        Some(Action::Submit(mags.iter().filter_map(|m| Request::mag_pull(m, "").ok()).collect()))
    }

    /// A key at the question: Enter asks for the mags.
    pub(in crate::tui::server) fn back_key(&mut self, b: Back, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Enter if b.can() => Some(Action::Submit(b.requests())),
            KeyCode::Esc => None,
            _ => {
                self.popup = Some(Popup::Back(b));
                None
            }
        }
    }

    /// A key that marks mags or takes the marks away (Esc does that first); `None` for any
    /// other key.
    fn library_mark_key(&mut self, k: KeyEvent) -> Option<Option<Action>> {
        if k.code == KeyCode::Esc && !self.lib.marked.is_empty() {
            self.lib.marked.clear();
            return Some(None);
        }
        if self.producer || self.lib.pane() != Pane::Mags {
            return None;
        }
        let shift = k.modifiers.contains(KeyModifiers::SHIFT);
        match k.code {
            KeyCode::Up if shift => Some(self.lib.mark_on(-1).then_some(Action::LibLoad)),
            KeyCode::Down if shift => Some(self.lib.mark_on(1).then_some(Action::LibLoad)),
            KeyCode::Char(' ') => {
                self.lib.mark();
                Some(None)
            }
            _ => None,
        }
    }

    /// A key for the Library's own popups (the export's name, the project popup, the
    /// search); `None` when none is open.
    fn library_popup_key(&mut self, k: KeyEvent) -> Option<Option<Action>> {
        if self.lib.naming.is_some() {
            let waiting = if self.requests.waiting() { Waiting::Yes } else { Waiting::No };
            return Some(self.lib.name_key(k, waiting).map(Action::Submit));
        }
        if self.lib.picker.is_some() {
            if let Some((text, reqs)) = self.lib.picker_key(k) {
                self.popup = Some(Popup::Confirm { text, reqs });
            }
            return Some(None);
        }
        self.lib.search.as_ref()?;
        Some(match self.lib.search_key(k) {
            Some(false) => None,
            Some(true) | None => Some(Action::LibLoad),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::projects::RequestAction;
    use crate::tui::widgets::Note;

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
        assert_eq!(a.lib.pane(), Pane::Details);
    }

    #[test]
    fn the_name_is_typed_into_its_prompt_and_esc_gives_up() {
        let mut a = library();
        assert!(press(&mut a, &[key(KeyCode::Tab), ch('e')]).is_empty());
        a.lib.naming.as_mut().unwrap().input.set("");
        press(&mut a, &[ch('C'), ch('u'), ch('t'), ch('s')]);
        assert_eq!(a.lib.naming.as_ref().unwrap().input.text(), "Cuts");
        assert_eq!(a.screen, Screen::Library, "letters are the name's, not keys");
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::Submit(r)] if r.len() == 2 && r[0].library().unwrap().name == "Cuts")
        );
        press(&mut a, &[key(KeyCode::BackTab), ch('e')]);
        assert_eq!(a.lib.naming.as_ref().unwrap().mags.len(), 2, "in the projects pane: every mag of the project");
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.lib.naming.is_none() && a.screen == Screen::Library);
    }

    #[test]
    fn a_producer_browses_and_is_told_exports_are_the_admins() {
        let mut a = app();
        press(&mut a, &[ch('l')]);
        crate::tui::library::fixtures::fill(&mut a.lib);
        for c in ['e', 'm', 'c', 'x'] {
            a.lib.note = None;
            assert!(press(&mut a, &[ch(c)]).is_empty(), "{c}");
            assert!(a.lib.naming.is_none() && a.lib.picker.is_none() && a.popup.is_none(), "{c}");
            assert!(a.lib.note.as_deref().unwrap().contains("admin only: you can browse"), "{c}");
        }
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            assert!(s.contains("admin only: you can browse"), "whole\n{s}");
            assert!(!s.contains("e export") && s.contains("/ search"), "{s}");
        }
    }

    #[test]
    fn u_asks_what_it_needs_and_a_mag_in_the_bin_comes_back_at_once() {
        use crate::tui::library::fixtures::{fill, COLD};
        // A producer may: it deletes nothing (D66).
        let mut a = app();
        press(&mut a, &[ch('l')]);
        fill(&mut a.lib);
        press(&mut a, &[key(KeyCode::Tab)]);
        assert!(!screen(&a, 120, 36).contains("u bring back   "), "not for a mag that is here");
        a.lib.msel = 1;
        assert!(screen(&a, 120, 36).contains("u bring back   "), "{}", screen(&a, 120, 36));
        let acts = press(&mut a, &[ch('u')]);
        assert!(matches!(acts.as_slice(), [Action::LibNeeds(mags, _)] if mags == &[COLD]), "{acts:?}");
        let needs = crate::zmag::asks::Needs { size: 1, free: Some(9), zmags: vec![vec!["zmag-03".into()]] };
        let b = Back { mags: vec![COLD.into()], name: "a mag".into(), needs, docked: Some(Vec::new()) };
        a.popup = Some(Popup::Back(b));
        for (w, h) in [(120, 36), (150, 42)] {
            assert!(screen(&a, w, h).contains("○  Dock zmag-03"), "{}", screen(&a, w, h));
        }
        assert!(press(&mut a, &[ch('y')]).is_empty() && a.popup.is_some(), "Enter asks, nothing else");
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::MagPull), "{acts:?}");
        a.lib.hot.insert(COLD.into());
        let acts = press(&mut a, &[ch('u')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::MagPull), "{acts:?}");
    }

    #[test]
    fn m_picks_a_project_then_asks_and_x_asks() {
        let mut a = library();
        assert!(press(&mut a, &[ch('m')]).is_empty());
        assert!(a.lib.picker.is_some());
        press(&mut a, &[ch('d')]);
        assert!(!a.show_tech, "d is typed into the filter");
        press(&mut a, &[key(KeyCode::Backspace)]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty(), "Karoo is closed: no target");
        assert!(a.popup.is_none() && a.lib.picker.is_some(), "kept: the filter may change");
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.lib.picker.is_none());
        let (text, _) = a.lib.remove_ask().unwrap();
        press(&mut a, &[ch('x')]);
        assert!(
            matches!(&a.popup, Some(Popup::Confirm { text: t, reqs }) if *t == text && reqs[0].action == RequestAction::MagRemove)
        );
        let acts = press(&mut a, &[ch('y')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::MagRemove));
    }

    #[test]
    fn space_and_shift_mark_mags_and_esc_takes_the_marks_away_first() {
        let shift = |c| KeyEvent::new(c, KeyModifiers::SHIFT);
        let mut a = library();
        press(&mut a, &[ch(' ')]);
        assert!(a.lib.marked.is_empty(), "only in the Mags pane");
        press(&mut a, &[key(KeyCode::Tab), ch(' ')]);
        assert_eq!(a.lib.marks().len(), 1);
        assert_eq!(press(&mut a, &[shift(KeyCode::Down)]), [Action::LibLoad]);
        assert_eq!(a.lib.marks().len(), 2);
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert!(a.lib.marked.is_empty() && a.screen == Screen::Library);
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(a.screen, Screen::Dashboard);
        let mut p = app();
        press(&mut p, &[ch('l')]);
        crate::tui::library::fixtures::fill(&mut p.lib);
        press(&mut p, &[key(KeyCode::Tab), ch(' '), shift(KeyCode::Down)]);
        assert!(p.lib.marked.is_empty(), "a producer has nothing to do with them");
    }

    #[test]
    fn an_export_waits_for_serve_to_answer_the_last_request() {
        let mut a = library();
        a.requests.sent(vec![Request::new(RequestAction::ExportAdd).unwrap()], None);
        assert!(press(&mut a, &[ch('e')]).is_empty());
        assert!(a.lib.naming.is_none());
        assert_eq!(a.status, Some(Note::warn(crate::tui::server::WAITING.into())));
        a.requests = Default::default();
        press(&mut a, &[ch('e')]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r.last().unwrap().action == RequestAction::ExportAdd));
    }
}
