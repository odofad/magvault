//! The screens that set a new server up (PLAN.md D17, D68; issue 34): what was found, the one
//! typed yes, the password, and the list that ticks. They run before there are settings, a
//! database or a server. The words and the order are the approved mockups'
//! (`docs/mockups/setup.md`).
//!
//! Files: this one (the state and the keys), `view` (the drawing), `run` (the terminal loop
//! and the thread that runs the steps).

mod run;
pub(super) mod view;

pub use run::run;

use crate::fieldset::Secret;
use crate::fieldset::MAY_NOT;
use crate::setup::moved::Moved;
use crate::setup::plan::{Before, Plan};
use crate::setup::steps::{State, Step, Stopped, Way};
use crate::setup::{Found, Runs};
use crate::shared::in_the_way::{Early, MAYBE_FOOTAGE};
use crate::shared::setup_rules::DRIVES_CHANGED;
use crate::tui::input::TextInput;
use crate::tui::nav;
use crate::tui::password::{Pw, PwKey};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Which panel is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Panel {
    /// Empty drives, and what would be made of them.
    New,
    TooFew,
    /// A setup that stopped half way.
    Begun,
    /// A Magvault that ran elsewhere is on the drives: first its pool's name alone, then,
    /// looked at with the password, what it holds.
    Moved,
    /// A Magvault of an older version.
    Older,
    /// A server without an administrator.
    Unled,
    /// Something is where the archive has to go: a line for each.
    InTheWay(Vec<String>),
    /// There is an archive of Magvault, without its settings.
    Archive(Vec<String>),
    /// Nothing to set up here, and why.
    Other(String),
    /// The list that ticks.
    Steps,
}

/// What the loop is to do.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Act {
    Look,
    /// A new Magvault on the empty drives, beside the ones that were found.
    Beside,
    /// Look into this, with this password (none as root).
    Looks(At, Option<Pw>),
    /// Run the steps from this one on, with this password (none as root).
    Run(Step, Option<Pw>),
    /// Leave; the steps that are done stay.
    Leave,
    /// Ready: the dashboard.
    Open,
}

/// What only root can look into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// The closed pool on the drives.
    Pool,
    /// What is where the archive goes.
    Places,
}

/// Is a panel's help open?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Help {
    Open,
    Shut,
}

struct App {
    panel: Panel,
    plan: Plan,
    way: Way,
    /// The closed pools with a server's name, and what the one that was looked into holds.
    pools: Vec<String>,
    moved: Option<Moved>,
    /// It is being looked into.
    looking: bool,
    sel: usize,
    /// The words typed before the drives are erased.
    typed: TextInput,
    /// What a key could not do, or why the password was refused.
    note: Option<String>,
    /// The password being typed.
    asking: Option<Pw>,
    /// It was right: asked once for all the steps, and for opening Magvault after them.
    known: Option<Secret>,
    steps: Vec<(Step, State)>,
    help: Help,
    /// Who will run a server that is there already, when that has to be settled.
    runs: Runs,
    /// Who sits here.
    user: String,
    by: By,
}

/// Who changes the computer: root itself, or a person whose password sudo takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Root,
    Password,
}

/// For the archive's account, where nobody can be named or it may change nothing itself.
const OWN_LOGIN: &str = "Open Magvault from your own login, so that you become its administrator.";

/// The most characters the typed yes takes.
const TYPED_MAX: usize = 40;

impl App {
    fn new(user: &str, by: By) -> App {
        App {
            panel: Panel::TooFew,
            plan: Plan::default(),
            way: Way::New,
            pools: Vec::new(),
            moved: None,
            looking: false,
            sel: 0,
            typed: TextInput::new("", TYPED_MAX),
            note: None,
            asking: None,
            known: None,
            steps: waiting(Way::New),
            help: Help::Shut,
            runs: Runs::You,
            user: user.to_string(),
            by,
        }
    }

    /// What was found on this computer.
    fn found(&mut self, found: crate::error::Result<Found>) {
        self.typed.set("");
        self.sel = 0;
        let (panel, drives) = match found {
            Ok(Found::Drives(d)) => (Panel::New, d),
            Ok(Found::TooFew(d)) => (Panel::TooFew, d),
            Ok(Found::Moved(pools, d)) => {
                self.pools = pools;
                (Panel::Moved, d)
            }
            Ok(Found::Older) => (Panel::Older, Vec::new()),
            Ok(Found::Unled) => (Panel::Unled, Vec::new()),
            Ok(Found::Begun) => (Panel::Begun, Vec::new()),
            Ok(Found::InTheWay(lines)) => (Panel::InTheWay(lines), Vec::new()),
            Ok(Found::Archive(lines)) => (Panel::Archive(lines), Vec::new()),
            Ok(Found::Other(why)) => (Panel::Other(why), Vec::new()),
            Err(e) => (Panel::Other(e.into_msg()), Vec::new()),
        };
        self.moved = None;
        self.way = match panel {
            Panel::Older => Way::Older,
            Panel::Unled => Way::Unled,
            Panel::Moved => Way::Moved,
            _ => Way::New,
        };
        self.steps = waiting(self.way);
        self.panel = panel;
        self.plan = Plan::of(drives);
        self.plan.before = match self.way {
            Way::Older => Before::now(),
            Way::Moved => Before::Unknown,
            Way::New | Way::Unled => Before::New,
        };
        if matches!(self.way, Way::Older | Way::Unled) {
            match crate::setup::who_runs(&self.user) {
                Ok(runs) => self.runs = runs,
                Err(e) => self.panel = Panel::Other(e.into_msg()),
            }
        }
    }

    /// The people to choose the administrator from; none when nobody is asked.
    fn people(&self) -> &[String] {
        match &self.runs {
            Runs::OneOf(all) if matches!(self.panel, Panel::Older | Panel::Unled) => all,
            _ => &[],
        }
    }

    /// Enter on a server that is there already: whoever is under the cursor will run it.
    /// Without anybody nothing begins.
    fn led_key(&mut self, k: KeyEvent) -> Option<Act> {
        match k.code {
            KeyCode::Enter if self.runs == Runs::OneOf(Vec::new()) => None,
            KeyCode::Enter => {
                self.plan.admin = match &self.runs {
                    Runs::You => None,
                    Runs::Somebody(who) => Some(who.clone()),
                    Runs::OneOf(all) => all.get(self.sel).cloned(),
                };
                self.go()
            }
            c => {
                self.sel = nav::step(c, self.sel, self.people().len());
                None
            }
        }
    }

    /// The first step that is not done.
    fn next(&self) -> Option<Step> {
        self.steps.iter().find(|(_, st)| !matches!(st, State::Done(_) | State::NotYet(_))).map(|(s, _)| *s)
    }

    fn running(&self) -> bool {
        self.steps.iter().any(|(_, st)| *st == State::Running)
    }

    fn on_key(&mut self, k: KeyEvent) -> Option<Act> {
        if self.help == Help::Open {
            self.help = Help::Shut;
            return None;
        }
        if let Some(pw) = self.asking.take() {
            return self.password_key(pw, k);
        }
        let ctrl_c = k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL);
        let k = if ctrl_c { KeyEvent::from(KeyCode::Esc) } else { k };
        if k.code == KeyCode::F(1) {
            self.help = Help::Open;
            return None;
        }
        self.note = None;
        if self.panel == Panel::Steps {
            return self.steps_key(k);
        }
        if k.code == KeyCode::Esc {
            return Some(Act::Leave);
        }
        match self.panel {
            Panel::New => self.new_key(k),
            Panel::Moved => self.moved_key(k),
            Panel::Older | Panel::Unled => self.led_key(k),
            Panel::Begun if k.code == KeyCode::Enter => self.go(),
            Panel::InTheWay(_) if self.looking => None,
            Panel::InTheWay(_) if k.code == KeyCode::Enter && self.is_unseen() => self.go(),
            _ if k.code == KeyCode::Char('r') => Some(Act::Look),
            _ => None,
        }
    }

    /// Only root can look into what is in the way.
    fn is_unseen(&self) -> bool {
        matches!(&self.panel, Panel::InTheWay(lines) if lines.iter().any(|l| l.contains(MAYBE_FOOTAGE)))
    }

    fn moved_key(&mut self, k: KeyEvent) -> Option<Act> {
        match k.code {
            _ if self.looking => None,
            KeyCode::Enter if self.moved.as_ref().is_some_and(|m| m.refusal().is_some()) => None,
            KeyCode::Enter => self.go(),
            // The pool is left alone: its drives hold something, so they are never offered.
            KeyCode::Char('n') => Some(Act::Beside),
            KeyCode::Char('r') => Some(Act::Look),
            _ => None,
        }
    }

    /// What was seen in the closed pool.
    fn seen(&mut self, seen: crate::error::Result<Moved>) {
        self.looking = false;
        match seen {
            Ok(m) => {
                self.plan.moved = Some(m.id.clone());
                self.moved = Some(m);
            }
            Err(e) => self.not_seen(e),
        }
    }

    /// What root saw where the archive goes.
    fn within(&mut self, found: crate::error::Result<Found>) {
        self.looking = false;
        match found {
            Ok(found) => self.found(Ok(found)),
            Err(e) => self.not_seen(e),
        }
    }

    fn not_seen(&mut self, e: crate::error::Error) {
        if e.kind() == crate::error::ErrorKind::Refused {
            self.known = None;
            if e.msg() == MAY_NOT {
                self.note = Some(self.may_not());
                return;
            }
            self.asking = Some(Pw::empty());
        }
        self.note = Some(e.into_msg());
    }

    /// Of somebody whom no password helps: they do not administer this computer.
    fn may_not(&self) -> String {
        if self.runs == Runs::You { MAY_NOT } else { OWN_LOGIN }.to_string()
    }

    /// The list of drives and the typed yes share the keys: Space chooses until a word is
    /// begun, and is a letter of it after that.
    fn new_key(&mut self, k: KeyEvent) -> Option<Act> {
        match k.code {
            c if nav::moves_beside_text(c) => {
                self.sel = nav::step(c, self.sel, self.plan.drives.len());
            }
            KeyCode::Char(' ') if self.typed.text().is_empty() => self.turn(),
            KeyCode::Enter if !self.plan.ready() => {
                self.note = Some("mark two drives at least, twelve at most".into());
            }
            KeyCode::Enter if self.typed.text().trim() == self.plan.words() => return self.go(),
            KeyCode::Enter => {
                self.note = Some(format!("type  {}  first: nothing is erased before that", self.plan.words()))
            }
            _ => {
                self.typed.key(&k);
            }
        }
        None
    }

    fn turn(&mut self) {
        if self.plan.drives.get(self.sel).is_some_and(|c| c.drive.failing) {
            self.note = Some("this drive is failing and cannot be used".into());
        }
        self.plan.turn(self.sel);
    }

    /// Run what is left: with the password that was right, or after asking for it.
    fn go(&mut self) -> Option<Act> {
        let next = self.next()?;
        if self.by == By::Root {
            return Some(self.begin(next, None));
        }
        match &self.known {
            Some(pw) => {
                let pw = Pw(pw.0.clone());
                Some(self.begin(next, Some(pw)))
            }
            None => {
                self.asking = Some(Pw::empty());
                None
            }
        }
    }

    fn begin(&mut self, from: Step, pw: Option<Pw>) -> Act {
        if self.panel == Panel::Moved && self.moved.is_none() {
            (self.looking, self.note) = (true, None);
            return Act::Looks(At::Pool, pw);
        }
        if matches!(self.panel, Panel::InTheWay(_)) {
            (self.looking, self.note) = (true, None);
            return Act::Looks(At::Places, pw);
        }
        self.panel = Panel::Steps;
        self.note = None;
        Act::Run(from, pw)
    }

    fn password_key(&mut self, mut pw: Pw, k: KeyEvent) -> Option<Act> {
        match pw.key(k) {
            PwKey::On => self.asking = Some(pw),
            PwKey::Cancel => self.note = Some("nothing was changed".into()),
            PwKey::Run if pw.0.is_empty() => self.asking = Some(pw),
            PwKey::Run => {
                self.known = Some(pw.clone().secret());
                let next = self.next()?;
                return Some(self.begin(next, Some(pw)));
            }
        }
        None
    }

    fn steps_key(&mut self, k: KeyEvent) -> Option<Act> {
        let leave = k.code == KeyCode::Esc;
        match (self.running(), self.next()) {
            (true, _) if leave => {
                self.note = Some("leaving when this step is done".into());
                Some(Act::Leave)
            }
            (false, None) if k.code == KeyCode::Enter => Some(Act::Open),
            (false, Some(_)) if k.code == KeyCode::Enter => self.go(),
            (false, _) if leave => Some(Act::Leave),
            _ => None,
        }
    }

    /// News of a step from the thread that runs them.
    fn told(&mut self, step: Step, state: State) {
        if let Some(s) = self.steps.iter_mut().find(|(s, _)| *s == step) {
            s.1 = state;
        }
    }

    /// The steps stopped before a drive was touched, for something that was not there on the
    /// first screen: `again` is what is found now. What only root sees is said as root said it.
    fn overtaken(&mut self, why: Early, again: crate::error::Result<Found>) {
        self.found(again);
        match why {
            Early::InTheWay(_) if matches!(self.panel, Panel::InTheWay(_) | Panel::Archive(_)) => {}
            Early::InTheWay(lines) => self.panel = Panel::InTheWay(lines),
            Early::OtherDrives => {
                self.note = Some(format!("{DRIVES_CHANGED}, and nothing was erased: look at them once more"));
            }
        }
    }

    /// The steps stopped. A password that sudo did not take is asked for again, and a failing
    /// drive goes out of the plan: in both nothing was changed, so the panel before is back.
    fn stopped(&mut self, s: &Stopped) {
        if s.refused() {
            self.known = None;
            self.told(s.at, State::Waiting);
            // Nothing has begun: back to the drives, should they give up here.
            match s.at {
                Step::Pool if self.plan.ready() => self.panel = Panel::New,
                Step::Open => self.panel = Panel::Moved,
                Step::Look => self.panel = Panel::Older,
                Step::Admin if self.way == Way::Unled => self.panel = Panel::Unled,
                _ => {}
            }
            if s.may_not() {
                self.note = Some(self.may_not());
                return;
            }
            self.asking = Some(Pw::empty());
            self.note = Some(s.why.msg().to_string());
            return;
        }
        if s.failing_serial().is_some_and(|serial| self.plan.failing(serial)) {
            self.told(s.at, State::Waiting);
            self.panel = Panel::New;
            self.typed.set("");
            self.note = Some("one of the drives is failing and was left out; nothing was erased".into());
        }
    }
}

fn waiting(way: Way) -> Vec<(Step, State)> {
    way.steps().iter().map(|s| (*s, State::Waiting)).collect()
}

#[cfg(test)]
mod testkit {
    use super::*;
    use crate::setup::samples;
    use crate::tui::testing::{ch, key, render};

    pub fn new() -> App {
        let mut a = App::new("anna", By::Password);
        a.found(Ok(Found::Drives(samples::drives())));
        a
    }

    pub fn shown(a: &App) -> String {
        render(150, 42, "setup", |f| view::draw(f, a));
        render(120, 36, "setup", |f| view::draw(f, a))
    }

    pub fn typed(a: &mut App, text: &str) -> Option<Act> {
        text.chars().for_each(|c| assert_eq!(a.on_key(ch(c)), None));
        a.on_key(key(KeyCode::Enter))
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::*;
    use super::*;
    use crate::error::{Error, ErrorKind};
    use crate::tui::testing::{ch, key, row_has};

    #[test]
    fn space_chooses_a_drive_until_a_word_is_begun_and_the_words_follow() {
        let mut a = new();
        a.on_key(ch(' '));
        let s = shown(&a);
        assert!(s.contains("erase 5 drives") && row_has(&s, "▶ [ ] ST16000NM000J"), "{s}");
        a.on_key(ch('e'));
        a.on_key(ch(' '));
        assert_eq!((a.typed.text(), a.plan.count()), ("e ", 5), "a letter of the words now");
        for i in 0..a.plan.drives.len() {
            a.plan.drives[i].taken = false;
        }
        assert!(shown(&a).contains("no: two drives at least, twelve at most"));
        assert_eq!(a.on_key(key(KeyCode::Enter)), None);
    }

    #[test]
    fn esc_before_the_steps_changes_nothing_and_a_wrong_password_is_asked_again() {
        let mut a = new();
        assert_eq!(a.on_key(key(KeyCode::Esc)), Some(Act::Leave));
        let mut a = new();
        typed(&mut a, "erase 6 drives");
        typed(&mut a, "wrong");
        a.told(Step::Pool, State::Running);
        let why = Error::with(ErrorKind::Refused, "that password was not right; nothing was done");
        a.stopped(&Stopped { at: Step::Pool, why });
        let s = shown(&a);
        assert!(
            a.asking.is_some()
                && a.known.is_none()
                && a.panel == Panel::New
                && s.contains("that password was not right"),
            "{s}"
        );
    }

    #[test]
    fn a_failing_drive_goes_out_and_the_words_are_typed_again() {
        let mut a = new();
        typed(&mut a, "erase 6 drives");
        typed(&mut a, "pw");
        let said = format!("sdc (serial ZL2A1C03): {}; it is not used", crate::shared::zmag_rules::FAILING);
        a.stopped(&Stopped { at: Step::Pool, why: Error::new(said) });
        let s = shown(&a);
        for want in
            ["[-] ST16000NM000J  16.0 TB  ZL2A1C03  failing: it cannot be used", "nothing was erased", "erase 5 drives"]
        {
            assert!(row_has(&s, want), "{want}\n{s}");
        }
        assert_eq!(
            typed(&mut a, "erase 5 drives"),
            Some(Act::Run(Step::Pool, Some(Pw("pw".into())))),
            "not asked twice"
        );
    }
}
