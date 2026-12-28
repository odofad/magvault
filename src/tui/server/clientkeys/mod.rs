//! The keys of the programs on other machines (PLAN.md D36), as the Access screen handles
//! them: a new one generated on the server or pasted, what it may read (`program`), and
//! revoking one, a client's key of before too. Every change is a request to serve
//! (`reader-key-…`, `key-revoke`), which writes the keys files sshd reads
//! (`magvault authorized-keys`); nothing edits authorized_keys.
//!
//! A generated private key lives in this screen only (`Hand`), shown once, until `w`
//! writes it to a chosen file or `u` to a mounted USB drive. Leaving without writing
//! discards it, and its public key is revoked: a key nobody holds grants nothing. It is
//! never written anywhere else.
//!
//! The list, its keys and its notes are `super::access`; `Flow::List` hands the screen back.

use super::{Action, App, Request};
use crate::config::Config;
use crate::keys::handover::{self, Drive, PrivateKey};
use crate::keys::{self, Key};
use crate::tui::input::TextInput;
use crate::tui::nav;
use crate::tui::widgets::Note;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::path::PathBuf;

pub mod program;
pub mod view;

/// The longest path or pasted key typed here.
const TEXT_MAX: usize = 1000;

/// The field being typed in a two-field step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Field {
    #[default]
    First,
    Second,
}

/// Where the screen is.
#[derive(Debug, Default)]
pub enum Flow {
    #[default]
    List,
    /// `m`, `e`: a reader key and what it may read.
    Program(program::Program),
    /// The generated private key, shown once.
    Shown,
    /// `w`: the file to write it to.
    ToFile(TextInput),
    /// `u`: the mounted USB drives and the file name.
    ToUsb { drives: Vec<Drive>, sel: usize, name: TextInput, field: Field },
    /// Written: where to, and whether the file could be kept private.
    Done(String, Privacy),
    /// `x`: revoke the selected key?
    Revoke,
}

/// Whether a written key file is readable by its owner only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privacy {
    Kept,
    /// The filesystem did not keep 0600 (FAT on a USB stick).
    Open,
}

/// What is said and logged once the key is written (`handover::written_note`).
pub fn written_note(label: &str, path: &std::path::Path, mode: u32) -> (Privacy, String) {
    let (kept, line) = handover::written_note(label, path, mode);
    (if kept { Privacy::Kept } else { Privacy::Open }, line)
}

/// A generated key on its way to its machine.
#[derive(Debug)]
pub struct Hand {
    pub whose: keys::Whose,
    pub label: String,
    pub fingerprint: String,
    pub private: PrivateKey,
}

/// What the loop does for the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAct {
    Load,
    /// The label, and what it may read.
    Generate(String, keys::reader::Reads),
    Drives,
    Write(PathBuf),
}

#[derive(Debug, Default)]
pub struct KeyScreen {
    pub list: Vec<Key>,
    pub sel: usize,
    pub flow: Flow,
    pub hand: Option<Hand>,
    /// The last thing that happened here: (fine, text).
    pub note: Option<Note>,
    pub error: Option<String>,
    /// The programs on this server that read, and what is wrong with the access of any.
    pub readers: crate::readers::Access,
    /// The admin's home (the chosen file's default folder).
    pub home: PathBuf,
}

impl KeyScreen {
    /// Nothing read yet; files are offered in the admin's home.
    pub fn at_home() -> KeyScreen {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        KeyScreen { home, ..KeyScreen::default() }
    }

    /// `x` on the key with this label: ask.
    pub fn start_revoke(&mut self, label: &str) {
        if let Some(at) = self.list.iter().position(|k| k.label == label) {
            (self.sel, self.note, self.flow) = (at, None, Flow::Revoke);
        }
    }

    pub fn selected(&self) -> Option<&Key> {
        self.list.get(self.sel)
    }

    /// The name offered for the private key's file.
    fn key_file(&self) -> String {
        self.hand.as_ref().map(|h| h.whose.key_file(&h.label)).unwrap_or_default()
    }

    /// Drop the generated private key (wiped) and say why.
    fn discard(&mut self) -> Option<Request> {
        let h = self.hand.take()?;
        self.note = Some(Note::warn(handover::discarded_note(&h.label)));
        let r = Request::key_revoke(&h.label).ok()?;
        Some(r)
    }
}

/// Read the managed keys file again, keeping the selection.
pub fn load(cfg: &Config, k: &mut KeyScreen) {
    let keep = k.selected().map(|x| x.label.clone());
    k.readers = crate::readers::access(cfg);
    match keys::all(&cfg.dir) {
        Ok(list) => {
            k.error = None;
            k.list = list;
        }
        Err(e) => k.error = Some(e.into_msg()),
    }
    k.sel = keep
        .and_then(|l| k.list.iter().position(|x| x.label == l))
        .unwrap_or(k.sel)
        .min(k.list.len().saturating_sub(1));
    // Read after serve answered the key-add: a key serve did not add is no use to anyone.
    if k.hand.as_ref().is_some_and(|h| k.error.is_none() && !k.list.iter().any(|x| x.label == h.label)) {
        k.hand = None;
        k.flow = Flow::List;
        k.note = Some(Note::warn(
            "the server did not add the key (its answer is below); the private key is discarded".into(),
        ));
    }
    if let Some(h) = &k.hand {
        k.sel = k.list.iter().position(|x| x.label == h.label).unwrap_or(k.sel);
    }
}

/// The loop's work for the screen: read the list, generate a key (and send its public key
/// to serve), list the USB drives, write the private key. Returns requests to send.
pub fn perform(cfg: &Config, app: &mut App, act: KeyAct) -> Option<Vec<Request>> {
    let k = &mut app.clientkeys;
    match act {
        KeyAct::Load => load(cfg, k),
        KeyAct::Generate(label, reads) => match handover::generate(&label) {
            Ok(g) => {
                let whose = keys::Whose::of(Some(&reads));
                let r = Request::reader_key_add(&label, &g.public, reads).ok()?;
                let fingerprint = keys::parse_public(&g.public).map(|(_, b)| keys::fingerprint(&b)).unwrap_or_default();
                k.hand = Some(Hand { whose, label, fingerprint, private: g.private });
                k.flow = Flow::Shown;
                return Some(vec![r]);
            }
            Err(e) => k.note = Some(Note::warn(format!("no key generated: {}", e.msg()))),
        },
        KeyAct::Drives => {
            let drives = handover::mounted_drives();
            let name = TextInput::new(&k.key_file(), TEXT_MAX);
            k.flow = Flow::ToUsb { drives, sel: 0, name, field: Field::First };
        }
        KeyAct::Write(path) => write(cfg, k, &path),
    }
    None
}

/// Write the private key; once written it is dropped (wiped) and only the public key and
/// label stay. Logged (module keys) where this account may write the log.
fn write(cfg: &Config, k: &mut KeyScreen, path: &std::path::Path) {
    let Some(h) = &k.hand else { return };
    match handover::write_private(&h.private, path) {
        Ok(mode) => {
            let (privacy, line) = written_note(&h.label, path, mode);
            let level = if privacy == Privacy::Kept { crate::log::Level::Info } else { crate::log::Level::Warn };
            // The screen owns the terminal: a log that cannot be written prints nothing.
            let _ = crate::log::Log::new(&cfg.paths.logs).try_write(level, "keys", &line, &[]);
            k.hand = None;
            k.note = Some(if privacy == Privacy::Kept { Note::good(line) } else { Note::warn(line) });
            k.flow = Flow::Done(path.display().to_string(), privacy);
        }
        Err(e) => k.note = Some(Note::warn(e.into_msg())),
    }
}

impl App {
    /// A key while one of these steps is on show.
    pub(super) fn program_flow_key(&mut self, k: KeyEvent) -> Option<Action> {
        match self.clientkeys.flow {
            Flow::List => None,
            Flow::Program(_) => self.program_key(k),
            Flow::Shown => self.shown_key(k),
            Flow::ToFile(_) | Flow::ToUsb { .. } => self.write_key(k),
            Flow::Done(..) => {
                if matches!(k.code, KeyCode::Enter | KeyCode::Esc) {
                    self.clientkeys.flow = Flow::List;
                    return Some(Action::Keys(KeyAct::Load));
                }
                None
            }
            Flow::Revoke => self.revoke_key(k),
        }
    }

    /// The reader key form; `None`: the selected key is no reader key.
    pub(super) fn start_program(&mut self, form: Option<program::Program>) -> Option<Action> {
        let form = form?;
        if self.busy() {
            return None;
        }
        self.clientkeys.note = None;
        self.clientkeys.flow = Flow::Program(form);
        None
    }

    fn program_key(&mut self, k: KeyEvent) -> Option<Action> {
        let s = &mut self.clientkeys;
        let Flow::Program(form) = &mut s.flow else { return None };
        s.note = None;
        match form.key(k, &s.list) {
            program::Next::Stay => None,
            program::Next::Close => {
                s.flow = Flow::List;
                None
            }
            program::Next::Say(why) => {
                s.note = Some(Note::warn(why));
                None
            }
            program::Next::Act(act) => Some(Action::Keys(act)),
            program::Next::Send(..) if self.requests.waiting() => {
                self.status = Some(Note::warn(super::WAITING.into()));
                None
            }
            program::Next::Send(r, said) => {
                s.note = Some(Note::good(said));
                s.flow = Flow::List;
                Some(Action::Submit(vec![r]))
            }
        }
    }

    /// The private key on screen: `w` file, `u` USB drive; Esc discards it.
    fn shown_key(&mut self, k: KeyEvent) -> Option<Action> {
        let s = &mut self.clientkeys;
        match k.code {
            KeyCode::Char('w') => {
                let path = s.home.join(s.key_file()).display().to_string();
                s.note = None;
                s.flow = Flow::ToFile(TextInput::new(&path, TEXT_MAX));
                None
            }
            KeyCode::Char('u') => {
                s.note = None;
                Some(Action::Keys(KeyAct::Drives))
            }
            KeyCode::Esc => {
                s.flow = Flow::List;
                let r = s.discard()?;
                Some(Action::Submit(vec![r]))
            }
            _ => None,
        }
    }

    /// Choosing where to write: Enter writes, Esc goes back to the key (not discarded).
    fn write_key(&mut self, k: KeyEvent) -> Option<Action> {
        let s = &mut self.clientkeys;
        if k.code == KeyCode::Esc {
            s.flow = Flow::Shown;
            s.note = None;
            return None;
        }
        match &mut s.flow {
            Flow::ToFile(path) if k.code == KeyCode::Enter => {
                let p = PathBuf::from(path.text().trim());
                if !p.is_absolute() {
                    s.note = Some(Note::warn("write the key to a full path (starting with /)".into()));
                    return None;
                }
                return Some(Action::Keys(KeyAct::Write(p)));
            }
            Flow::ToFile(path) => {
                path.key(&k);
            }
            Flow::ToUsb { drives, sel, name, field } => match k.code {
                KeyCode::Tab | KeyCode::BackTab => {
                    *field = if *field == Field::First { Field::Second } else { Field::First }
                }
                c if *field == Field::First && nav::moves(c) => *sel = nav::step(c, *sel, drives.len()),
                KeyCode::Char('r') if *field == Field::First => return Some(Action::Keys(KeyAct::Drives)),
                KeyCode::Enter => {
                    let n = name.text().trim().to_string();
                    let Some(d) = drives.get(*sel) else {
                        s.note = Some(Note::warn("no mounted USB drive: plug one in, then r".into()));
                        return None;
                    };
                    if n.is_empty() || n.contains('/') || n.starts_with('.') {
                        s.note = Some(Note::warn("a file name only (no /, not starting with .)".into()));
                        return None;
                    }
                    return Some(Action::Keys(KeyAct::Write(d.mount.join(n))));
                }
                _ if *field == Field::Second => {
                    name.key(&k);
                }
                _ => {}
            },
            _ => {}
        }
        None
    }

    /// "Revoke this key?": Enter revokes, Esc keeps it.
    fn revoke_key(&mut self, k: KeyEvent) -> Option<Action> {
        let s = &mut self.clientkeys;
        s.flow = Flow::List;
        if k.code != KeyCode::Enter {
            return None;
        }
        let label = s.selected()?.label.clone();
        self.revoke(&label)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod parts {
    use super::*;

    #[test]
    fn a_key_file_others_can_read_gets_the_fat_note() {
        let p = std::path::Path::new("/mnt/keystick/magvault-client.key");
        let (privacy, line) = written_note("dit-cart-a", p, 0o600);
        assert_eq!(privacy, Privacy::Kept);
        assert_eq!(
            line,
            "private key for dit-cart-a written to /mnt/keystick/magvault-client.key; not kept on the server"
        );
        let (privacy, line) = written_note("dit-cart-a", p, 0o755);
        assert_eq!(privacy, Privacy::Open);
        assert!(line.ends_with(
            "not kept on the server; this drive cannot keep the key private (FAT): move it to its machine and delete it from the stick"
        ));
    }
}
