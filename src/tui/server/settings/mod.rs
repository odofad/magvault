//! The server's Settings screen (PLAN.md "Settings module", D68; docs/mockups/settings.md):
//! where everything Magvault keeps is, as facts. The setup put it there, and a changed path
//! would move no data, so nothing is edited here (owner, 26 December 2026); on a server that
//! was set up by hand `magvault settings set` still does it. From here the lists (`Ctrl+L`).
//! Admin only.
//!
//! Files: this one (reading the folders, the keys), `view`.

use super::{Action, App, Screen};
use crate::config::roots::{self, RootCheck};
use crate::config::Config;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub mod view;

/// A folder: what is in it, where it is, and whether it is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub key: String,
    pub path: String,
    pub check: RootCheck,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub config: std::path::PathBuf,
    pub facts: Vec<Fact>,
    pub error: Option<String>,
}

/// What a person calls the folder of a `path.conf` root.
pub fn name_of(root: &str) -> &str {
    match root {
        "mags" => "Mags",
        "proxies" => "Proxies",
        "bins" => "Exports",
        "db" => "Database",
        "logs" => "Logs",
        "cameras" => "Camera profiles",
        "encoders" => "Encoder profiles",
        "custom_encode" => "Custom encodes",
        "event_folder" => "Event folder",
        other => other,
    }
}

/// Read `path.conf`: every folder, checked.
pub fn load(cfg: &Config, s: &mut Settings) {
    *s = Settings { config: cfg.dir.clone(), ..Settings::default() };
    match roots::read(&cfg.dir) {
        Ok(kv) => {
            let fact = |(key, path): (String, String)| Fact { check: roots::check(&cfg.dir, &key, &path), key, path };
            s.facts = kv.into_iter().map(fact).collect();
        }
        Err(e) => s.error = Some(e.into_msg()),
    }
}

impl App {
    /// `s` on the dashboard: the Settings screen, for the admin (the producer is refused by
    /// `open_module`).
    pub fn open_settings(&mut self) -> Option<Action> {
        self.screen = Screen::Settings;
        self.settings = Settings::default();
        Some(Action::SetLoad)
    }

    /// A key on the Settings screen (no popup open).
    pub fn settings_key(&mut self, k: KeyEvent) -> Option<Action> {
        match k.code {
            // The locations and people lists (D37).
            KeyCode::Char('l') if k.modifiers.contains(KeyModifiers::CONTROL) => self.open_lists(),
            KeyCode::Char('r') => Some(Action::SetLoad),
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                self.status = None;
                Some(Action::Refresh)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press};
    use super::*;

    #[test]
    fn the_admin_opens_settings_and_another_account_is_told() {
        let mut a = app();
        a.producer = false;
        assert!(matches!(press(&mut a, &[ch('s')]).as_slice(), [Action::SetLoad]));
        assert_eq!(a.screen, Screen::Settings);
        assert_eq!(press(&mut a, &[key(KeyCode::Esc)]), [Action::Refresh]);
        let mut a = app();
        a.producer = true;
        assert!(press(&mut a, &[ch('s')]).is_empty());
        assert_eq!(a.screen, Screen::Dashboard);
        assert!(
            matches!(&a.popup, Some(super::super::Popup::Notice(t, m)) if t == "Settings" && m[0].contains("administrator's"))
        );
    }

    #[test]
    fn every_folder_is_read_and_checked_and_no_key_changes_one() {
        let s = crate::testkit::server("tui-settings-facts");
        let mut a = app();
        (a.producer, a.screen) = (false, Screen::Settings);
        load(&s.cfg, &mut a.settings);
        assert_eq!(a.settings.facts.len(), roots::ROOTS.len());
        assert!(a.settings.facts.iter().all(|f| f.check.ok()), "a fresh install");
        assert!(a.settings.facts.iter().all(|f| name_of(&f.key) != f.key), "each has a name");
        let before = a.settings.clone();
        let save = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL);
        assert!(press(&mut a, &[key(KeyCode::Enter), ch('x'), save]).is_empty());
        assert_eq!(a.settings, before);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
