//! The shared lists Logging picks from, and what is made with their names: a clip's readable
//! name (PLAN.md D39: `Wildlife_Lion_Wide_014`) and its line on the mag card. A clip keeps
//! ids, so both are worked out each time and follow a corrected name.

use super::kind::Kind;
use super::values::{ClipLog, Field, Subject, Value};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::lists::{self, species, Location, Person, Species};
use crate::magcard::LoggingRow;

/// Between the values of a list on the mag card (`zoom; pan`).
const LIST_SEP: &str = "; ";

/// The people, the locations and the animals.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists {
    pub people: Vec<Person>,
    pub locations: Vec<Location>,
    pub species: Vec<Species>,
}

impl Lists {
    /// The server's lists.
    ///
    /// # Errors
    /// A list that cannot be read.
    pub fn load(cfg: &Config) -> Result<Lists> {
        Ok(Lists { people: lists::people(cfg)?, locations: lists::locations(cfg)?, species: species::catalogue()? })
    }

    pub fn person(&self, id: &str) -> Option<&str> {
        self.people.iter().find(|p| p.id == id).map(|p| p.name.as_str())
    }

    pub fn animal(&self, id: &str) -> Option<&'static str> {
        self.species.iter().find(|s| s.has_id(id)).map(|s| s.name)
    }

    /// The names of a value, for a screen: each on its own for a list.
    pub fn shown(&self, v: &Value) -> Vec<String> {
        let named = |ids: &[String], find: &dyn Fn(&str) -> Option<String>| {
            ids.iter().map(|id| find(id).unwrap_or_else(|| format!("({id})"))).collect::<Vec<_>>()
        };
        let mut out = match v {
            Value::Type(t) => t.iter().map(|t| t.label().to_string()).collect(),
            Value::Size(s) => s.iter().map(|s| s.label().to_string()).collect(),
            Value::Movements(m) => m.iter().map(|m| m.label().to_string()).collect(),
            Value::People(l) => named(l, &|id| self.person(id).map(String::from)),
            Value::Animals(l) => named(l, &|id| self.animal(id).map(String::from)),
            _ => v.words(),
        };
        out.retain(|w| !w.is_empty());
        out
    }

    /// serve's check of a value it is sent: what it names is on the lists. An animal's other
    /// id becomes its first one. A retired location is taken: an undo may put one back.
    ///
    /// # Errors
    /// The form is wrong ([`Value::check`]), or a name is on no list.
    pub fn check(&self, v: Value) -> std::result::Result<Value, String> {
        v.check()?;
        match v {
            Value::People(l) => match l.iter().find(|id| self.person(id).is_none()) {
                Some(id) => Err(format!("no person with the id {id} on the people list")),
                None => Ok(Value::People(l)),
            },
            Value::Animals(l) => {
                let mut out: Vec<String> = Vec::new();
                for id in &l {
                    let s = species::find(&self.species, id)
                        .ok_or_else(|| format!("no animal with the id {id} in the species catalogue"))?;
                    if !out.iter().any(|o| o == s.id) {
                        out.push(s.id.to_string());
                    }
                }
                Ok(Value::Animals(out))
            }
            Value::Location(name) if !name.is_empty() && lists::find(&self.locations, &name).is_none() => {
                Err(format!("location {name:?} is not on the locations list"))
            }
            Value::Location(name) => {
                let into = lists::find(&self.locations, &name).and_then(|l| l.merged_into().map(str::to_string));
                Ok(Value::Location(into.unwrap_or(name)))
            }
            other => Ok(other),
        }
    }

    /// A value as a person types it on the command line: names, not ids, several separated
    /// by `;`, in any letter case; nothing typed clears the field.
    ///
    /// # Errors
    /// Not a value of the field, or a name on no list.
    pub fn typed(&self, field: Field, text: &str) -> std::result::Result<Value, String> {
        let text = text.trim();
        let words: Vec<String> = match field {
            Field::Description => vec![text.to_string()],
            Field::Location if !text.is_empty() => {
                let name = lists::location_name(text)?;
                let known = self.locations.iter().find(|l| l.name.eq_ignore_ascii_case(&name) && l.in_use());
                vec![known.ok_or_else(|| format!("location {name:?} is not on the locations list"))?.name.clone()]
            }
            Field::People => split(text)
                .map(|n| {
                    let p = lists::find_person(&self.people, n);
                    p.map(|p| p.id.clone()).ok_or_else(|| format!("{n:?} is not on the people list"))
                })
                .collect::<std::result::Result<_, _>>()?,
            Field::Animals => split(text).map(|n| self.typed_animal(n)).collect::<std::result::Result<_, _>>()?,
            _ => split(text).map(|w| w.to_lowercase().replace([' ', '_'], "-")).collect(),
        };
        Value::from_words(field, &words)
    }

    fn typed_animal(&self, name: &str) -> std::result::Result<String, String> {
        if let Some(s) = species::known_as(&self.species, name) {
            return Ok(s.id.to_string());
        }
        let mut found = species::search(&self.species, &[], name);
        if found.is_empty() {
            found = species::near(&self.species, name);
        }
        let near: Vec<&str> = found.into_iter().take(5).map(|s| s.name).collect();
        Err(match near.as_slice() {
            [] => format!("{name:?} is not in the species catalogue"),
            _ => format!("{name:?} is not in the species catalogue; near it: {}", near.join(", ")),
        })
    }

    /// The clip's line in the mag card's `# logging` section: its readable name and the
    /// lists' names as they are now, with the ids in brackets.
    pub fn card_row(&self, rel: &str, name: String, log: &ClipLog, slow: SlowOnCard) -> LoggingRow {
        let ids = |ids: &[String], find: &dyn Fn(&str) -> Option<String>| {
            let one = |id: &String| format!("{} ({id})", find(id).unwrap_or_default()).trim_start().to_string();
            ids.iter().map(one).collect::<Vec<_>>().join(LIST_SEP)
        };
        let word = |f: Field| log.value(f).words().join(LIST_SEP);
        LoggingRow {
            rel: rel.to_string(),
            name,
            kind: word(Field::Type),
            size: word(Field::Size),
            movements: word(Field::Movements),
            people: ids(&log.people, &|id| self.person(id).map(String::from)),
            animals: ids(&log.animals, &|id| self.animal(id).map(String::from)),
            location: log.location.clone(),
            rating: word(Field::Rating),
            slow_motion: slow.word().to_string(),
            description: log.description.clone(),
        }
    }
}

/// A clip's logging back from its card line ([`Lists::card_row`]): the ids in the brackets
/// count, not the names. `by_rates` is what the clip's frame rates say of slow motion; only a
/// line that says otherwise was corrected by hand.
///
/// # Errors
/// A word this build does not know.
pub fn read_card_row(row: &LoggingRow, by_rates: Option<bool>) -> std::result::Result<ClipLog, String> {
    let words = |text: &str| split(text).map(String::from).collect::<Vec<_>>();
    let ids = |text: &str| -> Vec<String> {
        let id = |w: &str| w.strip_suffix(')').and_then(|w| w.rsplit_once('(')).map(|(_, id)| id.to_string());
        split(text).filter_map(id).collect()
    };
    let one = |text: &String| vec![text.clone()];
    let auto = by_rates == Some(true);
    let slow = match row.slow_motion.as_str() {
        "yes" if !auto => super::SlowMotion::Yes,
        "no" if auto => super::SlowMotion::No,
        _ => super::SlowMotion::Auto,
    };
    let mut log = ClipLog::default();
    for (field, words) in [
        (Field::Type, one(&row.kind)),
        (Field::Size, one(&row.size)),
        (Field::Movements, words(&row.movements)),
        (Field::People, ids(&row.people)),
        (Field::Animals, ids(&row.animals)),
        (Field::Location, one(&row.location)),
        (Field::Description, one(&row.description)),
        (Field::Rating, one(&row.rating)),
        (Field::SlowMotion, one(&slow.to_string())),
    ] {
        log.set(Value::from_words(field, &words)?);
    }
    Ok(log)
}

/// Whether a clip is slow motion, as its card line says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlowOnCard {
    Yes,
    No,
}

impl SlowOnCard {
    fn word(self) -> &'static str {
        match self {
            SlowOnCard::Yes => "yes",
            SlowOnCard::No => "no",
        }
    }
}

fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(';').map(str::trim).filter(|w| !w.is_empty())
}

/// One that is not logged: `Clip_005`, `Photo_014`.
pub fn unlogged_name(is: Kind, number: i64) -> String {
    let word = match is {
        Kind::Video => "Clip",
        Kind::Photo => "Photo",
    };
    format!("{word}_{number:03}")
}

/// The name of a clip or a photo (D39, D40): `<Type>_<Subject>_<Size>_<NNN>` once it is
/// logged, `Clip_005` or `Photo_005` before. `mag_location` is the location of a clip that has none of its own.
pub fn clip_name(log: &ClipLog, is: Kind, number: i64, mag_location: &str, lists: &Lists) -> String {
    let (Some(kind), Some(size), None) = (log.kind, log.size, log.missing()) else { return unlogged_name(is, number) };
    let person = || log.people.first().and_then(|id| lists.person(id));
    let place = if log.location.is_empty() { mag_location } else { &log.location };
    // `_` goes between the parts only.
    let part = |s: &str| s.split([' ', '_']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    // Two animals by name, and how many more: `Lion+Plains-Zebra+1`.
    let animals = || {
        let mut named: Vec<String> = log.animals.iter().take(2).filter_map(|id| lists.animal(id)).map(part).collect();
        if log.animals.len() > 2 {
            named.push((log.animals.len() - 2).to_string());
        }
        named.join("+")
    };
    let subject = match kind.subject() {
        Subject::Person => person().map(part),
        Subject::Animal => Some(animals()),
        Subject::Place => Some(part(place)),
        Subject::PersonOrAnimal => person().map(part).or_else(|| Some(animals())),
        Subject::None => None,
    };
    let mut parts = vec![kind.name_part().to_string()];
    parts.extend(subject.filter(|s| !s.is_empty()));
    parts.push(part(size.label()));
    parts.push(format!("{number:03}"));
    parts.join("_")
}

/// A field of `magvault logging set`, by its name.
///
/// # Errors
/// Not a field; the message lists them.
pub fn field_named(name: &str) -> Result<Field> {
    name.parse::<Field>().map_err(|_| {
        let names: Vec<&str> = Field::ALL.iter().map(|f| f.as_str()).collect();
        Error::new(format!("{name:?} is not a logging field ({})", names.join(", ")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipType, Movement, Size};
    use crate::testkit::{animal, lists, ANA, JOHN};

    fn log(kind: ClipType, size: Size) -> ClipLog {
        ClipLog { kind: Some(kind), size: Some(size), ..Default::default() }
    }

    #[test]
    fn a_logged_clip_is_named_by_its_type_subject_size_and_number() {
        let l = lists();
        let name = |log: &ClipLog| clip_name(log, Kind::Video, 14, "Maasai-Mara", &l);
        assert_eq!(name(&ClipLog::default()), "Clip_014");
        let mut w = log(ClipType::Wildlife, Size::Wide);
        assert_eq!(name(&w), "Clip_014", "no animal yet");
        w.animals = vec![animal(&l, "African_Wild_Dog"), animal(&l, "Lion")];
        assert_eq!(name(&w), "Wildlife_African-Wild-Dog+Lion_Wide_014", "both animals");
        w.animals.push(animal(&l, "Bird"));
        w.animals.push(animal(&l, "Leopard"));
        assert_eq!(name(&w), "Wildlife_African-Wild-Dog+Lion+2_Wide_014", "two, and how many more");
        let i = ClipLog { people: vec![JOHN.into()], ..log(ClipType::Interview, Size::ExtremeClose) };
        assert_eq!(name(&i), "Interview_John-Smith_Extreme-close_014");
        let mut e = log(ClipType::Establishing, Size::Wide);
        assert_eq!(name(&e), "Establishing_Maasai-Mara_Wide_014", "the mag's location");
        e.location = "Mana-Pools".into();
        assert_eq!(name(&e), "Establishing_Mana-Pools_Wide_014");
        e.location.clear();
        assert_eq!(clip_name(&e, Kind::Video, 14, "", &l), "Establishing_Wide_014", "a mag from before locations");
        let mut b = log(ClipType::BRoll, Size::Wide);
        assert_eq!(name(&b), "Broll_Wide_014");
        b.animals = vec![animal(&l, "Lion")];
        assert_eq!(name(&b), "Broll_Lion_Wide_014");
        assert_eq!(name(&ClipLog { people: vec![JOHN.into()], ..log(ClipType::Bts, Size::Medium) }), "BTS_Medium_014");
        assert_eq!(clip_name(&b, Kind::Video, 1234, "", &l), "Broll_Lion_Wide_1234");
    }

    #[test]
    fn serve_takes_only_what_is_on_the_lists() {
        let l = lists();
        let gone = "cce28b9f-0000-4000-8000-0000000000ff".to_string();
        assert!(l.check(Value::People(vec![gone.clone()])).unwrap_err().contains("people list"));
        assert!(l.check(Value::Animals(vec![gone])).unwrap_err().contains("species catalogue"));
        assert!(l.check(Value::Location("Nowhere".into())).unwrap_err().contains("locations list"));
        for ok in [Value::People(vec![JOHN.into()]), Value::Location("Old-Camp".into()), Value::Location("".into())] {
            assert_eq!(l.check(ok.clone()), Ok(ok));
        }
        assert!(l.check(Value::Rating(Some(9))).is_err(), "the form too");
    }

    #[test]
    fn a_name_is_typed_in_any_case_and_a_near_miss_is_helped() {
        let l = lists();
        assert_eq!(l.typed(Field::People, "john smith; ANA"), Ok(Value::People(vec![JOHN.into(), ANA.into()])));
        assert_eq!(
            l.typed(Field::Animals, "african wild dog"),
            Ok(Value::Animals(vec![animal(&l, "African_Wild_Dog")]))
        );
        assert!(l.typed(Field::Animals, "wild do").unwrap_err().contains("African_Wild_Dog"));
        assert_eq!(l.typed(Field::Type, "B-roll"), Ok(Value::Type(Some(ClipType::BRoll))));
        assert_eq!(l.typed(Field::Size, "Extreme wide"), Ok(Value::Size(Some(Size::ExtremeWide))));
        assert_eq!(l.typed(Field::Movements, "Pan; zoom"), Ok(Value::Movements(vec![Movement::Pan, Movement::Zoom])));
        assert_eq!(l.typed(Field::Location, "mana pools"), Ok(Value::Location("Mana-Pools".into())));
        assert!(l.typed(Field::Location, "Old-Camp").is_err(), "retired: not picked again");
        assert_eq!(l.typed(Field::Location, " "), Ok(Value::Location(String::new())));
        assert!(l.typed(Field::People, "Nobody").unwrap_err().contains("not on the people list"));
        assert!(field_named("mood").unwrap_err().msg().contains("slow_motion"));
    }

    #[test]
    fn the_card_line_has_the_names_with_their_ids() {
        let l = lists();
        let lion = animal(&l, "Lion");
        let log = ClipLog {
            movements: vec![Movement::Zoom, Movement::Pan],
            animals: vec![lion.clone()],
            people: vec![JOHN.into(), "gone".into()],
            ..log(ClipType::Wildlife, Size::Tight)
        };
        let r = l.card_row("A/C1.MP4", "Wildlife_Lion_Tight_001".into(), &log, SlowOnCard::No);
        assert_eq!((r.kind.as_str(), r.movements.as_str()), ("wildlife", "zoom; pan"));
        assert_eq!((r.animals, r.people), (format!("Lion ({lion})"), format!("John Smith ({JOHN}); (gone)")));
        assert_eq!((r.slow_motion.as_str(), r.rating.as_str()), ("no", ""));
    }
}
