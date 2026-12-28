//! What Magvault asks of the root helper on the server (`magvault-helper zmag-…` for the Zmag
//! manager, `readers-…` for read access; src/bin/magvault-helper/): through `sudo -k` with the password the screen asked for, every
//! time (PLAN.md "Sudo (no root)"). The helper checks every argument again as root.

use crate::error::Result;
use crate::fieldset::{run_helper_lines, Secret, Sudo};
use std::path::PathBuf;

/// Where the helper is installed (as on the client).
pub const HELPER: &str = crate::config::DEFAULT_HELPER;

/// One privileged action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Create {
        name: String,
        role: super::Role,
        /// One of the layouts allowed for the number of disks (PLAN.md D33).
        layout: super::ZLayout,
        disks: Vec<String>,
    },
    Scrub(String),
    /// Eject: `zpool export`.
    Export(String),
    /// Import every zmag on the attached drives.
    Import,
    /// Delete the cleared mags waiting in this mags folder.
    Clear(String),
    Replace {
        pool: String,
        old: String,
        new: String,
    },
    Smart(String),
    SelfTest(String),
    Hold(String),
    Release(String),
    Destroy(String),
    /// Let an account read the archive (D36).
    ReadersAdd {
        account: String,
        give: Give,
        /// The archive's folders, as the helper takes them ([`crate::readers::folders`]).
        folders: Vec<String>,
    },
    ReadersRemove {
        account: String,
        /// `-` without one.
        event_folder: String,
    },
    /// May this program ask for cold mags (D36)?
    ReadersPulls {
        account: String,
        may: May,
        event_folder: String,
    },
    ReadersSetup(Vec<String>),
    /// The accounts of the people and the computers that have access (D72).
    Access(crate::access::root::Root),
    /// Take a snapshot of these folders every night (D36), and of the database's every hour
    /// when it is a dataset of its own.
    SnapshotsSetup {
        mags: String,
        proxies: String,
        db: Option<String>,
    },
    /// Open the server's own drives when they are closed, and start the service again.
    Start,
    /// Destroy these daily snapshots, to free their space.
    SnapshotsClear {
        names: Vec<String>,
        /// Which they are, as chosen: `older than 3 days`.
        what: String,
    },
}

/// What `readers-add` gives. The helper knows two: with the names of people or without. The
/// other two are the same for an account that reads already, said as what changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Give {
    General,
    WithPeople,
    PeopleToo,
    PeopleNoMore,
}

/// The answer to a question of right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum May {
    Yes,
    No,
}

impl Op {
    /// The helper's verb and arguments.
    pub fn args(&self) -> Vec<String> {
        let one = |v: &str, a: &str| vec![v.to_string(), a.to_string()];
        match self {
            Op::Create { name, role, layout, disks } => {
                let mut a =
                    vec!["zmag-create".to_string(), name.clone(), role.as_str().to_string(), layout.word().to_string()];
                a.extend(disks.iter().cloned());
                a
            }
            Op::Scrub(p) => one("zmag-scrub", p),
            Op::Export(p) => one("zmag-export", p),
            Op::Import => vec!["zmag-import".to_string()],
            Op::Clear(d) => one("zmag-clear", d),
            Op::Replace { pool, old, new } => vec!["zmag-replace".into(), pool.clone(), old.clone(), new.clone()],
            Op::Smart(d) => one("zmag-smart", d),
            Op::SelfTest(d) => one("zmag-selftest", d),
            Op::Hold(s) => one("zmag-hold", s),
            Op::Release(s) => one("zmag-release", s),
            Op::Destroy(s) => one("zmag-destroy", s),
            Op::ReadersAdd { account, give, folders } => {
                let what = match give {
                    Give::WithPeople | Give::PeopleToo => "people",
                    Give::General | Give::PeopleNoMore => "general",
                };
                let mut a = vec!["readers-add".to_string(), account.clone(), what.to_string()];
                a.extend(folders.iter().cloned());
                a
            }
            Op::ReadersRemove { account, event_folder } => {
                vec!["readers-remove".to_string(), account.clone(), event_folder.clone()]
            }
            Op::ReadersPulls { account, may, event_folder } => {
                let word = if *may == May::Yes { "yes" } else { "no" };
                vec!["readers-pulls".to_string(), account.clone(), word.to_string(), event_folder.clone()]
            }
            Op::ReadersSetup(folders) => {
                let mut a = vec!["readers-setup".to_string()];
                a.extend(folders.iter().cloned());
                a
            }
            Op::SnapshotsSetup { mags, proxies, db } => {
                let mut a = vec!["snapshots-setup".to_string(), mags.clone(), proxies.clone()];
                a.extend(db.clone());
                a
            }
            Op::Access(root) => root.args(),
            Op::Start => vec!["serve-start".to_string()],
            Op::SnapshotsClear { names, .. } => {
                let mut a = vec!["snapshots-clear".to_string()];
                a.extend(names.iter().cloned());
                a
            }
        }
    }

    /// The log's module.
    fn module(&self) -> &'static str {
        match self {
            Op::ReadersAdd { .. } | Op::ReadersRemove { .. } | Op::ReadersPulls { .. } | Op::ReadersSetup(_) => {
                "readers"
            }
            Op::SnapshotsSetup { .. } | Op::SnapshotsClear { .. } => "snapshots",
            Op::Access(_) => "keys",
            Op::Start => "serve",
            _ => "zmag",
        }
    }

    /// What the password prompt and the log say it is.
    pub fn what(&self) -> String {
        match self {
            Op::Create { name, role, layout, disks } => {
                format!("Create {name} ({role}, {}) from {}", layout.word(), disks.join(" "))
            }
            Op::Scrub(p) => format!("Scrub {p}"),
            Op::Export(p) => format!("Eject {p}"),
            Op::Import => "Import the zmags on the attached drives".into(),
            Op::Clear(_) => "Delete the cleared mags' files".into(),
            Op::Replace { pool, old, new } => format!("Replace {old} in {pool} with {new}"),
            Op::Smart(d) => format!("Read SMART of {d}"),
            Op::SelfTest(d) => format!("Start a SMART self-test on {d}"),
            Op::Hold(s) => format!("Hold {s}"),
            Op::Release(s) => format!("Release {s}"),
            Op::Destroy(s) => format!("Destroy {s}"),
            Op::ReadersAdd { account, give, .. } => match give {
                Give::General => format!("Give {account} read access"),
                Give::WithPeople => format!("Give {account} read access, with the names of people"),
                Give::PeopleToo => format!("Let {account} read the names of people"),
                Give::PeopleNoMore => format!("Take the names of people from {account}"),
            },
            Op::ReadersRemove { account, .. } => format!("Take read access from {account}"),
            Op::ReadersPulls { account, may: May::Yes, .. } => format!("Let {account} ask for cold mags"),
            Op::ReadersPulls { account, .. } => format!("Take the right to ask for cold mags from {account}"),
            Op::ReadersSetup(_) => "Set the readers' access on the archive".into(),
            Op::SnapshotsSetup { .. } => "Set up the daily snapshots".into(),
            Op::Access(root) => root.what(),
            Op::Start => "Start the server again".into(),
            Op::SnapshotsClear { what, .. } => format!("Free snapshot space ({what})"),
        }
    }

    /// A drive the helper refused as failing (create, replace): its serial, from
    /// "<drive> (serial <S>): SMART says this drive is failing; …".
    pub fn failing_serial(&self, msg: &str) -> Option<String> {
        if !matches!(self, Op::Create { .. } | Op::Replace { .. }) || !msg.contains(super::FAILING) {
            return None;
        }
        let rest = msg.split_once("(serial ")?.1;
        let serial = rest.split_once(')')?.0;
        super::valid_serial(serial).then(|| serial.to_string())
    }

    /// The helper's own output says what happened, per pool or per mag (import: imported or
    /// why not; clear: each mag deleted), so that is shown instead of [`Op::done`].
    pub fn says_itself(&self) -> bool {
        matches!(self, Op::Import | Op::Clear(_)) || self.module() != "zmag"
    }

    /// What the screen and the log say when it worked.
    pub fn done(&self) -> String {
        match self {
            Op::Create { name, .. } => format!("{name} created and mounted; serve lists it within a few seconds"),
            Op::Scrub(p) => format!("scrub of {p} started; progress shows in its scrub line"),
            Op::Export(p) => format!("{p} ejected; its drives can be removed"),
            Op::Import => "import done; imported zmags show within a few seconds".into(),
            Op::Clear(_) => "the cleared mags' files are deleted".into(),
            Op::Replace { pool, old, new } => {
                format!("{old} in {pool} is being replaced by {new}; every copy on it is checked once it is rebuilt")
            }
            Op::Smart(d) => format!("SMART of {d} read"),
            Op::SelfTest(d) => format!("short self-test started on {d}; m reads the result in a few minutes"),
            Op::Hold(s) => format!("{s} held"),
            Op::Release(s) => format!("{s} released"),
            Op::Destroy(s) => format!("{s} destroyed"),
            Op::ReadersAdd { account, .. } => format!("{account} may read the archive"),
            Op::ReadersRemove { account, .. } => format!("{account} has no read access any more"),
            Op::ReadersPulls { account, .. } => format!("the right of {account} to ask for cold mags is changed"),
            Op::ReadersSetup(_) => "the readers' access is set".into(),
            Op::SnapshotsSetup { .. } => "the daily snapshots are set up".into(),
            Op::Access(root) => root.done(),
            Op::Start => "the server runs".into(),
            Op::SnapshotsClear { names, .. } => {
                format!("{snapshots} destroyed", snapshots = crate::util::count(names.len(), "daily snapshot"))
            }
        }
    }
}

/// Run `op` with the password (`None` as root): the helper's stdout, or why it did not run
/// (sudo refused the password, or the helper refused or failed); and its messages (and the
/// tools'), which come back as lines, never on the terminal.
pub fn call(op: &Op, password: Option<Secret>) -> (Result<String>, Vec<String>) {
    call_verb(&op.args(), password)
}

/// [`call`] for a verb and its arguments as they are: the setup's steps, which run before
/// there are settings, a log or a server (`crate::setup`).
pub fn call_verb(args: &[String], password: Option<Secret>) -> (Result<String>, Vec<String>) {
    if password.is_none() && crate::bridge::errand::needs_password() {
        return (Err(crate::error::Error::new("a password is needed; nothing was done".to_string())), Vec::new());
    }
    let (out, lines) = match crate::bridge::errand::send(args, password.as_ref()) {
        Some(answer) => answer,
        None => run_here(args, password),
    };
    match (out, explain(&lines)) {
        (Err(_), Some(why)) => (Err(crate::error::Error::new(why)), shown(&lines)),
        // sudo refused the password: its own lines ("Authentication required but not
        // attempted") only confuse; the one-line reason says it.
        (Err(e), None) if e.kind() == crate::error::ErrorKind::Refused => (Err(e), Vec::new()),
        (out, _) => (out, lines),
    }
}

fn run_here(args: &[String], password: Option<Secret>) -> (Result<String>, Vec<String>) {
    // The helper's messages come back as lines: the program-wide output sink (a client job's)
    // is left alone.
    run_helper_lines(
        &PathBuf::from(HELPER),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
        Sudo::Given(password),
    )
}

/// A root action that ran: the helper's output, and the answer said and logged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub out: String,
    /// What it did (import and clear: per pool or mag, in the helper's words).
    pub said: String,
    /// The answer's log line could not be written (the account cannot write the log).
    pub unlogged: Option<String>,
}

/// A root action that did not run: why, and the tools' own lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    pub msg: String,
    pub lines: Vec<String>,
}

/// Run `op` and log it under its module, as the Zmag manager and `magvault zmags` both do: the
/// steps the helper marks (one INFO line each), then `<what> by <by>: <answer>` (INFO), or
/// `<what> by <by> failed: <why>` (WARN). A drive the helper refused as failing is sent to
/// serve to remember (no wait for the answer).
pub fn run_logged(
    cfg: &crate::config::Config,
    op: &Op,
    by: &str,
    password: Option<Secret>,
) -> std::result::Result<Ran, Failed> {
    let log = crate::log::Log::new(&cfg.paths.logs);
    let (out, lines) = call(op, password);
    match out {
        Ok(out) => {
            let (steps, said) = split_steps(&out);
            for step in steps {
                // ignore: as below, a log the account cannot write is said by the answer
                let _ = log.try_write(crate::log::Level::Info, op.module(), &format!("{}: {step}", op.what()), &[]);
            }
            if let Op::Replace { pool, .. } = op {
                check_after_rebuild(cfg, &log, pool);
            }
            let said = if op.says_itself() && !said.is_empty() { said.join("; ") } else { op.done() };
            let logged =
                log.try_write(crate::log::Level::Info, op.module(), &format!("{} by {by}: {said}", op.what()), &[]);
            Ok(Ran { unlogged: logged.err().map(|e| e.to_string()), said, out })
        }
        Err(e) => {
            let msg = e.into_msg();
            remember_failing(cfg, &log, op, &msg);
            // ignore: the caller shows the reason whether or not the log line was written
            let _ = log.try_write(
                crate::log::Level::Warn,
                op.module(),
                &format!("{} by {by} failed: {msg}", op.what()),
                &[],
            );
            Err(Failed { msg, lines })
        }
    }
}

/// The helper's output split in two: the steps it marks for the log, and the answer lines
/// to show (both without blank lines).
pub fn split_steps(out: &str) -> (Vec<&str>, Vec<&str>) {
    let step = crate::shared::zmag_rules::STEP;
    let steps = out.lines().filter_map(|l| l.strip_prefix(step)).collect();
    let said = out.lines().filter(|l| !l.starts_with(step)).map(str::trim).filter(|l| !l.is_empty()).collect();
    (steps, said)
}

/// The helper refused a drive SMART calls failing: have serve remember its serial, so the
/// drive lists show it red and skip it from now on. Sent without waiting for the answer.
fn remember_failing(cfg: &crate::config::Config, log: &crate::log::Log, op: &Op, msg: &str) {
    use crate::projects::Request;
    let Some(serial) = op.failing_serial(msg) else { return };
    let Ok(r) = Request::drive_failing(&serial, msg) else { return };
    if let Err(e) = crate::projects::submit(cfg, &r) {
        log.warn("zmag", &format!("drive {serial} not remembered as failing: {}", e.msg()));
    }
}

/// A drive of `pool` was replaced: every copy on it is checked, which serve starts when the
/// pool is rebuilt. Sent without waiting for the answer.
fn check_after_rebuild(cfg: &crate::config::Config, log: &crate::log::Log, pool: &str) {
    let sent = crate::projects::Request::zmag_check(pool, &[]).and_then(|r| crate::projects::submit(cfg, &r));
    if let Err(e) = sent {
        log.warn("zmag", &format!("{pool}: the check after the rebuild is not asked for: {}", e.msg()));
    }
}

/// The helper speaks as `magvault-helper: …`; the tools it runs speak as themselves.
const HELPER_SAYS: &str = "magvault-helper: ";
const TOOLS: [&str; 9] =
    ["zpool", "zfs", "smartctl", "groupadd", "usermod", "gpasswd", "systemctl", "runuser", "chown"];

/// Why an action that sudo let run did not happen: the tool's own last line (`zpool
/// refused: raidz contains devices of different sizes`), else the helper's refusal. `None`
/// when the helper never spoke (sudo refused the password: its own message stands).
fn explain(lines: &[String]) -> Option<String> {
    let last = lines.iter().rev().find_map(|l| l.strip_prefix(HELPER_SAYS))?;
    let tool_said = lines.iter().rev().find(|l| !l.starts_with(HELPER_SAYS) && !l.trim().is_empty());
    Some(match (tool_said, last.split_whitespace().next()) {
        // Magvault itself, run as the archive's account: its own words are the reason.
        (Some(t), Some("runuser")) => t.trim().trim_start_matches("error: ").to_string(),
        (Some(t), Some(tool)) if TOOLS.contains(&tool) => format!("{tool} refused: {}", t.trim()),
        _ => last.to_string(),
    })
}

/// What the failure notice shows: the tools' own words and the helper's refusals, without
/// the helper's echo of the whole command line (the summary names the tool).
fn shown(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|l| {
            !l.strip_prefix(HELPER_SAYS).and_then(|r| r.split_whitespace().next()).is_some_and(|w| TOOLS.contains(&w))
        })
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::Role;
    use super::*;

    #[test]
    fn each_action_is_one_helper_verb_with_its_arguments() {
        let disks = vec!["sdi".into(), "sdj".into()];
        let c = Op::Create { name: "zmag-04".into(), role: Role::Backup, layout: super::super::ZLayout::Mirror, disks };
        assert_eq!(c.args(), ["zmag-create", "zmag-04", "backup", "mirror", "sdi", "sdj"]);
        assert_eq!(c.what(), "Create zmag-04 (backup, mirror) from sdi sdj");
        let r = Op::Replace { pool: "zmag-02".into(), old: "sdg".into(), new: "sdm".into() };
        assert_eq!(r.args(), ["zmag-replace", "zmag-02", "sdg", "sdm"]);
        // Import and clear answer per pool or per mag in their own words.
        assert!(Op::Import.says_itself() && Op::Clear("/m".into()).says_itself() && !r.says_itself());
        // A replace refused for a failing drive names its serial; other refusals do not.
        let said = "dm-2 (serial Z1Z91EMK): SMART says this drive is failing; it is not used";
        assert_eq!(r.failing_serial(said).as_deref(), Some("Z1Z91EMK"));
        assert_eq!(r.failing_serial("dm-2 is not a raw drive"), None);
        assert_eq!(Op::Smart("dm-2".into()).failing_serial(said), None);
        let verbs: Vec<String> = [
            Op::Scrub("p".into()),
            Op::Export("p".into()),
            Op::Import,
            Op::Clear("/m".into()),
            Op::Smart("d".into()),
            Op::SelfTest("d".into()),
            Op::Hold("s".into()),
            Op::Release("s".into()),
            Op::Destroy("s".into()),
        ]
        .iter()
        .map(|o| o.args()[0].clone())
        .collect();
        assert_eq!(
            verbs,
            [
                "zmag-scrub",
                "zmag-export",
                "zmag-import",
                "zmag-clear",
                "zmag-smart",
                "zmag-selftest",
                "zmag-hold",
                "zmag-release",
                "zmag-destroy"
            ]
        );
        // The helper knows each of these verbs.
        let helper = include_str!("../bin/magvault-helper/zmag.rs");
        for v in verbs.iter().chain(["zmag-create".to_string(), "zmag-replace".to_string()].iter()) {
            assert!(helper.contains(&format!("\"{v}\"")), "{v}");
        }
    }

    #[test]
    fn a_readers_action_is_logged_as_the_readers_and_says_itself() {
        let folders: Vec<String> = ["/m", "/m/.incoming", "/p", "/b", "-"].map(String::from).into();
        let add = |give| Op::ReadersAdd { account: "speciesnet".into(), give, folders: folders.clone() };
        assert_eq!(add(Give::General).args().join(" "), "readers-add speciesnet general /m /m/.incoming /p /b -");
        assert_eq!(
            (add(Give::WithPeople).args(), add(Give::General).args()),
            (add(Give::PeopleToo).args(), add(Give::PeopleNoMore).args())
        );
        assert_eq!(add(Give::WithPeople).args()[2], "people");
        assert_eq!(add(Give::WithPeople).what(), "Give speciesnet read access, with the names of people");
        assert_eq!(add(Give::PeopleToo).what(), "Let speciesnet read the names of people");
        assert_eq!(add(Give::PeopleNoMore).what(), "Take the names of people from speciesnet");
        assert_eq!(Op::ReadersSetup(folders.clone()).args()[0], "readers-setup");
        let (account, event_folder) = ("x".to_string(), "/ef".to_string());
        let pulls = |may| Op::ReadersPulls { account: account.clone(), may, event_folder: event_folder.clone() };
        assert_eq!(pulls(May::Yes).args(), ["readers-pulls", "x", "yes", "/ef"]);
        assert_eq!(pulls(May::No).args(), ["readers-pulls", "x", "no", "/ef"]);
        assert_eq!(Op::ReadersRemove { account, event_folder }.args(), ["readers-remove", "x", "/ef"]);
        assert!(add(Give::General).module() == "readers" && add(Give::General).says_itself());
        assert_eq!(Op::Import.module(), "zmag");
        let clear = Op::SnapshotsClear { names: vec!["t/m@a".into(), "t/p@a".into()], what: "all".into() };
        assert_eq!(clear.args(), ["snapshots-clear", "t/m@a", "t/p@a"]);
        assert!(clear.module() == "snapshots" && clear.says_itself());
        let setup = Op::SnapshotsSetup { mags: "/m".into(), proxies: "/p".into(), db: None };
        assert_eq!(setup.args(), ["snapshots-setup", "/m", "/p"]);
        let snaps = include_str!("../bin/magvault-helper/snapshots.rs");
        assert!(snaps.contains("\"snapshots-setup\"") && snaps.contains("\"snapshots-clear\""));
        let helper = include_str!("../bin/magvault-helper/readers.rs");
        for v in ["readers-add", "readers-remove", "readers-pulls", "readers-setup"] {
            assert!(helper.contains(&format!("\"{v}\"")), "{v}");
        }
    }

    #[test]
    fn a_refusal_names_the_tool_and_its_reason_not_the_password() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let zpool = v(&[
            "invalid vdev specification",
            "use '-f' to override the following errors:",
            "raidz contains devices of different sizes",
            "magvault-helper: zpool create -o ashift=12 … zmag-02 raidz1 /dev/disk/by-id/wwn-… failed (exit status: 1)",
        ]);
        assert_eq!(explain(&zpool).unwrap(), "zpool refused: raidz contains devices of different sizes");
        assert_eq!(shown(&zpool), zpool[..3].to_vec(), "the long command echo is left out");
        let own = v(&["magvault-helper: sdm and sdo are two paths to the same disk; a zmag is four different disks"]);
        assert_eq!(
            explain(&own).unwrap(),
            "sdm and sdo are two paths to the same disk; a zmag is four different disks"
        );
        assert_eq!(shown(&own), own);
        assert_eq!(explain(&v(&["Sorry, try again."])), None, "sudo refused: its own message stands");
    }

    #[test]
    fn without_a_password_nothing_runs() {
        if crate::fieldset::is_root() {
            return; // as root the helper runs without sudo
        }
        let (out, lines) = call(&Op::Scrub("zmag-01".into()), None);
        assert_eq!(out.unwrap_err().into_msg(), "a password is needed; nothing was done");
        assert!(lines.is_empty());
    }
}
