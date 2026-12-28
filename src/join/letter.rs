//! What a new computer and the administrator's screen say to each other through the join gate:
//! `key: value` lines under a version line, with an empty line after each letter.

use crate::error::{Error, Result};
use crate::keys::parse_public;
use crate::textfile::{parse_config, version_line, versioned};

const FORMAT: &str = "magvault-join/1";
/// More than any letter has.
pub const LONGEST: u64 = 4096;

/// The new computer's: what it calls itself, and the public key it made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Knock {
    pub computer: String,
    /// `<type> <base64>`.
    pub public: String,
}

impl Knock {
    pub fn text(&self) -> String {
        format!("{}computer: {}\npublic_key: {}\n\n", version_line(FORMAT), self.computer, self.public)
    }

    /// # Errors
    /// It is not such a letter, or the key is not a public key.
    pub fn parse(text: &str) -> Result<Knock> {
        let kv = parse_config(versioned(text, FORMAT).map_err(Error::new)?);
        let (kind, blob) = parse_public(&value(&kv, "public_key"))?;
        Ok(Knock { computer: label(&value(&kv, "computer")), public: format!("{kind} {blob}") })
    }
}

/// The server's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The administrator looks at the words now; the proof that the server knows the code.
    Wait { proof: String },
    /// Let in: the account to log in as, and what this computer is called here.
    In { account: String, label: String },
    /// Another computer had the code first.
    Used,
    /// The administrator said no, or left.
    Refused,
}

impl Answer {
    pub fn text(&self) -> String {
        let says = match self {
            Answer::Wait { proof } => format!("answer: wait\nproof: {proof}\n"),
            Answer::In { account, label } => format!("answer: in\naccount: {account}\nlabel: {label}\n"),
            Answer::Used => "answer: used\n".into(),
            Answer::Refused => "answer: refused\n".into(),
        };
        format!("{}{says}\n", version_line(FORMAT))
    }

    /// # Errors
    /// It is not such a letter.
    pub fn parse(text: &str) -> Result<Answer> {
        let kv = parse_config(versioned(text, FORMAT).map_err(Error::new)?);
        Ok(match value(&kv, "answer").as_str() {
            "wait" => Answer::Wait { proof: value(&kv, "proof") },
            "in" => Answer::In { account: value(&kv, "account"), label: value(&kv, "label") },
            "used" => Answer::Used,
            "refused" => Answer::Refused,
            other => crate::bail!("the server answered {other:?}"),
        })
    }

    /// Nothing comes after it.
    pub fn is_last(&self) -> bool {
        !matches!(self, Answer::Wait { .. })
    }
}

fn value(kv: &[(String, String)], key: &str) -> String {
    kv.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default()
}

/// A computer's name as the label of its folders and its key: `Thabo's Laptop.local` is
/// `thabo-s-laptop`. It comes from a computer nobody knows yet, so nothing else gets through.
pub fn label(name: &str) -> String {
    let mut s = String::new();
    for c in name.split('.').next().unwrap_or_default().chars() {
        match c.to_ascii_lowercase() {
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => s.push(c),
            _ if s.is_empty() || s.ends_with('-') => {}
            _ => s.push('-'),
        }
    }
    let s: String = s.chars().take(28).collect();
    match s.trim_end_matches('-') {
        "" => "computer".into(),
        s if crate::layout::ROLES.contains(&s) => format!("{s}-computer"),
        s => s.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::fixtures::ED_B;

    #[test]
    fn the_letters_read_back_and_a_strange_one_does_not() {
        let k = Knock { computer: "ws-one".into(), public: ED_B.into() };
        assert_eq!(Knock::parse(&k.text()).unwrap(), k);
        for a in [
            Answer::Wait { proof: "00ff".into() },
            Answer::In { account: "mg_thabo".into(), label: "ws-one".into() },
            Answer::Used,
            Answer::Refused,
        ] {
            assert_eq!(Answer::parse(&a.text()).unwrap(), a);
        }
        assert!(Knock::parse("computer: x\n").is_err() && Answer::parse("format: magvault-join/2\n").is_err());
        assert!(Knock::parse(&k.text().replace("ssh-ed25519", "restrict")).is_err());
        assert!(Answer::parse(&Answer::Used.text().replace("used", "root")).is_err());
    }

    #[test]
    fn a_strangers_name_becomes_a_label() {
        assert_eq!(label("Thabo's Laptop.local"), "thabo-s-laptop");
        for (name, is) in
            [("", "computer"), ("../../etc", "computer"), ("\u{1b}[2J", "2j"), ("admin", "admin-computer")]
        {
            assert_eq!(label(name), is, "{name:?}");
        }
        assert!(crate::gate::client_label(&label(&"x-".repeat(60))));
    }
}
