//! Clip logging (PLAN.md "Logging module", "Logging fields (locked)", "Logging on the mag
//! card"): the fields an operator logs per clip, how they are checked, and how they map to a
//! line of the mag card's `# logging` section. The database keeps them ([`crate::mag::store`]),
//! serve writes them (Logging requests, [`apply`]), and the server TUI edits them.

pub mod apply;
pub mod view;

use crate::magcard::LoggingRow;
use crate::textfile::check_card_field;

crate::text_enum! {
    /// The shot types offered (PLAN.md: "Wide / medium / close / aerial"), as stored.
    pub enum ShotType {
        Wide = "wide",
        Medium = "medium",
        Close = "close",
        Aerial = "aerial",
    }
}
/// The longest description or technical note, in characters ("short free text").
pub const TEXT_MAX: usize = 400;
/// The longest tag or person name, in characters.
pub const NAME_MAX: usize = 60;
/// Between the names of a list field on the mag card (`a; b`).
pub const LIST_SEP: &str = "; ";

/// A mag's "logging complete" mark (PLAN.md "Mark complete").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagLogging {
    Open,
    Complete,
}

/// The locked logging fields of one clip.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipLog {
    pub description: String,
    pub technical_note: String,
    /// 1–5 stars.
    pub rating: Option<u8>,
    pub slow_motion: bool,
    pub shot_type: Option<ShotType>,
    pub tags: Vec<String>,
    pub camera_operators: Vec<String>,
    /// Director / producer.
    pub directors: Vec<String>,
}

impl ClipLog {
    /// A text field's value; `None` for a field of another kind.
    pub fn text(&self, f: Field) -> Option<&str> {
        match f {
            Field::Description => Some(&self.description),
            Field::Note => Some(&self.technical_note),
            _ => None,
        }
    }

    pub fn text_mut(&mut self, f: Field) -> Option<&mut String> {
        match f {
            Field::Description => Some(&mut self.description),
            Field::Note => Some(&mut self.technical_note),
            _ => None,
        }
    }

    /// A names field's list; empty for a field of another kind.
    pub fn names(&self, f: Field) -> &[String] {
        match f {
            Field::Tags => &self.tags,
            Field::CameraOperator => &self.camera_operators,
            Field::Director => &self.directors,
            _ => &[],
        }
    }

    pub fn names_mut(&mut self, f: Field) -> Option<&mut Vec<String>> {
        match f {
            Field::Tags => Some(&mut self.tags),
            Field::CameraOperator => Some(&mut self.camera_operators),
            Field::Director => Some(&mut self.directors),
            _ => None,
        }
    }

    /// Field `f` as it is in `from`; the others stay.
    pub fn set_from(&mut self, f: Field, from: &ClipLog) {
        match f {
            Field::Description => self.description = from.description.clone(),
            Field::Note => self.technical_note = from.technical_note.clone(),
            Field::Rating => self.rating = from.rating,
            Field::SlowMotion => self.slow_motion = from.slow_motion,
            Field::Shot => self.shot_type = from.shot_type,
            Field::Tags | Field::CameraOperator | Field::Director => {
                let list = from.names(f).to_vec();
                if let Some(mine) = self.names_mut(f) {
                    *mine = list;
                }
            }
        }
    }

    /// Any field set: the clip counts as logged.
    pub fn is_logged(&self) -> bool {
        self != &ClipLog::default()
    }

    /// The fields as serve accepts them: texts and names fit on a mag card line, the rating
    /// is 1–5, and no list names someone twice.
    pub fn check(&self) -> Result<(), String> {
        check_text("description", &self.description)?;
        check_text("technical note", &self.technical_note)?;
        if let Some(r) = self.rating {
            if !(1..=5).contains(&r) {
                return Err(format!("rating {r} is not 1-5"));
            }
        }
        for (what, list) in
            [("tag", &self.tags), ("camera operator", &self.camera_operators), ("director / producer", &self.directors)]
        {
            for (i, n) in list.iter().enumerate() {
                if clean_name(n).as_deref() != Ok(n.as_str()) {
                    return Err(format!("{what} {n:?}: {}", clean_name(n).err().unwrap_or_default()));
                }
                if list[..i].iter().any(|m| m.eq_ignore_ascii_case(n)) {
                    return Err(format!("{what} {n:?} is listed twice"));
                }
            }
        }
        Ok(())
    }

    /// The clip's line in the mag card's `# logging` section.
    pub fn to_row(&self, rel: &str) -> LoggingRow {
        LoggingRow {
            rel: rel.to_string(),
            rating: self.rating.map(|r| r.to_string()).unwrap_or_default(),
            slow_motion: if self.slow_motion { "1" } else { "0" }.to_string(),
            shot_type: self.shot_type.map(|t| t.as_str().to_string()).unwrap_or_default(),
            tags: self.tags.join(LIST_SEP),
            camera_operator: self.camera_operators.join(LIST_SEP),
            director_producer: self.directors.join(LIST_SEP),
            description: self.description.clone(),
            technical_note: self.technical_note.clone(),
        }
    }

    /// A clip's logging from its mag card line (revert from the card backup).
    pub fn from_row(r: &LoggingRow) -> Result<ClipLog, String> {
        let list = |s: &str| -> Vec<String> {
            s.split(';').map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect()
        };
        let log = ClipLog {
            description: r.description.trim().to_string(),
            technical_note: r.technical_note.trim().to_string(),
            rating: match r.rating.trim() {
                "" => None,
                n => Some(n.parse().map_err(|_| format!("{}: rating {n:?} is not a number", r.rel))?),
            },
            slow_motion: r.slow_motion.trim() == "1",
            shot_type: match r.shot_type.trim() {
                "" => None,
                t => Some(t.parse().map_err(|_| format!("{}: shot type {t:?} is not one of the list", r.rel))?),
            },
            tags: list(&r.tags),
            camera_operators: list(&r.camera_operator),
            directors: list(&r.director_producer),
        };
        log.check().map_err(|e| format!("{}: {e}", r.rel))?;
        Ok(log)
    }
}

crate::text_enum! {
    /// A logging field, named by its mag card `# logging` column: the name
    /// `magvault logging set` takes. `ALL` is the card's order. A new field is added here,
    /// with its kind and its value on [`ClipLog`]; the screen and the command follow.
    pub enum Field {
        Description = "description",
        Note = "technical_note",
        Rating = "rating",
        SlowMotion = "slow_motion",
        Shot = "shot_type",
        Tags = "tags",
        CameraOperator = "camera_operator",
        Director = "director_producer",
    }
}

/// What a field holds, and so how it is edited and drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// Short free text, typed.
    Text,
    /// Names picked from a shared list, or created.
    Names(NameList),
    /// 1–5 stars, or none.
    Rating,
    /// Yes or no.
    Toggle,
    /// One of a fixed list ([`ShotType`]), or none.
    Choice,
}

/// The shared list a names field picks from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameList {
    Tags,
    People,
}

impl Field {
    /// The order the Logging form shows them.
    pub const FORM: [Field; 8] = [
        Field::Description,
        Field::Tags,
        Field::Rating,
        Field::SlowMotion,
        Field::Note,
        Field::Shot,
        Field::CameraOperator,
        Field::Director,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Description => "Description",
            Field::Tags => "Tags",
            Field::Rating => "Rating",
            Field::SlowMotion => "Slow motion",
            Field::Note => "Technical note",
            Field::Shot => "Shot type",
            Field::CameraOperator => "Camera operator",
            Field::Director => "Director / Producer",
        }
    }

    pub fn kind(self) -> FieldKind {
        match self {
            Field::Description | Field::Note => FieldKind::Text,
            Field::Tags => FieldKind::Names(NameList::Tags),
            Field::CameraOperator | Field::Director => FieldKind::Names(NameList::People),
            Field::Rating => FieldKind::Rating,
            Field::SlowMotion => FieldKind::Toggle,
            Field::Shot => FieldKind::Choice,
        }
    }
}

/// One field's value on a clip's card line, as written there.
pub fn card_value(row: &LoggingRow, f: Field) -> &str {
    match f {
        Field::Description => &row.description,
        Field::Note => &row.technical_note,
        Field::Rating => &row.rating,
        Field::SlowMotion => &row.slow_motion,
        Field::Shot => &row.shot_type,
        Field::Tags => &row.tags,
        Field::CameraOperator => &row.camera_operator,
        Field::Director => &row.director_producer,
    }
}

/// Set one field of a clip's card line by its name, as typed: a list field takes names
/// separated by `;` (each cleaned as the screen cleans it), `slow_motion` takes yes / no,
/// an empty value clears. The whole line is checked after by [`ClipLog::from_row`].
pub fn set_field(row: &mut LoggingRow, name: &str, value: &str) -> Result<(), String> {
    let list = |v: &str| -> Result<String, String> {
        let names = v.split(';').filter(|n| !n.trim().is_empty()).map(clean_name).collect::<Result<Vec<_>, _>>()?;
        Ok(names.join(LIST_SEP))
    };
    let v = value.trim();
    let Ok(field) = name.parse::<Field>() else {
        let names: Vec<&str> = Field::ALL.iter().map(|f| f.as_str()).collect();
        return Err(format!("{name:?} is not a logging field ({})", names.join(", ")));
    };
    match field {
        Field::Description => row.description = v.into(),
        Field::Note => row.technical_note = v.into(),
        Field::Rating => row.rating = v.into(),
        Field::SlowMotion => {
            row.slow_motion = match v {
                "yes" | "1" => "1",
                "no" | "0" | "" => "0",
                other => return Err(format!("{field} {other:?}: yes or no")),
            }
            .into()
        }
        Field::Shot => row.shot_type = v.into(),
        Field::Tags => row.tags = list(v)?,
        Field::CameraOperator => row.camera_operator = list(v)?,
        Field::Director => row.director_producer = list(v)?,
    }
    Ok(())
}

/// A tag or person name as typed: spaces trimmed and runs of them made one. Refused when
/// empty, longer than [`NAME_MAX`], or holding `;` (the card's list separator), `|` or a
/// control character.
pub fn clean_name(raw: &str) -> Result<String, String> {
    let n = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err("a name cannot be empty".into());
    }
    if n.chars().count() > NAME_MAX {
        return Err(format!("longer than {NAME_MAX} characters"));
    }
    if n.contains(';') {
        return Err("';' separates names on the mag card".into());
    }
    check_card_field("name", &n).map_err(crate::error::Error::into_msg)?;
    Ok(n)
}

fn check_text(what: &str, v: &str) -> Result<(), String> {
    if v.chars().count() > TEXT_MAX {
        return Err(format!("the {what} is longer than {TEXT_MAX} characters"));
    }
    if v.trim() != v {
        return Err(format!("the {what} starts or ends with a space"));
    }
    check_card_field(what, v).map_err(crate::error::Error::into_msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_set_by_its_card_name_and_the_line_checked_after() {
        let mut row = full().to_row("A/C1.MP4");
        set_field(&mut row, "tags", " sunset ;  wide   shot; ").unwrap();
        set_field(&mut row, "slow_motion", "no").unwrap();
        set_field(&mut row, "rating", "").unwrap();
        let log = ClipLog::from_row(&row).unwrap();
        assert_eq!(
            (log.tags, log.slow_motion, log.rating),
            (vec!["sunset".to_string(), "wide shot".into()], false, None)
        );
        assert!(set_field(&mut row, "mood", "x").unwrap_err().contains("not a logging field"));
        assert!(set_field(&mut row, "slow_motion", "maybe").is_err());
        set_field(&mut row, "rating", "9").unwrap();
        assert!(ClipLog::from_row(&row).is_err(), "checked as serve checks it");
        // Every field is set by its card name, and read back by it.
        for f in Field::ALL {
            set_field(&mut row, f.as_str(), "").unwrap();
            let expect = if *f == Field::SlowMotion { "0" } else { "" };
            assert_eq!(card_value(&row, *f), expect, "{f}");
        }
    }

    fn full() -> ClipLog {
        ClipLog {
            description: "Sun setting behind the stage".into(),
            technical_note: "focus soft at the start".into(),
            rating: Some(4),
            slow_motion: true,
            shot_type: Some(ShotType::Wide),
            tags: vec!["sunset".into(), "crowd".into()],
            camera_operators: vec!["Thabo".into()],
            directors: vec!["Naledi Dlamini".into()],
        }
    }

    #[test]
    fn a_clip_is_logged_once_any_field_is_set() {
        assert!(!ClipLog::default().is_logged());
        assert!(ClipLog { slow_motion: true, ..Default::default() }.is_logged());
        assert!(ClipLog { tags: vec!["x".into()], ..Default::default() }.is_logged());
        assert!(full().is_logged());
    }

    #[test]
    fn the_card_line_reads_back_as_the_same_fields() {
        let row = full().to_row("A001/C005.MP4");
        assert_eq!(row.tags, "sunset; crowd");
        assert_eq!((row.rating.as_str(), row.slow_motion.as_str()), ("4", "1"));
        assert_eq!(ClipLog::from_row(&row), Ok(full()));
        let empty = ClipLog::default().to_row("x");
        assert_eq!((empty.rating.as_str(), empty.slow_motion.as_str()), ("", "0"));
        assert_eq!(ClipLog::from_row(&empty), Ok(ClipLog::default()));
        let bad = LoggingRow { rating: "9".into(), ..empty.clone() };
        assert!(ClipLog::from_row(&bad).unwrap_err().contains("rating 9"));
        let dolly = LoggingRow { shot_type: "dolly".into(), ..empty };
        assert!(ClipLog::from_row(&dolly).unwrap_err().contains("shot type"));
    }

    #[test]
    fn names_are_cleaned_and_bad_ones_refused() {
        assert_eq!(clean_name("  Naledi   Dlamini "), Ok("Naledi Dlamini".into()));
        assert!(clean_name("   ").is_err());
        assert!(clean_name("a;b").unwrap_err().contains("';'"));
        assert!(clean_name("a | b").is_err());
        assert!(clean_name(&"x".repeat(NAME_MAX + 1)).is_err());
        assert_eq!(clean_name(&"x".repeat(NAME_MAX)).map(|n| n.len()), Ok(NAME_MAX));
    }

    #[test]
    fn check_refuses_what_serve_would_not_store() {
        assert_eq!(full().check(), Ok(()));
        let bad = |f: fn(&mut ClipLog)| {
            let mut l = full();
            f(&mut l);
            l.check().unwrap_err()
        };
        assert!(bad(|l| l.rating = Some(6)).contains("rating 6"));
        assert!(bad(|l| l.tags.push("SUNSET".into())).contains("twice"));
        assert!(bad(|l| l.camera_operators.push(" Thabo".into())).contains("camera operator"));
        assert!(bad(|l| l.description = "a | b".into()).contains("'|'"));
        assert!(bad(|l| l.technical_note = "x".repeat(TEXT_MAX + 1)).contains("longer"));
        assert!(bad(|l| l.description = "padded ".into()).contains("space"));
    }

    #[test]
    fn every_field_is_read_written_and_put_back_by_its_kind() {
        let mut from = ClipLog {
            description: "lions at dawn".into(),
            technical_note: "wind".into(),
            rating: Some(4),
            slow_motion: true,
            shot_type: Some(ShotType::Wide),
            tags: vec!["Lion".into()],
            camera_operators: vec!["Ann".into()],
            directors: vec!["Ben".into()],
        };
        let mut log = ClipLog::default();
        for f in Field::FORM {
            match f.kind() {
                FieldKind::Text => assert!(from.text(f).is_some_and(|t| !t.is_empty()) && log.text_mut(f).is_some()),
                FieldKind::Names(_) => assert!(!from.names(f).is_empty() && log.names_mut(f).is_some()),
                FieldKind::Rating | FieldKind::Toggle | FieldKind::Choice => {
                    assert!(from.text(f).is_none() && from.names(f).is_empty())
                }
            }
            log.set_from(f, &from);
        }
        assert_eq!(log, from, "set_from covers every field");
        // The form shows every field once; the card names are the command's.
        let mut form = Field::FORM.to_vec();
        form.sort_by_key(|f| f.as_str());
        let mut all = Field::ALL.to_vec();
        all.sort_by_key(|f| f.as_str());
        assert_eq!(form, all);
        from.text_mut(Field::Note).unwrap().push_str(" noise");
        assert_eq!(from.technical_note, "wind noise");
    }
}
