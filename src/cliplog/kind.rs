//! What a video and a photo log differently (PLAN.md D40): each has its own types, and a
//! photo has neither movements nor slow motion. Everything else is the same for both.

use super::values::{ClipType, SlowMotion, Value};
use crate::util::count;

crate::text_enum! {
    /// What an item of a mag is.
    pub enum Kind {
        Video = "video",
        Photo = "photo",
    }
}

const OF_VIDEO: [ClipType; 7] = [
    ClipType::Interview,
    ClipType::Presenter,
    ClipType::Wildlife,
    ClipType::BRoll,
    ClipType::Establishing,
    ClipType::VoiceOver,
    ClipType::Bts,
];
const OF_PHOTO: [ClipType; 5] =
    [ClipType::Wildlife, ClipType::Portrait, ClipType::Landscape, ClipType::Detail, ClipType::Bts];

impl Kind {
    /// The types it can have, as the screens list them.
    pub fn types(self) -> &'static [ClipType] {
        match self {
            Kind::Video => &OF_VIDEO,
            Kind::Photo => &OF_PHOTO,
        }
    }

    /// The type on a key: the same letter can be another type on the other kind.
    pub fn type_on(self, key: char) -> Option<ClipType> {
        self.types().iter().copied().find(|t| t.key() == key)
    }

    /// As people call one of them.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Video => "clip",
            Kind::Photo => "photo",
        }
    }

    /// What the person who shot it is called.
    pub fn operator_word(self) -> &'static str {
        match self {
            Kind::Video => "Camera operator",
            Kind::Photo => "Photographer",
        }
    }

    /// serve's check of a value for an item of this kind; clearing a field is always right.
    ///
    /// # Errors
    /// A type of the other kind, or a photo with movements or slow motion.
    pub fn takes(self, v: &Value) -> Result<(), String> {
        let not = |what: String| Err(format!("a {} has no {what}", self.word()));
        match v {
            Value::Type(Some(t)) if !self.types().contains(t) => not(format!("type {t}")),
            Value::Movements(m) if self == Kind::Photo && !m.is_empty() => not("movements".into()),
            Value::SlowMotion(s) if self == Kind::Photo && *s != SlowMotion::Auto => not("slow motion".into()),
            _ => Ok(()),
        }
    }
}

/// How many clips and photos a card, a mag or a part of one holds, and how it is said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub clips: i64,
    pub photos: i64,
}

impl Held {
    /// `photos` of `all` are photos.
    pub fn of(all: i64, photos: i64) -> Held {
        Held { clips: all - photos, photos }
    }

    pub fn all(self) -> i64 {
        self.clips + self.photos
    }

    /// The kind it is spoken of as: a photo's only when there is nothing else.
    pub fn kind(self) -> Kind {
        match (self.clips, self.photos) {
            (0, 1..) => Kind::Photo,
            _ => Kind::Video,
        }
    }

    /// `38 clips · 212 photos`; one kind alone when the other is not there.
    pub fn text(self) -> String {
        match (self.clips, self.photos) {
            (_, 0) => count(self.clips, "clip"),
            (0, _) => count(self.photos, "photo"),
            _ => format!("{} · {}", count(self.clips, "clip"), count(self.photos, "photo")),
        }
    }

    /// Its items' name: `clips`, `photos`, or `clips and photos`.
    pub fn name(self) -> &'static str {
        match (self.clips, self.photos) {
            (_, 0) => "clips",
            (0, _) => "photos",
            _ => "clips and photos",
        }
    }

    /// `n` of its items, of either kind: `3 photos`, `1 clip or photo`.
    pub fn some(self, n: usize) -> String {
        match (self.name(), n) {
            ("clips and photos", 1) => "1 clip or photo".into(),
            ("clips and photos", _) => format!("{} clips and photos", crate::util::number(n)),
            _ => count(n, self.kind().word()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::values::Movement;
    use super::*;

    #[test]
    fn every_type_is_of_a_kind_and_has_a_key_of_its_own_there() {
        for t in ClipType::ALL {
            assert!(Kind::ALL.iter().any(|k| k.types().contains(t)), "{t}");
        }
        for k in Kind::ALL {
            for t in k.types() {
                assert_eq!(k.type_on(t.key()), Some(*t), "{k}: {t}");
            }
        }
        assert_eq!(Kind::Video.type_on('b'), Some(ClipType::BRoll));
        assert_eq!(Kind::Photo.type_on('b'), Some(ClipType::Detail));
        assert_eq!(Kind::Video.type_on('l'), None, "on a clip it plays");
    }

    #[test]
    fn what_a_mag_holds_is_said_by_kind() {
        let (video, photo, both) = (Held::of(38, 0), Held::of(1480, 1480), Held::of(250, 212));
        assert_eq!([video.text(), photo.text(), both.text()], ["38 clips", "1,480 photos", "38 clips · 212 photos"]);
        assert_eq!(
            [video, photo, both, Held::default()].map(Held::name),
            ["clips", "photos", "clips and photos", "clips"]
        );
        assert_eq!(
            [video.some(1), photo.some(2), both.some(1), both.some(3)],
            ["1 clip", "2 photos", "1 clip or photo", "3 clips and photos"]
        );
        assert_eq!([photo, both].map(|h| h.kind().operator_word()), ["Photographer", "Camera operator"]);
    }

    #[test]
    fn a_photo_takes_no_value_that_is_a_videos_alone() {
        let no = |k: Kind, v: Value| k.takes(&v).unwrap_err();
        assert_eq!(no(Kind::Photo, Value::Type(Some(ClipType::Interview))), "a photo has no type interview");
        assert_eq!(no(Kind::Video, Value::Type(Some(ClipType::Detail))), "a clip has no type detail");
        assert_eq!(no(Kind::Photo, Value::Movements(vec![Movement::Pan])), "a photo has no movements");
        assert!(Kind::Photo.takes(&Value::SlowMotion(SlowMotion::Yes)).is_err());
        for v in [Value::Type(None), Value::Movements(Vec::new()), Value::Rating(Some(5))] {
            assert_eq!(Kind::Photo.takes(&v), Ok(()));
        }
    }
}
