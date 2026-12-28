//! `magvault access …` on the server (PLAN.md D32, D72), admin only: who has access, letting
//! a person or a computer in with a code, what they may do, and taking it away. The steps are
//! the Access screen's ([`crate::access::steps`], [`crate::join`]).

use super::args::{confirmed, Cli};
use super::zmags_root::{password, read_hidden};
use crate::access::root::Root;
use crate::access::steps::{self, Hands};
use crate::access::{self, Kind, User};
use crate::config::Config;
use crate::error::Result;
use crate::fieldset::Secret;
use crate::join::door::{Door, Guest, Place, Seen};
use crate::join::scrypt::SLOW;
use crate::keys::{self, Key};
use crate::shared::access_rules::password_refusal;
use crate::zmag::helper::Op;
use crate::{projects, util};

/// `magvault access --help`.
pub(super) const HELP: &str = "\
magvault access — the people and the computers that have access (server, admin)

Everybody has an account of their own on the server, for all their computers. A computer is
let in with a code that works once, for 15 minutes; both screens then show the same three
words. The Access screen does all of this too.

USAGE
  magvault access [list]                 who has access, what they may do, their computers
  magvault access add <name> [--producer] [--admin]
                                         somebody new, and their first computer
  magvault access add <name> --shared    a computer that several people use
  magvault access computer <account>     another computer for somebody with access
  magvault access may <account> [--producer] [--admin]
                                         what somebody may do from now on; everybody may
                                         dump cards and log
  magvault access password <account>     the password of an administrator, which they type
                                         themselves: to run this server they need one
  magvault access remove <account> [--yes]
                                         none of their computers can log in any more (asks)
  magvault access remove <account> --computer <name> [--yes]
                                         only this computer cannot, as when it is lost (asks)
  --producer            may manage projects
  --admin               may run this server
  --wait <seconds>      how long to wait for serve's answer (default 30)

Making the code, a change and taking access away ask your password, and are logged.

EXAMPLE
  magvault access add \"Thabo Nkosi\" --producer
";

/// What was ticked for somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct May {
    producer: bool,
    admin: bool,
}

/// Server `magvault access …`.
pub(super) fn server_access(cfg: &Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let may = May { producer: cli.flag(&["--producer"]), admin: cli.flag(&["--admin"]) };
    let kind = if cli.flag(&["--shared"]) { Kind::Shared } else { Kind::Person };
    let one = cli.take("--computer");
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    let by = super::common::require_admin(cfg, projects::NOT_ADMIN_KEYS)?;
    let users = access::read(&cfg.dir)?;
    let mut hands = Hands { cfg, by: &by, password: None, wait };
    let words = cli.positional.clone();
    match words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] | ["list"] => super::common::print_lines(lines(&users, &keys::read(&cfg.dir)?)),
        ["add", name @ ..] if !name.is_empty() => {
            if kind == Kind::Shared && (may.producer || may.admin) {
                bail!("a shared computer dumps cards and logs; only a person may do more");
            }
            let accounts =
                crate::error::Context::ctx(std::fs::read_to_string("/etc/passwd"), "cannot read /etc/passwd")?;
            let u = steps::newcomer(&users, &accounts, &name.join(" "), kind)?;
            let_one_in(&mut hands, &User { producer: may.producer, admin: may.admin, ..u })
        }
        ["computer", account] => let_one_in(&mut hands, active(&users, account)?),
        ["may", account] => {
            let u = User { producer: may.producer, admin: may.admin, ..active(&users, account)?.clone() };
            if u.kind == Kind::Shared && (u.producer || u.admin) {
                bail!("{} is a shared computer; only a person may do more", u.name);
            }
            let steps = steps::change(&u, &by)?;
            hands.password = password(&Op::Access(Root::May(u.clone())))?;
            hands.take(&steps)?;
            println!("{} {}", util::esc(&u.name), access::may(&u));
            Ok(())
        }
        ["password", account] => own_password(&mut hands, active(&users, account)?),
        ["remove", account] if one.is_some() => {
            let (u, label) = (active(&users, account)?, one.unwrap_or_default());
            let steps = take_one(cfg, u, &label)?;
            confirmed(yes, &format!("{label} cannot log in any more; {} keeps their access", util::esc(&u.name)))?;
            hands.password = password(&Op::Access(Root::Logins { account: u.account.clone() }))?;
            hands.take(&steps)?;
            println!("{label} cannot log in any more");
            Ok(())
        }
        ["remove", account] => {
            let u = active(&users, account)?;
            let steps = steps::take_away(u, &by)?;
            confirmed(yes, &format!("{} loses all access; their logging and notes stay", util::esc(&u.name)))?;
            hands.password = password(&Op::Access(Root::End { account: u.account.clone() }))?;
            hands.take(&steps)?;
            println!("{} has no access any more", util::esc(&u.name));
            Ok(())
        }
        _ => bail!("access: wrong arguments (see `magvault access --help`)"),
    }
}

/// The computer `label` of `u` is taken away; it has to be one of theirs.
fn take_one(cfg: &Config, u: &User, label: &str) -> Result<Vec<steps::Step>> {
    if !keys::read(&cfg.dir)?.iter().any(|k| k.label == label && k.account.as_ref() == Some(&u.account)) {
        bail!("{} has no computer {:?} (see `magvault access`)", util::esc(&u.name), util::esc(label));
    }
    steps::take_computer(u, label)
}

fn active<'a>(users: &'a [User], account: &str) -> Result<&'a User> {
    match users.iter().find(|u| u.account == account && !u.gone) {
        Some(u) => Ok(u),
        None => bail!("{:?} has no access here (see `magvault access`)", util::esc(account)),
    }
}

/// They type it twice, then the one who runs this command types their own.
fn own_password(hands: &mut Hands<'_>, u: &User) -> Result<()> {
    if !u.admin {
        bail!("{} does not run this server, and needs no password", util::esc(&u.name));
    }
    let op = Op::Access(Root::Password(u.clone()));
    // Two passwords in a script's input could be taken for one another.
    if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        bail!("they type the new password on the keyboard; nothing was changed");
    }
    let new = new_password("New password: ")?;
    if let Some(why) = password_refusal(&new.0) {
        bail!("{why}; nothing was changed");
    }
    if new_password("The same again: ")?.0 != new.0 {
        bail!("these were not the same; nothing was changed");
    }
    hands.password = password(&op)?;
    hands.set_password(u, &new)?;
    println!("{} has a password for this server now", util::esc(&u.name));
    Ok(())
}

fn new_password(ask: &str) -> Result<Secret> {
    eprint!("{ask}");
    let typed = read_hidden();
    eprintln!();
    typed
}

/// A code for a computer of `u`, and the wait for it.
fn let_one_in(hands: &mut Hands<'_>, u: &User) -> Result<()> {
    let place = Place::here(hands.cfg)?;
    let ready = steps::ready(hands.cfg)?;
    hands.password = password(&Op::Access(Root::Ready(crate::access::root::Folders::of(hands.cfg)?)))?;
    hands.take(&ready)?;
    let mut door = Door::open(place, &std::env::current_exe()?, SLOW)?;
    println!("On the new computer, open Magvault and type:");
    let (name, address) = util::reached_at();
    println!("  Server  {name}");
    if let Some(ip) = address {
        println!("          (if that is not found: {ip})");
    }
    println!("  Code    {}", door.code());
    println!("The code works once, for 15 minutes. Waiting for the computer …");
    let guest = wait_for(&mut door)?;
    if let Some(old) = crate::join::key_of_before(hands.cfg, &guest)? {
        println!("When it is let in, the way it joined before, as {old}, ends.");
    }
    if !same_words(&guest)? {
        crate::join::turn_away(&mut door, &guest, hands)?;
        bail!("it was not let in; if the words were not the same, somebody else typed the code: make a new one");
    }
    let label = crate::join::admit(&mut door, &guest, u, hands)?;
    println!("{label} is let in, for {} ({})", util::esc(&u.name), u.account);
    Ok(())
}

fn wait_for(door: &mut Door) -> Result<Guest> {
    loop {
        match door.look()? {
            Seen::Came(guest) => return Ok(guest),
            Seen::TooLate => bail!("no computer came in 15 minutes; the code works no more"),
            Seen::Nothing | Seen::Left => std::thread::sleep(std::time::Duration::from_millis(300)),
        }
    }
}

fn same_words(guest: &Guest) -> Result<bool> {
    println!("{} has come.", guest.computer);
    println!("  {}", guest.words);
    crate::out::confirm(&format!("Does the screen of {} show the same three words?", guest.computer))
}

/// The list as text.
fn lines(users: &[User], keys: &[Key]) -> Vec<String> {
    let mut out = Vec::new();
    for u in users.iter().filter(|u| !u.gone) {
        let shared = if u.kind == Kind::Shared { ", a shared computer" } else { "" };
        out.push(format!("{:<28}{:<24}{}{shared}", u.name, u.account, access::may(u)));
        out.extend(keys.iter().filter(|k| k.account.as_ref() == Some(&u.account)).map(|k| format!("  {}", k.label)));
    }
    if out.is_empty() {
        out.push("nobody has an account of their own yet (magvault access add <name>)".into());
    }
    let old = keys.iter().filter(|k| k.account.is_none()).count();
    if old > 0 {
        out.push(format!("{} joined the old way; see `magvault keys`", util::count(old, "computer")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::fixtures::ED_A;

    #[test]
    fn the_list_has_who_is_here_and_their_computers() {
        let thabo = User { producer: true, name: "Thabo Nkosi".into(), ..access::person("mg_thabo", 40_001) };
        let gone = User { gone: true, ..access::person("mg_john", 40_002) };
        let (kind, blob) = keys::parse_public(ED_A).unwrap();
        let key = Key { label: "ws-one".into(), kind, blob, reads: None, account: Some("mg_thabo".into()) };
        let old = Key { label: "cart".into(), account: None, ..key.clone() };
        let l = lines(&[thabo, gone], &[key, old]);
        assert_eq!(l.len(), 3, "{l:?}");
        assert!(l[0].contains("Thabo Nkosi") && l[0].ends_with("may manage projects"));
        assert!(l[1] == "  ws-one" && l[2].starts_with("1 computer joined the old way"));
        assert!(lines(&[], &[])[0].contains("nobody"));
        assert!(active(&[access::person("mg_x", 40_003)], "mg_y").is_err());
    }
}
