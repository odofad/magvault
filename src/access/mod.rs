//! Who has access to this server (PLAN.md D32, D72): the people and the shared computers, each
//! with an account of the system. The record is `users.txt` in the config folder, which only
//! serve writes; its rules are in [`crate::shared::access_rules`], where the root helper has
//! them too. The accounts themselves are made and taken away by the root helper.

pub mod came;
pub mod root;
pub mod steps;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::readers::parse_group;
pub use crate::shared::access_rules::{account_for, next_number, Kind, User};
use crate::shared::access_rules::{check, parse, render, valid_account, FILE};
use crate::shared::setup_rules::{ADMINS, DOOR_SHUT, PRODUCERS};
use crate::textfile::atomic_write_mode;
use std::path::{Path, PathBuf};

pub fn path(config: &Path) -> PathBuf {
    config.join(FILE)
}

/// Everybody who has access, and those who had. Nobody, where no one was let in yet.
///
/// # Errors
/// The file cannot be read, or a line of it is wrong.
pub fn read(config: &Path) -> Result<Vec<User>> {
    let p = path(config);
    match std::fs::read_to_string(&p) {
        Ok(text) => parse(&text).map_err(Error::new),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => crate::bail!("cannot read {}: {e}", p.display()),
    }
}

/// serve: keep an account, a new one or one that changed. A name and a number stay together
/// for good.
///
/// # Errors
/// No such account can be, the name or the number is another's, or the file cannot be written.
pub fn keep(cfg: &Config, u: &User) -> Result<()> {
    check(u).map_err(|why| Error::new(format!("{}: {why}", u.account)))?;
    let mut all = read(&cfg.dir)?;
    match all.iter_mut().find(|x| x.account == u.account || x.number == u.number) {
        Some(x) if x.account != u.account || x.number != u.number => {
            crate::bail!("{} ({}) was {}'s", u.account, u.number, x.name)
        }
        Some(x) => *x = u.clone(),
        None => all.push(u.clone()),
    }
    atomic_write_mode(&path(&cfg.dir), render(&all).as_bytes(), crate::layout::SHARED_FILE)
}

/// serve: the access of `account` ends; its line stays, marked.
///
/// # Errors
/// It has none, or the file cannot be written.
pub fn end(cfg: &Config, account: &str) -> Result<User> {
    let Some(mut u) = read(&cfg.dir)?.into_iter().find(|u| u.account == account && !u.gone) else {
        crate::bail!("{account} has no access here");
    };
    (u.gone, u.producer, u.admin) = (true, false, false);
    keep(cfg, &u)?;
    Ok(u)
}

/// What somebody may do, for a sentence.
pub fn may(u: &User) -> &'static str {
    match (u.producer, u.admin) {
        (_, true) => "may run this server",
        (true, false) => "may manage projects",
        (false, false) => "may dump cards and log",
    }
}

/// Is this the account of a person here who runs the server? The system's group says so.
pub fn is_admin(account: &str) -> bool {
    valid_account(account) && crate::readers::in_group(account, ADMINS)
}

/// Why no computer can be let in here, when sshd would turn them away.
///
/// # Errors
/// The root helper's note cannot be read.
pub fn door_shut() -> Result<Option<String>> {
    match std::fs::read_to_string(DOOR_SHUT) {
        Ok(why) => Ok(Some(why.trim().to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::new(format!("{DOOR_SHUT} cannot be read: {e}"))),
    }
}

/// Who may change projects: the accounts in the system's groups of the producers and of the
/// administrators. Only root changes a group, so it is asked and not `users.txt`. The root
/// helper makes both on this computer: the file is the whole answer.
///
/// # Errors
/// The groups cannot be read; that is not "nobody".
pub fn producers() -> Result<Vec<String>> {
    let text = std::fs::read_to_string("/etc/group")
        .map_err(|e| Error::new(format!("cannot read who is a producer: /etc/group: {e}")))?;
    Ok(producers_in(&text))
}

fn producers_in(groups: &str) -> Vec<String> {
    let of = |name: &str| groups.lines().find(|l| l.split(':').next() == Some(name)).and_then(parse_group);
    let mut all: Vec<String> = [PRODUCERS, ADMINS].into_iter().filter_map(of).flat_map(|(_, m)| m).collect();
    all.retain(|a| valid_account(a));
    all
}

/// The account of somebody new: their name's, with a number after it when that was somebody
/// else's (`mg_john_2`), also one who has gone.
///
/// # Errors
/// Nothing of the name can be in an account's name.
pub fn new_account(users: &[User], name: &str) -> Result<String> {
    let first = account_for(name);
    if first.is_empty() {
        crate::bail!("{name:?} has no letter from a to z; write the name in those");
    }
    let taken = |a: &String| users.iter().any(|u| &u.account == a);
    let more = (2..).map(|n| {
        let tail = format!("_{n}");
        let room = 32 - tail.len();
        format!("{}{tail}", first.chars().take(room).collect::<String>().trim_end_matches(['_', '-']))
    });
    Ok(std::iter::once(first.clone()).chain(more).find(|a| !taken(a)).unwrap_or_default())
}

/// Somebody of a test, with no flag.
#[cfg(test)]
pub fn person(account: &str, number: u32) -> User {
    User {
        account: account.into(),
        number,
        kind: Kind::Person,
        producer: false,
        admin: false,
        gone: false,
        since: "2026-12-28".into(),
        name: "John".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::person as john;
    use super::*;
    use crate::shared::access_rules::FIRST;

    #[test]
    fn a_producer_is_in_one_of_the_two_groups_and_has_such_an_account() {
        let groups = "root:x:0:\nmagvault-admins:x:987:anna,mg_anna\nmagvault-producers:x:986:mg_thabo\n\
                      my-magvault-producers:x:9:mg_x\n";
        assert_eq!(producers_in(groups), ["mg_thabo", "mg_anna"]);
        assert!(producers_in("root:x:0:\n").is_empty());
    }

    #[test]
    fn a_second_john_is_never_the_first_one() {
        let s = crate::testkit::server("access-keep");
        assert_eq!(read(&s.cfg.dir).unwrap(), []);
        let first = john("mg_john", FIRST);
        keep(&s.cfg, &first).unwrap();
        keep(&s.cfg, &User { gone: true, ..first.clone() }).unwrap();
        let all = read(&s.cfg.dir).unwrap();
        assert!(all.len() == 1 && all[0].gone, "the line stays");
        assert_eq!(new_account(&all, "John").unwrap(), "mg_john_2");
        assert!(new_account(&all, "?").is_err());
        assert!(keep(&s.cfg, &john("mg_john", FIRST + 1)).is_err(), "another number");
        assert!(keep(&s.cfg, &john("mg_jane", FIRST)).is_err(), "another name");
        assert!(keep(&s.cfg, &john("root", 0)).is_err());
        assert_eq!(read(&s.cfg.dir).unwrap(), all);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_long_name_still_gets_its_number() {
        let long = "a".repeat(40);
        let first = new_account(&[], &long).unwrap();
        let second = new_account(&[john(&first, FIRST)], &long).unwrap();
        assert!(second.len() == 32 && second.ends_with("_2"), "{second}");
    }
}
