//! Places made in the field (PLAN.md, issue 36): a camera person at a place that is not on the
//! list types its name, the mag's folder carries it, and it joins the list "from the field"
//! with the mag. A producer confirms it at base, or merges it into the place it really is: the
//! mags then say that place, and only their folders keep the typed name.

use super::{location_name, locations, species::one_off, write, Location, State};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::projects::{Applied, ApplyCtx};

/// What a typed name comes to on a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    /// A place that is offered, as the list spells it.
    Known(String),
    /// Not on the list: it may be a new place. The names near it come with it.
    New { name: String, near: Vec<String> },
}

/// Look a typed name up, in any letter case; a merged place is the one it went into.
///
/// # Errors
/// It cannot be a location, or was retired.
pub fn typed(list: &[Location], text: &str) -> std::result::Result<Typed, String> {
    let name = location_name(text)?;
    match list.iter().find(|l| l.name.eq_ignore_ascii_case(&name)) {
        Some(l) => match &l.state {
            State::InUse | State::FromField => Ok(Typed::Known(l.name.clone())),
            State::MergedInto(into) => Ok(Typed::Known(into.clone())),
            State::Retired => Err(format!("{} was retired; a retired name is not taken again", l.name)),
        },
        None => Ok(Typed::New { near: near(list, &name), name }),
    }
}

/// The offered places a typed text could mean: those that hold it, else those a letter away.
/// The flag says which of the two they are.
pub fn like(list: &[Location], text: &str) -> (Vec<String>, bool) {
    let q = plain(text.trim());
    let offered = || list.iter().filter(|l| l.in_use());
    let hits: Vec<String> = offered().filter(|l| plain(&l.name).contains(&q)).map(|l| l.name.clone()).collect();
    if hits.is_empty() {
        let near = near(list, text);
        let any = !near.is_empty();
        return (near, any);
    }
    (hits, false)
}

/// The offered places a letter away from `text`, whole; else those with one such word of four
/// letters or more.
fn near(list: &[Location], text: &str) -> Vec<String> {
    let q = plain(text);
    let long = |w: &&str| w.chars().count() >= 4;
    let whole = |n: &str| long(&q.as_str()) && one_off(n, &q);
    let word = |n: &str| n.split('-').filter(long).any(|a| q.split('-').filter(long).any(|b| one_off(a, b)));
    let close = |is: &dyn Fn(&str) -> bool| -> Vec<String> {
        list.iter().filter(|l| l.in_use() && is(&plain(&l.name))).map(|l| l.name.clone()).collect()
    };
    let hits = close(&whole);
    if hits.is_empty() {
        return close(&word);
    }
    hits
}

fn plain(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase()
}

/// serve: the place a mag that arrives says, as the list has it now. One that is on no list
/// joins it, from the field; one that was merged is the place it went into.
///
/// # Errors
/// Not a location, or the list cannot be read or written.
pub fn arrive(cfg: &Config, name: &str, by: &str, now: &str) -> Result<String> {
    if name.is_empty() {
        return Ok(String::new());
    }
    let mut list = locations(cfg)?;
    if let Some(l) = list.iter().find(|l| l.name.eq_ignore_ascii_case(name)) {
        return Ok(l.merged_into().unwrap_or(&l.name).to_string());
    }
    let name = location_name(name).map_err(Error::new)?;
    list.push(Location { name: name.clone(), state: State::FromField, added_at: now.into(), added_by: by.into() });
    list.sort_by_key(|l| l.name.to_lowercase());
    write(cfg, &list)?;
    Ok(name)
}

/// serve, for `location-confirm`: a place from the field is a place of the list.
///
/// # Errors
/// It is not from the field, or the file cannot be written.
pub fn confirm(cfg: &Config, name: &str) -> Result<String> {
    let mut list = locations(cfg)?;
    from_field(&mut list, name)?.state = State::InUse;
    write(cfg, &list)?;
    Ok(format!("location {name} confirmed"))
}

/// serve, for `location-merge`: a place from the field is another one of the list. Its mags
/// and clips say that one from now on, and so does a mag that arrives with the old name.
///
/// # Errors
/// It is not from the field, the other one is not on the list, or nothing can be written.
pub fn merge(cx: &ApplyCtx, name: &str, into: &str) -> Result<Applied> {
    let mut list = locations(cx.cfg)?;
    if !list.iter().any(|l| l.name == into && l.state == State::InUse) {
        crate::bail!("{into:?} is not a confirmed location on the list");
    }
    from_field(&mut list, name)?.state = State::MergedInto(into.into());
    let mags = crate::mag::store::move_place(cx.db, name, into, cx.now)?;
    write(cx.cfg, &list)?;
    let cards: Vec<_> = mags.into_iter().map(|m| (m.id, m.folder)).collect();
    let n = crate::util::count(cards.len(), "mag");
    Ok(Applied { cards, ..Applied::said(format!("location {name} is {into} now: {n}; the folders keep their names")) })
}

fn from_field<'a>(list: &'a mut [Location], name: &str) -> Result<&'a mut Location> {
    let Some(l) = list.iter_mut().find(|l| l.name == name) else { crate::bail!("no location {name:?} on the list") };
    if l.state != State::FromField {
        crate::bail!("location {name} does not wait for an answer ({})", l.state);
    }
    Ok(l)
}

/// A client's own copy keeps the places typed on it that the server does not know yet, until
/// their mag is there: the next card is likely shot at the same place.
pub fn keep_own(mut fresh: Vec<Location>, copy: &[Location]) -> Vec<Location> {
    for l in copy.iter().filter(|l| l.state == State::FromField) {
        if !fresh.iter().any(|f| f.name.eq_ignore_ascii_case(&l.name)) {
            fresh.push(l.clone());
        }
    }
    fresh.sort_by_key(|l| l.name.to_lowercase());
    fresh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{Kind, Request};
    use crate::testkit;

    const NOW: &str = "2026-12-28T09:00:00Z";
    const P: &str = "cce28b9f-0000-4000-8000-000000000001";
    const M: &str = "4f1c9a2e-0000-4000-8000-000000000001";

    fn loc(name: &str, state: State) -> Location {
        Location { name: name.into(), state, added_at: "t".into(), added_by: "w".into() }
    }

    fn list() -> Vec<Location> {
        vec![
            loc("Arusha", State::Retired),
            loc("Maasai-Mara", State::InUse),
            loc("Mana-Pools", State::InUse),
            loc("The-Mara", State::MergedInto("Maasai-Mara".into())),
        ]
    }

    #[test]
    fn a_typed_place_is_looked_up_and_the_near_ones_are_named() {
        assert_eq!(typed(&list(), "mana pools"), Ok(Typed::Known("Mana-Pools".into())));
        assert_eq!(typed(&list(), "the mara"), Ok(Typed::Known("Maasai-Mara".into())), "merged");
        assert!(typed(&list(), "arusha").unwrap_err().contains("was retired"));
        assert!(typed(&list(), "Kruger_NP").is_err());
        let new = |name: &str, near: &[&str]| {
            Ok(Typed::New { name: name.into(), near: near.iter().map(|n| n.to_string()).collect() })
        };
        assert_eq!(typed(&list(), "Masai Mara"), new("Masai-Mara", &["Maasai-Mara"]));
        assert_eq!(typed(&list(), "Kruger"), new("Kruger", &[]));
        assert_eq!(like(&list(), "ma"), (vec!["Maasai-Mara".into(), "Mana-Pools".into()], false));
        assert_eq!(like(&list(), "Masai"), (vec!["Maasai-Mara".into()], true));
        assert_eq!(like(&list(), "Kruger"), (Vec::new(), false));
    }

    #[test]
    fn a_place_from_the_field_joins_with_its_mag_and_is_confirmed_or_merged() {
        let s = testkit::server("places");
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        crate::lists::add_location(&s.cfg, "Maasai-Mara", "anna", NOW).unwrap();
        assert_eq!(arrive(&s.cfg, "", "dit", NOW).unwrap(), "", "an old card names none");
        assert_eq!(arrive(&s.cfg, "maasai-mara", "dit", NOW).unwrap(), "Maasai-Mara");
        assert_eq!(arrive(&s.cfg, "Masai-Mara", "dit", NOW).unwrap(), "Masai-Mara");
        assert_eq!(arrive(&s.cfg, "Kruger", "dit", NOW).unwrap(), "Kruger");
        let state = |name: &str| locations(&s.cfg).unwrap().into_iter().find(|l| l.name == name).unwrap().state;
        assert_eq!((state("Kruger"), state("Masai-Mara")), (State::FromField, State::FromField));

        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("C1.MP4", b"one")]);
        s.db.execute("UPDATE mags SET location = 'Masai-Mara'", &[]).unwrap();
        s.db.execute("UPDATE clips SET location = 'Masai-Mara'", &[]).unwrap();
        let ask = |r: Request| crate::projects::apply(&s.cfg, &s.db, &log, &r, "anna").map(|(said, _)| said);
        assert_eq!(ask(Request::location_confirm("Kruger").unwrap()).unwrap(), "location Kruger confirmed");
        assert!(ask(Request::location_confirm("Kruger").unwrap()).is_err(), "answered already");
        assert!(ask(Request::location_merge("Masai-Mara", "Nowhere").unwrap()).is_err());
        assert!(ask(Request::location_merge("Kruger", "Maasai-Mara").unwrap()).is_err(), "confirmed");
        assert_eq!(
            ask(Request::location_merge("Masai-Mara", "Maasai-Mara").unwrap()).unwrap(),
            "location Masai-Mara is Maasai-Mara now: 1 mag; the folders keep their names"
        );
        assert_eq!(crate::mag::store::get(&s.db, M).unwrap().unwrap().facts.location, "Maasai-Mara");
        let clip = crate::mag::store::clip_log(&s.db, &testkit::clip_id(M, 0)).unwrap().unwrap();
        assert_eq!(clip.location, "Maasai-Mara");
        let card = std::fs::read_to_string(s.cfg.paths.mags.join(testkit::folder(M)).join("magcard.txt")).unwrap();
        assert!(card.contains("location: Maasai-Mara\n"), "{card}");
        assert_eq!(arrive(&s.cfg, "Masai-Mara", "dit", NOW).unwrap(), "Maasai-Mara", "a later card follows");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_client_keeps_its_own_new_place_until_the_server_knows_it() {
        let own = [loc("Kruger", State::FromField), loc("Gone", State::InUse)];
        let kept = keep_own(list(), &own);
        assert_eq!(kept.iter().filter(|l| l.name == "Kruger").count(), 1);
        assert!(!kept.iter().any(|l| l.name == "Gone"), "the server's list decides about the rest");
        let answered = keep_own(vec![loc("Kruger", State::MergedInto("Mara".into()))], &own);
        assert_eq!(answered.len(), 1);
    }
}
