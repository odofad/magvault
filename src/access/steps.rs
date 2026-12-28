//! Giving access, changing it and taking it away, as steps in their order: the root helper's
//! ([`super::root`]) and serve's (requests). A step that did not work stops the rest, and
//! starting again goes over the ones that are done.
//!
//! In: the key comes last, so that nobody logs in to something half made. Out: the account is
//! shut first, by root, and what it runs is ended.

use super::root::{Folders, Root};
use super::{Kind, User};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::fieldset::Secret;
use crate::keys::Key;
use crate::projects::Request;
use crate::shared::access_rules::{valid_number, valid_shown};
use crate::zmag::helper::{run_logged, Op};
use std::os::unix::fs::MetadataExt;
use std::time::Duration;

/// One step.
#[derive(Debug, Clone)]
pub enum Step {
    Root(Root),
    Ask(Request),
}

/// Who takes them, and with what.
pub struct Hands<'a> {
    pub cfg: &'a Config,
    /// The person's account, for the log.
    pub by: &'a str,
    /// `None`: root needs none, or the bridge holds it.
    pub password: Option<Secret>,
    /// How long to wait for serve's answer.
    pub wait: Duration,
}

impl Hands<'_> {
    /// # Errors
    /// The first step that did not work, in its own words.
    pub fn take(&self, steps: &[Step]) -> Result<()> {
        for step in steps {
            match step {
                Step::Root(root) => {
                    let op = Op::Access(root.clone());
                    run_logged(self.cfg, &op, self.by, self.password.clone()).map_err(|f| Error::new(f.msg))?;
                }
                Step::Ask(r) => drop(crate::projects::run(self.cfg, r, self.wait)?),
            }
        }
        Ok(())
    }

    /// `u`, an administrator, gets the password `new`, which they typed.
    ///
    /// # Errors
    /// sudo or the root helper refused, in its own words.
    pub fn set_password(&self, u: &User, new: &Secret) -> Result<()> {
        let op = Op::Access(Root::Password(u.clone()));
        let both = Secret::with_new(self.password.as_ref(), new);
        run_logged(self.cfg, &op, self.by, Some(both)).map(drop).map_err(|f| Error::new(f.msg))
    }
}

/// Before the first code: the door, and what every client reads.
///
/// # Errors
/// The server has no event folder.
pub fn ready(cfg: &Config) -> Result<Vec<Step>> {
    Ok(vec![Step::Root(Root::Ready(Folders::of(cfg)?))])
}

/// A computer of `u` is let in, with the public key it made; `u` may be new, too.
///
/// # Errors
/// The server has no event folder, or something of it is no name or key.
pub fn let_in(cfg: &Config, u: &User, label: &str, public: &str) -> Result<Vec<Step>> {
    let account = u.account.clone();
    Ok(vec![
        Step::Root(Root::Make { account: account.clone(), number: u.number }),
        Step::Root(Root::Computer { account, label: label.into(), at: Folders::of(cfg)? }),
        Step::Root(Root::May(u.clone())),
        Step::Ask(Request::access_keep(u)?),
        Step::Ask(Request::computer_add(&u.account, label, public)?),
    ])
}

/// What `u` may do is changed to this.
///
/// # Errors
/// `by`, who asks, would stop being an administrator.
pub fn change(u: &User, by: &str) -> Result<Vec<Step>> {
    if u.account == by && !u.admin {
        crate::bail!("another administrator has to take that from you");
    }
    Ok(vec![Step::Root(Root::May(u.clone())), Step::Ask(Request::access_keep(u)?)])
}

/// The access of `u` ends.
///
/// # Errors
/// It is the one who asks.
pub fn take_away(u: &User, by: &str) -> Result<Vec<Step>> {
    if u.account == by {
        crate::bail!("another administrator has to take your access away");
    }
    let root = Root::End { account: u.account.clone() };
    Ok(vec![Step::Root(root), Step::Ask(Request::access_end(&u.account)?)])
}

/// The computer `label` of `u` cannot log in any more. Their other computers keep their keys;
/// what still runs ends, as nothing tells which of them it came from, and they connect again by
/// themselves. Root comes first too, so that a wrong password changes nothing.
///
/// # Errors
/// It is no name of a computer.
pub fn take_computer(u: &User, label: &str) -> Result<Vec<Step>> {
    let logins = || Step::Root(Root::Logins { account: u.account.clone() });
    Ok(vec![logins(), Step::Ask(Request::key_revoke(label)?), logins()])
}

/// Somebody new, as they are written down. `accounts` is /etc/passwd: an account that an
/// earlier try left there is taken again with its number.
///
/// # Errors
/// No account can be made of the name, or the numbers have run out.
pub fn newcomer(users: &[User], accounts: &str, name: &str, kind: Kind) -> Result<User> {
    if !valid_shown(name) {
        crate::bail!("a name is one line, without |, of at most 64 letters");
    }
    if let Some(u) = users.iter().find(|u| !u.gone && u.name.to_lowercase() == name.to_lowercase()) {
        crate::bail!("{} has access already", u.name);
    }
    let account = super::new_account(users, name)?;
    let here: Vec<(&str, u32)> = accounts
        .lines()
        .filter_map(|l| {
            let mut f = l.split(':');
            Some((f.next()?, f.nth(1)?.parse().ok()?))
        })
        .collect();
    let left = here.iter().find(|(a, n)| *a == account && valid_number(*n)).map(|(_, n)| *n);
    let taken = users.iter().map(|u| u.number).chain(here.iter().map(|(_, n)| *n));
    let number = left
        .or_else(|| super::next_number(taken))
        .ok_or_else(|| Error::new("there is no number left for another account".into()))?;
    let (y, m, d) = crate::time::local_date(crate::time::now_secs());
    let since = format!("{y:04}-{m:02}-{d:02}");
    Ok(User { account, number, kind, producer: false, admin: false, gone: false, since, name: name.into() })
}

/// What a computer that calls itself `wanted` is called here: that, or with a number after it
/// when it is another's. Its folders outlive a key, so they count too.
///
/// # Errors
/// The folders cannot be looked at.
pub fn free_label(cfg: &Config, keys: &[Key], u: &User, wanted: &str) -> Result<String> {
    let mut places = vec![crate::layout::CLIENT_SPOOL.at(cfg)];
    places.extend(cfg.paths.event_folder.as_ref().map(|e| e.join(crate::layout::INBOX)));
    let free = |label: &str| -> Result<bool> {
        if keys.iter().any(|k| k.label == label && k.account.as_ref() != Some(&u.account)) {
            return Ok(false);
        }
        for dir in &places {
            match std::fs::symlink_metadata(dir.join(label)) {
                Ok(m) if m.uid() != u.number => return Ok(false),
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    crate::bail!("cannot see whether {label} is taken: {e}")
                }
                _ => {}
            }
        }
        Ok(true)
    };
    for n in 1..100 {
        let label = if n == 1 { wanted.to_string() } else { format!("{wanted}-{n}") };
        if free(&label)? {
            return Ok(label);
        }
    }
    crate::bail!("there are a hundred computers called {wanted} here; give this one another name")
}

#[cfg(test)]
mod tests {
    use super::super::person;
    use super::*;
    use crate::keys::fixtures::ED_B;

    fn order(steps: &[Step]) -> Vec<String> {
        let one = |s: &Step| match s {
            Step::Root(r) => r.args()[0].clone(),
            Step::Ask(r) => r.action.to_string(),
        };
        steps.iter().map(one).collect()
    }

    #[test]
    fn a_key_comes_last_on_the_way_in_and_root_first_on_the_way_out() {
        let s = crate::testkit::server("access-steps");
        let u = person("mg_thabo", 40_001);
        assert_eq!(
            order(&let_in(&s.cfg, &u, "ws", ED_B).unwrap()),
            ["access-add", "access-computer", "access-flags", "access-keep", "computer-add"]
        );
        assert_eq!(order(&change(&u, "mg_anna").unwrap()), ["access-flags", "access-keep"]);
        assert_eq!(order(&take_away(&u, "mg_anna").unwrap()), ["access-gone", "access-end"]);
        assert_eq!(
            order(&take_computer(&u, "ws").unwrap()),
            ["access-logins", "key-revoke", "access-logins"],
            "nothing from it comes in between"
        );
        assert!(take_away(&u, "mg_thabo").is_err() && change(&u, "mg_thabo").is_err(), "never oneself");
        assert!(change(&User { admin: true, ..u }, "mg_thabo").is_ok());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_newcomer_gets_a_number_nobody_had_and_a_half_made_account_is_finished() {
        let old = User { gone: true, name: "Thabo".into(), ..person("mg_thabo", 40_004) };
        let accounts = "root:x:0:0::/:/bin/sh\nmg_other:x:40007:40007::/:/x\nmg_sipho:x:40002:40002::/:/x\n";
        let all = [old];
        let of = |name: &str| newcomer(&all, accounts, name, Kind::Person);
        let thabo = of("Thabo").unwrap();
        assert_eq!((thabo.account.as_str(), thabo.number), ("mg_thabo_2", 40_008));
        assert_eq!(of("Sipho").unwrap().number, 40_002, "an earlier try stopped half way");
        assert!(of("a | b").is_err() && of("").is_err());
        let here = [person("mg_john", 40_000)];
        assert!(newcomer(&here, "", "john", Kind::Person).unwrap_err().msg().contains("already"));
    }

    #[test]
    fn a_computer_gets_a_label_that_is_nobody_elses() {
        let s = crate::testkit::server("access-label");
        let mut u = person("mg_thabo", crate::sys::own_ids().0);
        let mut keys = Vec::new();
        let label = |keys: &[Key], u: &User| free_label(&s.cfg, keys, u, "ws").unwrap();
        assert_eq!(label(&keys, &u), "ws");
        std::fs::create_dir_all(crate::layout::CLIENT_SPOOL.at(&s.cfg).join("ws")).unwrap();
        assert_eq!(label(&keys, &u), "ws", "its own folder");
        let (kind, blob) = crate::keys::parse_public(ED_B).unwrap();
        keys.push(Key { label: "ws".into(), kind, blob, reads: None, account: Some(u.account.clone()) });
        assert_eq!(label(&keys, &u), "ws", "let in again");
        keys[0].account = None;
        assert_eq!(label(&keys, &u), "ws-2");
        keys.clear();
        u.number += 1;
        assert_eq!(label(&keys, &u), "ws-2", "the folder of somebody who has gone");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
