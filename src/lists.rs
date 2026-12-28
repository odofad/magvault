//! The shared lists people pick from (PLAN.md D37, D39): `locations.txt`
//! (`magvault-locations/1`, here) and `people.txt` ([`people`]), in the config folder. They
//! are added to on the server only, through serve: the admin's and the producers' requests
//! (`location-add`, `location-retire`, `person-add`, `person-rename`), each logged with the
//! account. serve publishes each list for clients (gate `locations`, `people`), which keep
//! a copy for offline work. Nobody types a value where a list exists: ingest and Logging
//! pick from it. The animals are a fixed list Magvault ships ([`species`]).
//!
//! A location is spelt once, already in folder form: letters, digits and `-` (a space typed
//! becomes `-`), at most 24 characters, unique in any letter case. It is never renamed once
//! a mag folder carries it: a correction is a new name, and the old one is retired (hidden
//! from pickers, still valid for the mags that have it). One made in the field joins it with
//! its mag, until a producer answers ([`places`]).

use crate::config::Config;
use crate::error::Result;
use crate::layout::{List, SHARED_FILE};
use crate::textfile::{atomic_write_mode, version_line, versioned};
use std::path::{Path, PathBuf};

pub mod people;
pub mod places;
pub mod species;
pub use people::{find_person, people, person_name, Person};
pub use species::Species;

/// `/2` has places from the field, and merged ones.
pub const LOCATIONS_FORMAT: &str = "magvault-locations/2";
const LOCATIONS_FORMAT_1: &str = "magvault-locations/1";
pub const LOCATIONS_FILE: &str = "locations.txt";
/// The longest location (D37), so a folder name stays readable.
pub const LOCATION_MAX: usize = 24;
const COLUMNS: &str = "name | state | added_at | added_by";

/// A list entry's state: offered in pickers, or not any more (kept for the mags that have it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    InUse,
    /// Typed in the field, and offered: a producer confirms it or merges it ([`places`]).
    FromField,
    Retired,
    /// It was another place of the list.
    MergedInto(String),
}

/// How the list file says that a place was merged, before the other one's name.
const MERGED: &str = "merged into ";

impl State {
    fn parse(s: &str) -> Option<State> {
        if let Some(into) = s.strip_prefix(MERGED) {
            return (location_name(into).as_deref() == Ok(into)).then(|| State::MergedInto(into.into()));
        }
        [State::InUse, State::FromField, State::Retired].into_iter().find(|v| v.to_string() == s)
    }
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            State::InUse => f.pad("in use"),
            State::FromField => f.pad("from the field"),
            State::Retired => f.pad("retired"),
            State::MergedInto(into) => f.pad(&format!("{MERGED}{into}")),
        }
    }
}

/// One location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub name: String,
    pub state: State,
    pub added_at: String,
    pub added_by: String,
}

impl Location {
    /// Offered in pickers.
    pub fn in_use(&self) -> bool {
        matches!(self.state, State::InUse | State::FromField)
    }

    /// The place it was merged into.
    pub fn merged_into(&self) -> Option<&str> {
        match &self.state {
            State::MergedInto(into) => Some(into),
            State::InUse | State::FromField | State::Retired => None,
        }
    }
}

/// The server's list file.
pub fn locations_path(cfg: &Config) -> PathBuf {
    cfg.dir.join(LOCATIONS_FILE)
}

/// A location as typed, in folder form: spaces become `-`; then only letters, digits and
/// `-`, not at either end, at most [`LOCATION_MAX`] characters.
///
/// # Errors
/// Why the name cannot be a location.
pub fn location_name(typed: &str) -> std::result::Result<String, String> {
    let name = typed.split_whitespace().collect::<Vec<_>>().join("-");
    if name.is_empty() {
        return Err("a location needs a name".into());
    }
    if name.chars().count() > LOCATION_MAX {
        return Err(format!("{name:?} is longer than {LOCATION_MAX} characters"));
    }
    if let Some(c) = name.chars().find(|c| !(c.is_ascii_alphanumeric() || *c == '-')) {
        return Err(format!("{name:?} has {c:?}: a location has letters, digits and - only"));
    }
    if name.starts_with('-') || name.ends_with('-') || name.contains("--") {
        return Err(format!("{name:?}: a - only goes between words"));
    }
    Ok(name)
}

pub fn render_locations(list: &[Location]) -> String {
    let mut out = format!("{}# {COLUMNS}\n", version_line(LOCATIONS_FORMAT));
    for l in list {
        out.push_str(&format!("{} | {} | {} | {}\n", l.name, l.state, l.added_at, l.added_by));
    }
    out
}

/// The list, or why it cannot be read: a list is a contract, so a bad line is said, not
/// skipped (an operator's location would otherwise vanish from the picker unnoticed).
///
/// # Errors
/// A newer version, or a line that is not a location.
pub fn parse_locations(text: &str) -> std::result::Result<Vec<Location>, String> {
    let body = versioned(text, LOCATIONS_FORMAT_1).or_else(|_| versioned(text, LOCATIONS_FORMAT))?;
    let mut out: Vec<Location> = Vec::new();
    for (i, line) in body.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |why: &str| format!("{LOCATIONS_FILE} line {}: {why}", i + 1);
        let f: Vec<&str> = line.split(" | ").collect();
        let [name, state, at, by] = f.as_slice() else {
            return Err(bad("needs 4 fields: name | state | added_at | added_by"));
        };
        let name = location_name(name).map_err(|e| bad(&e))?;
        if name != *f.first().unwrap_or(&"") {
            return Err(bad("the name is not in folder form"));
        }
        let state = State::parse(state)
            .ok_or_else(|| bad("state is `in use`, `from the field`, `retired` or `merged into <location>`"))?;
        if out.iter().any(|l| l.name.eq_ignore_ascii_case(&name)) {
            return Err(bad(&format!("{name} is on the list twice")));
        }
        out.push(Location { name, state, added_at: at.to_string(), added_by: by.to_string() });
    }
    Ok(out)
}

/// The server's locations: none yet when the file does not exist.
///
/// # Errors
/// The file cannot be read, or is not a list.
pub fn locations(cfg: &Config) -> Result<Vec<Location>> {
    read_locations(&locations_path(cfg))
}

pub(crate) fn read_locations(path: &Path) -> Result<Vec<Location>> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_locations(&text).map_err(crate::error::Error::new),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => crate::bail!("cannot read {}: {e}", path.display()),
    }
}

/// A location on the list, offered or retired (a retired one is still valid for the mags
/// that have it).
pub fn find<'a>(list: &'a [Location], name: &str) -> Option<&'a Location> {
    list.iter().find(|l| l.name == name)
}

/// serve, for `location-add`: the name in folder form joins the list. Refused when the
/// name is on it already in any letter case, retired or not.
///
/// # Errors
/// A bad or known name, or the file cannot be written.
/// `now` is the time of the request, as serve writes it (`2026-12-21T09:00:00Z`).
pub fn add_location(cfg: &Config, typed: &str, by: &str, now: &str) -> Result<String> {
    let name = location_name(typed).map_err(crate::error::Error::new)?;
    let mut list = locations(cfg)?;
    if let Some(l) = list.iter().find(|l| l.name.eq_ignore_ascii_case(&name)) {
        let why = if l.in_use() { "is on the list" } else { "was retired; a retired name is not taken again" };
        crate::bail!("location {} {why}", l.name);
    }
    list.push(Location { name: name.clone(), state: State::InUse, added_at: now.into(), added_by: by.into() });
    list.sort_by_key(|l| l.name.to_lowercase());
    write(cfg, &list)?;
    Ok(format!("location {name} added"))
}

/// serve, for `location-retire`: hidden from pickers from now on; mags that have it keep it.
///
/// # Errors
/// Not on the list, retired already, or the file cannot be written.
pub fn retire_location(cfg: &Config, name: &str) -> Result<String> {
    let mut list = locations(cfg)?;
    let Some(l) = list.iter_mut().find(|l| l.name == name) else { crate::bail!("no location {name:?} on the list") };
    if !l.in_use() {
        crate::bail!("location {name} is retired already");
    }
    l.state = State::Retired;
    write(cfg, &list)?;
    Ok(format!("location {name} retired; mags that have it keep it"))
}

/// serve: the lists for clients (`.results/locations.txt` and `people.txt`, gate
/// `locations` and `people`), each written only when it changed.
///
/// # Errors
/// A list cannot be read or its copy written.
pub fn publish(cfg: &Config, results: &Path) -> Result<()> {
    publish_locations(cfg, results)?;
    people::publish(cfg, results)
}

fn publish_locations(cfg: &Config, results: &Path) -> Result<()> {
    let list = locations(cfg)?;
    crate::textfile::publish(results, List::Locations.file_name(), &render_locations(&list))
}

fn write(cfg: &Config, list: &[Location]) -> Result<()> {
    write_config_list(cfg, &locations_path(cfg), &render_locations(list))
}

/// A list in the config folder, as serve writes it: mode `0640` and the config folder's own
/// group, so the accounts that run `magvault locations` and `magvault people` (producers,
/// in that group) can read it. serve runs with its own group, and the folder is not setgid:
/// without the chown the file would be serve's group only, and a producer could not read it.
pub(crate) fn write_config_list(cfg: &Config, path: &Path, text: &str) -> Result<()> {
    atomic_write_mode(path, text.as_bytes(), SHARED_FILE)?;
    folder_group(cfg, path)
}

/// serve at start: the lists already there get the config folder's group, as a write gives
/// them (lists written by a build that left them in serve's group). A missing list is fine.
///
/// # Errors
/// A list's group cannot be read or set.
pub fn keep_groups(cfg: &Config) -> Result<()> {
    for path in [locations_path(cfg), people::people_path(cfg)] {
        if path.exists() {
            folder_group(cfg, &path)?;
        }
    }
    Ok(())
}

fn folder_group(cfg: &Config, path: &Path) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let failed = |e: std::io::Error| crate::error::Error::new(format!("{}: group not set: {e}", path.display()));
    let folder = std::fs::metadata(&cfg.dir).map_err(failed)?.gid();
    if std::fs::metadata(path).map_err(failed)?.gid() != folder {
        std::os::unix::fs::chown(path, None, Some(folder)).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn a_location_is_typed_once_in_folder_form() {
        assert_eq!(location_name("  Maasai  Mara ").unwrap(), "Maasai-Mara");
        assert_eq!(location_name("Kruger-NP").unwrap(), "Kruger-NP");
        for bad in ["", "Maasai_Mara", "Dörnbrack", "-Mara", "Mara-", "a--b", "Twenty-Five-Characters-xx"] {
            assert!(location_name(bad).is_err(), "{bad:?}");
        }
        assert_eq!(location_name("Twenty-Four-Characters-x").unwrap().len(), 24);
    }

    #[test]
    fn the_list_is_added_to_retired_from_and_published() {
        let s = testkit::server("lists-locations");
        assert!(locations(&s.cfg).unwrap().is_empty(), "no file yet: none");
        assert_eq!(
            add_location(&s.cfg, "Maasai Mara", "anna", "2025-12-21T06:53:20Z").unwrap(),
            "location Maasai-Mara added"
        );
        add_location(&s.cfg, "Kruger", "producer", "2025-12-21T06:55:00Z").unwrap();
        let e = add_location(&s.cfg, "maasai-mara", "x", "t").unwrap_err().into_msg();
        assert_eq!(e, "location Maasai-Mara is on the list", "any letter case");
        let list = locations(&s.cfg).unwrap();
        assert_eq!(list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Kruger", "Maasai-Mara"], "sorted");
        assert_eq!((list[1].added_by.as_str(), list[1].added_at.as_str()), ("anna", "2025-12-21T06:53:20Z"));
        assert_eq!(retire_location(&s.cfg, "Kruger").unwrap(), "location Kruger retired; mags that have it keep it");
        assert!(retire_location(&s.cfg, "Kruger").is_err(), "retired already");
        assert!(add_location(&s.cfg, "KRUGER", "x", "t").unwrap_err().into_msg().contains("was retired"));
        assert!(find(&locations(&s.cfg).unwrap(), "Kruger").is_some_and(|l| !l.in_use()));
        let results = s.root.join("results");
        std::fs::create_dir_all(&results).unwrap();
        publish(&s.cfg, &results).unwrap();
        let text = std::fs::read_to_string(results.join("locations.txt")).unwrap();
        assert!(text.starts_with("format: magvault-locations/2\n# name | state | added_at | added_by\n"), "{text}");
        assert_eq!(parse_locations(&text).unwrap(), locations(&s.cfg).unwrap());
        use std::os::unix::fs::PermissionsExt;
        for f in [results.join("locations.txt"), locations_path(&s.cfg)] {
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o640, "{}", f.display());
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_list_takes_the_config_folders_group_so_producers_can_read_it() {
        use std::os::unix::fs::MetadataExt;
        let s = testkit::server("lists-group");
        // A group of this process other than the one its files get: root may use any.
        let own = std::fs::metadata(&s.root).unwrap().gid();
        let other = if crate::sys::is_root() {
            Some(own + 4242)
        } else {
            let out = crate::cmd::Cmd::new("id").arg("-G").output().unwrap();
            let groups = String::from_utf8_lossy(&out.stdout).into_owned();
            groups.split_whitespace().filter_map(|g| g.parse::<u32>().ok()).find(|g| *g != own)
        };
        let Some(group) = other else {
            eprintln!("skipped: this account has one group only");
            return;
        };
        std::os::unix::fs::chown(&s.cfg.dir, None, Some(group)).unwrap();
        add_location(&s.cfg, "Maasai Mara", "serve", "t").unwrap();
        crate::lists::people::add_person(&s.cfg, "Anna Kirui", "serve", "t").unwrap();
        for f in [locations_path(&s.cfg), crate::lists::people::people_path(&s.cfg)] {
            let m = std::fs::metadata(&f).unwrap();
            assert_eq!((m.gid(), m.mode() & 0o777), (group, 0o640), "{}", f.display());
            // A list an older build left in serve's group gets the folder's at serve's start.
            std::os::unix::fs::chown(&f, None, Some(own)).unwrap();
        }
        keep_groups(&s.cfg).unwrap();
        assert_eq!(std::fs::metadata(locations_path(&s.cfg)).unwrap().gid(), group);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn serve_applies_a_location_request_and_keeps_who_sent_it() {
        use crate::projects::Request;
        let s = testkit::server("lists-apply");
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        let add = Request::location_add("Ngorongoro Crater").unwrap();
        let (said, _) = crate::projects::apply(&s.cfg, &s.db, &log, &add, "producer-anna").unwrap();
        assert_eq!(said, "location Ngorongoro-Crater added");
        assert_eq!(locations(&s.cfg).unwrap()[0].added_by, "producer-anna", "serve's log line names the sender too");
        let bad = Request::location_add("Ngorongoro_Crater").unwrap();
        assert!(crate::projects::apply(&s.cfg, &s.db, &log, &bad, "x").is_err(), "not in folder form");
        let retire = Request::location_retire("Ngorongoro-Crater").unwrap();
        let (said, _) = crate::projects::apply(&s.cfg, &s.db, &log, &retire, "anna").unwrap();
        assert!(said.starts_with("location Ngorongoro-Crater retired"), "{said}");
        assert!(Request::parse(&Request::location_add(" ").unwrap().render()).is_err(), "a name is needed");
        assert!(!crate::projects::RequestAction::LocationAdd.is_admin_only(), "producers add locations too");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_bad_list_is_said_not_skipped() {
        let ok = "format: magvault-locations/1\nMara | in use | t | w\n";
        assert_eq!(parse_locations(ok).unwrap().len(), 1);
        let new =
            "format: magvault-locations/2\nMara | merged into Maasai-Mara | t | w\nMana | from the field | t | w\n";
        let states: Vec<State> = parse_locations(new).unwrap().into_iter().map(|l| l.state).collect();
        assert_eq!(states, [State::MergedInto("Maasai-Mara".into()), State::FromField]);
        for (text, why) in [
            ("format: magvault-locations/1\nMara | in use | t\n", "needs 4 fields"),
            ("format: magvault-locations/1\nMaasai Mara | in use | t | w\n", "not in folder form"),
            ("format: magvault-locations/1\nMara | gone | t | w\n", "state is"),
            ("format: magvault-locations/1\nMara | in use | t | w\nmara | in use | t | w\n", "twice"),
            ("format: magvault-locations/3\nMara | in use | t | w\n", "this build reads magvault-locations/2"),
        ] {
            let e = parse_locations(text).unwrap_err();
            assert!(e.contains(why), "{text:?}: {e}");
        }
    }
}
