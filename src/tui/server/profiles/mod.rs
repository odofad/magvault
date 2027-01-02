//! The server's Profile editor (PLAN.md "Profile Editor module"; docs/mockups/profile-editor.md),
//! admin only: 1 the profile types, 2 that type's files, 3 the selected profile's fields
//! (one row per schema field; the encoder's encode-time rules as "source (locked)", and what
//! every proxy is as facts: PLAN.md D82), 4 the
//! file as it would be written and its checks. `n` new, `c` duplicate, `x` delete (asks),
//! `r` reload, Ctrl+S save (blocked while a check fails), Esc back (asks when unsaved).
//! A save or delete is a request serve applies (PLAN.md D51), as `magvault profiles` sends;
//! reading files is the loop's ([`perform`]), so a key only changes the state.
//!
//! Files: this one (the state, its keys and the work), `view`.

use super::{Action, App, Screen};
use crate::config::Config;
use crate::profile_edit::{self as pe, Check, Draft, Entry, Group, ProfileKind, Row};
use crate::profiles::PROXY_LOCK;
use crate::tui::input::cycle_in;
use crate::tui::input::TextInput;
use crate::tui::nav;
use crate::tui::question::{answer, Answer};
use crate::tui::widgets::Note;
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

/// What a new profile starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Camera,
    Encoder(Group),
    /// The open profile.
    Copy,
}

/// What "Discard changes?" leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Leave,
    Reload,
    /// Open another file (its index) or type.
    File(usize),
    Kind(ProfileKind),
}

/// The answers to [`Ask::Which`], the first one selected.
pub const WHICH: [Group; 2] = [Group::People, Group::Proxies];

/// A question over the panes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// What a new encoder profile (`n`) is for; the selected answer.
    Which(Group),
    /// The new profile's id (`n`), or the copy's (`c`).
    NewId {
        from: Start,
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
        from: Start,
    },
    /// serve answered the save or delete sent for [`Profiles::pending`].
    Answered {
        ok: bool,
    },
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
    pub note: Option<Note>,
    /// The profile a save or delete was sent for, until serve answers.
    pub pending: Option<String>,
}

impl Profiles {
    pub fn dirty(&self) -> bool {
        self.draft.as_ref().is_some_and(Draft::dirty)
    }

    /// The edit pane's selected row.
    pub fn row(&self) -> Option<Row> {
        self.rows().get(self.row).copied()
    }

    /// The edit pane's rows: the open profile's.
    pub fn rows(&self) -> &'static [Row] {
        self.draft.as_ref().map_or(self.kind.rows(), Draft::rows)
    }

    fn ask_id(&mut self, from: Start) {
        self.ask = Some(Ask::NewId { from, text: TextInput::new("", 64) });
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
                p.note = Some(Note::warn(e.into_msg()));
                None
            }
        },
        None => None,
    };
    p.in_use = p.draft.as_ref().map(|d| pe::in_use(cfg, p.kind, &d.id())).unwrap_or_default();
}

/// The loop's work: read, create, and the files again once serve has answered.
pub fn perform(cfg: &Config, app: &mut App, act: ProfAct) {
    let said = app.status.clone();
    let p = &mut app.profiles;
    match act {
        ProfAct::Load => load(cfg, p),
        ProfAct::Create { id, from } => {
            let source = p.draft.as_ref().filter(|_| from == Start::Copy);
            match Draft::create(p.kind, &p.kind.dir(cfg), &id, source) {
                Ok(mut d) => {
                    if from == Start::Encoder(Group::Proxies) {
                        d.make_proxy();
                    }
                    p.note = Some(Note::good(format!("{id} is new: fill it in, then Ctrl+S saves it")));
                    p.draft = Some(d);
                    p.in_use.clear();
                    p.pane = Pane::Edit;
                    p.row = 0;
                }
                Err(e) => p.note = Some(Note::warn(e.into_msg())),
            }
        }
        ProfAct::Answered { ok } => {
            let id = p.pending.take();
            p.note = said;
            if ok {
                // Saved or deleted: the file as serve wrote it (or the next one) is opened.
                p.draft = None;
                p.files = pe::list(p.kind, &p.kind.dir(cfg));
                p.fsel = id.and_then(|id| p.files.iter().position(|e| e.id == id)).unwrap_or(p.fsel);
                p.fsel = p.fsel.min(p.files.len().saturating_sub(1));
                open(cfg, p);
            }
        }
    }
}

impl App {
    /// `p` on the dashboard (and `e` on the Encoder): the admin's Profile editor; another
    /// account is told.
    /// The Profile editor, for the admin (the producer is refused by `open_module`).
    pub fn open_profiles(&mut self, kind: ProfileKind) -> Option<Action> {
        self.screen = Screen::Profiles;
        self.profiles = Profiles { kind, ..Profiles::default() };
        Some(Action::Profiles(ProfAct::Load))
    }

    /// A key on the Profile editor.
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
            KeyCode::Tab => p.pane = cycle_in(&PANES, p.pane, 1),
            KeyCode::BackTab => p.pane = cycle_in(&PANES, p.pane, -1),
            c if nav::moves(c) => return self.profiles_move(c),
            KeyCode::Enter if p.pane == Pane::Files => p.pane = Pane::Edit,
            KeyCode::Enter if p.pane == Pane::Edit => self.profiles_start_edit(),
            KeyCode::Char('r') => {
                let t = p.then(Then::Reload)?;
                return self.profiles_then(t);
            }
            KeyCode::Char('n') if p.kind == ProfileKind::Encoder => p.ask = Some(Ask::Which(Group::People)),
            KeyCode::Char('n') => p.ask_id(Start::Camera),
            KeyCode::Char('c') if p.draft.is_some() => p.ask_id(Start::Copy),
            KeyCode::Char('x') if p.draft.as_ref().is_some_and(|d| !d.new) => p.ask = Some(Ask::Delete),
            _ => {}
        }
        None
    }

    /// ↑↓: the type, the file or the row, by pane.
    fn profiles_move(&mut self, to: KeyCode) -> Option<Action> {
        let p = &mut self.profiles;
        let step = |at: usize, n: usize| nav::step(to, at, n);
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
            Pane::Edit | Pane::Disk => p.row = step(p.row, p.rows().len()),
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
            Then::Reload => p.note = Some(Note::good("read from disk again".into())),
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
                p.note = Some(Note::warn("the id is the file name: c duplicates it under another".into()))
            }
            Some(Row::Key(k)) => p.editing = Some(TextInput::new(d.value(k), 400)),
            Some(Row::Locked(what)) => {
                p.note = Some(Note::warn(format!("{what} is always the source's, enforced at encode time")))
            }
            Some(Row::Fact(..)) => p.note = Some(Note::warn(PROXY_LOCK.into())),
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
                        p.note = Some(Note::warn(e));
                    }
                }
            }
            _ => {
                t.key(&k);
            }
        }
    }

    /// Ctrl+S: blocked while a check fails (said), else a `profile-save` request to serve.
    fn profiles_save(&mut self) -> Option<Action> {
        let p = &mut self.profiles;
        let d = p.draft.as_ref()?;
        if let Some(c) = d.checks().iter().find(|c| c.mark == pe::Mark::Bad) {
            p.note = Some(Note::warn(format!("save blocked: {}", c.text)));
            return None;
        }
        if !d.dirty() {
            p.note = Some(Note::good("nothing to save".into()));
            return None;
        }
        let r = crate::projects::Request::profile_save(d).ok()?;
        p.pending = Some(d.id());
        Some(Action::Submit(vec![r]))
    }

    /// The answer to a question.
    fn profiles_ask(&mut self, a: Ask, k: KeyEvent) -> Option<Action> {
        let p = &mut self.profiles;
        match a {
            Ask::Which(at) => {
                match k.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => p.ask_id(Start::Encoder(at)),
                    c if nav::moves(c) => p.ask = Some(Ask::Which(cycle_in(&WHICH, at, 1))),
                    _ => p.ask = Some(Ask::Which(at)),
                }
                None
            }
            Ask::NewId { from, mut text } => match k.code {
                KeyCode::Esc => None,
                KeyCode::Enter => {
                    let id = text.text().trim().to_string();
                    if p.dirty() && from != Start::Copy {
                        p.note = Some(Note::warn("save or reload the open profile first".into()));
                        return None;
                    }
                    Some(Action::Profiles(ProfAct::Create { id, from }))
                }
                _ => {
                    text.key(&k);
                    p.ask = Some(Ask::NewId { from, text });
                    None
                }
            },
            Ask::Delete if answer(k) == Answer::Yes => {
                let id = p.files.get(p.fsel)?.id.clone();
                let r = crate::projects::Request::profile_delete(p.kind, &id).ok()?;
                p.pending = Some(id);
                Some(Action::Submit(vec![r]))
            }
            Ask::Discard(t) if answer(k) == Answer::Yes => self.profiles_then(t),
            Ask::Delete | Ask::Discard(_) if answer(k) == Answer::No => None,
            ask => {
                p.ask = Some(ask);
                None
            }
        }
    }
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
