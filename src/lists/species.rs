//! The species catalogue (PLAN.md D39, D61): the animals Logging picks from, never typed. It
//! is the Painted Dog species list, made in its own repository. The current build is in
//! `share/species/` (`painteddog-species/1`) and ships inside Magvault. An animal SpeciesNet
//! has keeps SpeciesNet's id, so a program that runs it means the same animal by the same id.
//!
//! An animal may have more ids than one: [`find`] takes any and gives the one entry. One that
//! is no longer picked stays in the list, for the clips that have it.
//! Broader groups are entries too (`Mongoose_Family`, `Bird`), for when nobody is sure.

use crate::error::{Error, Result};
use crate::textfile::versioned;

pub const SPECIES_FORMAT: &str = "painteddog-species/1";
const LIST: &str = include_str!("../../share/species/painteddog-species-southern-africa.txt");

/// One animal, or a group of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Species {
    /// What a clip keeps.
    pub id: &'static str,
    /// As Magvault spells it: `African_Wild_Dog`.
    pub name: &'static str,
    /// `Lycaon pictus`; a group's is its rank's (`Canidae`). Empty for `Animal`.
    pub scientific: &'static str,
    /// Names people also search by.
    pub others: Vec<&'static str>,
    /// Ids that also mean this animal.
    other_ids: Vec<&'static str>,
    /// Loggers can pick it.
    picked: bool,
}

impl Species {
    /// Whether `id` is this animal's (any of them).
    pub fn has_id(&self, id: &str) -> bool {
        self.id == id || self.other_ids.contains(&id)
    }

    pub fn other_ids(&self) -> &[&'static str] {
        &self.other_ids
    }

    /// Whether loggers can pick it.
    pub fn is_picked(&self) -> bool {
        self.picked
    }

    /// Every name it is known by, with spaces: what a search over the mags looks in.
    pub fn search_text(&self) -> String {
        let names = [self.name, self.scientific].into_iter().chain(self.others.iter().copied());
        names.map(|n| n.replace('_', " ")).collect::<Vec<_>>().join("\n")
    }
}

/// The catalogue, by name.
///
/// # Errors
/// A line of the shipped list that is not an animal (a build fault; a test reads them all).
pub fn catalogue() -> Result<Vec<Species>> {
    parse(LIST).map_err(Error::new)
}

/// What the list says of itself: its build number, and each source's name, holder and licence.
pub fn credits() -> (&'static str, Vec<String>) {
    let mut build = "";
    let mut sources = Vec::new();
    for (key, value) in LIST.lines().map_while(key_line) {
        let f: Vec<&str> = value.split('|').map(str::trim).collect();
        match (key, f.as_slice()) {
            ("build", _) => build = value,
            ("credit", [name, holder, licence, ..]) => sources.push(format!("{name}, © {holder}, {licence}")),
            _ => {}
        }
    }
    (build, sources)
}

/// A `key: value` line of the list's head. An animal's line starts with its id, which is none.
fn key_line(line: &'static str) -> Option<(&'static str, &'static str)> {
    let (key, value) = line.split_once(':')?;
    key.chars().all(|c| c.is_ascii_lowercase() || c == '-').then_some((key, value.trim()))
}

fn parse(text: &'static str) -> std::result::Result<Vec<Species>, String> {
    let body = versioned(text, SPECIES_FORMAT)?;
    let list = |field: &'static str| field.split(';').map(str::trim).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let mut out: Vec<Species> = Vec::new();
    let mut not_picked = Vec::new();
    for line in body.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some((key, value)) = key_line(line) {
            // A key this Magvault does not know changes nothing.
            if key == "not-picked" {
                not_picked.push(value);
            }
            continue;
        }
        let f: Vec<&'static str> = line.split('|').map(str::trim).collect();
        let [id, name, scientific, others, ids] = f.as_slice() else {
            return Err(format!("species: {line:?} needs 5 fields"));
        };
        if !crate::util::uuid_ok(id) || name.is_empty() {
            return Err(format!("species: {line:?} has no id or no name"));
        }
        out.push(Species {
            id,
            name,
            scientific,
            others: list(others),
            other_ids: list(ids),
            picked: !not_picked.contains(id),
        });
    }
    Ok(out)
}

/// The animal with this id (any of its ids), or this name in any letter case.
pub fn find<'a>(list: &'a [Species], key: &str) -> Option<&'a Species> {
    list.iter().find(|s| s.has_id(key)).or_else(|| list.iter().find(|s| s.name.eq_ignore_ascii_case(key)))
}

/// The one animal known by this name, common, scientific or other (`painted dog`), spelled in
/// any letter case and with spaces or `_`. `None` too when several share it.
pub fn known_as<'a>(list: &'a [Species], name: &str) -> Option<&'a Species> {
    let q = plain(name);
    let list = || list.iter().filter(|s| s.picked);
    if let Some(s) = list().find(|s| plain(s.name) == q) {
        return Some(s);
    }
    let mut all = list().filter(|s| answers(s, &q) == Some(Match::Whole));
    all.next().filter(|_| all.next().is_none())
}

/// How well an animal answers what was typed; the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    /// One of its names is exactly it.
    Whole,
    /// One of its names starts with it.
    Start,
    /// A word in one of its names starts with it.
    Word,
    /// So does one of its names with the spaces left out (`wilddog`).
    Joined,
}

/// The animals that answer `typed`: a common, scientific or other name with a word that
/// starts with it (`wild d`, `lycaon` and `painted` all find `African_Wild_Dog`). The ids in
/// `short` (a project's own animals) come first, in their order there; then the best match.
/// Nothing typed: the short list, then every animal by name. A group that has what was typed
/// in its scientific name comes after the animals that have it.
pub fn search<'a>(list: &'a [Species], short: &[String], typed: &str) -> Vec<&'a Species> {
    let q = plain(typed);
    let mut hits: Vec<(usize, Match, &Species)> = list
        .iter()
        .filter(|s| s.picked)
        .filter_map(|s| {
            let at = short.iter().position(|id| id == s.id).unwrap_or(short.len());
            let group = !s.scientific.contains(' ') && plain(s.scientific).starts_with(&q);
            answers(s, &q).map(|m| (at, if group && !q.is_empty() { m.max(Match::Word) } else { m }, s))
        })
        .collect();
    // Stable: the catalogue's order, by name, stays within equals.
    hits.sort_by_key(|(at, m, _)| (*at, *m));
    hits.into_iter().map(|(_, _, s)| s).collect()
}

/// The animals with a name, or a word in one, that is one letter away from `typed` (another,
/// one more, one less, or two changed round): `lino` and `liom` give `Lion`. For when
/// [`search`] finds none. Whole names first. Under four letters everything is near.
pub fn near<'a>(list: &'a [Species], typed: &str) -> Vec<&'a Species> {
    let q = plain(typed);
    if q.chars().count() < 4 {
        return Vec::new();
    }
    let answer = |s: &'a Species| {
        let names: Vec<String> =
            [s.name, s.scientific].into_iter().chain(s.others.iter().copied()).map(plain).collect();
        let whole = names.iter().any(|n| one_off(n, &q));
        (whole || names.iter().any(|n| n.split(' ').any(|w| one_off(w, &q)))).then_some((!whole, s))
    };
    let mut hits: Vec<(bool, &Species)> = list.iter().filter(|s| s.picked).filter_map(answer).collect();
    hits.sort_by_key(|(part, _)| *part);
    hits.into_iter().map(|(_, s)| s).collect()
}

/// Whether two words are one letter apart, or the same.
pub(super) fn one_off(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    match (a, b) {
        ([], []) => true,
        ([_, x @ ..], y) if x == y => true,
        (x, [_, y @ ..]) if x == y => true,
        ([_, x @ ..], [_, y @ ..]) if x == y => true,
        ([p, q, x @ ..], [r, s, y @ ..]) => (p, q) == (s, r) && x == y,
        _ => false,
    }
}

fn answers(s: &Species, q: &str) -> Option<Match> {
    let solid = q.replace(' ', "");
    let one = |name: &str| {
        let n = plain(name);
        if n == q {
            Some(Match::Whole)
        } else if n.starts_with(q) {
            Some(Match::Start)
        } else if n.contains(&format!(" {q}")) {
            Some(Match::Word)
        } else if n.match_indices(' ').map(|(i, _)| i).chain([0]).any(|i| n[i..].replace(' ', "").starts_with(&solid)) {
            Some(Match::Joined)
        } else {
            None
        }
    };
    [s.name, s.scientific].into_iter().chain(s.others.iter().copied()).filter_map(one).min()
}

/// A name as it is compared: lower case, `_` and `-` as spaces, no `'`, single spaces.
fn plain(name: &str) -> String {
    let spaced: String =
        name.chars().filter(|c| *c != '\'').map(|c| if matches!(c, '_' | '-') { ' ' } else { c }).collect();
    spaced.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const WILD_DOG: &str = "979cb74b-38b3-4d88-b828-c6091e64564a";

    fn names(list: &[Species], short: &[String], typed: &str) -> Vec<&'static str> {
        search(list, short, typed).into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn the_shipped_list_reads_and_every_id_and_name_is_there_once() {
        let list = catalogue().unwrap();
        assert!(list.len() > 1000, "{}", list.len());
        let mut ids: Vec<&str> = list.iter().flat_map(|s| s.other_ids.iter().copied().chain([s.id])).collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all, "an id is there twice");
        let mut lower: Vec<String> = list.iter().map(|s| s.name.to_lowercase()).collect();
        lower.sort_unstable();
        lower.dedup();
        assert_eq!(lower.len(), list.len(), "a name is there twice");
        for s in &list {
            // A clip's name carries it.
            assert!(s.name.chars().all(|c| c.is_ascii_alphabetic() || "_-".contains(c)), "{}", s.name);
        }
        for no_animal in ["Blank", "Human", "Vehicle"] {
            assert!(find(&list, no_animal).is_none(), "{no_animal}");
        }
    }

    #[test]
    fn an_animal_is_found_by_its_id_its_second_id_and_its_name() {
        let list = catalogue().unwrap();
        assert_eq!(find(&list, WILD_DOG).unwrap().name, "African_Wild_Dog");
        assert_eq!(find(&list, "african_wild_dog").unwrap().id, WILD_DOG);
        let (first, second) = ("1744bcc8-f0f4-4c2d-9deb-094edd5f56a4", "f8db21f0-6b79-4444-8be4-b87906d56e6a");
        assert_eq!(find(&list, second).unwrap().id, first, "one animal, two ids");
        assert!(find(&list, "Unicorn").is_none());
    }

    #[test]
    fn a_typed_name_is_an_animal_when_only_one_has_it() {
        let list = catalogue().unwrap();
        for typed in ["african wild dog", "African_Wild_Dog", "Painted dog", "lycaon pictus"] {
            assert_eq!(known_as(&list, typed).unwrap().id, WILD_DOG, "{typed}");
        }
        assert!(known_as(&list, "painted").is_none(), "a part of a name is not one");
        let two = "format: painteddog-species/1\n\
                   cce28b9f-0000-4000-8000-000000000001 | Red_Dog | Canis a | dog |\n\
                   cce28b9f-0000-4000-8000-000000000002 | Blue_Dog | Canis b | dog |\n";
        assert!(known_as(&parse(two).unwrap(), "dog").is_none(), "two have it");
    }

    #[test]
    fn an_animal_no_longer_picked_keeps_its_name_for_old_clips() {
        let text = "format: painteddog-species/1\n\
                    build: 20261225.9\n\
                    a-key-to-come: x | y\n\
                    not-picked: cce28b9f-0000-4000-8000-000000000001\n\
                    # id | name | scientific name | other names | other ids\n\
                    cce28b9f-0000-4000-8000-000000000001 | Red_Dog | Canis a | |\n\
                    cce28b9f-0000-4000-8000-000000000002 | Blue_Dog | Canis b | |\n";
        let list = parse(text).unwrap();
        let red = "cce28b9f-0000-4000-8000-000000000001";
        assert_eq!(find(&list, red).unwrap().name, "Red_Dog");
        let short = [red.to_string()];
        assert_eq!((names(&list, &short, ""), names(&list, &short, "dog")), (vec!["Blue_Dog"], vec!["Blue_Dog"]));
        assert_eq!(near(&list, "red dgo").len(), 0);
        assert!(known_as(&list, "red dog").is_none() && known_as(&list, "blue dog").is_some());
        assert!(parse("format: painteddog-species/2\n").is_err(), "a layout it does not know");
    }

    #[test]
    fn the_list_names_its_build_and_its_sources() {
        let (build, sources) = credits();
        assert!(build.starts_with("2026") && build.contains('.'), "{build}");
        assert_eq!(sources.len(), 2, "{sources:?}");
        assert!(sources[0].contains("Google LLC, Apache-2.0") && sources[1].contains("CC-BY-4.0"), "{sources:?}");
    }

    #[test]
    fn the_picker_finds_an_animal_by_any_of_its_names() {
        let list = catalogue().unwrap();
        for typed in ["wild d", "lycaon", "painted", "Cape hunting", "wilddog"] {
            // `lycaon` is a group's whole name too: the animal comes first.
            assert_eq!(names(&list, &[], typed).first(), Some(&"African_Wild_Dog"), "{typed}");
        }
        assert_eq!(names(&list, &[], "lioness"), ["Lion"]);
        assert_eq!(names(&list, &[], "lion").first(), Some(&"Lion"), "the whole name before its parts");
        assert_eq!(names(&list, &[], "burchells").first(), Some(&"Plains_Zebra"), "with or without the '");
        assert_eq!(names(&list, &[], "blue wildebeest").first(), Some(&"Common_Wildebeest"));
        assert!(!names(&list, &[], "lion").contains(&"Pangolin_Family"), "a word's start, not its middle");
        assert!(names(&list, &[], "zzz").is_empty());
    }

    #[test]
    fn a_name_one_letter_off_still_finds_the_animal() {
        let list = catalogue().unwrap();
        for typed in ["lino", "liom", "lionn", "lon"] {
            assert!(names(&list, &[], typed).iter().all(|n| *n != "Lion"), "{typed}");
            let near = near(&list, typed);
            assert_eq!(near.first().map(|s| s.name), (typed.len() > 3).then_some("Lion"), "{typed}");
        }
        assert!(near(&list, "elepahnt").iter().any(|s| s.name == "African_Elephant"));
        assert!(near(&list, "xyzzyx").is_empty());
    }

    #[test]
    fn a_projects_own_animals_come_first() {
        let list = catalogue().unwrap();
        let id = |n: &str| find(&list, n).unwrap().id.to_string();
        let short = [id("Lion"), id("African_Wild_Dog")];
        assert_eq!(names(&list, &short, "")[..2], ["Lion", "African_Wild_Dog"]);
        assert_eq!(names(&list, &short, "").len(), list.len());
        assert_eq!(names(&list, &short, "wild").first(), Some(&"African_Wild_Dog"));
    }
}
