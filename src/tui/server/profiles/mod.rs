//! The server's Profile Editor (PLAN.md "Profile Editor module"; docs/mockups/profile-editor.md),
//! admin only: 1 the profile types, 2 that type's files, 3 the selected profile's fields
//! (one row per schema field; the encoder's encode-time rules as "source (locked)"), 4 the
//! file as it would be written and its checks. `n` new, `c` duplicate, `x` delete (asks),
//! `r` reload, Ctrl+S save (blocked while a check fails), Esc back (asks when unsaved).
//! The work on files is `profile_edit`'s, shared with `magvault profiles`; the loop does
//! it ([`perform`]), so a key only changes the state.
//!
//! Files: this one (the state, its keys and the work), `view`.

use super::{Action, App, Popup, Screen};
use crate::config::Config;
use crate::profile_edit::{self as pe, Check, Draft, Entry, ProfileKind, Row};
use crate::tui::input::TextInput;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub mod view;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    Type,
    #[default]
    Files,
    Edit,
    Disk,
}

const PANES: [Pane; 4] = [Pane::Type, Pane::Files, Pane::Edit, Pane::Disk];

/// What "Discard changes?" leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Leave,
    Reload,
    /// Open another file (its index) or type.
    File(usize),
    Kind(ProfileKind),
}

/// A question over the panes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// The new profile's id (`n`), or the copy's (`c`).
    NewId {
        copy: bool,
        text: TextInput,
    },
    Delete,
    Discard(Then),
}

/// What the loop does for the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfAct {
    /// Read the type's files, and open the selected one.
    Load,
    Create {
        id: String,
        copy: bool,
    },
    Save,
    Delete,
}

#[derive(Debug, Clone, Default)]
pub struct Profiles {
    pub kind: ProfileKind,
    pub pane: Pane,
    pub files: Vec<Entry>,
    pub fsel: usize,
    pub draft: Option<Draft>,
    /// The edit pane's row.
    pub row: usize,
    /// The value being typed.
    pub editing: Option<TextInput>,
    pub ask: Option<Ask>,
    /// The in-use warnings of the open profile (encoder).
    pub in_use: Vec<Check>,
    /// The last thing that happened: (fine, text).
    pub note: Option<(bool, String)>,
}

impl Profiles {
    pub fn dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(Draft::dirty)
    }

    /// The edit pane's selected row.
    pub fn row(&self) -> Option<Row> {
        self.kind.rows().get(self.row).copied()
    }

    /// Ask first when the change would drop unsaved edits.
    fn then(&mut self, t: Then) -> Option<Then> {
        if self.dirty() {
            self.ask = Some(Ask::Discard(t));
            return None;
        }
        Some(t)
    }
}

/// Read the type's files again and open the selected one (a new, unsaved draft is kept).
pub fn load(cfg: &Config, p: &mut Profiles) {
    let keep = p.draft.as_ref().map(Draft::id);
    p.files = pe::list(p.kind, &p.kind.dir(cfg));
    if let Some(id) = &keep {
        p.fsel = p.files.iter().position(|e| &e.id == id).unwrap_or(p.fsel);
    }
    p.fsel = p.fsel.min(p.files.len().saturating_sub(1));
    if p.draft.as_ref().is_some_and(|d| d.new) {
        return;
    }
    open(cfg, p);
}

/// Open the selected file as the draft.
fn open(cfg: &Config, p: &mut Profiles) {
    p.editing = None;
    p.draft = match p.files.get(p.fsel) {
        Some(e) => match Draft::open(p.kind, &e.path) {
            Ok(d) => Some(d),
            Err(e) => {
                p.note = Some((false, e.into_msg()));
                None
            }
        },
        None => None,
    };
    p.in_use = p.draft.as_ref().map(|d| pe::in_use(cfg, p.kind, &d.id())).unwrap_or_default();
}

/// The loop's work: read, create, save, delete (each logged by `profile_edit`).
pub fn perform(cfg: &Config, app: &mut App, act: ProfAct) {
    let by = app.user.clone();
    let p = &mut app.profiles;
    match act {
        ProfAct::Load => load(cfg, p),
        ProfAct::Create { id, copy } => {
            let from = if copy { p.draft.as_ref() } else { None };
            match Draft::create(p.kind, &p.kind.dir(cfg), &id, from) {
                Ok(d) => {
                    p.note = Some((true, format!("{id} is new: fill it in, then Ctrl+S saves it")));
                    p.draft = Some(d);
                    p.in_use.clear();
                    p.pane = Pane::Edit;
                    p.row = 0;
                }
                Err(e) => p.note = Some((false, e.into_msg())),
            }
        }
        ProfAct::Save => {
            let Some(d) = &p.draft else { return };
            let id = d.id();
            match pe::save(cfg, d, &by) {
                Ok(line) => {
                    p.note = Some((true, line));
                    p.files = pe::list(p.kind, &p.kind.dir(cfg));
                    p.fsel = p.files.iter().position(|e| e.id == id).unwrap_or(0);
                    open(cfg, p);
                }
                Err(e) => p.note = Some((false, e.into_msg())),
            }
        }
        ProfAct::Delete => {
            let Some(e) = p.files.get(p.fsel).cloned() else { return };
            match pe::delete(cfg, p.kind, &e.path, &by) {
                Ok(line) => {
                    p.note = Some((true, line));
                    p.draft = None;
                    load(cfg, p);
                }
                Err(err) => p.note = Some((false, err.into_msg())),
            }
        }
    }
}

impl App {
    /// `p` on the dashboard (and `e` on the Encoder): the admin's Profile Editor; another
    /// account is told.
    pub fn open_profiles(&mut self, kind: ProfileKind) -> Option<Action> {
        if self.producer {
            self.popup = Some(Popup::Notice(
                "Profile Editor".into(),
                vec!["Camera and encoder profiles are the admin's (magvault).".into()],
            ));
            return None;
        }
        self.screen = Screen::Profiles;
        self.profiles = Profiles { kind, ..Profiles::default() };
        Some(Action::Profiles(ProfAct::Load))
    }

    /// A key on the Profile Editor.
    pub fn profiles_key(&mut self, k: KeyEvent) -> Option<Action> {
        if let Some(a) = self.profiles.ask.take() {
            return self.profiles_ask(a, k);
        }
        if self.profiles.editing.is_some() {
            self.profiles_edit_key(k);
            return None;
        }
        let p = &mut self.profiles;
        let ctrl_s = k.code == KeyCode::Char('s') && k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            _ if ctrl_s => return self.profiles_save(),
            KeyCode::Esc => {
                let t = p.then(Then::Leave)?;
                return self.profiles_then(t);
            }
            KeyCode::F(1) => self.popup = Some(Popup::Help),
            KeyCode::Tab => p.pane = PANES[(PANES.iter().position(|x| *x == p.pane).unwrap_or(0) + 1) % PANES.len()],
            KeyCode::BackTab => {
                p.pane = PANES[(PANES.iter().position(|x| *x == p.pane).unwrap_or(0) + PANES.len() - 1) % PANES.len()]
            }
            KeyCode::Up => return self.profiles_move(Way::Up),
            KeyCode::Down => return self.profiles_move(Way::Down),
            KeyCode::Enter if p.pane == Pane::Files => p.pane = Pane::Edit,
            KeyCode::Enter if p.pane == Pane::Edit => self.profiles_start_edit(),
            KeyCode::Char('r') => {
                let t = p.then(Then::Reload)?;
                return self.profiles_then(t);
            }
            KeyCode::Char('n') => p.ask = Some(Ask::NewId { copy: false, text: TextInput::new("", 64) }),
            KeyCode::Char('c') if p.draft.is_some() => {
                p.ask = Some(Ask::NewId { copy: true, text: TextInput::new("", 64) })
            }
            KeyCode::Char('x') if p.draft.as_ref().is_some_and(|d| !d.new) => p.ask = Some(Ask::Delete),
            _ => {}
        }
        None
    }

    /// ↑↓: the type, the file or the row, by pane.
    fn profiles_move(&mut self, way: Way) -> Option<Action> {
        let p = &mut self.profiles;
        let step = |at: usize, n: usize| match way {
            Way::Down => (at + 1).min(n.saturating_sub(1)),
            Way::Up => at.saturating_sub(1),
        };
        match p.pane {
            Pane::Type => {
                let all = ProfileKind::ALL;
                let at = all.iter().position(|k| *k == p.kind).unwrap_or(0);
                let to = all[step(at, all.len())];
                if to != p.kind {
                    let t = p.then(Then::Kind(to))?;
                    return self.profiles_then(t);
                }
            }
            Pane::Files => {
                let to = step(p.fsel, p.files.len());
                if to != p.fsel {
                    let t = p.then(Then::File(to))?;
                    return self.profiles_then(t);
                }
            }
            Pane::Edit | Pane::Disk => p.row = step(p.row, p.kind.rows().len()),
        }
        None
    }

    /// Go on with what was asked, once unsaved edits may go.
    fn profiles_then(&mut self, t: Then) -> Option<Action> {
        let p = &mut self.profiles;
        p.draft = None;
        match t {
            Then::Leave => {
                self.screen = Screen::Dashboard;
                return Some(Action::Refresh);
            }
            Then::Reload => p.note = Some((true, "read from disk again".into())),
            Then::File(i) => p.fsel = i,
            Then::Kind(k) => *p = Profiles { kind: k, pane: Pane::Type, ..Profiles::default() },
        }
        Some(Action::Profiles(ProfAct::Load))
    }

    /// Enter on a row: type its value (not the id, not a locked rule).
    fn profiles_start_edit(&mut self) {
        let p = &mut self.profiles;
        let Some(d) = &p.draft else { return };
        match p.row() {
            Some(Row::Key("id")) => {
                p.note = Some((false, "the id is the file name: c duplicates it under another".into()))
            }
            Some(Row::Key(k)) => p.editing = Some(TextInput::new(d.value(k), 400)),
            Some(Row::Locked(what)) => {
                p.note = Some((false, format!("{what} is always the source's, enforced at encode time")))
            }
            None => {}
        }
    }

    /// Typing a value: Enter keeps it in the draft, Esc puts it back.
    fn profiles_edit_key(&mut self, k: KeyEvent) {
        let p = &mut self.profiles;
        let Some(t) = &mut p.editing else { return };
        match k.code {
            KeyCode::Esc => p.editing = None,
            KeyCode::Enter => {
                let v = t.text().to_string();
                p.editing = None;
                if let (Some(Row::Key(key)), Some(d)) = (p.row(), &mut p.draft) {
                    if let Err(e) = d.set(key, &v) {
                        p.note = Some((false, e));
                    }
                }
            }
            _ => {
                t.key(&k);
            }
        }
    }

    /// Ctrl+S: blocked while a check fails (said), else the loop saves.
    fn profiles_save(&mut self) -> Option<Action> {
        let p = &mut self.profiles;
        let d = p.draft.as_ref()?;
        if let Some(c) = d.checks().iter().find(|c| c.mark == pe::Mark::Bad) {
            p.note = Some((false, format!("save blocked: {}", c.text)));
            return None;
        }
        if !d.dirty() {
            p.note = Some((true, "nothing to save".into()));
            return None;
        }
        Some(Action::Profiles(ProfAct::Save))
    }

    /// The answer to a question.
    fn profiles_ask(&mut self, a: Ask, k: KeyEvent) -> Option<Action> {
        let p = &mut self.profiles;
        match a {
            Ask::NewId { copy, mut text } => match k.code {
                KeyCode::Esc => None,
                KeyCode::Enter => {
                    let id = text.text().trim().to_string();
                    if p.dirty() && !copy {
                        p.note = Some((false, "save or reload the open profile first".into()));
                        return None;
                    }
                    Some(Action::Profiles(ProfAct::Create { id, copy }))
                }
                _ => {
                    text.key(&k);
                    p.ask = Some(Ask::NewId { copy, text });
                    None
                }
            },
            Ask::Delete => (k.code == KeyCode::Char('y')).then_some(Action::Profiles(ProfAct::Delete)),
            Ask::Discard(t) => match k.code {
                KeyCode::Char('y') => self.profiles_then(t),
                _ => None,
            },
        }
    }
}

/// ↑ or ↓.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Up,
    Down,
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn a_dirty_draft_asks_before_it_is_dropped() {
        let mut p = Profiles::default();
        assert_eq!(p.then(Then::Reload), Some(Then::Reload), "nothing open: no question");
        let path = std::path::Path::new("/nowhere/x.cam");
        let d = Draft::create(ProfileKind::Camera, path.parent().unwrap(), "x", None).unwrap();
        p.draft = Some(d);
        assert!(p.dirty());
        assert_eq!(p.then(Then::Leave), None);
        assert_eq!(p.ask, Some(Ask::Discard(Then::Leave)));
        p.row = 1;
        assert_eq!(p.row(), Some(Row::Key("id")));
    }
}
