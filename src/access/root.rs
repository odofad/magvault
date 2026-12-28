//! What the root helper does for the accounts of the people and the computers that have access
//! (`magvault-helper access-…`; src/bin/magvault-helper/access.rs): each as its verb, its
//! arguments and its words. [`super::steps`] says which come when.

use super::User;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::util::full_path;

/// One root action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Root {
    /// The door, sshd's lines, and what every client may read.
    Ready(Folders),
    Make {
        account: String,
        number: u32,
    },
    Computer {
        account: String,
        label: String,
        at: Folders,
    },
    /// In and out of the two groups.
    May(User),
    End {
        account: String,
    },
    /// What the account runs, but for the login that asks.
    Logins {
        account: String,
    },
    /// The password an administrator uses here; the helper reads it from its input.
    Password(User),
}

/// The folders as the helper takes them: config, where each client uploads, event folder, proxies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders([String; 4]);

impl Folders {
    /// # Errors
    /// The server has no event folder.
    pub fn of(cfg: &Config) -> Result<Folders> {
        let p = &cfg.paths;
        let events = p.event_folder.as_ref().ok_or_else(|| {
            Error::new("this server has no event folder, which computers of people with access need".into())
        })?;
        let uploads = crate::layout::CLIENT_SPOOL.at(cfg);
        Ok(Folders([&cfg.dir, &uploads, events, &p.proxies].map(|d| full_path(d))))
    }
}

impl Root {
    /// The helper's verb and arguments.
    pub fn args(&self) -> Vec<String> {
        let (verb, words, at): (_, Vec<String>, _) = match self {
            Root::Ready(at) => ("access-setup", vec![], Some(at)),
            Root::Make { account, number } => ("access-add", vec![account.clone(), number.to_string()], None),
            Root::Computer { account, label, at } => {
                ("access-computer", vec![account.clone(), label.clone()], Some(at))
            }
            Root::May(u) => {
                let word = |on: bool, w: &str| if on { w } else { "-" }.to_string();
                ("access-flags", vec![u.account.clone(), word(u.producer, "producer"), word(u.admin, "admin")], None)
            }
            Root::End { account } => ("access-gone", vec![account.clone()], None),
            Root::Logins { account } => ("access-logins", vec![account.clone()], None),
            Root::Password(u) => ("access-password", vec![u.account.clone()], None),
        };
        let at = at.map(|f| f.0.to_vec()).unwrap_or_default();
        std::iter::once(verb.to_string()).chain(words).chain(at).collect()
    }

    /// For the password prompt and the log.
    pub fn what(&self) -> String {
        match self {
            Root::Ready(_) => "Letting people in".into(),
            Root::Make { account, .. } => format!("Making the account {account}"),
            Root::Computer { account, label, .. } => format!("Making the folders of {label} for {account}"),
            Root::May(u) => format!("Setting what {} may do", u.name),
            Root::End { account } => format!("Taking the access of {account} away"),
            Root::Logins { account } => format!("Ending what {account} runs"),
            Root::Password(u) => format!("Setting the password of {}", u.name),
        }
    }

    /// When it worked.
    pub fn done(&self) -> String {
        match self {
            Root::Ready(_) => "this server can let people in".into(),
            Root::Make { account, .. } => format!("the account {account} is there"),
            Root::Computer { label, .. } => format!("{label} has its folders"),
            Root::May(u) => format!("{} {}", u.name, super::may(u)),
            Root::End { account } => format!("{account} cannot log in any more, and nothing of theirs runs"),
            Root::Logins { account } => format!("what {account} ran is ended"),
            Root::Password(u) => format!("{} has a password of their own now", u.name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::person;
    use super::*;

    #[test]
    fn each_is_a_verb_the_helper_knows() {
        let s = crate::testkit::server("access-root");
        let at = Folders::of(&s.cfg).unwrap();
        let u = User { producer: true, ..person("mg_thabo", 40_001) };
        let (account, label) = (u.account.clone(), "ws".to_string());
        let all = [
            Root::Ready(at.clone()),
            Root::Make { account: account.clone(), number: u.number },
            Root::Computer { account: account.clone(), label, at },
            Root::May(u.clone()),
            Root::Logins { account: account.clone() },
            Root::End { account },
            Root::Password(u),
        ];
        let helper = include_str!("../bin/magvault-helper/access.rs");
        for r in &all {
            assert!(helper.contains(&format!("\"{}\" =>", r.args()[0])), "{r:?}");
            assert!(!r.what().is_empty() && !r.done().is_empty());
        }
        assert_eq!((all[0].args().len(), all[2].args().len()), (5, 7));
        // Where the gate looks for them (`gate --spool`).
        assert!(all[2].args()[4].ends_with("/.incoming/.clients"), "{:?}", all[2].args());
        assert_eq!(all[1].args(), ["access-add", "mg_thabo", "40001"]);
        assert_eq!(all[3].args(), ["access-flags", "mg_thabo", "producer", "-"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
