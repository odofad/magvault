//! The steps that make a computer a Magvault server, in their order. Each but the last is one
//! verb of the root helper, which looks first whether it is done already: trying again runs
//! them all from the first that failed, and no drive is erased twice.

use super::plan::{number, Plan};
use crate::error::{Error, ErrorKind};
use crate::fieldset::Secret;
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
    Keep,
    Replace,
    Check,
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
}

impl Way {
    pub fn steps(self) -> &'static [Step] {
        use Step::*;
        match self {
            Way::New => &[Pool, Folders, Settings, Snapshots, Door, Admin, Start, Check],
            Way::Moved => &[Open, HandOver, Bring, Snapshots, Door, Admin, People, Start, Check],
            Way::Older => &[Look, Admin, Database, Change, Keep, Replace, Check, Proxies],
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
            Step::Admin => "You are the first administrator",
            Step::Start => "Magvault runs, now and whenever this computer starts",
            Step::Look => "This server can be brought up to date",
            Step::Database => "The database is copied, and its update tried",
            Step::Change => "The settings are brought up to date",
            Step::Replace => "The new Magvault runs in the old one's place",
            Step::Check => "A last check of everything",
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
            Step::Look => "its folders stay where they are".into(),
            Step::Open | Step::Admin | Step::People | Step::Database | Step::Change | Step::Keep | Step::Proxies => {
                said.into()
            }
            _ => String::new(),
        }
    }

    /// Its verb ran; `door` is what keeps computers out, if anything does.
    fn done(self, plan: &Plan, said: &str, door: Option<String>) -> State {
        match door {
            Some(why) if self == Step::Door => State::NotYet(why),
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
            Step::Keep => "upgrade-snapshots",
            Step::Replace => "upgrade-start",
            Step::Proxies => "upgrade-proxies",
            Step::Check => return None,
        };
        let args = match self {
            Step::Pool => plan.args(),
            Step::Open => plan.moved.iter().cloned().collect(),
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
            None => check(Instant::now() + HEALTHY_IN),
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

/// Wait until the server that was just started says that all is well.
fn check(until: Instant) -> crate::error::Result<String> {
    use crate::health::{read, Check};
    loop {
        let why = match read(&crate::health::path(), crate::time::now_secs()) {
            Check::Ok => return Ok(String::new()),
            Check::Problems(p) => p.join("; "),
            Check::Unreadable(why) => why,
        };
        if Instant::now() > until {
            crate::bail!("Magvault does not say that all is well: {why}");
        }
        std::thread::sleep(Duration::from_millis(500));
    }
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
        assert_eq!(Step::Admin.done(&plan, "anna", door()), State::Done("anna".into()));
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
