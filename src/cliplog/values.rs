//! The fields of a clip's logging and their values (PLAN.md D39). Type, size and movement
//! are fixed in Magvault, because they make the clip names. People, animals and locations
//! are kept by id (a location's name is its id), never by a name that may be corrected.
//!
//! A [`Value`] is one field with what it holds: a request carries the values that change
//! (D42), a clip takes them with [`ClipLog::set`], and an undo sends the old ones back.

use super::check_text;

crate::text_enum! {
    /// What kind of clip or photo it is; which ones each can be is [`super::Kind::types`].
    pub enum ClipType {
        Interview = "interview",
        Presenter = "presenter",
        Wildlife = "wildlife",
        BRoll = "b-roll",
        Establishing = "establishing",
        VoiceOver = "voice-over",
        Bts = "bts",
        Portrait = "portrait",
        Landscape = "landscape",
        Detail = "detail",
    }
}

crate::text_enum! {
    /// The shot's size: exactly one.
    pub enum Size {
        ExtremeWide = "extreme-wide",
        Wide = "wide",
        Medium = "medium",
        Tight = "tight",
        ExtremeClose = "extreme-close",
    }
}

crate::text_enum! {
    /// How the camera moves: any of them, beside the size.
    pub enum Movement {
        Zoom = "zoom",
        Pan = "pan",
        Tilt = "tilt",
        Tracking = "tracking",
        Handheld = "handheld",
        Aerial = "aerial",
    }
}

crate::text_enum! {
    /// Slow motion: worked out from the frame rates, or as the logger corrected it.
    #[derive(Default)]
    pub enum SlowMotion {
        #[default]
        Auto = "auto",
        Yes = "yes",
        No = "no",
    }
}

crate::text_enum! {
    /// A logging field, by the name the mag card and `magvault logging set` give it. `ALL` is
    /// the order everywhere.
    pub enum Field {
        Type = "type",
        Size = "size",
        Movements = "movements",
        People = "people",
        Animals = "animals",
        Location = "location",
        Description = "description",
        Rating = "rating",
        SlowMotion = "slow_motion",
    }
}

/// What a type's clip name needs, and so when the clip counts as logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Person,
    Animal,
    /// In the name when there is one; the clip is logged without it.
    Place,
    PersonOrAnimal,
    None,
}

impl ClipType {
    /// As the screens say it.
    pub fn label(self) -> &'static str {
        match self {
            ClipType::Interview => "Interview",
            ClipType::Presenter => "Presenter",
            ClipType::Wildlife => "Wildlife",
            ClipType::BRoll => "B-roll",
            ClipType::Establishing => "Establishing",
            ClipType::VoiceOver => "Voice-over",
            ClipType::Bts => "BTS",
            ClipType::Portrait => "Portrait",
            ClipType::Landscape => "Landscape",
            ClipType::Detail => "Detail",
        }
    }

    /// As a clip's name has it.
    pub fn name_part(self) -> &'static str {
        match self {
            ClipType::BRoll => "Broll",
            other => other.label(),
        }
    }

    /// The Logging screen's key for it: its own among the types of a kind.
    pub fn key(self) -> char {
        match self {
            ClipType::Interview => 'i',
            ClipType::Presenter | ClipType::Portrait => 'p',
            ClipType::Wildlife => 'w',
            ClipType::BRoll | ClipType::Detail => 'b',
            ClipType::Landscape => 'l',
            ClipType::Establishing => 'e',
            ClipType::VoiceOver => 'o',
            ClipType::Bts => 't',
        }
    }

    pub fn subject(self) -> Subject {
        match self {
            ClipType::Interview | ClipType::Presenter | ClipType::Portrait => Subject::Person,
            ClipType::Wildlife => Subject::Animal,
            ClipType::Establishing | ClipType::Landscape => Subject::Place,
            ClipType::BRoll | ClipType::VoiceOver => Subject::PersonOrAnimal,
            ClipType::Bts | ClipType::Detail => Subject::None,
        }
    }
}

impl Size {
    pub fn label(self) -> &'static str {
        match self {
            Size::ExtremeWide => "Extreme wide",
            Size::Wide => "Wide",
            Size::Medium => "Medium",
            Size::Tight => "Tight",
            Size::ExtremeClose => "Extreme close",
        }
    }

    /// The size on the digit `1` to `5`.
    pub fn of_digit(c: char) -> Option<Size> {
        let n = c.to_digit(10)?.checked_sub(1)?;
        Size::ALL.get(n as usize).copied()
    }
}

impl Movement {
    pub fn label(self) -> &'static str {
        match self {
            Movement::Zoom => "Zoom",
            Movement::Pan => "Pan",
            Movement::Tilt => "Tilt",
            Movement::Tracking => "Tracking",
            Movement::Handheld => "Handheld",
            Movement::Aerial => "Aerial",
        }
    }
}

impl SlowMotion {
    /// Whether the clip is slow motion, given what the frame rates say.
    pub fn is_slow(self, by_rates: Option<bool>) -> bool {
        match self {
            SlowMotion::Yes => true,
            SlowMotion::No => false,
            SlowMotion::Auto => by_rates == Some(true),
        }
    }
}

impl Field {
    pub fn label(self) -> &'static str {
        match self {
            Field::Type => "Type",
            Field::Size => "Shot",
            Field::Movements => "Movements",
            Field::People => "People",
            Field::Animals => "Animals",
            Field::Location => "Location",
            Field::Description => "Description",
            Field::Rating => "Rating",
            Field::SlowMotion => "Slow motion",
        }
    }

    /// The word of its lines in a request (D42): one line per value for a list.
    pub fn word(self) -> &'static str {
        match self {
            Field::Movements => "movement",
            Field::People => "person",
            Field::Animals => "animal",
            other => other.as_str(),
        }
    }

    /// Holds several values, in the order they were picked.
    pub fn is_list(self) -> bool {
        matches!(self, Field::Movements | Field::People | Field::Animals)
    }
}

/// One field and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Type(Option<ClipType>),
    Size(Option<Size>),
    Movements(Vec<Movement>),
    /// Ids on the people list.
    People(Vec<String>),
    /// Ids of the species catalogue.
    Animals(Vec<String>),
    /// A name on the locations list; empty for the mag's.
    Location(String),
    Description(String),
    /// 1 to 5 stars.
    Rating(Option<u8>),
    SlowMotion(SlowMotion),
}

impl Value {
    pub fn field(&self) -> Field {
        match self {
            Value::Type(_) => Field::Type,
            Value::Size(_) => Field::Size,
            Value::Movements(_) => Field::Movements,
            Value::People(_) => Field::People,
            Value::Animals(_) => Field::Animals,
            Value::Location(_) => Field::Location,
            Value::Description(_) => Field::Description,
            Value::Rating(_) => Field::Rating,
            Value::SlowMotion(_) => Field::SlowMotion,
        }
    }

    /// As words: one for a single value (empty when there is none), one each for a list.
    pub fn words(&self) -> Vec<String> {
        let one = |v: Option<&str>| vec![v.unwrap_or_default().to_string()];
        match self {
            Value::Type(t) => one(t.map(ClipType::as_str)),
            Value::Size(s) => one(s.map(Size::as_str)),
            Value::Movements(m) => m.iter().map(|m| m.as_str().to_string()).collect(),
            Value::People(l) | Value::Animals(l) => l.clone(),
            Value::Location(t) | Value::Description(t) => vec![t.clone()],
            Value::Rating(r) => vec![r.map(|r| r.to_string()).unwrap_or_default()],
            Value::SlowMotion(s) => one(Some(s.as_str())),
        }
    }

    /// The value of `field` in its words ([`Value::words`]); empty words clear it.
    ///
    /// # Errors
    /// A word that is not a value of the field, one given twice, or several for one value.
    pub fn from_words(field: Field, words: &[String]) -> Result<Value, String> {
        let words: Vec<&str> = words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect();
        if let Some(w) = words.iter().enumerate().find_map(|(i, w)| words[..i].contains(w).then_some(w)) {
            return Err(format!("{field} {w:?} is given twice"));
        }
        if words.len() > 1 && !field.is_list() {
            return Err(format!("{field} takes one value"));
        }
        let one = words.first().copied();
        let known = |w: &str, all: Vec<&str>| format!("{field} {w:?} is not one of {}", all.join(", "));
        let value = match field {
            Field::Type => Value::Type(match one {
                None => None,
                Some(w) => Some(w.parse().map_err(|_| known(w, ClipType::ALL.iter().map(|t| t.as_str()).collect()))?),
            }),
            Field::Size => Value::Size(match one {
                None => None,
                Some(w) => Some(w.parse().map_err(|_| known(w, Size::ALL.iter().map(|t| t.as_str()).collect()))?),
            }),
            Field::Movements => Value::Movements(
                words
                    .iter()
                    .map(|w| w.parse().map_err(|_| known(w, Movement::ALL.iter().map(|t| t.as_str()).collect())))
                    .collect::<Result<_, _>>()?,
            ),
            Field::People => Value::People(words.iter().map(|w| w.to_string()).collect()),
            Field::Animals => Value::Animals(words.iter().map(|w| w.to_string()).collect()),
            Field::Location => Value::Location(one.unwrap_or_default().to_string()),
            Field::Description => Value::Description(one.unwrap_or_default().to_string()),
            Field::Rating => Value::Rating(match one {
                None => None,
                Some(w) => Some(
                    w.parse::<u8>()
                        .ok()
                        .filter(|r| (1..=5).contains(r))
                        .ok_or_else(|| format!("rating {w:?} is not 1-5"))?,
                ),
            }),
            Field::SlowMotion => Value::SlowMotion(match one {
                None => SlowMotion::Auto,
                Some(w) => w.parse().map_err(|_| known(w, SlowMotion::ALL.iter().map(|t| t.as_str()).collect()))?,
            }),
        };
        value.check()?;
        Ok(value)
    }

    /// The form of a value: whether what it names is on the lists is
    /// [`Lists::check`](super::Lists::check).
    ///
    /// # Errors
    /// A text the mag card cannot hold, a rating that is not 1-5, or an id that is none.
    pub fn check(&self) -> Result<(), String> {
        match self {
            Value::Description(t) => check_text("description", t),
            Value::Location(t) => check_text("location", t),
            Value::Rating(Some(r)) if !(1..=5).contains(r) => Err(format!("rating {r} is not 1-5")),
            Value::People(l) | Value::Animals(l) => match l.iter().find(|id| !crate::util::uuid_ok(id)) {
                Some(id) => Err(format!("{}: {id:?} is not an id", self.field())),
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }
}

/// What is logged of one clip. Its notes are beside it ([`super::Note`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipLog {
    pub kind: Option<ClipType>,
    pub size: Option<Size>,
    pub movements: Vec<Movement>,
    pub people: Vec<String>,
    pub animals: Vec<String>,
    pub location: String,
    pub description: String,
    pub rating: Option<u8>,
    pub slow_motion: SlowMotion,
}

impl ClipLog {
    pub fn value(&self, f: Field) -> Value {
        match f {
            Field::Type => Value::Type(self.kind),
            Field::Size => Value::Size(self.size),
            Field::Movements => Value::Movements(self.movements.clone()),
            Field::People => Value::People(self.people.clone()),
            Field::Animals => Value::Animals(self.animals.clone()),
            Field::Location => Value::Location(self.location.clone()),
            Field::Description => Value::Description(self.description.clone()),
            Field::Rating => Value::Rating(self.rating),
            Field::SlowMotion => Value::SlowMotion(self.slow_motion),
        }
    }

    pub fn set(&mut self, v: Value) {
        match v {
            Value::Type(t) => self.kind = t,
            Value::Size(s) => self.size = s,
            Value::Movements(m) => self.movements = m,
            Value::People(l) => self.people = l,
            Value::Animals(l) => self.animals = l,
            Value::Location(t) => self.location = t,
            Value::Description(t) => self.description = t,
            Value::Rating(r) => self.rating = r,
            Value::SlowMotion(s) => self.slow_motion = s,
        }
    }

    /// What the clip still needs to count as logged; `None` when it is (D39: its type, a
    /// size, and the subject its type needs). The one rule for every count and marker; the
    /// database's own form of it is `logged_rule` in `mag/store/logging.rs`.
    pub fn missing(&self) -> Option<&'static str> {
        let Some(kind) = self.kind else { return Some("a type") };
        if self.size.is_none() {
            return Some("a shot size");
        }
        match kind.subject() {
            Subject::Person if self.people.is_empty() => Some("a person"),
            Subject::Animal if self.animals.is_empty() => Some("an animal"),
            _ => None,
        }
    }

    pub fn is_logged(&self) -> bool {
        self.missing().is_none()
    }

    /// Nothing at all is set.
    pub fn is_blank(&self) -> bool {
        self == &ClipLog::default()
    }

    /// `Tight + Zoom + Pan`; empty without a size and a movement.
    pub fn shot_label(&self) -> String {
        self.size
            .map(Size::label)
            .into_iter()
            .chain(self.movements.iter().map(|m| m.label()))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "cce28b9f-0000-4000-8000-0000000000e1";

    fn full() -> ClipLog {
        ClipLog {
            kind: Some(ClipType::Wildlife),
            size: Some(Size::Tight),
            movements: vec![Movement::Zoom, Movement::Pan],
            people: vec![ID.into()],
            animals: vec![ID.into()],
            location: "Mana-Pools".into(),
            description: "Lions at dawn".into(),
            rating: Some(4),
            slow_motion: SlowMotion::Yes,
        }
    }

    #[test]
    fn every_field_is_read_written_and_put_back_by_its_words() {
        let from = full();
        let mut to = ClipLog::default();
        for &f in Field::ALL {
            let v = from.value(f);
            assert_eq!(v.field(), f);
            assert_ne!(v, to.value(f), "{f} is set in the full log");
            to.set(Value::from_words(f, &v.words()).unwrap());
        }
        assert_eq!(to, from);
        for &f in Field::ALL {
            to.set(Value::from_words(f, &[]).unwrap());
        }
        assert!(to.is_blank(), "no word clears a field: {to:?}");
    }

    #[test]
    fn a_word_that_is_no_value_is_refused_with_the_ones_that_are() {
        let bad =
            |f, w: &[&str]| Value::from_words(f, &w.iter().map(|w| w.to_string()).collect::<Vec<_>>()).unwrap_err();
        assert!(bad(Field::Type, &["tag"]).ends_with(
            "interview, presenter, wildlife, b-roll, establishing, voice-over, bts, portrait, landscape, detail"
        ));
        assert!(bad(Field::Size, &["close"]).contains("extreme-close"));
        assert!(bad(Field::Size, &["wide", "tight"]).contains("one value"));
        assert!(bad(Field::Movements, &["dolly"]).contains("tracking"));
        assert!(bad(Field::Movements, &["pan", "pan"]).contains("twice"));
        assert!(bad(Field::People, &["John Smith"]).contains("not an id"));
        assert!(bad(Field::Rating, &["6"]).contains("1-5"));
        assert!(bad(Field::Description, &["a | b"]).contains("'|'"));
        assert!(bad(Field::Description, &[&"x".repeat(super::super::TEXT_MAX + 1)]).contains("longer"));
    }

    #[test]
    fn a_clip_is_logged_with_its_type_a_size_and_the_subject_the_type_needs() {
        let mut l = ClipLog::default();
        assert_eq!(l.missing(), Some("a type"));
        l.set(Value::Rating(Some(5)));
        assert!(!l.is_logged(), "a rating alone is not logged");
        l.kind = Some(ClipType::Interview);
        assert_eq!(l.missing(), Some("a shot size"));
        l.size = Some(Size::Tight);
        assert_eq!(l.missing(), Some("a person"));
        l.people = vec![ID.into()];
        assert!(l.is_logged());
        l.kind = Some(ClipType::Wildlife);
        assert_eq!(l.missing(), Some("an animal"), "a person is no animal");
        for t in [ClipType::BRoll, ClipType::Establishing, ClipType::VoiceOver, ClipType::Bts] {
            assert!(ClipLog { kind: Some(t), size: Some(Size::Wide), ..Default::default() }.is_logged(), "{t}");
        }
    }

    #[test]
    fn slow_motion_follows_the_rates_until_it_is_corrected() {
        assert!(SlowMotion::Auto.is_slow(Some(true)) && !SlowMotion::Auto.is_slow(Some(false)));
        assert!(!SlowMotion::Auto.is_slow(None), "rates not known");
        assert!(SlowMotion::Yes.is_slow(Some(false)) && !SlowMotion::No.is_slow(Some(true)));
    }

    #[test]
    fn the_digits_are_the_sizes() {
        assert_eq!((Size::of_digit('1'), Size::of_digit('5')), (Some(Size::ExtremeWide), Some(Size::ExtremeClose)));
        assert_eq!((Size::of_digit('0'), Size::of_digit('6')), (None, None));
        assert_eq!(full().shot_label(), "Tight + Zoom + Pan");
    }
}
