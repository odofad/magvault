//! The server's Settings screen (PLAN.md "Settings module"; docs/mockups/settings.md):
//! the admin edits the nine `path.conf` roots (the shared rows and keys, `tui::settings`).
//! Ctrl+S sends the changes to serve as one `settings-save` request, refused here while any
//! root has an error; serve checks again, writes `path.conf` and creates what is missing.
//! Admin only.
//!
//! Files: this one (reading the roots, the keys' requests), `view`.

use super::{Action, App, Request, Screen};
use crate::config::roots;
use crate::config::Config;
pub use crate::tui::settings::{Discard, Row, Settings};
use crate::tui::settings::{Edit, Step};
use crate::tui::widgets::Note;
use ratatui::crossterm::event::KeyEvent;

pub mod view;

/// Read `path.conf` again: every root as on disk, checked; the selection is kept.
pub fn load(cfg: &Config, s: &mut Settings) {
    s.config = cfg.dir.clone();
    match roots::read(&cfg.dir) {
        Ok(kv) => s.set_rows(kv.into_iter().map(|(k, v)| (k, v, Edit::Free)).collect()),
        Err(e) => s.error = Some(e.into_msg()),
    }
}

impl App {
    /// `s` on the dashboard: the admin's Settings; another account is told so.
    /// The Settings screen, for the admin (the producer is refused by `open_module`).
    pub fn open_settings(&mut self) -> Option<Action> {
        self.screen = Screen::Settings;
        self.settings = Settings::default();
        Some(Action::SetLoad)
    }

    /// A key on the Settings screen (no popup open). Ctrl+S sends the changed roots to
    /// serve as one `settings-save` request, one at a time.
    pub fn settings_key(&mut self, k: KeyEvent) -> Option<Action> {
        // Ctrl+L: the locations and people lists (D37; Logging setup takes it in Phase 8).
        use ratatui::crossterm::event::{KeyCode, KeyModifiers};
        if k.code == KeyCode::Char('l') && k.modifiers.contains(KeyModifiers::CONTROL) {
            return self.open_lists();
        }
        // `a`: the programs with read access (D36), not while a value is typed.
        let at_rest = self.settings.editing.is_none() && self.settings.asking.is_none();
        if k.code == KeyCode::Char('a') && k.modifiers.is_empty() && at_rest {
            return self.open_readers();
        }
        match self.settings.key(k) {
            Step::Stay => None,
            Step::Save(changes) => Some(Action::Submit(vec![Request::settings_save(changes).ok()?])),
            Step::Refused(why) => {
                self.status = Some(Note::warn(why));
                None
            }
            Step::Unchanged => {
                self.status = Some(Note::good(crate::tui::settings::UNCHANGED.into()));
                None
            }
            Step::Reload => Some(Action::SetLoad),
            Step::Leave => {
                self.screen = Screen::Dashboard;
                self.status = None;
                Some(Action::Refresh)
            }
            // The shared key layer (keys.rs) takes F1 and d before the screen sees them.
            Step::Help | Step::Details => None,
        }
    }
}

#[cfg(test)]
pub(super) mod fixtures {
    //! The screen on the mockup's sample: nine roots, `custom_encode` to be created.
    use super::*;
    use crate::config::roots::RootCheck;

    pub fn settings_app() -> App {
        let mut a = super::super::tests::app();
        a.producer = false;
        a.screen = Screen::Settings;
        let s = &mut a.settings;
        s.config = std::path::PathBuf::from("/srv/magvault/config");
        s.rows = roots::ROOTS
            .iter()
            .map(|k| {
                let value = match *k {
                    "bins" => "/srv/bins".to_string(),
                    _ => format!("/srv/magvault/{k}"),
                };
                let check = if *k == "custom_encode" { RootCheck::WillCreate } else { RootCheck::Exists };
                Row { key: k.to_string(), disk: value.clone(), value, check, edit: Edit::Free }
            })
            .collect();
        a
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press};
    use super::fixtures::settings_app;
    use super::*;
    use crate::config::roots::RootCheck;
    use crate::projects::RequestAction;
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};

    fn ctrl_s() -> KeyEvent {
        KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)
    }

    #[test]
    fn the_admin_opens_settings_and_another_account_is_told() {
        let mut a = app();
        a.producer = false;
        assert!(matches!(press(&mut a, &[ch('s')]).as_slice(), [Action::SetLoad]));
        assert_eq!(a.screen, Screen::Settings);
        let mut a = app();
        a.producer = true;
        assert!(press(&mut a, &[ch('s')]).is_empty());
        assert_eq!(a.screen, Screen::Dashboard);
        assert!(
            matches!(&a.popup, Some(super::super::Popup::Notice(t, m)) if t == "Settings" && m[0].contains("admin's"))
        );
    }

    #[test]
    fn a_value_is_edited_checked_and_saved_as_one_request() {
        let s = crate::testkit::server("tui-settings-save");
        let mut a = settings_app();
        load(&s.cfg, &mut a.settings);
        assert!(a.settings.rows.iter().all(|r| r.check.ok()), "a fresh install");
        a.settings.sel = 4;
        assert_eq!(a.settings.row().unwrap().key, "logs");
        press(&mut a, &[key(KeyCode::Enter)]);
        let new = s.root.join("var-log").display().to_string();
        a.settings.editing.as_mut().unwrap().set(&new);
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(a.settings.editing.is_none() && a.settings.dirty());
        assert_eq!(a.settings.row().unwrap().check, RootCheck::WillCreate);
        let acts = press(&mut a, &[ctrl_s()]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (reqs[0].action, reqs[0].settings().unwrap().roots.clone()),
            (RequestAction::SettingsSave, vec![("logs".to_string(), new)])
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn save_is_blocked_by_an_error_and_says_so() {
        let s = crate::testkit::server("tui-settings-blocked");
        let mut a = settings_app();
        load(&s.cfg, &mut a.settings);
        press(&mut a, &[key(KeyCode::Enter)]);
        a.settings.editing.as_mut().unwrap().set("");
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(press(&mut a, &[ctrl_s()]).is_empty());
        let n = a.status.clone().unwrap();
        let (ok, line) = (n.ok(), n.text);
        assert!(!ok && line.contains("not saved: mags a path is required"), "{line}");
        let mut a = settings_app();
        assert!(press(&mut a, &[ctrl_s()]).is_empty());
        assert_eq!(a.status, Some(Note::good("nothing to save: the file is as shown".into())), "not amber");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
