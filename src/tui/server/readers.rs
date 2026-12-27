//! Settings → Apps with read access (PLAN.md D36): the accounts of other programs that may
//! read the archive. A popup over Settings, opened with `a`: `a` adds an account and asks
//! whether it may see the names of people, `m` sets up the account of the reader keys
//! (programs on other machines), `p` changes the names, `c` whether it may ask for cold
//! mags, `x` takes the access away (asks),
//! `s` sets the access on the archive again. Each is a root helper action with the sudo
//! password, as `magvault readers`.

use super::zmag::{Pw, PwKey};
use super::*;
use crate::config::Config;
use crate::readers::Access;
use crate::tui::nav;
use crate::tui::question::{self, answer, Answer};
use crate::tui::widgets::{bold, dim, good, needs_look_rows, sel, wrap_line, Note};
use crate::zmag::helper::{Give, May, Op};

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
    /// F1.
    Help,
}

/// F1 in the popup.
const HELP: &[&str] = &[
    "A program that reads the archive runs as an account of its own on this server. Read access lets it read \
     mags, proxies, exports and the catalogue, and nothing else; it can change nothing.",
    "a gives an account read access; p lets it read the names of people too, or no more.",
    "c lets it ask for a cold mag: it gets a folder in the inbox for its requests and one for the answers. \
     The Zmag manager (u) and the Dashboard then say which zmags to dock (any one of them). c again takes the right away.",
    "x takes everything away: what it reads, the names and the right to ask. What it asked for already stays asked, \
     and adding it again does not give the right back.",
    "m lets reader keys in: programs on other machines, which copy with a key from the Key module. All of them log \
     in as magvaultreader; what each may do is set on its key.",
    "s sets the access on the whole archive again, and the folders of the programs that may ask.",
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Readers {
    pub access: Access,
    pub sel: usize,
    pub step: Step,
    pub error: Option<String>,
    /// What the last action did, in the helper's words.
    pub done: Option<String>,
}

/// The loop's work for the popup.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadAct {
    Load,
    /// May this account be a reader? Asked before the question about names.
    Account(String),
    /// Would the helper refuse it? Asked before the password.
    Check(Op),
    Helper(Op, Option<Pw>),
}

impl App {
    /// `a` in Settings.
    pub(in crate::tui::server) fn open_readers(&mut self) -> Option<Action> {
        self.popup = Some(Popup::Readers(Readers::default()));
        Some(Action::Readers(ReadAct::Load))
    }

    pub(in crate::tui::server) fn readers_key(&mut self, mut r: Readers, k: KeyEvent) -> Option<Action> {
        (r.error, r.done) = (None, None);
        let act = match std::mem::take(&mut r.step) {
            Step::Rest => match k.code {
                KeyCode::Esc => return None,
                _ => rest_key(&mut r, k),
            },
            Step::Account(text) => account_key(&mut r, text, k),
            Step::People(account) => people_key(&mut r, account, k),
            Step::Remove(account) if answer(k) == Answer::Yes => check(r.access.remove(account)),
            Step::Remove(account) if answer(k) == Answer::NotYet => {
                r.step = Step::Remove(account);
                None
            }
            Step::Remove(account) => {
                r.error = Some(format!("{account} keeps its access; nothing was run"));
                None
            }
            Step::Password(op, text) => self.readers_password(&mut r, op, text, k),
            Step::Help => None,
        };
        self.popup = Some(Popup::Readers(r));
        act
    }

    fn readers_password(&mut self, r: &mut Readers, op: Op, mut text: Pw, k: KeyEvent) -> Option<Action> {
        match text.key(k) {
            PwKey::Cancel => r.error = Some("cancelled; nothing was run".into()),
            PwKey::Run => {
                self.status = Some(Note::good(format!("{}: running …", op.what())));
                return Some(Action::Readers(ReadAct::Helper(op, Some(text))));
            }
            PwKey::On => r.step = Step::Password(op, text),
        }
        None
    }
}

fn rest_key(r: &mut Readers, k: KeyEvent) -> Option<Action> {
    let at = r.access.readers.get(r.sel).cloned();
    match k.code {
        c if nav::moves(c) => r.sel = nav::step(c, r.sel, r.access.readers.len()),
        KeyCode::Char('a') => r.step = Step::Account(String::new()),
        // The helper makes this one: nothing to look up first.
        KeyCode::Char('m') => r.step = Step::People(crate::readers::READER_USER.into()),
        KeyCode::Char('x') => r.step = at.map_or(Step::Rest, |x| Step::Remove(x.account)),
        KeyCode::Char('p') => {
            let x = at?;
            return check(r.access.give(x.account, if x.people { Give::General } else { Give::WithPeople }));
        }
        KeyCode::Char('c') => {
            let x = at?;
            return check(r.access.pulls(x.account, if x.pulls { May::No } else { May::Yes }));
        }
        KeyCode::Char('s') => {
            return check(Op::ReadersSetup(r.access.folders.clone()));
        }
        _ => {}
    }
    None
}

fn account_key(r: &mut Readers, mut text: String, k: KeyEvent) -> Option<Action> {
    match k.code {
        KeyCode::Esc => {}
        KeyCode::Enter if crate::readers::valid_account(&text) => {
            return Some(Action::Readers(ReadAct::Account(text)));
        }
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
    let give = match k.code {
        KeyCode::Char('y') => Give::WithPeople,
        KeyCode::Char('n') => Give::General,
        KeyCode::Esc => return None,
        _ => {
            r.step = Step::People(account);
            return None;
        }
    };
    check(r.access.give(account, give))
}

fn check(op: Op) -> Option<Action> {
    Some(Action::Readers(ReadAct::Check(op)))
}

/// Read who has access again, while the popup is open and nothing is being typed or asked:
/// another screen, or the command line, may have changed it.
pub fn follow(cfg: &Config, app: &mut App) {
    if matches!(&app.popup, Some(Popup::Readers(r)) if r.step == Step::Rest) {
        perform(cfg, app, ReadAct::Load);
    }
}

/// The loop's side: read who has access; look whether an action would be refused, then ask
/// the password (unless Magvault runs as root); or run the helper and then read.
pub fn perform(cfg: &Config, app: &mut App, act: ReadAct) {
    let mut r = if let Some(Popup::Readers(r)) = &app.popup { r.clone() } else { Readers::default() };
    let act = match act {
        ReadAct::Account(account) => {
            match crate::readers::account_refused(&account) {
                Some(why) => r.error = Some(format!("{why}; nothing was run")),
                None => r.step = Step::People(account),
            }
            app.popup = Some(Popup::Readers(r));
            return;
        }
        ReadAct::Check(op) => match crate::readers::refused(&op) {
            Some(why) => {
                r.error = Some(format!("{why}; nothing was run"));
                app.popup = Some(Popup::Readers(r));
                return;
            }
            None if crate::fieldset::is_root() => ReadAct::Helper(op, None),
            None => {
                r.step = Step::Password(op, Pw(String::new()));
                app.popup = Some(Popup::Readers(r));
                return;
            }
        },
        other => other,
    };
    if let ReadAct::Helper(op, pw) = act {
        let pw = pw.map(|mut p| crate::fieldset::Secret(std::mem::take(&mut p.0)));
        match crate::zmag::helper::run_logged(cfg, &op, &app.user, pw) {
            Ok(ran) => {
                app.status = Some(Note::good(format!("{}: done", op.what())));
                r.done = Some(ran.said);
            }
            Err(f) => {
                app.status =
                    Some(Note::warn(format!("{} did not run: the reason is in the notice and the log", op.what())));
                app.popup = Some(Popup::Failed(format!("{} did not run", op.what()), vec![f.msg]));
                return;
            }
        }
    }
    let shut = std::mem::take(&mut r.access.shut);
    r.take(crate::readers::access(cfg));
    if let (Some(done), Some(opened)) = (&mut r.done, opened(&shut, &r.access.shut)) {
        done.push_str(&opened);
    }
    app.popup = Some(Popup::Readers(r));
}

/// The programs whose folder in the inbox was closed to serve and is open again, as a sentence
/// more for the popup.
fn opened(before: &[String], now: &[String]) -> Option<String> {
    let open: Vec<&str> = before.iter().filter(|n| !now.contains(n)).map(String::as_str).collect();
    (!open.is_empty()).then(|| format!("; serve can read the requests of {} again", open.join(", ")))
}

impl Readers {
    /// The list as read now; the selection stays on its account.
    fn take(&mut self, access: Access) {
        let at = self.access.readers.get(self.sel).map(|x| x.account.clone());
        let same = access.readers.iter().position(|x| Some(&x.account) == at.as_ref());
        self.sel = same.unwrap_or(self.sel).min(access.readers.len().saturating_sub(1));
        self.access = access;
    }
}

/// The popup's width.
const WIDTH: u16 = 90;

/// The popup's lines.
pub(in crate::tui::server) fn panel(r: &Readers) -> super::view::Panel {
    let wrapped = |text: &str, style| wrap_line(&Line::styled(format!("  {text}"), style), WIDTH as usize - 4);
    if r.step == Step::Help {
        let mut l = vec![Line::raw("")];
        for t in HELP {
            l.extend(wrapped(t, ratatui::style::Style::default()));
            l.push(Line::raw(""));
        }
        l.push(crate::tui::widgets::closes());
        return ("Help · Apps with read access".into(), l, WIDTH);
    }
    let mut l = vec![
        Line::raw(""),
        Line::raw("  Programs on this server that read mags, proxies, exports and the catalogue."),
        Line::raw("  They change nothing, and never see the database, the uploads or the logs."),
        Line::raw(""),
    ];
    for (i, x) in r.access.readers.iter().enumerate() {
        let what = if x.people { crate::readers::WITH_PEOPLE } else { crate::readers::GENERAL };
        l.push(Line::raw(format!("  {}{:<24}{what}", sel(i == r.sel), x.account)));
        if x.pulls {
            l.push(Line::raw(format!("  {:<26}{}", "", crate::readers::PULLS.trim_start_matches(" · "))));
        }
    }
    if r.access.readers.is_empty() {
        l.push(Line::styled("  none yet: a adds one", dim()));
    }
    l.push(Line::raw(""));
    l.extend(
        crate::readers::problems(&r.access, "press s to mend it")
            .iter()
            .flat_map(|p| needs_look_rows(format!("  {p}"), usize::from(WIDTH) - 4)),
    );
    let file = match r.access.readers.get(r.sel) {
        Some(x) if x.account == crate::readers::READER_USER => {
            l.push(Line::styled("  Its programs copy catalogue/share.txt with their reader keys (Key module)", dim()));
            None
        }
        Some(x) => r.access.share_of(x).map(|s| (format!("Give {} this file", x.account), s)),
        None => r.access.share.as_ref().map(|s| ("Give the program this file".to_string(), s)),
    };
    if let Some((what, s)) = file {
        l.push(Line::styled(format!("  {what}: {}", s.display()), dim()));
    }
    l.push(Line::raw(""));
    // The helper's sentences, one a row; a long one goes on in the next, clear of the border.
    l.extend(r.done.iter().flat_map(|d| d.split("; ")).flat_map(|d| wrapped(d, good())));
    l.extend(r.error.iter().flat_map(|e| needs_look_rows(format!("  {e}"), usize::from(WIDTH) - 4)));
    if r.done.is_some() || r.error.is_some() {
        l.push(Line::raw(""));
    }
    l.extend(step_lines(r));
    ("Apps with read access".into(), l, WIDTH)
}

fn step_lines(r: &Readers) -> Vec<Line<'static>> {
    let keys = |t: &'static str| Line::styled(t, dim());
    match &r.step {
        Step::Rest => {
            vec![
                keys("  a add a program · x remove it (asks) · p names of people yes / no"),
                keys("  c may it ask for cold mags yes / no · s set the access again"),
                keys("  m let reader keys in (programs on other machines)"),
                keys("  ↑↓ select · F1 · Esc close"),
            ]
        }
        Step::Account(text) => vec![
            Line::raw(format!("  The program's account on this server: {text}▏")),
            keys("  Enter next · Esc cancel"),
        ],
        Step::People(account) if account == crate::readers::READER_USER => vec![
            Line::raw(if r.access.readers.iter().any(|x| x.account == *account) {
                format!("  {account} is set up already; an answer here sets it up again.")
            } else if r.access.keys_account {
                format!("  All reader keys log in as {account}, which exists and gets its access back.")
            } else {
                format!("  All reader keys log in as {account}, which is made now.")
            }),
            Line::raw("  May reader keys be given the names of people?"),
            Line::raw("  Each key still needs its own yes: catalogue-people, in the Key module."),
            keys("  y they may · n they may not · Esc cancel"),
        ],
        Step::People(account) => vec![
            Line::raw(format!("  May {account} also read the names of people?")),
            keys("  y with the names · n without them · Esc cancel"),
        ],
        Step::Remove(account) => vec![
            Line::styled(format!("  Take read access from {account}?"), bold()),
            Line::raw(format!("  {}", crate::readers::also_ends(&r.access, account).unwrap_or_default())),
            question::keys("take it away", "keep it"),
        ],
        Step::Password(op, text) => super::zmag::password_lines(op, text),
        // The help has the whole popup.
        Step::Help => Vec::new(),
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
        let who = |n: &str, people| Reader { account: n.into(), people, pulls: people };
        r.access.readers = vec![who("mvlibrary", true), who("speciesnet", false)];
        r.access.folders = vec!["/m".into()];
        a
    }

    fn step(a: &App) -> &Step {
        let Some(Popup::Readers(r)) = &a.popup else { panic!("{:?}", a.popup) };
        &r.step
    }

    /// The helper action a key led to; it is looked at before the password is asked.
    fn op(acts: &[Action]) -> Op {
        match acts {
            [Action::Readers(ReadAct::Check(op))] => op.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_account_is_added_after_the_question_about_names() {
        let mut a = open();
        press(&mut a, &[ch('a'), ch('A'), key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("small letters, digits"));
        press(&mut a, &[key(KeyCode::Backspace), ch('x'), ch('1')]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(acts, [Action::Readers(ReadAct::Account("x1".into()))], "looked at before the names question");
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!() };
        r.step = Step::People("x1".into());
        assert!(screen(&a, 120, 36).contains("May x1 also read the names of people?"));
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty(), "Enter answers neither way");
        let acts = press(&mut a, &[ch('n')]);
        let want = Op::ReadersAdd { account: "x1".into(), give: Give::General, folders: vec!["/m".into()] };
        assert_eq!(op(&acts), want);
    }

    #[test]
    fn the_names_are_given_or_taken_and_removing_asks_first() {
        let mut a = open();
        let s = screen(&a, 120, 36);
        assert!(s.contains("▶ mvlibrary") && s.contains("speciesnet") && s.contains("s set the access again"), "{s}");
        let acts = press(&mut a, &[ch('p')]);
        assert_eq!(op(&acts).what(), "Take the names of people from mvlibrary", "it had them");
        let acts = press(&mut a, &[key(KeyCode::Down), ch('p')]);
        assert_eq!(op(&acts).what(), "Let speciesnet read the names of people");
        let mut a = open();
        press(&mut a, &[key(KeyCode::Down), ch('x')]);
        assert!(screen(&a, 120, 36).contains("Take read access from speciesnet?"));
        assert!(press(&mut a, &[ch('n'), key(KeyCode::Esc)]).is_empty());
        assert!(screen(&a, 120, 36).contains("speciesnet keeps its access; nothing was run"));
        let acts = press(&mut a, &[ch('x'), key(KeyCode::Enter)]);
        assert_eq!(op(&acts), Op::ReadersRemove { account: "speciesnet".into(), event_folder: "/m".into() });
    }

    #[test]
    fn f1_explains_the_keys_and_goes_back_to_the_list() {
        let mut a = open();
        press(&mut a, &[key(KeyCode::F(1))]);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in ["Help · Apps with read access", "c lets it ask for a cold mag", "any key closes"] {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
        }
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(*step(&a), Step::Rest);
        press(&mut a, &[ch('x')]);
        assert!(screen(&a, 120, 36).contains("its right to ask for cold mags goes too; what it asked for stays asked"));
    }

    #[test]
    fn the_right_to_ask_for_cold_mags_is_shown_and_changed() {
        let mut a = open();
        let s = screen(&a, 120, 36);
        assert_eq!(s.matches("may ask for cold mags").count(), 1, "mvlibrary alone\n{s}");
        assert!(s.contains("c may it ask for cold mags yes / no"), "{s}");
        let acts = press(&mut a, &[ch('c')]);
        assert_eq!(op(&acts).what(), "Take the right to ask for cold mags from mvlibrary");
        let acts = press(&mut a, &[key(KeyCode::Down), ch('c')]);
        assert_eq!(op(&acts).what(), "Let speciesnet ask for cold mags");
    }

    #[test]
    fn the_reader_keys_account_is_set_up_with_m() {
        let mut a = open();
        press(&mut a, &[ch('m')]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("All reader keys log in as magvaultreader") && s.contains("catalogue-people"), "{s}");
        let acts = press(&mut a, &[ch('n')]);
        assert_eq!(op(&acts).what(), "Give magvaultreader read access");
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!() };
        r.access.key_labels = vec!["cuda".into(), "lib".into()];
        r.step = Step::Remove("magvaultreader".into());
        assert!(screen(&a, 120, 36).contains("cannot log in after that: cuda, lib"));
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

    #[test]
    fn a_refusal_comes_before_the_password_and_the_result_is_whole() {
        let srv = crate::testkit::server("tui-readers");
        let mut a = open();
        let root = Op::ReadersAdd { account: "root".into(), give: Give::General, folders: Vec::new() };
        perform(&srv.cfg, &mut a, ReadAct::Check(root));
        assert_eq!(step(&a), &Step::Rest);
        perform(&srv.cfg, &mut a, ReadAct::Account("root".into()));
        assert_eq!(step(&a), &Step::Rest, "no question about names");
        assert!(screen(&a, 120, 36).contains("root can write everything of Magvault's"));
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!() };
        let end = "speciesnet may read the mags, the proxies, the exports and the catalogue, from its next start";
        r.done = Some(format!("folders and files of the archive looked at: 1019; ACL entries set: 1489; {end}"));
        let s = screen(&a, 120, 36);
        assert!(s.contains("ACL entries set: 1489") && s.contains("  next start "), "{s}");
    }

    #[test]
    fn a_mended_inbox_is_said() {
        let names = |n: &[&str]| n.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let said = opened(&names(&["cuda", "lib"]), &names(&["lib"]));
        assert_eq!(said.as_deref(), Some("; serve can read the requests of cuda again"));
        assert_eq!(opened(&names(&["lib"]), &names(&["lib"])), None, "still closed");
        assert_eq!(opened(&[], &[]), None);
    }

    #[test]
    fn the_list_follows_and_each_program_has_its_own_file() {
        let mut a = open();
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!() };
        r.access.share = Some("/ef/readers/share.txt".into());
        r.access.share_people = Some("/ef/library/share.txt".into());
        assert!(screen(&a, 120, 36).contains("Give mvlibrary this file: /ef/library/share.txt"));
        press(&mut a, &[key(KeyCode::Down)]);
        assert!(screen(&a, 120, 36).contains("Give speciesnet this file: /ef/readers/share.txt"));
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!() };
        let mut now = r.access.clone();
        now.readers.insert(0, Reader { account: "another".into(), people: false, pulls: false });
        r.take(now);
        assert_eq!(r.sel, 2, "still speciesnet");
        r.take(Access::default());
        assert_eq!(r.sel, 0);
    }
}
