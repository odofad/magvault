//! The server's Access screen (PLAN.md D32, D72; docs/mockups/access.md), admin only: the
//! people and the shared computers that have access, and the programs on other machines that
//! read. Letting somebody in, changing what they may do, and taking it away. A computer
//! joins with a code (`letting`); what a program's key may read, and handing that key over,
//! is `super::clientkeys`, which works on the key selected here.
//!
//! Files: this one (the state, its keys and the work the loop does for it), `letting` (the
//! code, the wait and the words), `view`.

pub mod letting;
pub mod view;

use super::clientkeys::{self, program::Program};
use super::{Action, App, Screen};
use crate::access::steps::{self, Hands};
use crate::access::{self, Kind, User};
use crate::config::Config;
use crate::error::Result;
use crate::keys::Key;
use crate::projects::Request;
use crate::readers::Reader;
use crate::shared::access_rules::password_refusal;
use crate::tui::input::{cycle_in, TextInput};
use crate::tui::nav;
use crate::tui::password::{Pw, PwKey};
use crate::tui::question::{answer, Answer};
use crate::tui::server::readers::Step;
use crate::tui::widgets::Note;
use letting::Letting;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Row<'a> {
    User(&'a User),
    /// A client's key of before: no person's.
    Old(&'a Key),
    /// A program on this server that reads.
    Here(&'a Reader),
    /// One on another machine.
    Program(&'a Key),
}

/// Who can be let in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comes {
    Person,
    Shared,
    Program,
    ProgramHere,
}

/// Each as the screen asks, with a word more.
pub const COMES: [(Comes, &str, &str); 4] = [
    (Comes::Person, "A person", "with their first computer"),
    (Comes::Shared, "A computer that several people use", "a field cart"),
    (Comes::Program, "A program on another machine", "it reads what you tick, and changes nothing"),
    (Comes::ProgramHere, "A program on this server", "it reads the archive, and changes nothing"),
];

/// The parts of the form, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Producer,
    Admin,
}

/// Somebody new, or what somebody may do.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    /// `None`: somebody new.
    pub of: Option<User>,
    pub kind: Kind,
    pub name: TextInput,
    pub producer: bool,
    pub admin: bool,
    pub at: Field,
}

impl Form {
    fn new(kind: Kind) -> Form {
        Form { of: None, kind, name: TextInput::new("", 64), producer: false, admin: false, at: Field::Name }
    }

    fn change(u: &User) -> Form {
        let (name, producer, admin) = (TextInput::new(&u.name, 64), u.producer, u.admin);
        Form { of: Some(u.clone()), kind: u.kind, name, producer, admin, at: Field::Producer }
    }

    fn fields(&self) -> &'static [Field] {
        match (&self.of, self.kind) {
            (Some(_), _) => &[Field::Producer, Field::Admin],
            (None, Kind::Person) => &[Field::Name, Field::Producer, Field::Admin],
            (None, Kind::Shared) => &[Field::Name],
        }
    }

    fn key(&mut self, k: KeyEvent) {
        if let Some(by) = nav::field(k.code) {
            self.at = cycle_in(self.fields(), self.at, by);
            return;
        }
        match (k.code, self.at) {
            (KeyCode::Char(' '), Field::Producer) => self.producer = !self.producer,
            (KeyCode::Char(' '), Field::Admin) => self.admin = !self.admin,
            (_, Field::Name) => {
                self.name.key(&k);
            }
            _ => {}
        }
    }
}

/// What needs the password.
#[derive(Debug, Clone, PartialEq)]
pub enum Wanted {
    /// A code for a computer of theirs; they may be new.
    Code(User),
    Change(User),
    End(User),
    /// This one of their computers cannot log in any more.
    Computer(User, String),
    /// The password they typed, for running this server.
    Password(User, Pw),
}

impl Wanted {
    /// For the password's question, and while it runs.
    pub fn what(&self) -> String {
        match self {
            Wanted::Code(u) => format!("Letting in a computer of {}", u.name),
            Wanted::Change(u) => format!("Changing what {} may do", u.name),
            Wanted::End(u) => format!("Taking the access of {} away", u.name),
            Wanted::Computer(_, label) => format!("Taking {label} away"),
            Wanted::Password(u, _) => format!("Setting the password of {}", u.name),
        }
    }
}

/// A password that somebody types for themselves, twice.
#[derive(Debug, Clone, PartialEq)]
pub struct Own {
    pub of: User,
    pub first: Pw,
    /// `None`: the first is still being typed.
    pub again: Option<Pw>,
    pub wrong: Option<String>,
}

impl Own {
    fn new(of: User) -> Own {
        Own { of, first: Pw::empty(), again: None, wrong: None }
    }

    /// Enter: on to the second time, or `true` when both are the same.
    fn enter(&mut self) -> bool {
        self.wrong = match &self.again {
            None => password_refusal(&self.first.0),
            Some(again) if *again == self.first => return true,
            Some(_) => Some("these were not the same; type it again".into()),
        };
        if self.wrong.is_some() {
            (self.first, self.again) = (Pw::empty(), None);
        } else {
            self.again = Some(Pw::empty());
        }
        false
    }
}

/// Where the screen is.
#[derive(Debug, Default)]
pub enum Flow {
    #[default]
    List,
    /// `n`: who comes; the selected one of [`COMES`].
    Choose(usize),
    Form(Form),
    /// `x`: take it away?
    Sure(User),
    /// `x` on one of their computers: take that one away?
    SureOne(User, String),
    /// `p`: an administrator types a password of their own.
    Own(Own),
    Password(Wanted, Pw),
    /// A code waits, or a computer does.
    Letting(Letting),
}

/// What the loop does for the screen.
#[derive(Debug, Clone, PartialEq)]
pub enum AccessAct {
    Load,
    Do(Wanted, Option<Pw>),
}

#[derive(Debug, Default)]
pub struct AccessScreen {
    /// Everybody, also who has gone.
    pub users: Vec<User>,
    pub sel: usize,
    /// The computer the cursor is on, in the right pane; `None`: it is in the list.
    pub computer: Option<usize>,
    pub flow: Flow,
    pub note: Option<Note>,
    pub error: Option<String>,
}

/// The rows of the list: people, shared computers, keys of before, programs.
pub fn rows<'a>(users: &'a [User], keys: &'a [Key], readers: &'a [Reader]) -> Vec<Row<'a>> {
    let of = |kind: Kind| users.iter().filter(move |u| !u.gone && u.kind == kind).map(Row::User);
    let old = keys.iter().filter(|k| k.reads.is_none() && k.account.is_none()).map(Row::Old);
    let programs = keys.iter().filter(|k| k.reads.is_some()).map(Row::Program);
    // The account all keys log in with is no program.
    let here = readers.iter().filter(|r| r.account != crate::readers::READER_USER).map(Row::Here);
    of(Kind::Person).chain(of(Kind::Shared)).chain(old).chain(here).chain(programs).collect()
}

/// The names of the computers of `u`.
fn computers<'a>(u: &User, keys: &'a [Key]) -> Vec<&'a str> {
    keys.iter().filter(|k| k.account.as_ref() == Some(&u.account)).map(|k| k.label.as_str()).collect()
}

/// Read who has access, keeping the selection.
pub fn load(cfg: &Config, app: &mut App) {
    clientkeys::load(cfg, &mut app.clientkeys);
    match access::read(&cfg.dir) {
        Ok(mut users) => {
            users.sort_by_key(|u| u.name.to_lowercase());
            app.access.error = None;
            app.access.users = users;
        }
        Err(e) => app.access.error = Some(e.into_msg()),
    }
    app.access.computer = None;
    app.access.sel = app.access.sel.min(app.access_rows().len().saturating_sub(1));
}

/// The loop's work for the screen.
pub fn perform(cfg: &Config, app: &mut App, act: AccessAct) {
    let AccessAct::Do(wanted, pw) = act else { return load(cfg, app) };
    let password = pw.map(Pw::secret);
    let by = app.user.clone();
    let done = match wanted {
        Wanted::Code(u) => {
            app.access.flow = Flow::Letting(Letting::start(cfg, by, password, u));
            return;
        }
        Wanted::Password(u, new) => {
            let hands = Hands { cfg, by: &by, password, wait: super::ANSWER_WAIT };
            let set = hands.set_password(&u, &new.secret());
            return finish(cfg, app, set.map(|()| format!("{} has a password for this server now", u.name)));
        }
        Wanted::Change(u) => steps::change(&u, &by).map(|s| (s, changed(&app.access.users, &u))),
        Wanted::Computer(u, label) => {
            steps::take_computer(&u, &label).map(|s| (s, format!("{label} of {} cannot log in any more", u.name)))
        }
        Wanted::End(u) => steps::take_away(&u, &by).map(|s| (s, format!("{} has no access any more", u.name))),
    };
    let taken: Result<String> = done.and_then(|(steps, said)| {
        Hands { cfg, by: &by, password, wait: super::ANSWER_WAIT }.take(&steps)?;
        Ok(said)
    });
    finish(cfg, app, taken);
}

/// What was changed, and what is next for a new administrator.
fn changed(before: &[User], u: &User) -> String {
    let was = before.iter().any(|b| b.account == u.account && b.admin);
    let next = if u.admin && !was { "; now they type a password for it: p" } else { "" };
    format!("{} {}{next}", u.name, access::may(u))
}

fn finish(cfg: &Config, app: &mut App, taken: Result<String>) {
    app.status = None;
    app.access.note = Some(match taken {
        Ok(said) => Note::good(said),
        Err(e) => Note::warn(e.into_msg()),
    });
    load(cfg, app);
}

impl App {
    pub fn access_rows(&self) -> Vec<Row<'_>> {
        rows(&self.access.users, &self.clientkeys.list, &self.clientkeys.readers.readers)
    }

    fn access_row(&self) -> Option<Row<'_>> {
        self.access_rows().get(self.access.sel).copied()
    }

    /// `k` on the dashboard (another account is refused by `open_module`).
    pub fn open_access(&mut self) -> Option<Action> {
        self.screen = Screen::Access;
        self.access = AccessScreen::default();
        self.clientkeys = clientkeys::KeyScreen::at_home();
        Some(Action::Access(AccessAct::Load))
    }

    /// The list is on show, with nothing asked or typed.
    pub fn access_at_rest(&self) -> bool {
        matches!((&self.access.flow, &self.clientkeys.flow), (Flow::List, clientkeys::Flow::List))
    }

    /// A key on the Access screen (no popup open).
    pub fn access_key(&mut self, k: KeyEvent) -> Option<Action> {
        if !matches!(self.clientkeys.flow, clientkeys::Flow::List) {
            return self.program_flow_key(k);
        }
        match std::mem::take(&mut self.access.flow) {
            Flow::List => self.access_list_key(k),
            Flow::Choose(at) => self.choose_key(at, k),
            Flow::Form(form) => self.access_form_key(form, k),
            Flow::Sure(u) => match answer(k) {
                Answer::Yes => self.with_password(Wanted::End(u)),
                Answer::No => None,
                Answer::NotYet => {
                    self.access.flow = Flow::Sure(u);
                    None
                }
            },
            Flow::SureOne(u, label) => match answer(k) {
                Answer::Yes if self.only_computer(&u) => self.with_password(Wanted::End(u)),
                Answer::Yes => self.with_password(Wanted::Computer(u, label)),
                Answer::No => None,
                Answer::NotYet => {
                    self.access.flow = Flow::SureOne(u, label);
                    None
                }
            },
            Flow::Own(own) => self.own_key(own, k),
            Flow::Password(wanted, mut pw) => match pw.key(k) {
                PwKey::Cancel => {
                    self.access.note = Some(Note::warn("cancelled; nothing was run".into()));
                    None
                }
                PwKey::Run => self.run(wanted, Some(pw)),
                PwKey::On => {
                    self.access.flow = Flow::Password(wanted, pw);
                    None
                }
            },
            Flow::Letting(l) => self.letting_key(l, k),
        }
    }

    /// The names of the computers of the selected person, or none.
    pub(super) fn computers_here(&self) -> Vec<String> {
        match self.access_row() {
            Some(Row::User(u)) => computers(u, &self.clientkeys.list).into_iter().map(String::from).collect(),
            _ => Vec::new(),
        }
    }

    /// They have no other, so taking it away takes their access away. An administrator's own
    /// access is never theirs to take, but a computer of theirs is.
    pub(super) fn only_computer(&self, u: &User) -> bool {
        u.account != self.user && computers(u, &self.clientkeys.list).len() == 1
    }

    fn access_list_key(&mut self, k: KeyEvent) -> Option<Action> {
        let n = self.access_rows().len();
        let theirs = self.computers_here();
        match (k.code, self.access.computer) {
            (KeyCode::Tab, None) => {
                self.access.computer = (!theirs.is_empty()).then_some(0);
                return None;
            }
            (KeyCode::Tab | KeyCode::Esc, Some(_)) => {
                self.access.computer = None;
                return None;
            }
            (c, Some(at)) if nav::moves(c) => {
                self.access.computer = Some(nav::step(c, at, theirs.len()));
                return None;
            }
            _ => {}
        }
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                self.status = None;
                return Some(Action::Refresh);
            }
            c if nav::moves(c) => self.access.sel = nav::step(c, self.access.sel, n),
            KeyCode::Char('r') => return Some(Action::Access(AccessAct::Load)),
            // Nothing is started while serve still has to answer an earlier change.
            KeyCode::Char('n' | 'c' | 'e' | 'p' | 's' | 'x') if self.busy() => {}
            KeyCode::Char('s') => return self.cure_readers(),
            KeyCode::Char('n') => {
                (self.access.note, self.clientkeys.note) = (None, None);
                self.access.flow = Flow::Choose(0);
            }
            KeyCode::Char(c @ ('c' | 'e' | 'p' | 'x')) => {
                (self.access.note, self.clientkeys.note) = (None, None);
                return self.on_row(c);
            }
            _ => {}
        }
        None
    }

    /// Who comes?
    fn choose_key(&mut self, at: usize, k: KeyEvent) -> Option<Action> {
        match (k.code, COMES[at].0) {
            (KeyCode::Esc, _) => {}
            (KeyCode::Enter, Comes::Person) => self.access.flow = Flow::Form(Form::new(Kind::Person)),
            (KeyCode::Enter, Comes::Shared) => self.access.flow = Flow::Form(Form::new(Kind::Shared)),
            (KeyCode::Enter, Comes::Program) => return self.start_program(Some(Program::blank())),
            (KeyCode::Enter, Comes::ProgramHere) => return self.open_reader(None, Step::Account(String::new())),
            (c, _) => self.access.flow = Flow::Choose(nav::step(c, at, COMES.len())),
        }
        None
    }

    /// `c`, `e`, `p` or `x` on the selected row.
    fn on_row(&mut self, c: char) -> Option<Action> {
        match (self.access_row()?, c) {
            (Row::User(u), 'c') => {
                let wanted = Wanted::Code(u.clone());
                self.with_password(wanted)
            }
            (Row::User(u), 'e') if u.kind == Kind::Person => {
                self.access.flow = Flow::Form(Form::change(u));
                None
            }
            (Row::User(u), 'p') if u.admin => {
                self.access.flow = Flow::Own(Own::new(u.clone()));
                None
            }
            (Row::User(u), 'x') => {
                let u = u.clone();
                let one = self.access.computer.and_then(|at| self.computers_here().get(at).cloned());
                self.access.flow = match one {
                    Some(label) => Flow::SureOne(u, label),
                    None => Flow::Sure(u),
                };
                None
            }
            (Row::Here(r), 'e' | 'x') => {
                let step = if c == 'x' { Step::Remove(r.account.clone()) } else { Step::Rest };
                let of = Some(r.account.clone());
                self.open_reader(of, step)
            }
            (Row::Program(key), 'e') => {
                let form = Program::change(key);
                self.start_program(form)
            }
            (Row::Old(key) | Row::Program(key), 'x') => {
                let label = key.label.clone();
                self.clientkeys.start_revoke(&label);
                None
            }
            _ => None,
        }
    }

    fn own_key(&mut self, mut own: Own, k: KeyEvent) -> Option<Action> {
        match own.again.as_mut().unwrap_or(&mut own.first).key(k) {
            PwKey::Cancel => {
                self.access.note = Some(Note::warn("cancelled; the password is as it was".into()));
                return None;
            }
            PwKey::Run if own.enter() => return self.with_password(Wanted::Password(own.of, own.first)),
            PwKey::Run | PwKey::On => {}
        }
        self.access.flow = Flow::Own(own);
        None
    }

    fn access_form_key(&mut self, mut form: Form, k: KeyEvent) -> Option<Action> {
        self.access.note = None;
        match k.code {
            KeyCode::Esc => return None,
            KeyCode::Enter => match self.filled(&form) {
                Ok(wanted) => return self.with_password(wanted),
                Err(e) => self.access.note = Some(Note::warn(e.into_msg())),
            },
            _ => form.key(k),
        }
        self.access.flow = Flow::Form(form);
        None
    }

    /// What Enter on the form asks for.
    fn filled(&self, form: &Form) -> Result<Wanted> {
        let (producer, admin) = (form.producer, form.admin);
        if let Some(u) = &form.of {
            let u = User { producer, admin, ..u.clone() };
            // Refused here, before a password is asked.
            steps::change(&u, &self.user)?;
            return Ok(Wanted::Change(u));
        }
        let accounts = std::fs::read_to_string("/etc/passwd")?;
        let u = steps::newcomer(&self.access.users, &accounts, form.name.text().trim(), form.kind)?;
        Ok(Wanted::Code(User { producer, admin, ..u }))
    }

    /// The password first, unless Magvault runs as root.
    fn with_password(&mut self, wanted: Wanted) -> Option<Action> {
        if let Wanted::End(u) = &wanted {
            if let Err(e) = steps::take_away(u, &self.user) {
                self.access.note = Some(Note::warn(e.into_msg()));
                return None;
            }
        }
        if !crate::bridge::errand::needs_password() {
            return self.run(wanted, None);
        }
        self.access.flow = Flow::Password(wanted, Pw::empty());
        None
    }

    fn run(&mut self, wanted: Wanted, pw: Option<Pw>) -> Option<Action> {
        self.status = Some(Note::good(format!("{} …", wanted.what())));
        Some(Action::Access(AccessAct::Do(wanted, pw)))
    }

    /// While a code or a computer waits. Leaving ends the code.
    fn letting_key(&mut self, mut l: Letting, k: KeyEvent) -> Option<Action> {
        match l.key(k) {
            letting::Next::Stay => {
                self.access.flow = Flow::Letting(l);
                None
            }
            letting::Next::Leave(note) => {
                self.status = None;
                self.access.note = note;
                Some(Action::Access(AccessAct::Load))
            }
        }
    }

    /// The loop, between two keys: what the letting-in has to say.
    pub fn access_news(&mut self) {
        if let Flow::Letting(l) = &mut self.access.flow {
            l.news();
        }
    }

    /// The request that revokes, from the question of `clientkeys`.
    pub(super) fn revoke(&mut self, label: &str) -> Option<Action> {
        let r = Request::key_revoke(label).ok()?;
        self.access.note = Some(Note::good(format!("revoking {label} …")));
        Some(Action::Submit(vec![r]))
    }
}

#[cfg(test)]
pub(super) mod tests;

#[cfg(test)]
mod parts {
    use super::*;
    use crate::access::person;
    use crate::keys::{all, fixtures};

    #[test]
    fn people_come_first_then_shared_computers_old_keys_and_programs() {
        let s = crate::testkit::server("access-rows");
        let cart = User { kind: Kind::Shared, ..person("mg_field_cart", 40_002) };
        let users = [cart.clone(), person("mg_sipho", 40_001), User { gone: true, ..person("mg_gone", 40_003) }];
        access::keep(&s.cfg, &users[1]).unwrap();
        crate::keys::add(&s.cfg.dir, "dit-cart-a", fixtures::ED_A).unwrap();
        crate::keys::add_of(&s.cfg.dir, "mg_sipho", "sipho-laptop", fixtures::ED_C).unwrap();
        let keys = all(&s.cfg.dir).unwrap();
        let old = keys.iter().find(|k| k.label == "dit-cart-a").unwrap();
        let reader = |a: &str| Reader { account: a.into(), people: false, pulls: false };
        let readers = [reader(crate::readers::READER_USER), reader("speciesnet")];
        assert_eq!(
            rows(&users, &keys, &readers),
            [Row::User(&users[1]), Row::User(&cart), Row::Old(old), Row::Here(&readers[1])]
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_shared_computer_has_a_name_only_and_a_change_keeps_the_name() {
        let mut f = Form::new(Kind::Shared);
        for k in [KeyCode::Tab, KeyCode::Char('a'), KeyCode::Char(' ')] {
            f.key(KeyEvent::from(k));
        }
        assert_eq!((f.at, f.name.text(), f.producer), (Field::Name, "a ", false));
        let mut f = Form::change(&person("mg_sipho", 40_001));
        for k in [KeyCode::Char(' '), KeyCode::Up, KeyCode::Char(' '), KeyCode::Char('z')] {
            f.key(KeyEvent::from(k));
        }
        assert_eq!((f.producer, f.admin, f.name.text()), (true, true, "John"));
    }
}
