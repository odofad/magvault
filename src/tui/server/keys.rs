//! Keys of the server TUI: the shared keys, the dashboard and the shared popups; then each
//! screen's own keys, in its folder. A key changes the screen state or returns an
//! [`Action`].

use super::{Action, App, Module, Popup, Screen, MODULES, WAITING};
use crate::projects::{Request, RequestAction};
use crate::tui::manual::Manual;
use crate::tui::nav;
use crate::tui::question::{answer, Answer};
use crate::tui::widgets::Note;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

impl App {
    /// A key. The status line belongs to the screen it was said on: it goes when the key
    /// leaves that screen.
    pub fn on_key(&mut self, k: KeyEvent) -> Option<Action> {
        let before = self.screen;
        let action = self.screen_key(k);
        if self.screen != before {
            self.status = None;
        }
        action
    }

    fn screen_key(&mut self, k: KeyEvent) -> Option<Action> {
        if let Some(p) = self.popup.take() {
            return self.popup_key(p, k);
        }
        // The shared keys first, the same on every screen; not while it takes text or
        // asks a question, where every key is the screen's.
        if self.at_rest() {
            match k.code {
                KeyCode::F(1) | KeyCode::Char('?') => {
                    self.popup = Some(Popup::Help);
                    return None;
                }
                KeyCode::Char('d') if self.screen.has_details() => {
                    self.show_tech = !self.show_tech;
                    return None;
                }
                _ => {}
            }
        }
        // The reader key's form has rows to explain, and F1 is no text.
        let form = matches!(self.clientkeys.flow, super::clientkeys::Flow::Program(_));
        if k.code == KeyCode::F(1) && self.screen == Screen::Access && form {
            self.popup = Some(Popup::Help);
            return None;
        }
        match self.screen {
            Screen::Dashboard => self.dashboard_key(k),
            Screen::Projects => self.projects_key(k),
            Screen::Encoder => self.encoder_key(k),
            Screen::Logging => self.logging_key(k),
            Screen::Library => self.library_key(k),
            Screen::Bins => self.bins_key(k),
            Screen::Settings => self.settings_key(k),
            Screen::Logs => self.logs_key(k),
            Screen::Access => self.access_key(k),
            Screen::Zmag => self.zmag_key(k),
            Screen::Profiles => self.profiles_key(k),
            Screen::Damaged => self.damaged_key(k),
        }
    }

    /// The screen is at rest: no text being typed and no question or picker open. The
    /// shared keys work only then.
    fn at_rest(&self) -> bool {
        match self.screen {
            Screen::Dashboard | Screen::Projects | Screen::Encoder | Screen::Bins | Screen::Logs | Screen::Damaged => {
                true
            }
            Screen::Logging => self.log.at_rest(),
            Screen::Library => {
                let l = &self.lib;
                l.naming.is_none() && l.picker.is_none() && !l.search.as_ref().is_some_and(|s| s.typing)
            }
            Screen::Settings => true,
            Screen::Access => self.access_at_rest(),
            Screen::Zmag => {
                let picking = matches!(&self.zmag.sub, super::zmag::Sub::Health(h) if h.pick.is_some());
                self.zmag.ask.is_none() && !picking
            }
            Screen::Profiles => self.profiles.ask.is_none() && self.profiles.editing.is_none(),
        }
    }

    /// A dashboard key: a module's letter ([`MODULES`]) opens it; `↑↓` and `Enter` too. A
    /// letter with Ctrl or Alt is not the letter (Ctrl+L opened the Library).
    fn dashboard_key(&mut self, k: KeyEvent) -> Option<Action> {
        if k.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) {
            return None;
        }
        match k.code {
            KeyCode::Char('q') => Some(Action::Quit),
            c if nav::moves(c) => {
                self.dsel = nav::step(c, self.dsel, self.menu().len());
                None
            }
            KeyCode::Enter => {
                let menu = self.menu();
                let m = menu[self.dsel.min(menu.len() - 1)].module;
                self.open_module(m)
            }
            KeyCode::Char('r') => Some(Action::Refresh),
            KeyCode::Char('f') => self.open_snapshots(),
            KeyCode::Char('o') => self.open_start(),
            KeyCode::Char('h') => self.open_damaged(),
            KeyCode::Char(c) => MODULES.iter().find(|m| m.key == c).and_then(|m| self.open_module(m.module)),
            _ => None,
        }
    }

    /// Open a module. One that is the admin's is refused here for the producer, with what
    /// [`MODULES`] says; the Encoder also tells serve, which logs the attempt.
    pub(super) fn open_module(&mut self, m: Module) -> Option<Action> {
        let row = MODULES.iter().find(|r| r.module == m)?;
        if self.producer && !row.admin_only.is_empty() {
            self.popup = Some(Popup::Notice(row.name.into(), row.admin_only.iter().map(|l| l.to_string()).collect()));
            // serve refuses it and logs the attempt, as for the CLI; its answer lands in the
            // status line.
            if m != Module::Encoder || self.requests.waiting() {
                return None;
            }
            return Some(Action::Submit(vec![Request::bare(RequestAction::EncoderOpen).ok()?]));
        }
        match m {
            Module::Projects => {
                self.screen = Screen::Projects;
                Some(Action::Refresh)
            }
            Module::Logging => {
                self.screen = Screen::Logging;
                self.log = crate::tui::logging::Logbook::default();
                Some(Action::LogLoad)
            }
            Module::Library => Some(self.open_library()),
            Module::Bins => Some(self.open_bins()),
            Module::Logs => Some(self.open_logs()),
            Module::Encoder => {
                self.screen = Screen::Encoder;
                self.jfollow = true;
                Some(Action::Refresh)
            }
            Module::Settings => self.open_settings(),
            Module::Access => self.open_access(),
            Module::Zmag => self.open_zmag(),
            Module::Profiles => self.open_profiles(crate::profile_edit::ProfileKind::Camera),
        }
    }

    /// A batch waits for serve: the key is refused with the one message, [`WAITING`], on
    /// the status line, as `submit` refuses.
    pub(super) fn busy(&mut self) -> bool {
        if self.requests.waiting() {
            self.status = Some(Note::warn(WAITING.into()));
            return true;
        }
        false
    }

    pub(super) fn popup_key(&mut self, p: Popup, k: KeyEvent) -> Option<Action> {
        match p {
            // F2, not `a`: `a` is a screen key (approve) the help itself describes.
            Popup::Help if k.code == KeyCode::F(2) => {
                self.popup = Some(Popup::About);
                None
            }
            Popup::Help if k.code == KeyCode::F(3) => {
                self.popup = Some(Popup::Manual(Manual::at(self.screen.page())));
                None
            }
            Popup::Manual(m) => {
                self.popup = m.key(k).map(Popup::Manual);
                None
            }
            Popup::Message(_) | Popup::Notice(..) | Popup::Failed(..) | Popup::Help | Popup::About => None,
            Popup::ProjectLog(log) => {
                self.popup = log.key(k).map(Popup::ProjectLog);
                None
            }
            Popup::Confirm(ask) => match answer(k) {
                Answer::Yes => Some(Action::Submit(ask.reqs)),
                Answer::No => None,
                Answer::NotYet => {
                    self.popup = Some(Popup::Confirm(ask));
                    None
                }
            },
            Popup::Back(b) => self.back_key(b, k),
            Popup::Merge { temp, into, sel } => self.merge_key(temp, into, sel, k),
            Popup::Lists(l) => self.lists_key(l, k),
            Popup::Readers(r) => self.readers_key(r, k),
            Popup::Start(pw) => self.start_key(pw, k),
            Popup::Snapshots(s) => self.snapshots_key(s, k),
            Popup::Discard(f) => {
                if answer(k) != Answer::Yes {
                    self.popup = Some(Popup::Form(f));
                }
                None
            }
            Popup::Form(f) => self.form_key(f, k),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, app, ch, key, press};
    use super::*;
    use crate::tui::question::Question;

    #[test]
    fn the_shared_popups_close_send_or_open_the_about_page() {
        let mut a = app();
        let r = Request::new(RequestAction::Close).unwrap();
        a.popup =
            Some(Popup::Confirm(Question { text: vec!["Close?".into()], yes: "close it", reqs: vec![r.clone()] }));
        assert!(press(&mut a, &[ch('x')]).is_empty() && matches!(a.popup, Some(Popup::Confirm { .. })), "kept");
        assert_eq!(press(&mut a, &[key(KeyCode::Enter)]), vec![Action::Submit(vec![r])]);
        a.popup = Some(Popup::Confirm(Question { text: Vec::new(), yes: "", reqs: Vec::new() }));
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none(), "Esc cancels");
        a.popup = Some(Popup::Help);
        press(&mut a, &[key(KeyCode::F(2))]);
        assert!(matches!(a.popup, Some(Popup::About)));
        press(&mut a, &[ch('z')]);
        assert!(a.popup.is_none(), "any key closes it");
    }

    #[test]
    fn a_letter_with_ctrl_on_the_dashboard_opens_nothing() {
        let mut a = admin();
        let ctrl_l = KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL);
        assert!(press(&mut a, &[ctrl_l]).is_empty());
        assert_eq!((a.screen, a.popup.is_none()), (Screen::Dashboard, true), "Ctrl+L is not l");
        press(&mut a, &[ch('l')]);
        assert_eq!(a.screen, Screen::Library, "l still opens it");
    }

    #[test]
    fn the_shared_keys_mean_the_same_on_every_screen_at_rest() {
        // Logging's exceptions (PLAN.md D60): Space plays, the digits set the shot size,
        // [ ] ← → move in the clip, and d is the description.
        let screens = [
            Screen::Dashboard,
            Screen::Projects,
            Screen::Encoder,
            Screen::Logging,
            Screen::Library,
            Screen::Bins,
            Screen::Settings,
            Screen::Logs,
            Screen::Access,
            Screen::Zmag,
            Screen::Profiles,
            Screen::Damaged,
        ];
        for s in screens {
            let mut a = admin();
            a.screen = s;
            assert!(press(&mut a, &[key(KeyCode::F(1))]).is_empty());
            assert!(matches!(a.popup, Some(Popup::Help)), "F1 on {s:?}");
            a.popup = None;
            press(&mut a, &[ch('d')]);
            assert_eq!(a.show_tech, s.has_details(), "d on {s:?}");
        }
    }

    #[test]
    fn a_screen_taking_text_keeps_the_shared_keys() {
        let mut a = app();
        a.screen = Screen::Library;
        a.lib.export_project();
        assert!(a.lib.naming.is_none(), "no project yet");
        crate::tui::library::fixtures::fill(&mut a.lib);
        a.lib.export_project();
        press(&mut a, &[key(KeyCode::F(1)), ch('d')]);
        assert!(a.popup.is_none() && !a.show_tech, "typed into the export's name");
    }
}
