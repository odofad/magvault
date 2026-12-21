//! The people list (PLAN.md D39): `people.txt` (`magvault-people/1`) in the config folder.
//! Admins and producers add names on the server, through serve (`person-add`), and correct
//! them (`person-rename`), each logged with the account. Each person has a fixed id: a mag's
//! camera operator and a clip's people point to it, so a corrected name reaches all of them.
//! Nobody adds a name from the field: an unknown person goes into Notes.
//!
//! A name is one spelling, unique in any letter case: letters, digits, spaces and `-`, `'`
//! or `.`, at most 48 characters (a clip's name carries it, with `-` for the spaces).

use crate::config::Config;
use crate::error::Result;
use crate::layout::{List, SHARED_FILE};
use crate::textfile::{atomic_write_mode, version_line, versioned};
use std::path::{Path, PathBuf};

pub const PEOPLE_FORMAT: &str = "magvault-people/1";
pub const PEOPLE_FILE: &str = "people.txt";
/// The longest name, so a clip name stays readable.
pub const PERSON_MAX: usize = 48;
const COLUMNS: &str = "id | name | added_at | added_by";

/// One person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// A UUID, fixed for good.
    pub id: String,
    pub name: String,
    pub added_at: String,
    pub added_by: String,
}

/// The server's list file.
pub fn people_path(cfg: &Config) -> PathBuf {
    cfg.dir.join(PEOPLE_FILE)
}

/// A name as typed: runs of spaces become one; then letters, digits, spaces, `-`, `'` and
/// `.` only, at most [`PERSON_MAX`] characters.
///
/// # Errors
/// Why the name cannot be a person's.
pub fn person_name(typed: &str) -> std::result::Result<String, String> {
    let name = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("a person needs a name".into());
    }
    if name.chars().count() > PERSON_MAX {
        return Err(format!("{name:?} is longer than {PERSON_MAX} characters"));
    }
    if let Some(c) = name.chars().find(|c| !(c.is_alphanumeric() || " -'.".contains(*c))) {
        return Err(format!("{name:?} has {c:?}: a name has letters, digits, spaces and - ' . only"));
    }
    Ok(name)
}

/// Whether two names are the same person's (letter case does not count).
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

pub fn render_people(list: &[Person]) -> String {
    let mut out = format!("{}# {COLUMNS}\n", version_line(PEOPLE_FORMAT));
    for p in list {
        out.push_str(&format!("{} | {} | {} | {}\n", p.id, p.name, p.added_at, p.added_by));
    }
    out
}

/// The list, or why it cannot be read: a bad line is said, not skipped.
///
/// # Errors
/// A newer version, or a line that is not a person.
pub fn parse_people(text: &str) -> std::result::Result<Vec<Person>, String> {
    let body = versioned(text, PEOPLE_FORMAT)?;
    let mut out: Vec<Person> = Vec::new();
    for (i, line) in body.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |why: &str| format!("{PEOPLE_FILE} line {}: {why}", i + 1);
        let f: Vec<&str> = line.split(" | ").collect();
        let [id, name, at, by] = f.as_slice() else {
            return Err(bad("needs 4 fields: id | name | added_at | added_by"));
        };
        if !crate::util::uuid_ok(id) {
            return Err(bad("the id is not a UUID"));
        }
        if person_name(name).as_deref() != Ok(*name) {
            return Err(bad("the name is not as Magvault writes it"));
        }
        if let Some(p) = out.iter().find(|p| p.id == *id || same(&p.name, name)) {
            return Err(bad(&format!("{} is on the list twice", p.name)));
        }
        out.push(Person {
            id: id.to_string(),
            name: name.to_string(),
            added_at: at.to_string(),
            added_by: by.to_string(),
        });
    }
    Ok(out)
}

/// The server's people: none yet when the file does not exist.
///
/// # Errors
/// The file cannot be read, or is not a list.
pub fn people(cfg: &Config) -> Result<Vec<Person>> {
    read_people(&people_path(cfg))
}

fn read_people(path: &Path) -> Result<Vec<Person>> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_people(&text).map_err(crate::error::Error::new),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => crate::bail!("cannot read {}: {e}", path.display()),
    }
}

/// The person with this id, or this name in any letter case.
pub fn find_person<'a>(list: &'a [Person], key: &str) -> Option<&'a Person> {
    list.iter().find(|p| p.id == key).or_else(|| list.iter().find(|p| same(&p.name, key)))
}

/// serve, for `person-add`: a new person with a new id. Refused when the name is on the
/// list already in any letter case.
///
/// # Errors
/// A bad or known name, or the file cannot be written.
pub fn add_person(cfg: &Config, typed: &str, by: &str, now: &str) -> Result<String> {
    let name = person_name(typed).map_err(crate::error::Error::new)?;
    let mut list = people(cfg)?;
    if let Some(p) = list.iter().find(|p| same(&p.name, &name)) {
        crate::bail!("{} is on the list already; two people need names that tell them apart", p.name);
    }
    let id = crate::util::uuid_v4()?;
    list.push(Person { id, name: name.clone(), added_at: now.into(), added_by: by.into() });
    list.sort_by_key(|p| p.name.to_lowercase());
    write(cfg, &list)?;
    Ok(format!("person {name} added"))
}

/// serve, for `person-rename`: the person `id` gets a corrected name; everything that points
/// to them shows it.
///
/// # Errors
/// No such person, a bad name or another person's, or the file cannot be written.
pub fn rename_person(cfg: &Config, id: &str, typed: &str) -> Result<String> {
    let name = person_name(typed).map_err(crate::error::Error::new)?;
    let mut list = people(cfg)?;
    if let Some(other) = list.iter().find(|p| p.id != id && same(&p.name, &name)) {
        crate::bail!("{} is another person on the list", other.name);
    }
    let Some(p) = list.iter_mut().find(|p| p.id == id) else { crate::bail!("no person with the id {id}") };
    if p.name == name {
        crate::bail!("{name} has that name already");
    }
    let old = std::mem::replace(&mut p.name, name.clone());
    list.sort_by_key(|p| p.name.to_lowercase());
    write(cfg, &list)?;
    Ok(format!("person {old} is now {name}"))
}

/// serve: the list for clients (`.results/people.txt`, gate `people`).
///
/// # Errors
/// The list cannot be read or the copy written.
pub fn publish(cfg: &Config, results: &Path) -> Result<()> {
    let list = people(cfg)?;
    crate::textfile::publish(results, List::People.file_name(), &render_people(&list))
}

/// The server's file, readable by serve's group (producers list it with `magvault people`).
fn write(cfg: &Config, list: &[Person]) -> Result<()> {
    atomic_write_mode(&people_path(cfg), render_people(list).as_bytes(), SHARED_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn a_name_is_one_spelling_of_letters_digits_and_a_few_marks() {
        assert_eq!(person_name("  Zoë   O'Brien-Smith ").unwrap(), "Zoë O'Brien-Smith");
        assert_eq!(person_name("Dr. J. Mwangi 2").unwrap(), "Dr. J. Mwangi 2");
        for (typed, why) in [("", "needs a name"), ("Anna_K", "'_'"), ("A | B", "'|'"), (&"x".repeat(49), "longer")] {
            assert!(person_name(typed).unwrap_err().contains(why), "{typed}");
        }
    }

    #[test]
    fn people_are_added_once_renamed_by_id_and_published() {
        let s = testkit::server("lists-people");
        assert!(people(&s.cfg).unwrap().is_empty(), "no file yet: none");
        assert_eq!(
            add_person(&s.cfg, "John  Smith", "wium", "2026-12-21T09:00:00Z").unwrap(),
            "person John Smith added"
        );
        add_person(&s.cfg, "Anna Kirui", "producer-anna", "t").unwrap();
        let e = add_person(&s.cfg, "john smith", "x", "t").unwrap_err().into_msg();
        assert!(e.starts_with("John Smith is on the list already"), "{e}");
        let list = people(&s.cfg).unwrap();
        assert_eq!(list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Anna Kirui", "John Smith"], "sorted");
        assert!(crate::util::uuid_ok(&list[1].id));
        let john = list[1].id.clone();
        assert_eq!(rename_person(&s.cfg, &john, "John Smyth").unwrap(), "person John Smith is now John Smyth");
        let list = people(&s.cfg).unwrap();
        assert_eq!(find_person(&list, &john).map(|p| p.name.as_str()), Some("John Smyth"), "the id stays");
        assert_eq!(find_person(&list, "anna kirui").map(|p| p.added_by.as_str()), Some("producer-anna"));
        assert!(rename_person(&s.cfg, &john, "Anna Kirui").unwrap_err().msg().contains("another person"));
        assert!(rename_person(&s.cfg, &john, "John Smyth").unwrap_err().msg().contains("has that name already"));
        assert!(rename_person(&s.cfg, "cce28b9f-0000-4000-8000-000000000001", "X").is_err(), "no such id");
        let results = s.root.join("results");
        std::fs::create_dir_all(&results).unwrap();
        publish(&s.cfg, &results).unwrap();
        let text = std::fs::read_to_string(results.join(PEOPLE_FILE)).unwrap();
        assert!(text.starts_with("format: magvault-people/1\n# id | name | added_at | added_by\n"), "{text}");
        assert_eq!(parse_people(&text).unwrap(), list);
        use std::os::unix::fs::PermissionsExt;
        for f in [results.join(PEOPLE_FILE), people_path(&s.cfg)] {
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o640, "{}", f.display());
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn serve_adds_and_renames_a_person_from_a_request() {
        use crate::projects::Request;
        let s = testkit::server("lists-people-apply");
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        let add = Request::person_add("John Smith").unwrap();
        let (said, _) = crate::projects::apply(&s.cfg, &s.db, &log, &add, "producer-anna").unwrap();
        assert_eq!(said, "person John Smith added");
        let id = people(&s.cfg).unwrap()[0].id.clone();
        let rename = Request::person_rename(&id, "John Smyth").unwrap();
        let (said, _) = crate::projects::apply(&s.cfg, &s.db, &log, &rename, "wium").unwrap();
        assert_eq!(said, "person John Smith is now John Smyth");
        assert_eq!(people(&s.cfg).unwrap()[0].added_by, "producer-anna", "a rename keeps who added them");
        let no_id = Request::person_rename("John", "X").unwrap();
        assert!(Request::parse(&no_id.render()).unwrap_err().msg().contains("needs the person's id"));
        assert!(!crate::projects::RequestAction::PersonRename.is_admin_only(), "producers correct names too");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_bad_people_list_is_said_not_skipped() {
        let id = "cce28b9f-0000-4000-8000-000000000001";
        for (text, why) in [
            ("format: magvault-people/1\nAnna | t | w\n".to_string(), "needs 4 fields"),
            ("format: magvault-people/1\nnot-a-uuid | Anna | t | w\n".to_string(), "not a UUID"),
            (format!("format: magvault-people/1\n{id} | Anna  K | t | w\n"), "not as Magvault writes it"),
            (format!("format: magvault-people/1\n{id} | Anna | t | w\n{id} | Ben | t | w\n"), "on the list twice"),
            ("format: magvault-people/2\n".to_string(), "this build reads magvault-people/1"),
        ] {
            assert!(parse_people(&text).unwrap_err().contains(why), "{text}");
        }
    }
}
