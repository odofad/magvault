//! The server's Settings screen (PLAN.md "Settings module"; docs/mockups/settings.md):
//! the admin edits the ten `path.conf` roots, each checked as it is typed (it exists, it
//! can be created, or what is wrong). Ctrl+S sends the changes to serve as one
//! `settings-save` request, refused here while any root has an error; serve checks again,
//! writes `path.conf` and creates what is missing. `r` reads `path.conf` again; Esc and `r`
//! ask "Discard changes?" when something is not saved. Admin only.
//!
//! Files: this one (the state and its keys), `view`.

use super::{Action, App, Popup, Request, RequestAction, Screen};
use crate::config::roots::{self, RootCheck};
use crate::config::Config;
use crate::tui::input::TextInput;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;

pub mod view;

/// The longest root value, in characters.
const VALUE_MAX: usize = 400;

/// A `path.conf` root: on disk, as edited, and its check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    pub disk: String,
    pub value: String,
    pub check: RootCheck,
}

impl Row {
    pub fn changed(&self) -> bool {
        self.value.trim() != self.disk
    }
}

/// What "Discard changes?" leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discard {
    Leave,
    Reload,
}

#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// The server's config folder (relative roots are under it).
    pub config: PathBuf,
    pub rows: Vec<Row>,
    pub sel: usize,
    /// The value being typed.
    pub editing: Option<TextInput>,
    /// "Discard changes?" is asked.
    pub asking: Option<Discard>,
    pub error: Option<String>,
}

impl Settings {
    pub fn row(&self) -> Option<&Row> {
        self.rows.get(self.sel)
    }

    pub fn dirty(&self) -> bool {
        self.rows.iter().any(Row::changed)
    }

    /// The first root with an error.
    pub fn blocked(&self) -> Option<&Row> {
        self.rows.iter().find(|r| !r.check.ok())
    }

    fn recheck(&mut self, i: usize) {
        if let Some(r) = self.rows.get_mut(i) {
            r.check = roots::check(&self.config, &r.key, &r.value);
        }
    }
}

/// Read `path.conf` again: every root as on disk, checked; the selection is kept.
pub fn load(cfg: &Config, s: &mut Settings) {
    s.config = cfg.dir.clone();
    s.editing = None;
    s.asking = None;
    match roots::read(&cfg.dir) {
        Ok(kv) => {
            s.error = None;
            s.rows = kv
                .into_iter()
                .map(|(key, value)| Row {
                    check: roots::check(&cfg.dir, &key, &value),
                    disk: value.clone(),
                    key,
                    value,
                })
                .collect();
        }
        Err(e) => s.error = Some(e.into_msg()),
    }
    s.sel = s.sel.min(s.rows.len().saturating_sub(1));
}

impl App {
    /// `s` on the dashboard: the admin's Settings; another account is told so.
    pub fn open_settings(&mut self) -> Option<Action> {
        if self.producer {
            self.popup = Some(Popup::Notice(
                "Settings".into(),
                vec![roots_admin_only().into(), "Ask the admin (magvault) to change path.conf.".into()],
            ));
            return None;
        }
        self.screen = Screen::Settings;
        self.settings = Settings::default();
        Some(Action::SetLoad)
    }

    /// A key on the Settings screen (no popup open).
    pub fn settings_key(&mut self, k: KeyEvent) -> Option<Action> {
        if self.settings.asking.is_some() {
            return self.discard_key(k);
        }
        if self.settings.editing.is_some() {
            self.edit_key(k);
            return None;
        }
        let s = &mut self.settings;
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Char('s') if ctrl => self.save(),
            KeyCode::Esc if s.dirty() => {
                s.asking = Some(Discard::Leave);
                None
            }
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                self.status = None;
                Some(Action::Refresh)
            }
            KeyCode::Char('r') if s.dirty() => {
                s.asking = Some(Discard::Reload);
                None
            }
            KeyCode::Char('r') => Some(Action::SetLoad),
            KeyCode::F(1) => {
                self.popup = Some(Popup::Help);
                None
            }
            KeyCode::Char('d') => {
                self.show_tech = !self.show_tech;
                None
            }
            KeyCode::Up => {
                s.sel = s.sel.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                s.sel = (s.sel + 1).min(s.rows.len().saturating_sub(1));
                None
            }
            KeyCode::Enter => {
                let v = s.row()?.value.clone();
                s.editing = Some(TextInput::new(&v, VALUE_MAX));
                None
            }
            _ => None,
        }
    }

    /// Typing a value: Enter keeps it (checked at once), Esc puts the old one back.
    fn edit_key(&mut self, k: KeyEvent) {
        let s = &mut self.settings;
        match k.code {
            KeyCode::Enter => {
                let text = s.editing.take().map(|t| t.text().to_string()).unwrap_or_default();
                if let Some(r) = s.rows.get_mut(s.sel) {
                    r.value = text.trim().to_string();
                }
                let i = s.sel;
                s.recheck(i);
            }
            KeyCode::Esc => s.editing = None,
            _ => {
                if let Some(t) = s.editing.as_mut() {
                    t.key(&k);
                }
            }
        }
    }

    /// "Discard changes?": y does what was asked, n or Esc stays.
    fn discard_key(&mut self, k: KeyEvent) -> Option<Action> {
        let what = self.settings.asking.take()?;
        if k.code != KeyCode::Char('y') {
            return None;
        }
        match what {
            Discard::Reload => Some(Action::SetLoad),
            Discard::Leave => {
                self.screen = Screen::Dashboard;
                self.status = None;
                Some(Action::Refresh)
            }
        }
    }

    /// Ctrl+S: the changed roots to serve, in one request; refused while one has an error.
    fn save(&mut self) -> Option<Action> {
        if self.pending.is_some() {
            return None;
        }
        let s = &self.settings;
        if let Some(r) = s.blocked() {
            let why = match &r.check {
                RootCheck::Error(e) => e.clone(),
                _ => String::new(),
            };
            self.status =
                Some((false, format!("not saved: {} {why}; save is blocked while any root has an error", r.key)));
            return None;
        }
        let changes: Vec<(String, String)> =
            s.rows.iter().filter(|r| r.changed()).map(|r| (r.key.clone(), r.value.trim().to_string())).collect();
        if changes.is_empty() {
            self.status = Some((true, "nothing to save: path.conf is as shown".into()));
            return None;
        }
        let mut r = Request::new(RequestAction::SettingsSave).ok()?;
        r.settings = changes;
        Some(Action::Submit(vec![r]))
    }
}

/// Why the screen is the admin's.
pub fn roots_admin_only() -> &'static str {
    "Settings are the admin's: path.conf is changed by the account serve runs as."
}

#[cfg(test)]
pub(super) mod fixtures {
    //! The screen on the mockup's sample: ten roots, `custom_encode` to be created.
    use super::*;

    pub fn settings_app() -> App {
        let mut a = super::super::tests::app();
        a.producer = false;
        a.screen = Screen::Settings;
        let s = &mut a.settings;
        s.config = PathBuf::from("/srv/magvault/config");
        s.rows = roots::ROOTS
            .iter()
            .map(|k| {
                let value = match *k {
                    "bins" => "/srv/bins".to_string(),
                    "telemetry_live" => "/dev/shm/magvault-telemetry.json".to_string(),
                    _ => format!("/srv/magvault/{k}"),
                };
                let check = if *k == "custom_encode" { RootCheck::WillCreate } else { RootCheck::Exists };
                Row { key: k.to_string(), disk: value.clone(), value, check }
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
        assert!(matches!(&a.popup, Some(Popup::Notice(t, m)) if t == "Settings" && m[0].contains("admin's")));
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
            (reqs[0].action, reqs[0].settings.clone()),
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
        let (ok, line) = a.status.clone().unwrap();
        assert!(!ok && line.contains("not saved: mags a path is required"), "{line}");
        // Esc while typing puts the value back.
        press(&mut a, &[key(KeyCode::Enter), ch('x'), key(KeyCode::Esc)]);
        assert_eq!(a.settings.row().unwrap().value, "");
        let mut a = settings_app();
        assert!(press(&mut a, &[ctrl_s()]).is_empty());
        assert!(a.status.as_ref().unwrap().1.starts_with("nothing to save"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn esc_and_r_ask_before_dropping_changes() {
        let mut a = settings_app();
        assert!(matches!(press(&mut a, &[ch('r')]).as_slice(), [Action::SetLoad]), "nothing changed: no question");
        a.settings.rows[0].value = "/elsewhere".into();
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert_eq!(a.settings.asking, Some(Discard::Leave));
        assert!(press(&mut a, &[ch('n')]).is_empty());
        assert_eq!((a.screen, a.settings.asking), (Screen::Settings, None), "n stays");
        press(&mut a, &[ch('r')]);
        assert!(matches!(press(&mut a, &[ch('y')]).as_slice(), [Action::SetLoad]));
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(matches!(press(&mut a, &[ch('y')]).as_slice(), [Action::Refresh]));
        assert_eq!(a.screen, Screen::Dashboard);
        let mut a = settings_app();
        assert!(matches!(press(&mut a, &[key(KeyCode::Esc)]).as_slice(), [Action::Refresh]), "clean: straight back");
    }
}
