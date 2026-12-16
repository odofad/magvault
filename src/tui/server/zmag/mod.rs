//! The server's Zmag manager (PLAN.md "Zmag manager"; docs/mockups/zmag-manager.md), admin
//! only. The main view: 1 Server mags (online, filtered by project, with their copies) beside
//! 2 Zmag contents (a tab per zmag, remote ones status only), and 3 Operations below (auto-
//! backup, the copy running, the queue, the cold-pull requests). From there: snapshots
//! (`s`), pool health (`p`) and a new zmag from four raw drives (`n`).
//!
//! Copies and auto-backup are requests to serve (`zmag-copy`, `zmag-auto`). What needs root
//! (create, scrub, replace, SMART, snapshot hold / release / destroy) runs the root helper
//! through sudo with the password asked here, every time; each is logged under `zmag`.
//!
//! Files: this one (the state, the main view's keys, the loop's work), `data` (what it
//! reads), `view` (the main view, the popups, help), `snaps`, `health`, `create` (those
//! screens: their state, keys and drawing).

use super::{Action, App, Popup, Screen};
use crate::config::Config;
use crate::projects::{Request, RequestAction};
use crate::zmag::helper::Op;
use crate::zmag::Auto;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub mod bin;
pub mod create;
pub mod data;
pub mod health;
pub mod snaps;
pub mod view;

pub use data::{Place, Tab, ZData};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Mags,
    Contents,
}

/// The screen on show: the main two-pane view, or one opened from it (Esc returns to it).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Sub {
    #[default]
    Main,
    Snaps(snaps::Snaps),
    Health(Box<health::Health>),
    Create(create::Create),
    /// Cold mags still on the server (hot & cold): un-evict or clear.
    Bin(bin::Bin),
}

/// The sudo password as typed (shown as dots, never logged; handed to sudo once).
#[derive(Clone, PartialEq, Eq)]
pub struct Pw(pub String);

impl std::fmt::Debug for Pw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pw(***)")
    }
}

/// The typed password is wiped when it is dropped, so it does not linger in memory
/// (security review 2026-12-12, S11).
impl Drop for Pw {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.iter_mut().for_each(|b| *b = 0);
        std::hint::black_box(&bytes);
    }
}

/// A question in front of the screen.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// `y` goes on to the password, `n` / Esc cancels.
    Confirm { op: Op, lines: Vec<String> },
    /// The password being typed: a [`Pw`], so a debug print shows `***` (S11).
    Password { op: Op, text: Pw },
    /// Forgetting a zmag that is gone for good: its name typed, then Enter.
    Forget { zmag: String, text: String },
    /// Clearing mags from the recycle bin (id, folder, size): typed `yes`, then Enter.
    Clear { mags: Vec<(String, String, u64)>, text: String },
}

/// Whether sudo needs the password (not when Magvault runs as root).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sudo {
    #[default]
    Asks,
    Root,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Zmags {
    pub data: ZData,
    pub pane: Pane,
    /// The selected mag, in the filtered list.
    pub msel: usize,
    /// The selected row of the zmag's contents.
    pub csel: usize,
    pub tab: usize,
    /// The project filter: 0 all, else `data.projects[project - 1]`.
    pub project: usize,
    pub sub: Sub,
    pub ask: Option<Ask>,
    pub sudo: Sudo,
    /// A clear was sent: once serve has moved the folders aside, ask the password that
    /// lets the helper delete them.
    pub clear_after: bool,
    /// A zmag to select as soon as it is listed (one just created).
    pub select: Option<String>,
}

/// The loop's work for the Zmag manager.
#[derive(Debug, Clone, PartialEq)]
pub enum ZAct {
    /// Read the pools and the database again (and the open screen's own lists).
    Load,
    /// Run a root helper action with the password (none as root).
    Helper(Op, Option<Pw>),
}

impl Zmags {
    /// The mags the project filter lets through.
    pub fn shown(&self) -> Vec<&crate::mag::store::MagSize> {
        let p = self.project_id();
        self.data.mags.iter().filter(|m| p.is_none_or(|p| m.project_id == p)).collect()
    }

    pub fn project_id(&self) -> Option<&str> {
        self.project.checked_sub(1).and_then(|i| self.data.projects.get(i)).map(|(id, _)| id.as_str())
    }

    pub fn project_name(&self) -> &str {
        self.project.checked_sub(1).and_then(|i| self.data.projects.get(i)).map_or("all projects", |(_, n)| n.as_str())
    }

    pub fn mag(&self) -> Option<&crate::mag::store::MagSize> {
        self.shown().get(self.msel).copied()
    }

    pub fn zmag(&self) -> Option<&Tab> {
        self.data.tabs.get(self.tab)
    }

    /// New data: the selections stay on their mag and zmag when they are still there.
    pub fn set_data(&mut self, d: ZData) {
        let (mag, zmag) = (self.mag().map(|m| m.id.clone()), self.zmag().map(|z| z.id.clone()));
        let project = self.project_id().map(str::to_string);
        self.data = d;
        self.project =
            project.and_then(|p| self.data.projects.iter().position(|(id, _)| *id == p)).map_or(0, |i| i + 1);
        self.msel = mag.and_then(|m| self.shown().iter().position(|x| x.id == m)).unwrap_or(self.msel);
        self.msel = self.msel.min(self.shown().len().saturating_sub(1));
        let at = |id: &str| self.data.tabs.iter().position(|t| t.id == id);
        let new = self.select.as_deref().and_then(at);
        if new.is_some() {
            self.select = None;
        }
        self.tab = new.or_else(|| zmag.as_deref().and_then(at)).unwrap_or(self.tab);
        self.tab = self.tab.min(self.data.tabs.len().saturating_sub(1));
        self.csel = self.csel.min(self.zmag().map_or(0, |z| self.data.contents(&z.id).len()).saturating_sub(1));
    }

    /// A root action: the password first (unless Magvault runs as root).
    pub fn sudo_step(&mut self, op: Op) -> Option<Action> {
        match self.sudo {
            Sudo::Root => Some(Action::Zmag(ZAct::Helper(op, None))),
            Sudo::Asks => {
                self.ask = Some(Ask::Password { op, text: Pw(String::new()) });
                None
            }
        }
    }
}

impl App {
    /// `z` on the dashboard: the Zmag manager (admin only).
    pub fn open_zmag(&mut self) -> Option<Action> {
        if self.producer {
            self.popup = Some(Popup::Notice(
                "Zmag manager".into(),
                vec!["Zmags are the admin's: only magvault copies to them and manages their pools.".into()],
            ));
            return None;
        }
        self.screen = Screen::Zmag;
        let sudo = if crate::fieldset::is_root() { Sudo::Root } else { Sudo::Asks };
        self.zmag = Zmags { sudo, ..Zmags::default() };
        Some(Action::Zmag(ZAct::Load))
    }

    /// A key on the Zmag manager (no global popup open).
    pub fn zmag_key(&mut self, k: KeyEvent) -> Option<Action> {
        if let Some(ask) = self.zmag.ask.take() {
            return self.ask_key(ask, k);
        }
        // A message lasts until the next key: a key that has something to say sets a new
        // one, so nothing outlives its cause or its screen.
        if self.pending.is_none() {
            self.status = None;
        }
        match &self.zmag.sub {
            Sub::Main => self.zmag_main_key(k),
            Sub::Snaps(_) => self.snaps_key(k),
            Sub::Health(_) => self.health_key(k),
            Sub::Create(_) => self.create_key(k),
            Sub::Bin(_) => self.bin_key(k),
        }
    }

    fn ask_key(&mut self, ask: Ask, k: KeyEvent) -> Option<Action> {
        let ctrl_c = k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c');
        if let Ask::Clear { mags, text } = ask {
            return self.clear_key(mags, text, k);
        }
        if let Ask::Forget { zmag, text } = ask {
            return self.forget_key(zmag, text, k);
        }
        match ask {
            Ask::Confirm { op, .. } if k.code == KeyCode::Char('y') => self.zmag.sudo_step(op),
            Ask::Confirm { op, lines } if !matches!(k.code, KeyCode::Char('n') | KeyCode::Esc) => {
                self.zmag.ask = Some(Ask::Confirm { op, lines });
                None
            }
            Ask::Confirm { op, .. } => {
                self.status = Some((false, format!("{}: cancelled", op.what())));
                None
            }
            Ask::Password { op, .. } if ctrl_c || k.code == KeyCode::Esc => {
                self.status = Some((false, format!("{}: cancelled; nothing was run", op.what())));
                None
            }
            Ask::Password { op, text } if k.code == KeyCode::Enter => {
                self.status = Some((true, format!("{}: running …", op.what())));
                Some(Action::Zmag(ZAct::Helper(op, Some(text))))
            }
            Ask::Clear { .. } | Ask::Forget { .. } => None,
            Ask::Password { op, mut text } => {
                match k.code {
                    KeyCode::Backspace => {
                        text.0.pop();
                    }
                    KeyCode::Char(c) if !c.is_control() => text.0.push(c),
                    _ => {}
                }
                self.zmag.ask = Some(Ask::Password { op, text });
                None
            }
        }
    }

    fn zmag_main_key(&mut self, k: KeyEvent) -> Option<Action> {
        let z = &mut self.zmag;
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                return Some(Action::Refresh);
            }
            KeyCode::F(1) => self.popup = Some(Popup::Help),
            KeyCode::Char('r') => return Some(Action::Zmag(ZAct::Load)),
            KeyCode::Tab | KeyCode::BackTab => {
                z.pane = if z.pane == Pane::Mags { Pane::Contents } else { Pane::Mags };
            }
            KeyCode::Up | KeyCode::Down => {
                let down = k.code == KeyCode::Down;
                let n = match z.pane {
                    Pane::Mags => z.shown().len(),
                    Pane::Contents => z.zmag().map_or(0, |t| z.data.contents(&t.id).len()),
                };
                let at = if z.pane == Pane::Mags { &mut z.msel } else { &mut z.csel };
                *at = if down { (*at + 1).min(n.saturating_sub(1)) } else { at.saturating_sub(1) };
            }
            KeyCode::Left | KeyCode::Right => {
                let n = z.data.tabs.len().max(1);
                z.tab = if k.code == KeyCode::Right { (z.tab + 1) % n } else { (z.tab + n - 1) % n };
                z.csel = 0;
            }
            KeyCode::Char('f') => {
                z.project = (z.project + 1) % (z.data.projects.len() + 1);
                z.msel = 0;
            }
            KeyCode::Char('c') => return self.copy_request(),
            KeyCode::Char('a') => {
                let to = if z.data.auto == Auto::On { Auto::Off } else { Auto::On };
                let mut r = Request::new(RequestAction::ZmagAuto).ok()?;
                r.name = to.word().into();
                return self.zmag_submit(r);
            }
            KeyCode::Char('e') => return self.evict_request(),
            KeyCode::Char('b') => return self.open_bin(),
            KeyCode::Char('i') => return self.zmag.sudo_step(Op::Import),
            KeyCode::Char('x') => return self.eject(),
            KeyCode::Char('s') => return self.open_snaps(),
            KeyCode::Char('p') => return self.open_health(),
            KeyCode::Char('n') => return self.open_create(),
            _ => {}
        }
        None
    }

    /// Send a request, or, while others still wait for serve, keep it and send it as soon
    /// as serve has answered (a quick burst of `c` is not lost).
    fn zmag_submit(&mut self, r: Request) -> Option<Action> {
        if self.pending.is_some() {
            self.later.push(r);
            let n = self.later.len();
            self.status = Some((false, format!("kept: sent when serve has answered ({n} kept)")));
            return None;
        }
        Some(Action::Submit(vec![r]))
    }

    /// `e`: evict the selected mag, once it has verified copies on two different zmags.
    fn evict_request(&mut self) -> Option<Action> {
        let Some(m) = self.zmag.mag() else {
            self.status = Some((false, "select a mag first".into()));
            return None;
        };
        let copies = self.zmag.data.copies(&m.id);
        if copies.len() < 2 {
            self.status =
                Some((false, format!("{} has {} zmag copy(ies); evicting needs two", m.folder, copies.len())));
            return None;
        }
        let mut r = Request::new(RequestAction::MagEvict).ok()?;
        r.mag = m.id.clone();
        self.zmag_submit(r)
    }

    /// `x`: eject the selected zmag (not while a copy or pull uses it); on a zmag known here
    /// but not plugged in, forget it (its name typed).
    fn eject(&mut self) -> Option<Action> {
        let z = &self.zmag;
        if let Some(t) = z.zmag().filter(|t| t.unplugged()) {
            self.zmag.ask = Some(Ask::Forget { zmag: t.id.clone(), text: String::new() });
            return None;
        }
        let Some(t) = z.zmag().filter(|t| matches!(t.place, Place::Local { .. })) else {
            self.status =
                Some((false, "select a zmag plugged in here to eject (or an unplugged one to forget)".into()));
            return None;
        };
        let busy = z
            .data
            .jobs
            .iter()
            .any(|j| j.zmag_id == t.id && j.status == crate::zmag::store::CopyJobStatus::Running)
            || z.data.pulls.iter().any(|p| p.zmag_id == t.id && p.status == crate::library::store::PullStatus::Pulling);
        if busy {
            self.status = Some((false, format!("{} is in use by a copy or pull; eject it when that ends", t.id)));
            return None;
        }
        let op = Op::Export(t.id.clone());
        self.zmag.sudo_step(op)
    }

    /// Typing the zmag's name that forgets it.
    fn forget_key(&mut self, zmag: String, mut text: String, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => {
                self.status = Some((false, format!("{zmag} not forgotten")));
                None
            }
            KeyCode::Enter if text.trim() == zmag => {
                let mut r = Request::new(RequestAction::ZmagForget).ok()?;
                r.name = zmag;
                self.zmag_submit(r)
            }
            KeyCode::Enter => {
                self.status = Some((false, format!("type {zmag} to forget it; nothing was changed")));
                None
            }
            code => {
                match code {
                    KeyCode::Backspace => {
                        text.pop();
                    }
                    KeyCode::Char(c) if !c.is_control() => text.push(c),
                    _ => {}
                }
                self.zmag.ask = Some(Ask::Forget { zmag, text });
                None
            }
        }
    }

    /// Typing the `yes` that clears mags from the recycle bin.
    fn clear_key(&mut self, mags: Vec<(String, String, u64)>, mut text: String, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => {
                self.status = Some((false, "clear cancelled; nothing was deleted".into()));
                None
            }
            KeyCode::Enter if text.trim() == "yes" => {
                let reqs: Vec<Request> = mags
                    .iter()
                    .filter_map(|(id, _, _)| {
                        let mut r = Request::new(RequestAction::MagPurge).ok()?;
                        r.mag = id.clone();
                        Some(r)
                    })
                    .collect();
                if let Sub::Bin(b) = &mut self.zmag.sub {
                    b.marked.clear();
                }
                let sent = self.zmag_submit_all(reqs);
                self.zmag.clear_after = sent.is_some();
                sent
            }
            KeyCode::Enter => {
                self.status = Some((false, "type yes to clear; nothing was deleted".into()));
                None
            }
            code => {
                match code {
                    KeyCode::Backspace => {
                        text.pop();
                    }
                    KeyCode::Char(c) if !c.is_control() => text.push(c),
                    _ => {}
                }
                self.zmag.ask = Some(Ask::Clear { mags, text });
                None
            }
        }
    }

    /// Send several requests at once (one per mag) unless one is still waiting for serve.
    fn zmag_submit_all(&mut self, reqs: Vec<Request>) -> Option<Action> {
        if self.pending.is_some() {
            self.status = Some((false, "still waiting for serve's answer to the last request".into()));
            return None;
        }
        (!reqs.is_empty()).then_some(Action::Submit(reqs))
    }

    /// `c`: the selected mag to the selected zmag, when that can be done.
    fn copy_request(&mut self) -> Option<Action> {
        let z = &self.zmag;
        let (Some(m), Some(t)) = (z.mag(), z.zmag()) else {
            self.status = Some((false, "select a mag and a zmag first".into()));
            return None;
        };
        let refusal = if t.remote() {
            Some(format!("{} is a remote station's zmag: status only here", t.id))
        } else if !t.usable() {
            Some(format!("{} is not plugged in and mounted here", t.id))
        } else if z.data.copies(&m.id).contains(&t.id.as_str()) {
            Some(format!("{} is already on {}", m.folder, t.id))
        } else {
            None
        };
        if let Some(why) = refusal {
            self.status = Some((false, why));
            return None;
        }
        let mut r = Request::new(RequestAction::ZmagCopy).ok()?;
        (r.mag, r.name) = (m.id.clone(), t.id.clone());
        self.zmag_submit(r)
    }
}

/// The loop's side: read, or run the helper (then read again).
pub fn perform(cfg: &Config, app: &mut App, act: ZAct) {
    match act {
        ZAct::Load => {
            load(cfg, &mut app.zmag);
            settle_copy_status(app);
        }
        ZAct::Helper(op, pw) => {
            run_helper(cfg, app, &op, pw);
            load(cfg, &mut app.zmag);
        }
    }
}

/// A "copy … queued" status line gives way to the copy's result once no copy is queued or
/// running (serval close-out a6e31e8, finding 11).
fn settle_copy_status(app: &mut App) {
    use crate::zmag::store::CopyJobStatus;
    let queued = matches!(&app.status, Some((_, t)) if t.starts_with("copy of ") && t.contains(" queued: "));
    let busy = app.zmag.data.jobs.iter().any(|j| matches!(j.status, CopyJobStatus::Queued | CopyJobStatus::Running));
    if !queued || busy {
        return;
    }
    let last = app.zmag.data.jobs.first();
    app.status = last.map(|j| match j.status {
        CopyJobStatus::Failed => (false, format!("copy of {} to {} failed: {}", j.folder, j.zmag_id, j.error)),
        st => (true, format!("copy of {} to {} {st}", j.folder, j.zmag_id)),
    });
}

/// Read the main view's data, and the open screen's own.
pub fn load(cfg: &Config, z: &mut Zmags) {
    z.set_data(data::load(cfg));
    let tabs = z.data.tabs.clone();
    let mags = z.data.placements.clone();
    match &mut z.sub {
        Sub::Main => {}
        Sub::Snaps(s) => s.load(&tabs, &mags),
        Sub::Health(h) => h.load(&tabs, &z.data.failing),
        Sub::Create(c) => c.load(&tabs, &z.data.others, &z.data.failing),
        Sub::Bin(b) => b.fit(&z.data.bin),
    }
    ask_to_delete(z);
}

/// serve has moved cleared folders aside: the helper deletes them, after the password.
fn ask_to_delete(z: &mut Zmags) {
    if z.clear_after && !z.data.waiting.is_empty() && z.ask.is_none() && z.sudo == Sudo::Asks {
        z.clear_after = false;
        z.ask = Some(Ask::Password { op: Op::Clear(z.data.mags_root.clone()), text: Pw(String::new()) });
    }
}

/// Run a root action, show how it ended and log it (`zmag`).
/// The helper's output split in two: the steps it marks for the log, and the answer lines
/// for the screen (both without blank lines).
fn split_steps(out: &str) -> (Vec<&str>, Vec<&str>) {
    let step = crate::shared::zmag_rules::STEP;
    let steps = out.lines().filter_map(|l| l.strip_prefix(step)).collect();
    let said = out.lines().filter(|l| !l.starts_with(step)).map(str::trim).filter(|l| !l.is_empty()).collect();
    (steps, said)
}

fn run_helper(cfg: &Config, app: &mut App, op: &Op, pw: Option<Pw>) {
    let log = crate::log::Log::new(&cfg.paths.logs);
    let by = &app.user;
    let (out, lines) = crate::zmag::helper::call(op, pw.map(|mut p| crate::fieldset::Secret(std::mem::take(&mut p.0))));
    match out {
        Ok(out) => {
            // Steps the helper marks go to the log, one INFO line each (the safe import's
            // checks; serval close-out a6e31e8, finding 8).
            let (steps, said) = split_steps(&out);
            for step in steps {
                // ignore: as below, a log the account cannot write is said by the answer
                let _ = log.try_write(crate::log::Level::Info, "zmag", &format!("{}: {step}", op.what()), &[]);
            }
            // Import says per pool what happened, clear per mag; that is the answer to show.
            let done = if op.says_itself() && !said.is_empty() { said.join("; ") } else { op.done() };
            // The screen says it; a log the account cannot write is said there too.
            let logged = log.try_write(crate::log::Level::Info, "zmag", &format!("{} by {by}: {done}", op.what()), &[]);
            app.status = Some((true, if logged.is_ok() { done } else { format!("{done} (not logged)") }));
            if let (Op::Smart(d), Sub::Health(h)) = (op, &mut app.zmag.sub) {
                h.smart = Some((d.clone(), crate::zmag::smart::parse(&out)));
            }
            if let (Op::Create { name, .. }, Sub::Create(_)) = (op, &app.zmag.sub) {
                // Back to the main view with the new zmag selected, as the confirm pane says.
                app.zmag.select = Some(name.clone());
                app.zmag.sub = Sub::Main;
            }
        }
        Err(e) => {
            let msg = e.into_msg();
            remember_failing(cfg, &log, op, &msg);
            let line = format!("{} by {by} failed: {msg}", op.what());
            // As above: the popup shows it whether or not the log line was written.
            let _ = log.try_write(crate::log::Level::Warn, "zmag", &line, &[]);
            // The notice holds the whole reason; the status line only says where to look, so
            // it is never cut off at 120 columns (78837b2 screen review, finding 4).
            app.status = Some((false, format!("{} did not run: the reason is in the notice and the log", op.what())));
            app.popup = Some(Popup::Notice(format!("{} did not run", op.what()), notice_lines(lines, msg)));
        }
    }
}

/// What a "did not run" notice says: the tools' own lines, then the reason, once (the
/// helper's refusal is the reason, so its own line is not repeated above it).
fn notice_lines(lines: Vec<String>, msg: String) -> Vec<String> {
    let bare = |l: &String| l.strip_prefix("magvault-helper: ").unwrap_or(l).trim().to_string();
    let mut said: Vec<String> = lines.into_iter().filter(|l| !msg.contains(&bare(l))).collect();
    if !said.is_empty() {
        said.push(String::new());
    }
    said.push(msg);
    said
}

/// The helper refused a drive SMART calls failing: have serve remember its serial, so the
/// drive lists show it red and skip it from now on. Sent without waiting for the answer.
fn remember_failing(cfg: &Config, log: &crate::log::Log, op: &Op, msg: &str) {
    let Some(serial) = op.failing_serial(msg) else { return };
    let Ok(mut r) = Request::new(RequestAction::DriveFailing) else { return };
    r.name = serial;
    r.notes = crate::tui::widgets::cut(msg, 300);
    if let Err(e) = crate::projects::submit(cfg, &r) {
        log.warn("zmag", &format!("drive {} not remembered as failing: {}", r.name, e.msg()));
    }
}

#[cfg(test)]
pub(crate) mod fixtures;

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::tui::server::tests::{app, ch, key, press, screen};

    fn one(a: &mut App, k: KeyEvent) -> Option<Action> {
        press(a, &[k]).into_iter().next()
    }

    #[test]
    fn the_dashboard_opens_the_zmag_manager_for_the_admin_only() {
        let mut d = crate::tui::server::tests::admin();
        assert!(screen(&d, 150, 42).contains("z  Zmag manager"));
        assert_eq!(press(&mut d, &[ch('z')]), [Action::Zmag(ZAct::Load)]);
        assert_eq!(d.screen, Screen::Zmag);
        assert_eq!(press(&mut d, &[key(KeyCode::Esc)]), [Action::Refresh]);
        assert_eq!(d.screen, Screen::Dashboard);
        let mut p = app();
        assert!(press(&mut p, &[ch('z')]).is_empty());
        assert!(matches!(&p.popup, Some(Popup::Notice(t, _)) if t == "Zmag manager"));
        assert_eq!(p.screen, Screen::Dashboard);
    }

    #[test]
    fn zmags_projects_copies_and_auto_backup_from_the_keys() {
        let mut a = zmag_app();
        // → to zmag-02 (backup): its mags, the remote zmag-03 status only.
        press(&mut a, &[key(KeyCode::Right)]);
        assert_eq!(a.zmag.zmag().unwrap().id, "zmag-02");
        press(&mut a, &[key(KeyCode::Right)]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("zmag-03  backup · remote station elever-2 · status only"), "{s}");
        // c on the remote zmag: refused here.
        assert_eq!(one(&mut a, ch('c')), None);
        assert!(a.status.as_ref().unwrap().1.contains("remote station's zmag: status only"));
        // f: only Bamba's mags.
        press(&mut a, &[key(KeyCode::Right), ch('f'), ch('f')]);
        assert_eq!(a.zmag.project_name(), "Bamba");
        assert_eq!(a.zmag.shown().len(), 3);
        assert!(screen(&a, 120, 36).contains("project Bamba ▾"));
        // 20250412_55d0aa is on zmag-01 already; 20250410_11ab90 is not.
        assert_eq!(one(&mut a, ch('c')), None);
        assert!(a.status.as_ref().unwrap().1.contains("is already on zmag-01"));
        press(&mut a, &[key(KeyCode::Down)]);
        let Some(Action::Submit(r)) = one(&mut a, ch('c')) else { panic!("a copy request") };
        assert_eq!(
            (r[0].action, r[0].mag.as_str(), r[0].name.as_str()),
            (RequestAction::ZmagCopy, a.zmag.mag().unwrap().id.as_str(), "zmag-01")
        );
        assert!(a.zmag.mag().unwrap().folder.starts_with("20250410_11ab90"));
        // a: auto-backup is on, so off is asked.
        let Some(Action::Submit(r)) = one(&mut a, ch('a')) else { panic!("an auto-backup request") };
        assert_eq!((r[0].action, r[0].name.as_str()), (RequestAction::ZmagAuto, "off"));
        // A request still waiting: nothing more is sent now; it is kept and goes after.
        a.pending = Some(crate::tui::server::Pending { reqs: r, since: std::time::Instant::now() });
        assert_eq!(one(&mut a, ch('a')), None);
        assert_eq!(one(&mut a, ch('c')), None);
        assert_eq!(
            a.later.iter().map(|r| r.action).collect::<Vec<_>>(),
            [RequestAction::ZmagAuto, RequestAction::ZmagCopy]
        );
        assert!(a.status.as_ref().unwrap().1.contains("kept: sent when serve has answered (2 kept)"));
        (a.pending, a.status) = (None, None);
        a.later.clear();
        // The password being typed never shows in a debug print (S11).
        let typed = Ask::Password { op: Op::Scrub("zmag-01".into()), text: Pw("hunter2".into()) };
        assert!(!format!("{typed:?}").contains("hunter2"), "{typed:?}");
        // A refusal is said once: the helper's line is the reason itself.
        let why = "dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used";
        let said = notice_lines(vec![format!("magvault-helper: {why}")], format!("the helper refused: {why}"));
        assert_eq!(said, [format!("the helper refused: {why}")]);
        let tool = notice_lines(vec!["cannot create 'zmag-04': no such pool".into()], "zpool refused: x".into());
        assert_eq!(tool.len(), 3, "a tool's own words stay, then a gap, then the reason");
        // The notice wraps its reason inside the popup, whole at both sizes.
        let mut n = zmag_app();
        let long = format!("the helper refused: {why}");
        n.popup = Some(Popup::Notice("Create zmag-11 (primary) from dm-1 sdi sdk dm-2 did not run".into(), vec![long]));
        for (w, h) in [(150, 42), (120, 36)] {
            let sc = screen(&n, w, h);
            assert!(
                sc.contains("║  used") || sc.contains("it is not used  "),
                "whole, inside the margin: {w}x{h}\n{sc}"
            );
        }
        // A queued copy's status line gives way to its result once nothing is queued or running.
        let queued = "copy of 20261127_x to zmag-02 (backup) queued: rsync of the whole mag, then a hash check";
        a.status = Some((true, queued.into()));
        settle_copy_status(&mut a);
        assert_eq!(a.status.as_ref().map(|s| s.1.as_str()), Some(queued), "copies still running");
        for j in &mut a.zmag.data.jobs {
            j.status = crate::zmag::store::CopyJobStatus::Done;
        }
        settle_copy_status(&mut a);
        let done = a.status.clone().unwrap();
        assert!(done.0 && done.1.starts_with("copy of ") && done.1.ends_with(" to zmag-02 done"), "{done:?}");
        // A zmag just created is selected as soon as it is listed.
        let mut z = Zmags { select: Some("zmag-03".into()), ..Zmags::default() };
        z.set_data(fixtures::data());
        assert_eq!((z.zmag().map(|t| t.id.as_str()), z.select.as_deref()), (Some("zmag-03"), None));
        // A message lasts until the next key (it never outlives its cause or its screen).
        a.status = Some((false, "12 drives are marked already; unmark one first".into()));
        press(&mut a, &[key(KeyCode::Down)]);
        assert_eq!(a.status, None);
        // Tab: the contents pane; ↑↓ there.
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Down)]);
        assert_eq!((a.zmag.pane, a.zmag.csel), (Pane::Contents, 1));
        // New data keeps the selections.
        let before = (a.zmag.mag().unwrap().id.clone(), a.zmag.tab);
        a.zmag.set_data(data());
        assert_eq!((a.zmag.mag().unwrap().id.clone(), a.zmag.tab), before);
    }

    #[test]
    fn the_loop_reads_the_database_and_a_failed_helper_call_is_shown_and_logged() {
        use crate::ingest::Kind;
        let s = crate::testkit::server("tui-zmag-load");
        let m = "cce28b9f-0000-4000-8000-0000000000e9";
        crate::testkit::project(&s.db, ACME, "ACME_Campaign_2025", Kind::Real, Some(25));
        crate::testkit::mag(&s.db, m, ACME, &[("A/C1.MP4", b"one")]);
        crate::zmag::store::seen(&s.db, "zmag-07", crate::zmag::Role::Backup, "g", 9, "t").unwrap();
        crate::zmag::store::queue(&s.db, "j1", m, "zmag-07", 3, "magvault", "t").unwrap();
        let mut a = zmag_app();
        perform(&s.cfg, &mut a, ZAct::Load);
        let d = &a.zmag.data;
        assert_eq!((d.mags.len(), d.projects.len(), d.jobs.len()), (1, 1, 1));
        assert_eq!((d.tabs.len(), d.tabs[0].id.as_str()), (1, "zmag-07"), "known to the database, not plugged in");
        let sc = screen(&a, 120, 36);
        assert!(sc.contains("zmag-07  backup · not plugged in"), "{sc}");
        assert!(sc.contains("queued  20261201_cce28b → zmag-07 (waits until it is mounted)"), "{sc}");
        // The helper is not installed here: it did not run; said on screen and in the log.
        perform(&s.cfg, &mut a, ZAct::Helper(Op::Scrub("zmag-07".into()), Some(Pw("pw".into()))));
        assert!(matches!(&a.popup, Some(Popup::Notice(t, _)) if t == "Scrub zmag-07 did not run"), "{:?}", a.popup);
        assert!(!a.status.as_ref().unwrap().0);
        let log = std::fs::read_to_string(
            s.cfg.paths.logs.join(format!("{}.log", crate::time::utc_date(crate::time::now_secs()))),
        )
        .unwrap();
        assert!(log.contains("WARN   zmag      Scrub zmag-07 by magvault failed:"), "{log}");
        assert!(!log.contains("pw"), "the password is never logged");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
