//! Settings → Apps with read access (PLAN.md D36): the accounts of other programs that may
//! read the archive. A popup over Settings, opened with `a`: `a` adds an account and asks
//! whether it may see the names of people, `p` changes that, `x` takes the access away (asks),
//! `s` sets the access on the archive again. Each is a root helper action with the sudo
//! password, as `magvault readers`.

use super::zmag::Pw;
use super::*;
use crate::config::Config;
use crate::readers::Access;
use crate::tui::widgets::Note;
use crate::zmag::helper::Op;
use ratatui::crossterm::event::KeyModifiers;

/// What the popup is doing.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Step {
    #[default]
    Rest,
    /// The new account's name being typed.
    Account(String),
    /// May this new account see the names of people?
    People(String),
    /// Take the access of this account away?
    Remove(String),
    Password(Op, Pw),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Readers {
    pub access: Access,
    pub sel: usize,
    pub step: Step,
    pub error: Option<String>,
}

/// The loop's work for the popup.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadAct {
    Load,
    Helper(Op, Option<Pw>),
}

impl App {
    /// `a` in Settings.
    pub(in crate::tui::server) fn open_readers(&mut self) -> Option<Action> {
        self.popup = Some(Popup::Readers(Readers::default()));
        Some(Action::Readers(ReadAct::Load))
    }

    pub(in crate::tui::server) fn readers_key(&mut self, mut r: Readers, k: KeyEvent) -> Option<Action> {
        r.error = None;
        let act = match std::mem::take(&mut r.step) {
            Step::Rest => match k.code {
                KeyCode::Esc => return None,
                _ => rest_key(&mut r, k),
            },
            Step::Account(text) => account_key(&mut r, text, k),
            Step::People(account) => people_key(&mut r, account, k),
            Step::Remove(account) if k.code == KeyCode::Char('y') => sudo(&mut r, Op::ReadersRemove(account)),
            Step::Remove(account) => {
                r.error = Some(format!("{account} keeps its access; nothing was run"));
                None
            }
            Step::Password(op, text) => self.readers_password(&mut r, op, text, k),
        };
        self.popup = Some(Popup::Readers(r));
        act
    }

    fn readers_password(&mut self, r: &mut Readers, op: Op, mut text: Pw, k: KeyEvent) -> Option<Action> {
        let ctrl_c = k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c');
        match k.code {
            _ if ctrl_c => r.error = Some("cancelled; nothing was run".into()),
            KeyCode::Esc => r.error = Some("cancelled; nothing was run".into()),
            KeyCode::Enter => {
                self.status = Some(Note::good(format!("{}: running …", op.what())));
                return Some(Action::Readers(ReadAct::Helper(op, Some(text))));
            }
            KeyCode::Backspace => {
                text.0.pop();
                r.step = Step::Password(op, text);
            }
            KeyCode::Char(c) if !c.is_control() => {
                text.0.push(c);
                r.step = Step::Password(op, text);
            }
            _ => r.step = Step::Password(op, text),
        }
        None
    }
}

fn rest_key(r: &mut Readers, k: KeyEvent) -> Option<Action> {
    let at = r.access.readers.get(r.sel).cloned();
    match k.code {
        KeyCode::Up => r.sel = r.sel.saturating_sub(1),
        KeyCode::Down => r.sel = (r.sel + 1).min(r.access.readers.len().saturating_sub(1)),
        KeyCode::Char('a') => r.step = Step::Account(String::new()),
        KeyCode::Char('x') => r.step = at.map_or(Step::Rest, |x| Step::Remove(x.account)),
        KeyCode::Char('p') => {
            let x = at?;
            let folders = r.access.folders.clone();
            return sudo(r, Op::ReadersAdd { account: x.account, people: !x.people, folders });
        }
        KeyCode::Char('s') => {
            let folders = r.access.folders.clone();
            return sudo(r, Op::ReadersSetup(folders));
        }
        _ => {}
    }
    None
}

fn account_key(r: &mut Readers, mut text: String, k: KeyEvent) -> Option<Action> {
    match k.code {
        KeyCode::Esc => {}
        KeyCode::Enter if crate::readers::valid_account(&text) => r.step = Step::People(text),
        KeyCode::Enter => {
            r.error = Some("an account's name: small letters, digits, - and _".into());
            r.step = Step::Account(text);
        }
        KeyCode::Backspace => {
            text.pop();
            r.step = Step::Account(text);
        }
        KeyCode::Char(c) if !c.is_control() => {
            text.push(c);
            r.step = Step::Account(text);
        }
        _ => r.step = Step::Account(text),
    }
    None
}

fn people_key(r: &mut Readers, account: String, k: KeyEvent) -> Option<Action> {
    let people = match k.code {
        KeyCode::Char('y') => true,
        KeyCode::Char('n') => false,
        KeyCode::Esc => return None,
        _ => {
            r.step = Step::People(account);
            return None;
        }
    };
    let folders = r.access.folders.clone();
    sudo(r, Op::ReadersAdd { account, people, folders })
}

/// The password first, unless Magvault runs as root.
fn sudo(r: &mut Readers, op: Op) -> Option<Action> {
    if crate::fieldset::is_root() {
        return Some(Action::Readers(ReadAct::Helper(op, None)));
    }
    r.step = Step::Password(op, Pw(String::new()));
    None
}

/// The loop's side: read who has access, or run the helper and then read.
pub fn perform(cfg: &Config, app: &mut App, act: ReadAct) {
    let sel = if let Some(Popup::Readers(r)) = &app.popup { r.sel } else { 0 };
    if let ReadAct::Helper(op, pw) = act {
        let pw = pw.map(|mut p| crate::fieldset::Secret(std::mem::take(&mut p.0)));
        match crate::zmag::helper::run_logged(cfg, &op, &app.user, pw) {
            Ok(ran) => {
                app.status = Some(Note::good(ran.said));
            }
            Err(f) => {
                app.status =
                    Some(Note::warn(format!("{} did not run: the reason is in the notice and the log", op.what())));
                app.popup = Some(Popup::Failed(format!("{} did not run", op.what()), vec![f.msg]));
                return;
            }
        }
    }
    let access = crate::readers::access(cfg);
    let sel = sel.min(access.readers.len().saturating_sub(1));
    app.popup = Some(Popup::Readers(Readers { access, sel, ..Readers::default() }));
}

/// The popup's lines.
pub(in crate::tui::server) fn panel(r: &Readers) -> super::view::Panel {
    let mut l = vec![
        Line::raw(""),
        Line::raw("  Programs on this server that read mags, proxies, exports and the catalogue."),
        Line::raw("  They change nothing, and never see the database, the uploads or the logs."),
        Line::raw(""),
    ];
    for (i, x) in r.access.readers.iter().enumerate() {
        let what = if x.people { crate::readers::WITH_PEOPLE } else { crate::readers::GENERAL };
        l.push(Line::raw(format!("  {}{:<24}{what}", sel(i == r.sel), x.account)));
    }
    if r.access.readers.is_empty() {
        l.push(Line::styled("  none yet: a adds one", dim()));
    }
    l.push(Line::raw(""));
    l.extend(crate::readers::problems(&r.access).into_iter().map(|p| Line::styled(format!("  {p}"), warn())));
    if let Some(s) = &r.access.share {
        l.push(Line::styled(format!("  Give the program this file: {}", s.display()), dim()));
    }
    l.push(Line::raw(""));
    l.extend(step_lines(&r.step));
    if let Some(e) = &r.error {
        l.push(Line::styled(format!("  {e}"), warn()));
    }
    ("Apps with read access".into(), l, 90)
}

fn step_lines(step: &Step) -> Vec<Line<'static>> {
    let keys = |t: &'static str| Line::styled(t, dim());
    match step {
        Step::Rest => {
            vec![keys("  ↑↓ · a add · p names of people yes/no · x remove (asks) · s set the access again · Esc")]
        }
        Step::Account(text) => vec![
            Line::raw(format!("  The program's account on this server: {text}▏")),
            keys("  Enter next · Esc cancel"),
        ],
        Step::People(account) => vec![
            Line::raw(format!("  May {account} also read the names of people?")),
            keys("  y with the names · n without them · Esc cancel"),
        ],
        Step::Remove(account) => vec![
            Line::styled(format!("  Take read access from {account}?"), warn()),
            keys("  y take it · n / Esc keep it"),
        ],
        Step::Password(op, text) => vec![
            Line::raw(format!("  {} needs your sudo password.", op.what())),
            Line::raw(format!("  Password  {}▏", "•".repeat(text.0.chars().count()))),
            keys("  Enter run · Esc cancel (nothing is run) · the password goes to sudo only"),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, ch, key, press, screen};
    use super::*;
    use crate::readers::Reader;

    fn open() -> App {
        let mut a = admin();
        a.screen = Screen::Settings;
        assert_eq!(press(&mut a, &[ch('a')]), [Action::Readers(ReadAct::Load)]);
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!("{:?}", a.popup) };
        let who = |n: &str, people| Reader { account: n.into(), people };
        r.access.readers = vec![who("mvlibrary", true), who("speciesnet", false)];
        r.access.folders = vec!["/m".into()];
        a
    }

    fn step(a: &App) -> &Step {
        let Some(Popup::Readers(r)) = &a.popup else { panic!("{:?}", a.popup) };
        &r.step
    }

    /// The helper action a key led to: run at once as root, else waiting for the password.
    fn op(a: &App, acts: &[Action]) -> Op {
        match (acts, step(a)) {
            ([Action::Readers(ReadAct::Helper(op, None))], _) | ([], Step::Password(op, _)) => op.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_account_is_added_after_the_question_about_names() {
        let mut a = open();
        press(&mut a, &[ch('a'), ch('A'), key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("small letters, digits"));
        press(&mut a, &[key(KeyCode::Backspace), ch('x'), ch('1'), key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("May x1 also read the names of people?"));
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty(), "Enter answers neither way");
        let acts = press(&mut a, &[ch('n')]);
        assert_eq!(op(&a, &acts), Op::ReadersAdd { account: "x1".into(), people: false, folders: vec!["/m".into()] });
    }

    #[test]
    fn the_names_are_given_or_taken_and_removing_asks_first() {
        let mut a = open();
        let s = screen(&a, 120, 36);
        assert!(s.contains("▶ mvlibrary") && s.contains("speciesnet") && s.contains("s set the access again"), "{s}");
        let acts = press(&mut a, &[ch('p')]);
        assert!(matches!(op(&a, &acts), Op::ReadersAdd { people: false, .. }), "it had them");
        let mut a = open();
        press(&mut a, &[key(KeyCode::Down), ch('x')]);
        assert!(screen(&a, 120, 36).contains("Take read access from speciesnet?"));
        assert!(press(&mut a, &[ch('n')]).is_empty());
        assert!(screen(&a, 120, 36).contains("speciesnet keeps its access; nothing was run"));
        let acts = press(&mut a, &[ch('x'), ch('y')]);
        assert_eq!(op(&a, &acts), Op::ReadersRemove("speciesnet".into()));
    }

    #[test]
    fn the_password_is_dots_and_esc_runs_nothing() {
        let mut a = open();
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!() };
        r.step = Step::Password(Op::ReadersSetup(Vec::new()), Pw(String::new()));
        press(&mut a, &[ch('p'), ch('w')]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Password  ••▏") && !s.contains("pw▏"), "{s}");
        let mut b = open();
        let Some(Popup::Readers(r)) = &mut b.popup else { panic!() };
        r.step = Step::Password(Op::ReadersSetup(Vec::new()), Pw("pw".into()));
        assert!(press(&mut b, &[key(KeyCode::Esc)]).is_empty());
        assert!(screen(&b, 120, 36).contains("cancelled; nothing was run"));
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(acts, [Action::Readers(ReadAct::Helper(Op::ReadersSetup(Vec::new()), Some(Pw("pw".into()))))]);
    }
}
