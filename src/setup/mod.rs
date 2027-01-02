//! Setting a new server up (PLAN.md D17, D68): what is on this computer (`Found`, read
//! without root and changing nothing), which drives it would use (`plan`), and the steps that
//! make it Magvault's (`steps`, each one verb of the root helper). It runs before there are
//! settings, a database or a server, so it uses none of them. The setup screen
//! (`tui/setup`) and `magvault install` (`cli/install.rs`) both drive it.

pub mod moved;
pub mod plan;
pub mod record;
pub mod steps;

use crate::error::{Context, Error, Result};
use crate::fieldset::Secret;
use crate::shared::in_the_way::{self, Kept, Seen};
use crate::shared::setup_rules::{
    administrators, can_move, computer_admins, config_dir, is_pool_name, ACCOUNT, HAND_UNIT, POINTER, ROLE_FILE,
    SERVER_VALUE,
};
use crate::shared::zmag_rules::{valid_name, TYPE_PROP};
use crate::zmag::drives::{self, RawDrive};
use std::path::Path;

/// What is on a server that has no settings yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// Empty drives enough for a pool.
    Drives(Vec<RawDrive>),
    /// Not enough of them (the ones there are).
    TooFew(Vec<RawDrive>),
    /// Closed pools with a server's name: a Magvault that ran on another server, or on this
    /// one before its system was made again. And the empty drives beside them.
    Moved(Vec<String>, Vec<RawDrive>),
    /// A Magvault that was set up by hand, or by an older version, before the packages.
    Older,
    /// A server that runs and has no administrator, so nobody can let anybody in.
    Unled,
    /// A setup that was begun: its pool is there. No drive is chosen again.
    Begun,
    /// Something is where the archive has to go, or an account is not there: a line for each.
    /// No drive is offered.
    InTheWay(Vec<String>),
    /// Footage that Magvault took in is where the archive has to go, and this computer has no
    /// settings for it. It is no obstacle to clear.
    Archive(Vec<String>),
    /// Something the setup has no way for: what it is, in a line. Nothing is changed.
    Other(String),
}

/// How the setup's screens ended.
#[derive(Debug)]
pub enum End {
    /// Left; nothing more to open.
    Left,
    /// The server is ready: open it, with the password that was given (none as root).
    Ready(Option<crate::fieldset::Secret>),
}

/// Is this computer a server by its package, which waits for its setup? (A server set up by
/// hand has no such file.)
pub fn is_server() -> bool {
    has_role("server")
}

/// Is it a client by its package?
pub fn is_client() -> bool {
    has_role("client")
}

fn has_role(role: &str) -> bool {
    std::fs::read_to_string(ROLE_FILE).is_ok_and(|r| r.trim() == role)
}

/// Is there a Magvault from before the packages? Its own service still stands before the
/// package's; the update takes it away. Or it was updated before the settings moved too.
pub fn is_older() -> bool {
    Path::new(HAND_UNIT).exists() || settings_are_old()
}

/// This server's settings are where only an older one has them, and can move from there. Not
/// asked of the folder itself: who opens Magvault may not look into it.
fn settings_are_old() -> bool {
    let Ok(named) = std::fs::read_to_string(POINTER) else { return false };
    let named = named.trim();
    let ours = |uid: u32| crate::projects::user_name(uid) == ACCOUNT;
    is_server() && !named.is_empty() && named != config_dir() && can_move(Path::new(named), is_mounted, ours)
}

fn is_mounted(dir: &Path) -> bool {
    let at = |m: String| m.lines().any(|l| l.split(' ').nth(1).map(Path::new) == Some(dir));
    std::fs::read_to_string("/proc/self/mounts").is_ok_and(at)
}

/// Who will run a server that has no administrator yet (issue 90).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runs {
    /// The person who sits here.
    You,
    /// Somebody runs it already.
    Somebody(String),
    /// Opened as the archive's account or as root: these people administer the computer.
    OneOf(Vec<String>),
}

/// # Errors
/// The accounts of this computer cannot be read.
pub fn who_runs(user: &str) -> Result<Runs> {
    let (groups, accounts) = accounts()?;
    Ok(judge_runs(user, &groups, &accounts))
}

fn judge_runs(user: &str, groups: &str, accounts: &str) -> Runs {
    if ![ACCOUNT, "root"].contains(&user) {
        return Runs::You;
    }
    match administrators(groups, accounts).into_iter().next() {
        Some(who) => Runs::Somebody(who),
        None => Runs::OneOf(computer_admins(groups, accounts)),
    }
}

fn accounts() -> Result<(String, String)> {
    let read = |p: &str| std::fs::read_to_string(p).ctx(format!("cannot read {p}"));
    Ok((read("/etc/group")?, read("/etc/passwd")?))
}

/// May this person name the administrator: somebody who administers the computer, or the
/// archive's account, which asks who does?
pub fn may_name_one(user: &str) -> bool {
    accounts()
        .is_ok_and(|(g, a)| judge_runs(user, &g, &a) != Runs::You || computer_admins(&g, &a).iter().any(|w| w == user))
}

/// A server by its package that has no administrator. Accounts that cannot be read are not
/// "nobody".
pub fn is_unled() -> bool {
    is_server() && Path::new(POINTER).exists() && accounts().is_ok_and(|(g, a)| administrators(&g, &a).is_empty())
}

/// What is said of it.
pub const CLOSED: &str = "This server's drives, which hold everything Magvault keeps, are closed or not connected.";

/// This server was set up, and the drives its settings are on are closed or not connected.
pub fn drives_are_closed() -> bool {
    let named = std::fs::read_to_string(POINTER).is_ok_and(|p| p.trim() == config_dir());
    // By the mounts: who opens Magvault may not look into the folder itself.
    named && Path::new("/proc/self/mounts").exists() && !is_mounted(Path::new(&config_dir()))
}

/// Look.
///
/// # Errors
/// The drives cannot be listed.
pub fn look() -> Result<Found> {
    look_with(kept_here)
}

/// Look with root's eyes into the places where the archive goes; nothing is changed by it.
///
/// # Errors
/// The password was refused, or the drives cannot be listed.
pub fn look_inside(password: Option<Secret>) -> Result<Found> {
    let said = crate::zmag::helper::call_verb(&["setup-look".to_string()], password).0?;
    let lines = crate::zmag::helper::split_steps(&said).1;
    let kept: Option<Vec<_>> = lines.iter().filter(|l| !l.is_empty()).map(|l| in_the_way::read_line(l)).collect();
    let kept = kept.ok_or_else(|| Error::new("the look inside gave no answer that can be read; look again".into()))?;
    look_with(|_| Ok(kept))
}

fn look_with(kept: impl FnOnce(Option<&str>) -> Result<Vec<(Kept, Seen)>>) -> Result<Found> {
    if is_older() {
        return Ok(Found::Older);
    }
    // Never a new pool, or another server's, on a computer that has its own.
    if drives_are_closed() {
        return Ok(Found::Other(CLOSED.into()));
    }
    if is_unled() {
        return Ok(Found::Unled);
    }
    // The root helper would refuse it, with the words typed already.
    let named = if_there(POINTER)?;
    if ![String::new(), config_dir()].contains(&named.trim().to_string()) {
        return Ok(Found::Other(format!(
            "This server's Magvault has its settings in {}, and they cannot be read. The drive they are on may be closed or not connected.",
            named.trim()
        )));
    }
    let pools = match crate::cmd::Cmd::new(crate::zmag::tool("zfs"))
        .args(["list", "-H", "-d", "0", "-o", &format!("name,{TYPE_PROP}")])
        .c_locale()
        .timeout(crate::cmd::QUICK)
        .output()
    {
        // No pool at all says so on stderr; it is no error here.
        Ok(o) if o.status.success() => o.stdout_text(),
        Ok(o) => {
            let why = o.first_error_line().unwrap_or_default();
            return Ok(Found::Other(format!("ZFS, which keeps the drives, does not work on this computer: {why}")));
        }
        Err(e) => return Ok(Found::Other(format!("ZFS, which keeps the drives, is not there: {}", e.msg()))),
    };
    let found = judge(&pools, drives::list()?);
    let begun = pools.lines().find(is_marked).and_then(|l| l.split('\t').next());
    Ok(match found {
        Found::Other(_) => found,
        Found::Begun => blocked(&kept(begun)?)?.unwrap_or(found),
        _ => blocked(&kept(None)?)?.unwrap_or(found),
    })
}

/// A new Magvault on these drives, whatever else is on the others.
///
/// # Errors
/// The accounts or the mounts of this computer cannot be read.
pub fn new_on(raw: Vec<RawDrive>) -> Result<Found> {
    Ok(blocked(&kept_here(None)?)?.unwrap_or_else(|| of_empty(raw)))
}

/// How long the first screen counts the files that are in the way.
const COUNTED_IN: std::time::Duration = std::time::Duration::from_secs(2);

/// What is in the archive's places, by the rule that the root helper has too
/// (`shared/in_the_way.rs`); `own` is the pool of a setup that was begun.
fn kept_here(own: Option<&str>) -> Result<Vec<(Kept, Seen)>> {
    let mounts = crate::shared::rules::mounts(&if_there("/proc/self/mounts")?);
    let kept = in_the_way::kept(in_the_way::places(), &mounts, &if_there("/etc/fstab")?, own);
    Ok(in_the_way::counted(kept, COUNTED_IN))
}

/// What would stop the setup later on.
fn blocked(kept: &[(Kept, Seen)]) -> Result<Option<Found>> {
    Ok(judge_blocked(kept, in_the_way::missing_accounts(&if_there("/etc/passwd")?)))
}

/// The text of a file, empty when there is none.
fn if_there(path: &str) -> Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        read => read.ctx(format!("cannot read {path}")),
    }
}

/// An archive is not among the things to take away.
fn judge_blocked(kept: &[(Kept, Seen)], accounts: Vec<String>) -> Option<Found> {
    let line = |(k, s): &(Kept, Seen)| k.line(&if k.files { facts(*s) } else { String::new() });
    let lines: Vec<String> = kept.iter().map(line).chain(accounts).collect();
    match lines.is_empty() {
        true => None,
        false if kept.iter().any(|(k, _)| k.archive) => Some(Found::Archive(lines)),
        false => Some(Found::InTheWay(lines)),
    }
}

/// ` (1.2 TB, the newest from 3 May 2025)`.
fn facts(s: Seen) -> String {
    let least = if s.more { "at least " } else { "" };
    let newest = s.newest.map(|t| {
        let (y, m, d) = crate::time::local_date(crate::time::system_time_secs(t));
        format!(", the newest from {}", crate::time::date_text(y, m, d))
    });
    let facts = match s.files {
        0 if s.more => String::new(),
        0 => " (folders without files)".into(),
        _ => format!(" ({least}{}{})", crate::util::human(s.bytes), newest.unwrap_or_default()),
    };
    // A large folder is the likeliest to be footage.
    match (s.closed, s.more) {
        (true, _) => format!("{facts}, and {}", in_the_way::unseen("Magvault cannot look into all of it")),
        (_, true) => format!("{facts}, and {}", in_the_way::unseen("Magvault has not looked into all of it yet")),
        _ => facts,
    }
}

/// This line of an open pool says that it is a server's.
fn is_marked(line: &&str) -> bool {
    line.split_once('\t').is_some_and(|(name, mark)| mark == SERVER_VALUE && !valid_name(name))
}

/// What the open pools here (`name<TAB>mark`) and the drives come to.
fn judge(pools: &str, here: drives::Found) -> Found {
    let raw = here.raw;
    match pools.lines().filter(is_marked).count() {
        1 => return Found::Begun,
        0 => {}
        n => return Found::Other(format!("{n} pools on this computer say that they are a Magvault server's")),
    }
    let open = |name: &String| pools.lines().any(|l| l.split('\t').next() == Some(name));
    let closed: Vec<String> = here.pools.into_iter().filter(|p| is_pool_name(p) && !open(p)).collect();
    if !closed.is_empty() {
        return Found::Moved(closed, raw);
    }
    of_empty(raw)
}

/// What the empty drives alone come to.
pub fn of_empty(raw: Vec<RawDrive>) -> Found {
    match plan::Plan::of(raw.clone()).ready() {
        true => Found::Drives(raw),
        false => Found::TooFew(raw),
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use super::*;

    /// Six drives of 16 TB, a smaller one, in the order lsblk has them.
    pub fn drives() -> Vec<RawDrive> {
        let drive = |i: usize, size: u64, model: &str, serial: &str| RawDrive {
            name: format!("sd{}", char::from(b'b' + i as u8)),
            size,
            model: model.into(),
            serial: serial.into(),
            paths: Vec::new(),
            multipath: Default::default(),
            failing: false,
        };
        let serials = ["ZL2A1B7K", "ZL2A1C03", "ZL2A1F9Q", "ZL2A22MD", "ZL2A2H41", "ZL2A2K8E"];
        let mut all: Vec<RawDrive> =
            serials.iter().enumerate().map(|(i, s)| drive(i, 16_000_900_661_248, "ST16000NM000J", s)).collect();
        all.insert(2, drive(6, 4_000_787_030_016, "WDC WD40EFAX", "WX12D80"));
        all
    }

    pub fn begun() -> Found {
        judge("vault\tserver\n", drives::Found::default())
    }

    /// What the helper says of a moved pool.
    pub const MOVED: &str =
        "format: magvault-server/1\nhost: vault2\nseen: 1798128120\nversion: 0.9.2\nschema: SCHEMA\n\
        mags: 1204\nprojects: 14\nclients: 9\nuser: magvault 996\npool: vault\nid: 1234567890\ndrives: 6\n\
        health: ONLINE\nused: 17000000000000\nfree: 41000000000000\n";
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judge(pools: &str, raw: Vec<RawDrive>) -> Found {
        super::judge(pools, drives::Found { raw, ..Default::default() })
    }

    #[test]
    fn what_is_in_the_way_is_said_with_its_files_and_an_archive_apart() {
        let kept =
            |archive| (Kept { at: "/nowhere".into(), what: "a link".into(), archive, files: false }, Seen::default());
        assert_eq!(judge_blocked(&[], Vec::new()), None);
        let Some(Found::InTheWay(lines)) = judge_blocked(&[kept(false)], vec!["No account.".into()]) else { panic!() };
        assert_eq!(lines, ["Something is already kept at /nowhere: a link.", "No account."]);
        assert!(
            matches!(judge_blocked(&[kept(false), kept(true)], Vec::new()), Some(Found::Archive(l)) if l.len() == 2)
        );
        let newest = Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_746_273_600));
        let s = Seen { files: 3, bytes: 1_200_000_000_000, newest, more: true, closed: false };
        assert_eq!(facts(s), " (at least 1.2 TB, the newest from 3 May 2025), and Magvault has not looked into all of it yet: it may be footage");
        assert_eq!(facts(Seen { more: false, ..s }), " (1.2 TB, the newest from 3 May 2025)");
        let closed = facts(Seen { more: true, closed: true, ..Seen::default() });
        assert_eq!(closed, ", and Magvault cannot look into all of it: it may be footage");
    }

    #[test]
    fn a_closed_pool_with_a_servers_name_is_looked_at_before_a_drive_is_offered() {
        let of = |open: &str, on: &[&str]| {
            let pools = on.iter().map(|p| p.to_string()).collect();
            super::judge(open, drives::Found { raw: samples::drives(), pools, ..Default::default() })
        };
        assert!(matches!(of("", &["tank", "vault", "zmag-01"]), Found::Moved(p, d) if p == ["vault"] && d.len() == 7));
        assert!(matches!(of("vault\t-\n", &["vault"]), Found::Drives(_)), "it is open, and somebody else's");
        assert_eq!(of("vault\tserver\n", &["vault", "vault2"]), Found::Begun);
    }

    #[test]
    fn a_pool_with_the_mark_is_a_setup_to_go_on_with_and_no_drive_is_chosen_again() {
        assert_eq!(samples::begun(), Found::Begun);
        assert!(matches!(judge("", samples::drives()), Found::Drives(d) if d.len() == 7));
        // Pools of others and zmags are no setup.
        assert!(matches!(judge("tank\t-\nzmag-01\tzmag\n", samples::drives()), Found::Drives(_)));
        assert!(
            matches!(judge("a\tserver\nb\tserver\n", samples::drives()), Found::Other(w) if w.starts_with("2 pools"))
        );
    }

    #[test]
    fn who_runs_a_server_is_asked_only_of_the_people_who_administer_the_computer() {
        let accounts = "root:x:0:0::/root:/bin/bash\nmagvault:x:997:997::/home/magvault:/bin/bash\n\
            anna:x:1000:1000::/home/anna:/bin/bash\nben:x:1001:1001::/home/ben:/bin/bash\n\
            mg_sipho:x:40001:40001::/:/usr/bin/magvault\nrobot:x:1002:1002::/:/usr/sbin/nologin\n";
        let of = |user: &str, groups: &str| judge_runs(user, groups, accounts);
        let some = |who: &[&str]| Runs::OneOf(who.iter().map(|w| w.to_string()).collect());
        assert_eq!(of("anna", ""), Runs::You);
        let sudo = "sudo:x:27:ben,anna,magvault,mg_sipho,robot,gone\n";
        assert_eq!(of("magvault", sudo), some(&["anna", "ben"]));
        assert_eq!(of("root", "sudo:x:27:anna\n"), some(&["anna"]));
        assert_eq!(of("magvault", "sudo:x:27:\n"), some(&[]));
        assert_eq!(of("magvault", "magvault-admins:x:990:gone,ben\n"), Runs::Somebody("ben".into()));
    }

    #[test]
    fn one_drive_or_two_of_different_sizes_are_too_few() {
        let d = samples::drives();
        assert!(matches!(judge("", d[..1].to_vec()), Found::TooFew(d) if d.len() == 1));
        assert!(matches!(judge("", d[1..3].to_vec()), Found::TooFew(d) if d.len() == 2));
        assert!(matches!(judge("", Vec::new()), Found::TooFew(_)));
    }
}
