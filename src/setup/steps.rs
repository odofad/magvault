//! The steps that make a computer a Magvault server, in their order. Each but the last is one
//! verb of the root helper, which looks first whether it is done already: trying again runs
//! them all from the first that failed, and no drive is erased twice.

use super::plan::{number, Before, Plan};
use crate::error::{Error, ErrorKind};
use crate::fieldset::Secret;
use crate::health::{Check, NOT_RUNNING};
use crate::shared::in_the_way::{self, Early};
use crate::shared::zmag_rules::FAILING;
use crate::util::human;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Pool,
    // Another server's pool.
    Open,
    HandOver,
    Bring,
    People,
    Folders,
    Settings,
    Snapshots,
    Door,
    Admin,
    Start,
    // An older server's.
    Look,
    Database,
    Change,
    Move,
    Keep,
    Replace,
    Check,
    Ready,
    Proxies,
}

/// What a computer is made Magvault's server from: which steps there are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Way {
    /// From empty drives.
    #[default]
    New,
    /// From the drives of another server.
    Moved,
    /// From a server that was set up by hand, or by an older version.
    Older,
    /// A server that runs and has no administrator.
    Unled,
}

/// Said before an older server is brought up to date, on the screen and on the command line:
/// the root helper writes a file for sshd (`sshd.rs`).
pub const REMOTE_LOGIN: &str = "So that people and computers can be let in, the settings for remote login get one more file, for the new accounts only, and the folders of the mags, the proxies, the messages and the settings can keep a list of who may read them from then on (acltype=posixacl). The logins and the files of now stay as they are.";

impl Way {
    pub fn steps(self) -> &'static [Step] {
        use Step::*;
        match self {
            Way::New => &[Pool, Folders, Settings, Snapshots, Door, Admin, Start, Check],
            Way::Moved => &[Open, HandOver, Bring, Snapshots, Door, Admin, People, Start, Check],
            Way::Older => &[Look, Admin, Database, Change, Move, Keep, Replace, Check, Ready, Proxies],
            Way::Unled => &[Admin],
        }
    }
}

/// How long the started server has for its first health report.
const HEALTHY_IN: Duration = Duration::from_secs(60);

impl Step {
    pub fn says(self) -> &'static str {
        match self {
            Step::Pool => "The drives are joined into one pool",
            Step::Open => "The pool is opened here",
            Step::HandOver => "Its files are given to the accounts of this computer",
            Step::Bring => "The database is copied, and brought up to date",
            Step::People => "Everybody has their access again",
            Step::Folders => "The folders Magvault needs are made",
            Step::Settings => "The settings, the profiles and the database are made",
            Step::Snapshots | Step::Keep => "Snapshots are taken by themselves",
            Step::Door => "Other computers can be let in later",
            Step::Admin => "This server has an administrator",
            Step::Start => "Magvault runs, now and whenever this computer starts",
            Step::Look => "This server can be brought up to date",
            Step::Database => "The database is copied, and its update tried",
            Step::Change => "The settings are brought up to date",
            Step::Move => "The settings move to where a new server keeps them",
            Step::Replace => "The new Magvault runs in the old one's place",
            Step::Check => "A last check of everything",
            Step::Ready => "Other computers can be let in",
            Step::Proxies => "The proxies are brought up to date",
        }
    }

    /// The quiet words beside it once it is done; `said` is the helper's answer.
    fn detail(self, plan: &Plan, said: &str) -> String {
        match self {
            Step::Pool if plan.ready() => {
                let lost = plan.layout().map_or(0, |l| l.survives(plan.count()));
                let drives = if lost == 1 { "drive" } else { "drives" };
                format!("about {} · any {} {drives} may fail", human(plan.room()), number(lost))
            }
            Step::Folders => "mags, proxies, database, settings, exports, logs".into(),
            Step::Snapshots => "every night, seven are kept; the database every hour".into(),
            Step::Look => "no mag moves".into(),
            Step::Open | Step::Admin | Step::People | Step::Database | Step::Change => said.into(),
            Step::Move | Step::Keep | Step::Check | Step::Proxies => said.into(),
            _ => String::new(),
        }
    }

    /// Its verb ran; `door` is what keeps computers out, if anything does.
    fn done(self, plan: &Plan, said: &str, door: Option<String>) -> State {
        match door {
            Some(why) if self == Step::Door => State::NotYet(why),
            door if self == Step::Ready && (door.is_some() || !said.is_empty()) => {
                let all = door.into_iter().chain((!said.is_empty()).then(|| said.to_string()));
                State::NotYet(all.collect::<Vec<_>>().join("; "))
            }
            _ => State::Done(self.detail(plan, said)),
        }
    }

    /// The helper's verb and arguments; `None` for the check, which needs no root.
    fn call(self, plan: &Plan) -> Option<Vec<String>> {
        let verb = match self {
            Step::Pool => "setup-pool",
            Step::Open => "moved-open",
            Step::Folders | Step::HandOver => "setup-folders",
            Step::Settings | Step::Bring => "setup-settings",
            Step::Snapshots => "setup-snapshots",
            Step::Door => "setup-door",
            Step::Admin => "setup-admin",
            Step::People => "setup-people",
            Step::Start => "setup-start",
            Step::Look => "upgrade-look",
            Step::Database => "upgrade-database",
            Step::Change => "upgrade-settings",
            Step::Move => "upgrade-move",
            Step::Keep => "upgrade-snapshots",
            Step::Replace => "upgrade-start",
            Step::Ready => "upgrade-letting-in",
            Step::Proxies => "upgrade-proxies",
            Step::Check => return None,
        };
        let args = match self {
            Step::Pool => plan.args(),
            Step::Open => plan.moved.iter().cloned().collect(),
            Step::Admin => plan.admin.iter().cloned().collect(),
            _ => Vec::new(),
        };
        Some(std::iter::once(verb.to_string()).chain(args).collect())
    }
}

/// Where a step is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Waiting,
    Running,
    /// Done, and what to say beside it.
    Done(String),
    /// Behind us, but something is left for the admin: what.
    NotYet(String),
    /// Why it did not work.
    Failed(String),
}

/// Why the steps stopped.
#[derive(Debug)]
pub struct Stopped {
    pub at: Step,
    pub why: Error,
}

impl Stopped {
    /// sudo did not take the password (or the account): nothing was run.
    pub fn refused(&self) -> bool {
        self.why.kind() == ErrorKind::Refused
    }

    /// sudo lets this account do nothing here, whatever its password is.
    pub fn may_not(&self) -> bool {
        self.refused() && self.why.msg() == crate::fieldset::MAY_NOT
    }

    /// It stopped before a drive was touched, for something that the first screen looks at too.
    pub fn early(&self) -> Option<Early> {
        in_the_way::early(self.why.msg())
    }

    /// The serial of the drive that the helper found failing: nothing was erased.
    pub fn failing_serial(&self) -> Option<&str> {
        let (before, _) = self.why.msg().split_once(FAILING)?;
        before.rsplit_once("(serial ")?.1.split(')').next()
    }
}

/// Run the steps of `way` from `first` on; `tell` hears of each as it starts and ends. `stop` asked
/// between two steps leaves the rest for the next time.
///
/// # Errors
/// The step that did not work, and why. Those before it are done.
pub fn run(
    way: Way,
    first: Step,
    plan: &Plan,
    password: Option<&Secret>,
    tell: &mut dyn FnMut(Step, State),
    stop: &dyn Fn() -> bool,
) -> Result<(), Stopped> {
    for at in way.steps().iter().copied().skip_while(|s| *s != first) {
        if stop() {
            return Err(Stopped { at, why: Error::new("not begun: you left the setup".into()) });
        }
        tell(at, State::Running);
        let done = match at.call(plan) {
            // A setup that was begun has its pool; which drives it is made of is not asked.
            Some(_) if at == Step::Pool && !plan.ready() => Ok(String::new()),
            Some(args) => crate::zmag::helper::call_verb(&args, password.cloned()).0,
            None => check(Instant::now() + HEALTHY_IN, &plan.before),
        };
        match done {
            Ok(said) => {
                let door = crate::access::door_shut().map_err(|why| Stopped { at, why })?;
                tell(at, at.done(plan, answer(&said), door));
            }
            Err(why) => {
                tell(at, State::Failed(why.msg().to_string()));
                return Err(Stopped { at, why });
            }
        }
    }
    Ok(())
}

/// The helper's last line that is an answer and not a step for a log.
fn answer(said: &str) -> &str {
    crate::zmag::helper::split_steps(said).1.last().copied().unwrap_or_default()
}

/// Wait until the server that was just started says that all is well, or that nothing is wrong
/// but what was before.
fn check(until: Instant, before: &Before) -> crate::error::Result<String> {
    loop {
        let why = match judged(crate::health::read(&crate::health::path(), crate::time::now_secs()), before) {
            Ok(said) => return Ok(said),
            Err(why) => why,
        };
        if Instant::now() > until {
            crate::bail!("Magvault does not say that all is well: {why}");
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// What a health report comes to: what to say beside the step, or what is new and wrong. An
/// old problem is on the dashboard, as before (issue 87).
fn judged(now: Check, before: &Before) -> Result<String, String> {
    let wrong = match now {
        Check::Ok => return Ok(String::new()),
        Check::Unreadable(why) => return Err(why),
        Check::Problems(p) => p,
    };
    let new: Vec<&String> = match before {
        _ if wrong == [NOT_RUNNING] => wrong.iter().collect(),
        Before::New => wrong.iter().collect(),
        Before::Had(old) => wrong.iter().filter(|w| !old.contains(w)).collect(),
        Before::Unknown => Vec::new(),
    };
    if new.is_empty() {
        let since = if *before == Before::Unknown { "it runs; to look at" } else { "as before" };
        return Ok(format!("{since}: {}", wrong.join("; ")));
    }
    Err(new.into_iter().cloned().collect::<Vec<_>>().join("; "))
}

#[cfg(test)]
mod tests {
    use super::super::samples;
    use super::*;

    #[test]
    fn every_step_but_the_check_is_a_verb_the_helper_knows() {
        let helper =
            [include_str!("../bin/magvault-helper/setup.rs"), include_str!("../bin/magvault-helper/upgrade.rs")];
        let mut plan = Plan::of(samples::drives());
        plan.moved = Some("123".into());
        assert_eq!(Step::Open.call(&plan).unwrap(), ["moved-open", "123"]);
        for s in Way::New.steps().iter().chain(Way::Older.steps()).chain(&Way::Moved.steps()[1..]).copied() {
            match s.call(&plan) {
                Some(args) => assert!(helper.iter().any(|h| h.contains(&format!("\"{}\" =>", args[0]))), "{args:?}"),
                None => assert_eq!(s, Step::Check),
            }
        }
        assert_eq!(Step::Pool.call(&plan).unwrap()[..2], ["setup-pool", "raidz2"]);
        assert_eq!(Step::Pool.detail(&plan, ""), "about 62.1 TB · any two drives may fail");
        assert_eq!(answer("· the group made\nanna\n"), "anna");
        let door = || Some("sshd says no".to_string());
        assert_eq!(Step::Door.done(&plan, "", door()), State::NotYet("sshd says no".into()));
        assert_eq!(Step::Ready.done(&plan, "", door()), State::NotYet("sshd says no".into()));
        assert_eq!(Step::Ready.done(&plan, "/data is closed", None), State::NotYet("/data is closed".into()));
        let both = Step::Ready.done(&plan, "/data is closed", door());
        assert_eq!(both, State::NotYet("sshd says no; /data is closed".into()));
        assert_eq!(Step::Ready.done(&plan, "", None), State::Done(String::new()));
        assert_eq!(Step::Admin.done(&plan, "anna", door()), State::Done("anna".into()));
    }

    #[test]
    fn only_a_problem_that_is_new_stops_an_update() {
        let copies = "mags without two zmag copies".to_string();
        let had = Before::Had(vec![copies.clone()]);
        let wrong = |more: &[&str]| {
            Check::Problems(std::iter::once(copies.clone()).chain(more.iter().map(|s| s.to_string())).collect())
        };
        assert_eq!(judged(Check::Ok, &had), Ok(String::new()));
        assert_eq!(judged(wrong(&[]), &had), Ok(format!("as before: {copies}")));
        assert_eq!(judged(wrong(&["database not read"]), &had), Err("database not read".into()));
        assert_eq!(judged(wrong(&[]), &Before::New), Err(copies.clone()), "a new server has none");
        assert_eq!(judged(wrong(&[]), &Before::Unknown), Ok(format!("it runs; to look at: {copies}")));
        for before in [had, Before::Unknown] {
            assert!(judged(Check::Problems(vec![NOT_RUNNING.into()]), &before).is_err());
            assert!(judged(Check::Unreadable("no state".into()), &before).is_err());
        }
    }

    #[test]
    fn the_administrator_of_an_update_is_the_one_who_was_named() {
        let mut plan = Plan::default();
        assert_eq!(Step::Admin.call(&plan).unwrap(), ["setup-admin"]);
        plan.admin = Some("anna".into());
        assert_eq!(Step::Admin.call(&plan).unwrap(), ["setup-admin", "anna"]);
    }

    #[test]
    fn a_failing_drive_is_found_in_the_helpers_words() {
        let why = Error::new(format!("sdc (serial ZL2A1C03): {FAILING}; it is not used"));
        assert_eq!(Stopped { at: Step::Pool, why }.failing_serial(), Some("ZL2A1C03"));
        let why = Error::new("sdc is mounted".into());
        assert_eq!(Stopped { at: Step::Pool, why }.failing_serial(), None);
    }

    #[test]
    fn leaving_between_two_steps_runs_none_of_the_rest() {
        let mut told = Vec::new();
        let plan = Plan::default();
        let left = run(Way::New, Step::Pool, &plan, None, &mut |s, st| told.push((s, st)), &|| true).unwrap_err();
        assert!(left.at == Step::Pool && told.is_empty());
    }
}
