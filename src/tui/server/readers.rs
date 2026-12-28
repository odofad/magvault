//! The programs on this server that may read the archive (PLAN.md D36): each an account that
//! is there already. A popup over the Access screen (`super::access`), which lists them: a new
//! one is typed, and asked about the names of people; of one that is there, `p` changes the
//! names, `c` whether it may ask for cold mags, `x` takes the access away (asks). `s` on the
//! Access screen sets right what is wrong with the access ([`crate::readers::cure`]). Each is a
//! root helper action with the password, as `magvault readers`.

use super::*;
use crate::config::Config;
use crate::readers::{Access, Reader};
use crate::tui::password::{self, Pw, PwKey};
use crate::tui::question::{self, answer, Answer};
use crate::tui::widgets::{bold, dim, good, key_words, needs_look_rows, wrap_line, Note};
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
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Readers {
    pub access: Access,
    /// The program it is about; `None`: a new one, or the access of all of them.
    pub of: Option<String>,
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
    /// The program `of`, or a new one.
    pub(in crate::tui::server) fn open_reader(&mut self, of: Option<String>, step: Step) -> Option<Action> {
        let access = self.clientkeys.readers.clone();
        self.popup = Some(Popup::Readers(Readers { access, of, step, ..Readers::default() }));
        None
    }

    /// What is wrong with the access is set right.
    pub(in crate::tui::server) fn cure_readers(&mut self) -> Option<Action> {
        let op = crate::readers::cure(&self.clientkeys.readers)?;
        self.open_reader(None, Step::Rest);
        check(op)
    }

    pub(in crate::tui::server) fn readers_key(&mut self, mut r: Readers, k: KeyEvent) -> Option<Action> {
        (r.error, r.done) = (None, None);
        let act = match std::mem::take(&mut r.step) {
            Step::Rest => match k.code {
                KeyCode::Esc | KeyCode::Enter => return Some(Action::Access(super::access::AccessAct::Load)),
                _ => rest_key(&mut r, k),
            },
            // Nothing was made yet.
            Step::Account(_) if k.code == KeyCode::Esc => return None,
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
    let x = r.reader()?.clone();
    match k.code {
        KeyCode::Char('x') => r.step = Step::Remove(x.account),
        KeyCode::Char('p') => {
            return check(r.access.give(x.account, if x.people { Give::General } else { Give::WithPeople }));
        }
        KeyCode::Char('c') => {
            return check(r.access.pulls(x.account, if x.pulls { May::No } else { May::Yes }));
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
                None => (r.of, r.step) = (Some(account.clone()), Step::People(account)),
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
            None if !crate::bridge::errand::needs_password() => ReadAct::Helper(op, None),
            None => {
                r.step = Step::Password(op, Pw(String::new()));
                app.popup = Some(Popup::Readers(r));
                return;
            }
        },
        other => other,
    };
    if let ReadAct::Helper(op, pw) = act {
        let pw = pw.map(Pw::secret);
        match crate::zmag::helper::run_logged(cfg, &op, &app.user, pw) {
            Ok(ran) => {
                app.status = Some(Note::good(format!("{}: done", op.what())));
                r.done = Some(ran.said);
            }
            Err(f) => {
                app.status = Some(Note::warn(format!("{} did not run: the reason is on the screen", op.what())));
                app.popup = Some(Popup::Failed(format!("{} did not run", op.what()), vec![f.msg]));
                return;
            }
        }
    }
    let shut = std::mem::take(&mut r.access.shut);
    r.access = crate::readers::access(cfg);
    app.clientkeys.readers = r.access.clone();
    if let (Some(done), Some(opened)) = (&mut r.done, opened(&shut, &r.access.shut)) {
        done.push_str(&opened);
    }
    app.popup = Some(Popup::Readers(r));
}

/// The programs whose folder in the inbox was closed to serve and is open again, as a sentence
/// more for the popup.
fn opened(before: &[String], now: &[String]) -> Option<String> {
    let open: Vec<&str> = before.iter().filter(|n| !now.contains(n)).map(String::as_str).collect();
    (!open.is_empty()).then(|| format!("; what {} asks for can be read again", open.join(", ")))
}

impl Readers {
    /// The program it is about, when it has access.
    fn reader(&self) -> Option<&Reader> {
        self.access.readers.iter().find(|x| Some(&x.account) == self.of.as_ref())
    }
}

/// The popup's width.
const WIDTH: u16 = 90;

/// The popup's lines.
pub(in crate::tui::server) fn panel(r: &Readers) -> super::view::Panel {
    let wrapped = |text: &str, style| wrap_line(&Line::styled(format!("  {text}"), style), usize::from(WIDTH) - 4);
    let mut l = vec![Line::raw("")];
    if let (Some(x), Step::Rest) = (r.reader(), &r.step) {
        l.extend(about(x));
        if let Some(s) = r.access.share_of(x) {
            l.push(Line::raw(""));
            l.extend(wrapped(&format!("Give it this file, which says where everything is: {}", s.display()), dim()));
        }
        l.push(Line::raw(""));
    }
    // The helper's sentences, one a row; a long one goes on in the next, clear of the border.
    l.extend(r.done.iter().flat_map(|d| d.split("; ")).flat_map(|d| wrapped(d, good())));
    l.extend(r.error.iter().flat_map(|e| needs_look_rows(format!("  {e}"), usize::from(WIDTH) - 4)));
    if r.done.is_some() || r.error.is_some() {
        l.push(Line::raw(""));
    }
    l.extend(step_lines(r));
    (r.of.clone().unwrap_or_else(|| "Programs that read".into()), l, WIDTH)
}

/// What a program on this server may do; the Access screen shows it, too.
pub(in crate::tui::server) fn about(x: &Reader) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("  It may read mags, proxies, exports and the catalogue, and changes nothing.")];
    if x.people {
        l.push(Line::raw("  It may read the names of people."));
    }
    if x.pulls {
        l.push(Line::raw("  It may ask for cold mags."));
    }
    l
}

fn step_lines(r: &Readers) -> Vec<Line<'static>> {
    let yes_no = |on: bool, take: &str, give: &str| if on { take.to_string() } else { give.to_string() };
    match &r.step {
        Step::Rest => match r.reader() {
            Some(x) => vec![
                key_words(&format!(
                    "  p  {}",
                    yes_no(x.people, "no more names of people", "let it read the names of people")
                )),
                key_words(&format!(
                    "  c  {}",
                    yes_no(x.pulls, "no more asking for cold mags", "let it ask for cold mags")
                )),
                key_words("  x  take its access away (asks)"),
                Line::raw(""),
                crate::tui::widgets::closes(),
            ],
            None => vec![crate::tui::widgets::closes()],
        },
        Step::Account(text) => vec![
            Line::raw("  A program on this server runs as an account of its own. It must be there already."),
            Line::raw(""),
            Line::raw(format!("  Its account  {text}▏")),
            Line::raw(""),
            key_words("  Enter next · Esc cancel"),
        ],
        Step::People(account) => vec![
            Line::raw(format!("  May {account} also read the names of people?")),
            key_words("  y with the names · n without them · Esc cancel"),
        ],
        Step::Remove(account) => vec![
            Line::styled(format!("  Take read access from {account}?"), bold()),
            Line::raw(format!("  {}", crate::readers::also_ends(&r.access, account).unwrap_or_default())),
            question::keys("take it away", "keep it"),
        ],
        Step::Password(op, text) => password::lines(&op.what(), text),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, ch, key, press, screen};
    use super::*;

    fn open(of: &str) -> App {
        let mut a = admin();
        a.screen = Screen::Access;
        let who = |n: &str, people| Reader { account: n.into(), people, pulls: people };
        a.clientkeys.readers.readers = vec![who("mvlibrary", true), who("speciesnet", false)];
        a.clientkeys.readers.folders = vec!["/m".into()];
        a.open_reader(Some(of.into()), Step::Rest);
        a
    }

    fn popup(a: &mut App) -> &mut Readers {
        let Some(Popup::Readers(r)) = &mut a.popup else { panic!("no popup") };
        r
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
        let mut a = open("x");
        a.open_reader(None, Step::Account(String::new()));
        press(&mut a, &[ch('A'), key(KeyCode::Enter)]);
        assert!(screen(&a, 120, 36).contains("small letters, digits"));
        press(&mut a, &[key(KeyCode::Backspace), ch('x'), ch('1')]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(acts, [Action::Readers(ReadAct::Account("x1".into()))], "looked at before the names question");
        popup(&mut a).step = Step::People("x1".into());
        assert!(screen(&a, 120, 36).contains("May x1 also read the names of people?"));
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty(), "Enter answers neither way");
        let acts = press(&mut a, &[ch('n')]);
        let want = Op::ReadersAdd { account: "x1".into(), give: Give::General, folders: vec!["/m".into()] };
        assert_eq!(op(&acts), want);
    }

    #[test]
    fn each_right_is_given_or_taken_and_removing_asks_first() {
        let mut a = open("mvlibrary");
        let s = screen(&a, 120, 36);
        assert!(s.contains("p no more names of people") && s.contains("It may ask for cold mags."), "{s}");
        assert_eq!(op(&press(&mut a, &[ch('p')])).what(), "Take the names of people from mvlibrary");
        assert_eq!(op(&press(&mut a, &[ch('c')])).what(), "Take the right to ask for cold mags from mvlibrary");
        let mut a = open("speciesnet");
        assert_eq!(op(&press(&mut a, &[ch('p')])).what(), "Let speciesnet read the names of people");
        assert_eq!(op(&press(&mut a, &[ch('c')])).what(), "Let speciesnet ask for cold mags");
        press(&mut a, &[ch('x')]);
        assert!(screen(&a, 120, 36).contains("Take read access from speciesnet?"));
        assert!(press(&mut a, &[ch('n'), key(KeyCode::Esc)]).is_empty());
        assert!(screen(&a, 120, 36).contains("speciesnet keeps its access; nothing was run"));
        let acts = press(&mut a, &[ch('x'), key(KeyCode::Enter)]);
        assert_eq!(op(&acts), Op::ReadersRemove { account: "speciesnet".into(), event_folder: "/m".into() });
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.popup.is_none(), "back on the Access screen");
    }

    #[test]
    fn the_password_is_dots_and_esc_runs_nothing() {
        let setup = Op::ReadersSetup(Vec::new());
        let mut a = open("mvlibrary");
        popup(&mut a).step = Step::Password(setup.clone(), Pw(String::new()));
        press(&mut a, &[ch('p'), ch('w')]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Password  ••▏") && !s.contains("pw▏"), "{s}");
        let mut b = open("mvlibrary");
        popup(&mut b).step = Step::Password(setup.clone(), Pw("pw".into()));
        assert!(press(&mut b, &[key(KeyCode::Esc)]).is_empty());
        assert!(screen(&b, 120, 36).contains("cancelled; nothing was run"));
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(acts, [Action::Readers(ReadAct::Helper(setup, Some(Pw("pw".into()))))]);
    }

    #[test]
    fn a_refusal_comes_before_the_password_and_the_result_is_whole() {
        let srv = crate::testkit::server("tui-readers");
        let mut a = open("root");
        let root = Op::ReadersAdd { account: "root".into(), give: Give::General, folders: Vec::new() };
        perform(&srv.cfg, &mut a, ReadAct::Check(root));
        assert_eq!(popup(&mut a).step, Step::Rest);
        perform(&srv.cfg, &mut a, ReadAct::Account("root".into()));
        assert_eq!(popup(&mut a).step, Step::Rest, "no question about names");
        assert!(screen(&a, 120, 36).contains("root can write everything of Magvault's"));
        let end = "speciesnet may read the mags, the proxies, the exports and the catalogue, from its next start";
        popup(&mut a).done =
            Some(format!("folders and files of the archive looked at: 1019; ACL entries set: 1489; {end}"));
        let s = screen(&a, 120, 36);
        assert!(s.contains("ACL entries set: 1489") && s.contains("  next start "), "{s}");
        let _ = std::fs::remove_dir_all(&srv.root);
    }

    #[test]
    fn a_mended_inbox_is_said() {
        let names = |n: &[&str]| n.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let said = opened(&names(&["cuda", "lib"]), &names(&["lib"]));
        assert_eq!(said.as_deref(), Some("; what cuda asks for can be read again"));
        assert_eq!(opened(&names(&["lib"]), &names(&["lib"])), None, "still closed");
        assert_eq!(opened(&[], &[]), None);
    }

    #[test]
    fn each_program_has_its_own_file() {
        let mut a = open("mvlibrary");
        let r = popup(&mut a);
        r.access.share = Some("/ef/readers/share.txt".into());
        r.access.share_people = Some("/ef/library/share.txt".into());
        let mut b = r.clone();
        assert!(screen(&a, 120, 36).contains("/ef/library/share.txt"));
        b.of = Some("speciesnet".into());
        a.popup = Some(Popup::Readers(b));
        assert!(screen(&a, 120, 36).contains("/ef/readers/share.txt"));
    }
}
