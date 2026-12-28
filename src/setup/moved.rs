//! A Magvault found on drives that were moved here (PLAN.md D19, D69; issue 34, journey 2):
//! what the root helper's look says of it, and what a person reads of that.

use crate::db::SCHEMA_VERSION;
use crate::error::{Error, Result};
use crate::fieldset::Secret;
use crate::shared::server_record::Record;
use crate::util::{count, human};

/// What the drives hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moved {
    pub record: Record,
    pub pool: String,
    /// The pool's own number: what is opened, whatever its name.
    pub id: String,
    pub drives: usize,
    /// As ZFS says it: `ONLINE`, `DEGRADED`.
    pub health: String,
    pub used: u64,
    pub free: u64,
}

impl Moved {
    pub(crate) fn parse(said: &str) -> Result<Moved> {
        let record = Record::parse(said).map_err(Error::new)?;
        let get = |key: &str| {
            let mut lines = said.lines().filter_map(|l| l.split_once(": "));
            lines.find(|(k, _)| *k == key).map(|(_, v)| v.trim().to_string()).unwrap_or_default()
        };
        let number = |key: &str| get(key).parse().unwrap_or_default();
        Ok(Moved {
            record,
            pool: get("pool"),
            id: get("id"),
            drives: get("drives").parse().unwrap_or_default(),
            health: get("health"),
            used: number("used"),
            free: number("free"),
        })
    }

    pub fn is_well(&self) -> bool {
        self.health == "ONLINE"
    }

    /// Why this version cannot take it.
    pub fn refusal(&self) -> Option<String> {
        (self.record.schema > SCHEMA_VERSION).then(|| {
            format!(
                "It was made by a newer Magvault ({}) than the one on this computer ({}). Update Magvault here first.",
                self.record.version,
                env!("CARGO_PKG_VERSION")
            )
        })
    }

    /// The lines about it: a name, and what it says.
    pub fn facts(&self) -> Vec<(&'static str, String)> {
        let r = &self.record;
        let health = if self.is_well() { "healthy" } else { "a drive is missing or failing; it can be replaced later" };
        let seen = crate::time::when(r.seen);
        let mut made = format!("Magvault {}", r.version);
        if r.schema < SCHEMA_VERSION {
            made.push_str(&format!(" · this is {}, which brings the database up to date", env!("CARGO_PKG_VERSION")));
        }
        let holds = format!(
            "{} · {} · {} · {} free of {}",
            count(r.mags, "mag"),
            count(r.projects, "project"),
            count(r.clients, "client"),
            human(self.free),
            human(self.free + self.used)
        );
        vec![
            ("Pool", format!("{} · {health}", count(self.drives, "drive"))),
            ("Last ran on", format!("{} · until {seen}", r.host)),
            ("Holds", holds),
            ("Made by", made),
        ]
    }
}

/// Look what the drives hold; nothing on them is changed.
///
/// # Errors
/// The password was refused, or it is no Magvault that can be taken over: why.
pub fn look(password: Option<Secret>) -> Result<Moved> {
    let said = crate::zmag::helper::call_verb(&["moved-look".to_string()], password).0?;
    Moved::parse(&crate::zmag::helper::split_steps(&said).1.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::samples;

    #[test]
    fn what_the_helper_says_is_read_and_a_newer_one_is_refused() {
        let m = Moved::parse(&samples::MOVED.replace("SCHEMA", "18")).unwrap();
        assert_eq!((m.pool.as_str(), m.id.as_str(), m.drives, m.is_well()), ("vault", "1234567890", 6, true));
        assert_eq!(m.refusal(), None);
        let facts: Vec<String> = m.facts().into_iter().map(|(_, says)| says).collect();
        assert_eq!(facts[0], "6 drives · healthy");
        assert!(facts[1].starts_with("vault2 · until 24 Dec 2026"), "{}", facts[1]);
        assert!(facts[2].contains("14 projects · 9 clients · 41.0 TB free of 58.0 TB"), "{}", facts[2]);
        assert!(facts[3].contains("brings the database up to date"), "{}", facts[3]);
        assert!(Moved::parse(&samples::MOVED.replace("SCHEMA", "999")).unwrap().refusal().unwrap().contains("newer"));
        assert!(Moved::parse("nothing").is_err());
    }
}
