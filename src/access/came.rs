//! Who something came from over the network, as a record keeps it (PLAN.md D83): the person,
//! then the computer; a computer that several people use, or one that joined the old way, alone.
//! The person is told by the account the file belongs to, which the system sets, and never by
//! what a client writes. The names are kept as they were that day.

use super::{Kind, User};
use crate::config::Config;
use crate::error::Context;
use crate::log::Log;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Came {
    /// Empty for a computer of several people.
    pub person: String,
    /// Empty: not known, as for a mag taken in before this was kept.
    pub computer: String,
}

impl Came {
    /// The computer alone, by its key's label.
    pub fn from_computer(label: &str) -> Came {
        Came { person: String::new(), computer: label.into() }
    }

    /// By the account `number` that a file from the computer `label` belongs to; `None` when
    /// it is nobody's of `users`: a key of before those accounts.
    pub fn by_account(users: &[User], number: u32, label: &str) -> Option<Came> {
        let u = users.iter().find(|u| u.number == number)?;
        Some(match u.kind {
            Kind::Person => Came { person: u.name.clone(), computer: label.into() },
            Kind::Shared => Came::from_computer(&u.name),
        })
    }

    /// Who sent a mag from the computer `label`: whose account `marker`, the request to take
    /// it in, is of.
    pub fn sent(cfg: &Config, log: &Log, marker: &Path, label: &str) -> Came {
        use std::os::unix::fs::MetadataExt;
        let owner = std::fs::symlink_metadata(marker).ctx(format!("cannot read {}", marker.display()));
        let users = super::read(&cfg.dir);
        let known = users.and_then(|u| Ok(Came::by_account(&u, owner?.uid(), label)));
        let known = known.unwrap_or_else(|e| {
            // The mag comes in all the same: its computer is known.
            log.warn("ingest", &format!("who sent a mag from {label} is not known: {}", e.msg()));
            None
        });
        known.unwrap_or_else(|| Came::from_computer(label))
    }

    pub fn is_known(&self) -> bool {
        !self.computer.is_empty()
    }

    /// `taken in by Sipho Ncube on sipho-laptop`, `taken in on Field cart`.
    pub fn taken_in(&self) -> String {
        if self.person.is_empty() {
            return format!("taken in on {}", self.computer);
        }
        format!("taken in by {self}")
    }
}

/// `Sipho Ncube on sipho-laptop`, `Field cart`.
impl std::fmt::Display for Came {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.person.is_empty() {
            return f.write_str(&self.computer);
        }
        write!(f, "{} on {}", self.person, self.computer)
    }
}

#[cfg(test)]
mod tests {
    use super::super::person;
    use super::*;

    #[test]
    fn the_account_says_who_and_a_shared_computer_has_nobody() {
        let sipho = User { name: "Sipho Ncube".into(), ..person("mg_sipho_ncube", 40_001) };
        let cart = User { name: "Field cart".into(), kind: Kind::Shared, ..person("mg_field_cart", 40_002) };
        // Who lost their access keeps their name in what is recorded.
        let gone = User { name: "Anna".into(), gone: true, ..person("mg_anna", 40_003) };
        let users = [sipho, cart, gone];
        let of = |number, label| Came::by_account(&users, number, label).map(|c| (c.taken_in(), c.to_string()));
        let is = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(
            of(40_001, "sipho-laptop"),
            is("taken in by Sipho Ncube on sipho-laptop", "Sipho Ncube on sipho-laptop")
        );
        assert_eq!(of(40_002, "cart"), is("taken in on Field cart", "Field cart"));
        assert_eq!(of(40_003, "ws"), is("taken in by Anna on ws", "Anna on ws"));
        assert_eq!(of(995, "dit-a"), None, "the shared account of before");
        assert_eq!(Came::from_computer("dit-a").taken_in(), "taken in on dit-a");
        assert!(!Came::default().is_known());
    }
}
