//! The Settings screen's rows, as both TUIs edit them (PLAN.md "Settings module"): each
//! setting on disk and as edited, checked as it is typed; Enter edits, Ctrl+S saves (not
//! while a row has an error), `r` reads again and Esc leaves, both asking "Discard
//! changes?" when something is not saved. The server edits the eight `path.conf` roots
//! (`tui::server::settings`); the client its proxy cache and how it reaches the server
//! (`tui::client::settings`).

use crate::config::roots::{self, RootCheck};
use crate::tui::input::TextInput;
use crate::tui::widgets::Note;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;

/// The longest value, in characters.
const VALUE_MAX: usize = 400;

/// How a row may be edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Any value its check accepts.
    Free,
    /// The client's server host and user (PLAN.md: "limited edit"): a name only.
    Limited,
    /// Shown, not edited (the local test transport).
    Fixed,
}

/// A setting: on disk, as edited, and its check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    pub disk: String,
    pub value: String,
    pub check: RootCheck,
    pub edit: Edit,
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

/// What `Unchanged` says.
pub const UNCHANGED: &str = "nothing to save: the file is as shown";

/// What a key asks of the TUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Stay,
    /// Save these (key, value) changes.
    Save(Vec<(String, String)>),
    /// Not saved: why.
    Refused(String),
    /// Nothing to save: the file is as shown (not a refusal).
    Unchanged,
    Reload,
    Leave,
    Help,
    Details,
}

#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// The config folder (relative paths are under it).
    pub config: PathBuf,
    pub rows: Vec<Row>,
    pub sel: usize,
    /// The value being typed.
    pub editing: Option<TextInput>,
    /// "Discard changes?" is asked.
    pub asking: Option<Discard>,
    pub error: Option<String>,
    /// The client's answer to a key or a save: (fine, text).
    pub note: Option<Note>,
}

/// A value's check, by its key: a folder root, the client's proxy cache,
/// or the client's server host / user.
pub fn check(config: &std::path::Path, key: &str, value: &str) -> RootCheck {
    match key {
        crate::config::SERVER_HOST => crate::config::check_host(value),
        crate::config::SERVER_USER => crate::config::check_user(value),
        _ => roots::check(config, key, value),
    }
}

impl Settings {
    pub fn row(&self) -> Option<&Row> {
        self.rows.get(self.sel)
    }

    pub fn dirty(&self) -> bool {
        self.rows.iter().any(Row::changed)
    }

    /// The first row with an error.
    pub fn blocked(&self) -> Option<&Row> {
        self.rows.iter().find(|r| !r.check.ok())
    }

    /// Rows read from disk: `(key, value, edit)`, each checked; the selection is kept.
    pub fn set_rows(&mut self, rows: Vec<(String, String, Edit)>) {
        let config = self.config.clone();
        self.rows = rows
            .into_iter()
            .map(|(key, value, edit)| Row {
                check: check(&config, &key, &value),
                disk: value.clone(),
                value,
                key,
                edit,
            })
            .collect();
        self.sel = self.sel.min(self.rows.len().saturating_sub(1));
        (self.editing, self.asking, self.error) = (None, None, None);
    }

    /// A key on the screen.
    pub fn key(&mut self, k: KeyEvent) -> Step {
        if let Some(what) = self.asking.take() {
            return match (k.code, what) {
                (KeyCode::Char('y'), Discard::Reload) => Step::Reload,
                (KeyCode::Char('y'), Discard::Leave) => Step::Leave,
                _ => Step::Stay,
            };
        }
        if self.editing.is_some() {
            self.edit_key(k);
            return Step::Stay;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Char('s') if ctrl => self.save(),
            KeyCode::Esc | KeyCode::Char('r') if self.dirty() => {
                self.asking = Some(if k.code == KeyCode::Esc { Discard::Leave } else { Discard::Reload });
                Step::Stay
            }
            KeyCode::Esc => Step::Leave,
            KeyCode::Char('r') => Step::Reload,
            KeyCode::F(1) => Step::Help,
            KeyCode::Char('d') => Step::Details,
            KeyCode::Up => {
                self.sel = self.sel.saturating_sub(1);
                Step::Stay
            }
            KeyCode::Down => {
                self.sel = (self.sel + 1).min(self.rows.len().saturating_sub(1));
                Step::Stay
            }
            KeyCode::Enter => {
                if let Some(r) = self.row().filter(|r| r.edit != Edit::Fixed) {
                    self.editing = Some(TextInput::new(&r.value, VALUE_MAX));
                }
                Step::Stay
            }
            _ => Step::Stay,
        }
    }

    /// Typing a value: Enter keeps it (checked at once), Esc puts the old one back.
    fn edit_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => {
                let text = self.editing.take().map(|t| t.text().trim().to_string()).unwrap_or_default();
                let config = self.config.clone();
                if let Some(r) = self.rows.get_mut(self.sel) {
                    r.check = check(&config, &r.key, &text);
                    r.value = text;
                }
            }
            KeyCode::Esc => self.editing = None,
            _ => {
                if let Some(t) = self.editing.as_mut() {
                    t.key(&k);
                }
            }
        }
    }

    /// Ctrl+S: the changed rows, unless one has an error or nothing changed.
    fn save(&self) -> Step {
        if let Some(r) = self.blocked() {
            let why = match &r.check {
                RootCheck::Error(e) => e.as_str(),
                _ => "",
            };
            return Step::Refused(format!(
                "not saved: {} {why}; save is blocked while any setting has an error",
                r.key
            ));
        }
        let changes: Vec<(String, String)> =
            self.rows.iter().filter(|r| r.changed()).map(|r| (r.key.clone(), r.value.trim().to_string())).collect();
        if changes.is_empty() {
            return Step::Unchanged;
        }
        Step::Save(changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    fn form(dir: &std::path::Path) -> Settings {
        let mut s = Settings { config: dir.to_path_buf(), ..Settings::default() };
        s.set_rows(vec![
            ("mags".into(), dir.display().to_string(), Edit::Free),
            (crate::config::SERVER_USER.into(), "magvaultclient".into(), Edit::Limited),
            ("fixed".into(), "local".into(), Edit::Fixed),
        ]);
        s
    }

    #[test]
    fn a_value_is_typed_checked_and_saved_and_a_fixed_one_is_not_edited() {
        let dir = crate::testkit::scratch("tui-settings-form");
        let mut s = form(&dir);
        assert_eq!(s.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)), Step::Unchanged);
        s.key(key(KeyCode::Down));
        s.key(key(KeyCode::Enter));
        s.editing.as_mut().unwrap().set("Bad User");
        s.key(key(KeyCode::Enter));
        assert!(!s.rows[1].check.ok() && s.dirty());
        let Step::Refused(why) = s.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)) else { panic!() };
        assert!(why.starts_with("not saved: server_user "), "{why}");
        s.key(key(KeyCode::Enter));
        s.editing.as_mut().unwrap().set("dit");
        s.key(key(KeyCode::Enter));
        assert_eq!(
            s.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)),
            Step::Save(vec![(crate::config::SERVER_USER.into(), "dit".into())])
        );
        s.key(key(KeyCode::Down));
        s.key(key(KeyCode::Enter));
        assert!(s.editing.is_none(), "a fixed row is not edited");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn esc_and_r_ask_before_dropping_changes() {
        let dir = crate::testkit::scratch("tui-settings-discard");
        let mut s = form(&dir);
        assert_eq!(s.key(key(KeyCode::Char('r'))), Step::Reload, "nothing changed: no question");
        assert_eq!(s.key(key(KeyCode::Esc)), Step::Leave);
        s.rows[0].value = "/elsewhere".into();
        assert_eq!((s.key(key(KeyCode::Esc)), s.asking), (Step::Stay, Some(Discard::Leave)));
        assert_eq!((s.key(key(KeyCode::Char('n'))), s.asking), (Step::Stay, None), "n stays");
        s.key(key(KeyCode::Char('r')));
        assert_eq!(s.key(key(KeyCode::Char('y'))), Step::Reload);
        s.key(key(KeyCode::Esc));
        assert_eq!(s.key(key(KeyCode::Char('y'))), Step::Leave);
        // Esc while typing puts the value back.
        s.key(key(KeyCode::Enter));
        s.key(key(KeyCode::Char('x')));
        s.key(key(KeyCode::Esc));
        assert_eq!(s.rows[0].value, "/elsewhere");
        let _ = std::fs::remove_dir_all(dir);
    }
}
