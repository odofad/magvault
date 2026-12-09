//! The server's Key module (PLAN.md "Key module"; docs/mockups/key-module.md), admin only:
//! the client keys by label and fingerprint; a new key generated on the server or pasted;
//! a key revoked. Every change is a request to serve (`key-add`, `key-revoke`), which
//! writes the managed keys file sshd reads (`magvault authorized-keys`); nothing edits
//! authorized_keys.
//!
//! A generated private key lives in this screen only (`Hand`), shown once, until `w`
//! writes it to a chosen file or `u` to a mounted USB drive. Leaving the generate screen
//! without writing discards it, and its public key is revoked: a key nobody holds grants
//! nothing. It is never written anywhere else.
//!
//! Files: this one (the state, its keys and the work the loop does for it), `view`.

use super::{Action, App, Popup, Request, RequestAction, Screen};
use crate::config::Config;
use crate::keys::handover::{self, Drive, PrivateKey, KEY_FILE};
use crate::keys::{self, ClientKey};
use crate::tui::input::TextInput;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::path::PathBuf;

pub mod view;

/// The longest path or pasted key typed here.
const TEXT_MAX: usize = 1000;

/// How a new key comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddMode {
    Generate,
    Paste,
}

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
    /// `n`: generate or paste?
    Choose,
    /// The label (and, pasting, the public key).
    Add { mode: AddMode, label: TextInput, key: TextInput, field: Field },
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

/// What is said and logged once the key is written: (fine, text). A file others can read
/// gets the FAT note.
pub fn written_note(label: &str, path: &std::path::Path, mode: u32) -> (Privacy, String) {
    let line = format!("private key for {label} written to {}; not kept on the server", path.display());
    if handover::kept_private(mode) {
        (Privacy::Kept, line)
    } else {
        (Privacy::Open, format!("{line}; {}", handover::NOT_PRIVATE))
    }
}

/// A generated key on its way to its client.
#[derive(Debug)]
pub struct Hand {
    pub label: String,
    pub fingerprint: String,
    pub private: PrivateKey,
}

/// What the loop does for the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAct {
    Load,
    Generate(String),
    Drives,
    Write(PathBuf),
}

#[derive(Debug, Default)]
pub struct KeyScreen {
    pub list: Vec<ClientKey>,
    pub sel: usize,
    pub flow: Flow,
    pub hand: Option<Hand>,
    /// The last thing that happened here: (fine, text).
    pub note: Option<(bool, String)>,
    pub error: Option<String>,
    /// The admin's home (the chosen file's default folder).
    pub home: PathBuf,
}

impl KeyScreen {
    pub fn selected(&self) -> Option<&ClientKey> {
        self.list.get(self.sel)
    }

    /// The label is a client label no key has yet.
    fn check_label(&self, label: &str) -> Result<(), String> {
        if !crate::gate::valid_client(label) {
            return Err("a label is lower-case letters, digits and -, at most 32".into());
        }
        if self.list.iter().any(|k| k.label == label) {
            return Err(format!("there is a key labelled {label} already"));
        }
        Ok(())
    }

    /// Drop the generated private key (wiped) and say why.
    fn discard(&mut self) -> Option<Request> {
        let h = self.hand.take()?;
        self.note =
            Some((false, format!("private key for {} discarded, not written; its public key is revoked", h.label)));
        let mut r = Request::new(RequestAction::KeyRevoke).ok()?;
        r.name = h.label;
        Some(r)
    }
}

/// Read the managed keys file again, keeping the selection.
pub fn load(cfg: &Config, k: &mut KeyScreen) {
    let keep = k.selected().map(|x| x.label.clone());
    match keys::read(&cfg.dir) {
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
        k.note = Some((false, "serve did not add the key (its answer is below); the private key is discarded".into()));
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
        KeyAct::Generate(label) => match handover::generate(&label) {
            Ok(g) => {
                let mut r = Request::new(RequestAction::KeyAdd).ok()?;
                (r.name, r.public_key) = (label.clone(), g.public.clone());
                let fingerprint = keys::parse_public(&g.public).map(|(_, b)| keys::fingerprint(&b)).unwrap_or_default();
                k.hand = Some(Hand { label, fingerprint, private: g.private });
                k.flow = Flow::Shown;
                return Some(vec![r]);
            }
            Err(e) => k.note = Some((false, format!("no key generated: {}", e.msg()))),
        },
        KeyAct::Drives => {
            let drives = handover::mounted_drives();
            k.flow = Flow::ToUsb { drives, sel: 0, name: TextInput::new(KEY_FILE, TEXT_MAX), field: Field::First };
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
            k.note = Some((privacy == Privacy::Kept, line));
            k.flow = Flow::Done(path.display().to_string(), privacy);
        }
        Err(e) => k.note = Some((false, e.into_msg())),
    }
}

impl App {
    /// `k` on the dashboard: the admin's Key module; another account is told.
    pub fn open_keys(&mut self) -> Option<Action> {
        if self.producer {
            self.popup = Some(Popup::Notice(
                "Key module".into(),
                vec!["Client keys are the admin's: only magvault can grant or revoke access.".into()],
            ));
            return None;
        }
        self.screen = Screen::Keys;
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        self.clientkeys = KeyScreen { home, ..KeyScreen::default() };
        Some(Action::Keys(KeyAct::Load))
    }

    /// A key on the Key module (no popup open).
    pub fn keys_key(&mut self, k: KeyEvent) -> Option<Action> {
        match self.clientkeys.flow {
            Flow::List => self.list_key(k),
            Flow::Choose => {
                let s = &mut self.clientkeys;
                s.flow = Flow::List;
                match k.code {
                    KeyCode::Char('g') => self.start_add(AddMode::Generate),
                    KeyCode::Char('p') => self.start_add(AddMode::Paste),
                    _ => None,
                }
            }
            Flow::Add { .. } => self.add_key(k),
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

    fn list_key(&mut self, k: KeyEvent) -> Option<Action> {
        let s = &mut self.clientkeys;
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                self.status = None;
                return Some(Action::Refresh);
            }
            KeyCode::F(1) => self.popup = Some(Popup::Help),
            KeyCode::Char('d') => self.show_tech = !self.show_tech,
            KeyCode::Up => s.sel = s.sel.saturating_sub(1),
            KeyCode::Down => s.sel = (s.sel + 1).min(s.list.len().saturating_sub(1)),
            KeyCode::Char('r') => return Some(Action::Keys(KeyAct::Load)),
            KeyCode::Char('n') => {
                s.note = None;
                s.flow = Flow::Choose;
            }
            KeyCode::Char('g') => return self.start_add(AddMode::Generate),
            KeyCode::Char('p') => return self.start_add(AddMode::Paste),
            KeyCode::Char('x') if s.selected().is_some() && self.pending.is_none() => {
                s.note = None;
                s.flow = Flow::Revoke;
            }
            _ => {}
        }
        None
    }

    fn start_add(&mut self, mode: AddMode) -> Option<Action> {
        let s = &mut self.clientkeys;
        s.note = None;
        s.flow =
            Flow::Add { mode, label: TextInput::new("", 32), key: TextInput::new("", TEXT_MAX), field: Field::First };
        None
    }

    /// The label (and pasted key): Tab moves between them, Enter adds, Esc cancels.
    fn add_key(&mut self, k: KeyEvent) -> Option<Action> {
        let s = &mut self.clientkeys;
        let Flow::Add { mode, label, key, field } = &mut s.flow else { return None };
        match k.code {
            KeyCode::Esc => {
                s.flow = Flow::List;
                s.note = None;
            }
            KeyCode::Tab | KeyCode::BackTab if *mode == AddMode::Paste => {
                *field = if *field == Field::First { Field::Second } else { Field::First };
            }
            KeyCode::Enter => {
                let (mode, l, pk) = (*mode, label.text().trim().to_string(), key.text().trim().to_string());
                if let Err(e) = s.check_label(&l) {
                    s.note = Some((false, e));
                    return None;
                }
                if mode == AddMode::Generate {
                    s.note = None;
                    return Some(Action::Keys(KeyAct::Generate(l)));
                }
                if self.pending.is_some() {
                    return None;
                }
                let fp = match keys::parse_public(&pk) {
                    Ok((_, blob)) => keys::fingerprint(&blob),
                    Err(e) => {
                        s.note = Some((false, e.into_msg()));
                        return None;
                    }
                };
                let mut r = Request::new(RequestAction::KeyAdd).ok()?;
                (r.name, r.public_key) = (l.clone(), pk);
                s.note = Some((true, format!("adding {l} ({fp}): sent to serve")));
                s.flow = Flow::List;
                return Some(Action::Submit(vec![r]));
            }
            _ => {
                let target = if *field == Field::First { label } else { key };
                target.key(&k);
            }
        }
        None
    }

    /// The private key on screen: `w` file, `u` USB drive; Esc discards it.
    fn shown_key(&mut self, k: KeyEvent) -> Option<Action> {
        let s = &mut self.clientkeys;
        match k.code {
            KeyCode::Char('w') => {
                let path = s.home.join(KEY_FILE).display().to_string();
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
                    s.note = Some((false, "write the key to a full path (starting with /)".into()));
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
                KeyCode::Up if *field == Field::First => *sel = sel.saturating_sub(1),
                KeyCode::Down if *field == Field::First => *sel = (*sel + 1).min(drives.len().saturating_sub(1)),
                KeyCode::Char('r') if *field == Field::First => return Some(Action::Keys(KeyAct::Drives)),
                KeyCode::Enter => {
                    let n = name.text().trim().to_string();
                    let Some(d) = drives.get(*sel) else {
                        s.note = Some((false, "no mounted USB drive: plug one in, then r".into()));
                        return None;
                    };
                    if n.is_empty() || n.contains('/') || n.starts_with('.') {
                        s.note = Some((false, "a file name only (no /, not starting with .)".into()));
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
        let mut r = Request::new(RequestAction::KeyRevoke).ok()?;
        r.name = label.clone();
        s.note = Some((true, format!("revoking {label}: sent to serve")));
        Some(Action::Submit(vec![r]))
    }
}

#[cfg(test)]
pub(super) mod fixtures {
    //! The Key module as the admin opens it on a test server, with one key.
    use super::*;

    pub fn screen_on(name: &str) -> (crate::testkit::Server, App) {
        let s = crate::testkit::server(name);
        keys::add(&s.cfg.dir, "dit-cart-a", keys::fixtures::ED_A).ok();
        let mut a = super::super::tests::app();
        a.producer = false;
        let act = a.open_keys();
        assert!(matches!(act, Some(Action::Keys(KeyAct::Load))));
        load(&s.cfg, &mut a.clientkeys);
        a.clientkeys.home = s.root.clone();
        (s, a)
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::screen_on;
    use super::*;
    use crate::tui::server::tests::{app, ch, key, press};
    use std::os::unix::fs::PermissionsExt;

    /// The one loop action a key gives.
    fn one_act(a: &mut App, k: KeyEvent) -> KeyAct {
        match press(a, &[k]).as_slice() {
            [Action::Keys(act)] => act.clone(),
            other => panic!("{other:?}"),
        }
    }

    fn typed(a: &mut App, text: &str) {
        press(a, &text.chars().map(ch).collect::<Vec<_>>());
    }

    /// `g`, a label, Enter: the loop generates the pair; serve's add is played here.
    fn generated(s: &crate::testkit::Server, a: &mut App, label: &str) -> Request {
        press(a, &[ch('g')]);
        typed(a, label);
        let acts = press(a, &[key(KeyCode::Enter)]);
        let [Action::Keys(act)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(*act, KeyAct::Generate(label.into()));
        let reqs = perform(&s.cfg, a, act.clone()).unwrap();
        assert_eq!((reqs[0].action, reqs[0].name.as_str()), (RequestAction::KeyAdd, label));
        assert!(reqs[0].public_key.starts_with("ssh-ed25519 ") && !reqs[0].public_key.contains("PRIVATE"));
        keys::add(&s.cfg.dir, label, &reqs[0].public_key).unwrap();
        load(&s.cfg, &mut a.clientkeys);
        reqs[0].clone()
    }

    #[test]
    fn k_opens_the_module_for_the_admin_only() {
        let (s, a) = screen_on("tui-keys-open");
        assert_eq!(a.screen, Screen::Keys);
        assert_eq!(a.clientkeys.list[0].fingerprint(), keys::fixtures::ED_A_FP);
        let mut d = app();
        d.producer = false;
        assert!(matches!(press(&mut d, &[ch('k')]).as_slice(), [Action::Keys(KeyAct::Load)]));
        let mut p = app();
        p.producer = true;
        assert!(press(&mut p, &[ch('k')]).is_empty());
        assert!(matches!(&p.popup, Some(Popup::Notice(t, _)) if t == "Key module"));
        let mut a = a;
        assert!(matches!(press(&mut a, &[key(KeyCode::Esc)]).as_slice(), [Action::Refresh]));
        assert_eq!(a.screen, Screen::Dashboard);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_generated_key_is_written_to_a_file_and_then_not_kept() {
        let (s, mut a) = screen_on("tui-keys-file");
        generated(&s, &mut a, "wrangler-tablet");
        assert!(matches!(a.clientkeys.flow, Flow::Shown));
        let private = a.clientkeys.hand.as_ref().unwrap().private.text();
        assert_eq!(a.clientkeys.selected().unwrap().label, "wrangler-tablet");
        press(&mut a, &[ch('w')]);
        let Flow::ToFile(p) = &a.clientkeys.flow else { panic!() };
        assert_eq!(p.text(), s.root.join("magvault-client.key").display().to_string());
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Keys(act)] = acts.as_slice() else { panic!("{acts:?}") };
        assert!(perform(&s.cfg, &mut a, act.clone()).is_none());
        let file = s.root.join("magvault-client.key");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), private);
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(a.clientkeys.hand.is_none(), "not kept after it is written");
        assert!(matches!(&a.clientkeys.flow, Flow::Done(p, Privacy::Kept) if p.ends_with("magvault-client.key")));
        let text = std::fs::read_to_string(keys::path(&s.cfg.dir)).unwrap();
        assert!(!text.contains("PRIVATE"), "the server keeps the public key only");
        assert!(matches!(press(&mut a, &[key(KeyCode::Enter)]).as_slice(), [Action::Keys(KeyAct::Load)]));
        assert!(matches!(a.clientkeys.flow, Flow::List));
        // A second write never goes over the first file.
        generated(&s, &mut a, "edit-suite-02");
        press(&mut a, &[ch('w')]);
        let act = one_act(&mut a, key(KeyCode::Enter));
        perform(&s.cfg, &mut a, act);
        assert!(a.clientkeys.note.as_ref().unwrap().1.contains("exists already"));
        assert!(
            a.clientkeys.hand.is_some() && matches!(a.clientkeys.flow, Flow::ToFile(_)),
            "still there to try again"
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }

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
            "not kept on the server; this drive cannot keep the key private (FAT): move it to the client and delete it from the stick"
        ));
    }

    #[test]
    fn a_generated_key_is_written_to_a_usb_drive() {
        let (s, mut a) = screen_on("tui-keys-usb");
        generated(&s, &mut a, "wrangler-tablet");
        assert!(matches!(press(&mut a, &[ch('u')]).as_slice(), [Action::Keys(KeyAct::Drives)]));
        perform(&s.cfg, &mut a, KeyAct::Drives);
        let stick = s.root.join("media/KEYSTICK");
        std::fs::create_dir_all(&stick).unwrap();
        let Flow::ToUsb { drives, name, .. } = &mut a.clientkeys.flow else { panic!() };
        assert_eq!(name.text(), "magvault-client.key");
        drives.clear();
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(a.clientkeys.note.as_ref().unwrap().1.contains("no mounted USB drive"));
        let Flow::ToUsb { drives, .. } = &mut a.clientkeys.flow else { panic!() };
        drives.push(Drive { label: "KEYSTICK".into(), device: "/dev/sdh1".into(), mount: stick.clone() });
        let act = one_act(&mut a, key(KeyCode::Enter));
        assert_eq!(act, KeyAct::Write(stick.join("magvault-client.key")));
        perform(&s.cfg, &mut a, act);
        assert!(stick.join("magvault-client.key").is_file() && a.clientkeys.hand.is_none());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn leaving_without_writing_discards_the_private_key_and_revokes_its_public_key() {
        let (s, mut a) = screen_on("tui-keys-discard");
        generated(&s, &mut a, "wrangler-tablet");
        press(&mut a, &[ch('w'), key(KeyCode::Esc)]);
        assert!(
            matches!(a.clientkeys.flow, Flow::Shown) && a.clientkeys.hand.is_some(),
            "Esc from the file step goes back"
        );
        let acts = press(&mut a, &[key(KeyCode::Esc)]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((reqs[0].action, reqs[0].name.as_str()), (RequestAction::KeyRevoke, "wrangler-tablet"));
        assert!(a.clientkeys.hand.is_none() && matches!(a.clientkeys.flow, Flow::List));
        assert!(a.clientkeys.note.as_ref().unwrap().1.contains("discarded"));
        // serve did not add it (refused): the key at hand is discarded when the list is read.
        generated(&s, &mut a, "edit-suite-02");
        keys::revoke(&s.cfg.dir, "edit-suite-02").unwrap();
        load(&s.cfg, &mut a.clientkeys);
        assert!(a.clientkeys.hand.is_none() && a.clientkeys.note.as_ref().unwrap().1.contains("serve did not add"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_pasted_key_is_checked_then_sent_and_revoke_asks_first() {
        let (s, mut a) = screen_on("tui-keys-paste");
        press(&mut a, &[ch('n'), ch('p')]);
        typed(&mut a, "dit-cart-a");
        press(&mut a, &[key(KeyCode::Tab)]);
        typed(&mut a, keys::fixtures::ED_B);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(a.clientkeys.note.as_ref().unwrap().1.contains("labelled dit-cart-a already"));
        let Flow::Add { label, key: k, .. } = &mut a.clientkeys.flow else { panic!() };
        label.set("edit-suite-02");
        k.set("ssh-ed25519 not*base64");
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(a.clientkeys.note.as_ref().unwrap().1.contains("not valid base64"));
        let Flow::Add { key: k, .. } = &mut a.clientkeys.flow else { panic!() };
        k.set(keys::fixtures::ED_B);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((reqs[0].action, reqs[0].name.as_str()), (RequestAction::KeyAdd, "edit-suite-02"));
        assert!(a.clientkeys.note.as_ref().unwrap().1.contains(keys::fixtures::ED_B_FP));
        // Revoke: x asks, Esc keeps, Enter sends.
        press(&mut a, &[ch('x')]);
        assert!(matches!(a.clientkeys.flow, Flow::Revoke));
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert!(matches!(a.clientkeys.flow, Flow::List));
        press(&mut a, &[ch('x')]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((reqs[0].action, reqs[0].name.as_str()), (RequestAction::KeyRevoke, "dit-cart-a"));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
