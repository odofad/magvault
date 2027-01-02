//! Who sent a request to serve, and how the log and the database name them.

use crate::access::came::Came;

/// Who sent a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sender {
    /// The account serve runs as, from its own spool.
    Admin { uid: u32, name: String },
    /// Any other local account (or the admin's, from the producers' spool).
    Producer { uid: u32, name: String },
    /// A computer, from its key's folder, and whose account the request is of; `None` for a
    /// key of before those accounts.
    Client { label: String, came: Option<Came> },
    /// A program on this server, from its own folder in the inbox (D36).
    Program { uid: u32, name: String },
    /// A program on another machine, from its reader key's folder in the mailbox (D36).
    Reader { label: String },
}

impl Sender {
    /// A stable id, for comparing senders (D41's claims): `uid:<n>` or `key:<label>`. An
    /// account renamed, or missing from `/etc/passwd`, keeps its id.
    pub fn id(&self) -> String {
        match self {
            Sender::Admin { uid, .. } | Sender::Producer { uid, .. } | Sender::Program { uid, .. } => {
                crate::claims::Holder::account_id(*uid)
            }
            // No label is both a client's and a reader's.
            Sender::Client { label, .. } | Sender::Reader { label } => format!("key:{label}"),
        }
    }
}

/// How a program's sender begins as text; an account's name has no space in it.
const PROGRAM: &str = "program ";
const READER: &str = "reader key ";

/// Did a program (on this server, or by its reader key) send this, by its sender's text?
pub fn is_program(by: &str) -> bool {
    by.starts_with(PROGRAM) || by.starts_with(READER)
}

/// As the log and the database's `created_by` show it: the account's name (`uid <n>` when
/// it has none), `Sipho Ncube on sipho-laptop` (PLAN.md D83) or `client key <label>`, `program <account>` or `reader key <label>`.
impl std::fmt::Display for Sender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Sender::Admin { name, .. } | Sender::Producer { name, .. } => f.write_str(name),
            Sender::Client { came: Some(came), .. } => came.fmt(f),
            Sender::Client { label, came: None } => write!(f, "client key {label}"),
            Sender::Program { name, .. } => write!(f, "{PROGRAM}{name}"),
            Sender::Reader { label } => write!(f, "{READER}{label}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sender_shows_its_name_and_compares_by_a_stable_id() {
        let a = Sender::Producer { uid: 1001, name: "naledi".into() };
        let renamed = Sender::Producer { uid: 1001, name: "uid 1001".into() };
        assert_eq!((a.to_string(), a.id()), ("naledi".to_string(), "uid:1001".to_string()));
        assert_eq!(a.id(), renamed.id(), "the same account, renamed or not in /etc/passwd");
        let came = Came { person: "Sipho Ncube".into(), computer: "ws".into() };
        let p = Sender::Client { label: "ws".into(), came: Some(came) };
        assert_eq!((p.to_string(), p.id()), ("Sipho Ncube on ws".to_string(), "key:ws".to_string()));
        let k = Sender::Client { label: "dit-a".into(), came: None };
        assert_eq!((k.to_string(), k.id()), ("client key dit-a".to_string(), "key:dit-a".to_string()));
    }
}
