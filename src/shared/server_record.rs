//! What a server says of itself on its own pool (PLAN.md D18, D19, D69): `server.txt` in the
//! config folder. serve writes it; another computer that the drives are moved to reads it,
//! to say what they hold and to give the files to its own accounts, whose numbers differ.
//!
//! Standard library only, no `crate::` paths: it compiles inside both binaries.

pub const FORMAT: &str = "magvault-server/1";
pub const FILE: &str = "server.txt";

/// The accounts and the groups whose numbers stand on the files of an archive.
pub const USERS: [&str; 3] = ["magvault", "magvaultclient", "magvaultreader"];
pub const GROUPS: [&str; 10] = [
    "magvault",
    "magvault-spool",
    "magvault-producer",
    "magvault-bins",
    "magvault-admins",
    "magvault-clients",
    "magvault-readers",
    "magvault-library",
    "magvaultclient",
    "magvaultreader",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// The computer's name, and when serve last wrote here (seconds since 1970).
    pub host: String,
    pub seen: i64,
    /// The program that wrote it, and its database's schema.
    pub version: String,
    pub schema: i64,
    pub mags: u64,
    pub projects: u64,
    /// The keys other computers come in with.
    pub clients: u64,
    /// Name and number.
    pub users: Vec<(String, u32)>,
    pub groups: Vec<(String, u32)>,
}

impl Record {
    pub fn render(&self) -> String {
        let r = self;
        let mut s = format!(
            "format: {FORMAT}\nhost: {}\nseen: {}\nversion: {}\nschema: {}\nmags: {}\nprojects: {}\nclients: {}\n",
            r.host, r.seen, r.version, r.schema, r.mags, r.projects, r.clients
        );
        for (kind, all) in [("user", &r.users), ("group", &r.groups)] {
            all.iter().for_each(|(name, id)| s.push_str(&format!("{kind}: {name} {id}\n")));
        }
        s
    }

    /// Read one; it comes from drives of another computer, so only what is known is taken:
    /// plain characters, the accounts above, and no number of root's.
    ///
    /// # Errors
    /// It is no such file, or one of a newer Magvault.
    pub fn parse(text: &str) -> Result<Record, String> {
        let mut r = Record::default();
        let mut lines = text.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim(), v.trim()));
        match lines.next() {
            Some(("format", FORMAT)) => {}
            Some(("format", other)) if other.starts_with("magvault-server/") => {
                return Err("it was written by a newer Magvault".into())
            }
            _ => return Err(format!("{FILE} is not what a Magvault server writes")),
        }
        for (key, v) in lines {
            let number = || v.parse::<u64>().unwrap_or_default();
            match key {
                "host" => r.host = plain(v),
                "seen" => r.seen = v.parse().unwrap_or_default(),
                "version" => r.version = plain(v),
                "schema" => r.schema = v.parse().unwrap_or_default(),
                "mags" => r.mags = number(),
                "projects" => r.projects = number(),
                "clients" => r.clients = number(),
                "user" => r.users.extend(account(v, &USERS)),
                "group" => r.groups.extend(account(v, &GROUPS)),
                _ => {}
            }
        }
        Ok(r)
    }
}

fn plain(v: &str) -> String {
    v.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+')).take(64).collect()
}

fn account(v: &str, known: &[&str]) -> Option<(String, u32)> {
    let (name, id) = v.split_once(' ')?;
    let id = id.trim().parse().ok().filter(|id| *id != 0)?;
    known.contains(&name).then(|| (name.to_string(), id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_reads_back_and_takes_nothing_it_does_not_know() {
        let r = Record {
            host: "vault2".into(),
            seen: 1_798_243_200,
            version: "0.9.2".into(),
            schema: 19,
            mags: 1204,
            projects: 14,
            clients: 9,
            users: vec![("magvault".into(), 996)],
            groups: vec![("magvault".into(), 996), ("magvault-spool".into(), 990)],
        };
        assert_eq!(Record::parse(&r.render()), Ok(r.clone()));
        let more = format!("{}user: root 5\nuser: magvault 0\nuser: magvault\ngroup: sudo 27\nlater: x\n", r.render());
        assert_eq!(Record::parse(&more), Ok(r), "not root, and no account of others");
        assert_eq!(Record::parse("format: magvault-server/1\nhost: a\x1b[2Jb c\n").unwrap().host, "a2Jbc");
        assert!(Record::parse("format: magvault-server/2\n").unwrap_err().contains("newer"));
        assert!(Record::parse("").is_err() && Record::parse("host: x\n").is_err());
    }
}
