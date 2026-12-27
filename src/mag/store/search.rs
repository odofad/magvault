//! What the Library's basic search reads (PLAN.md D35): every mag with the words it is
//! known by, and every clip with what Logging holds. The matching is `library::search`.

use crate::cliplog::Kind;
use crate::db::{Db, FromRow, NamedRow};
use crate::error::Result;

use super::MagStatus;

/// A mag with its own searchable words: folder, location, camera, its projects' names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMag {
    pub id: String,
    pub folder: String,
    pub status: MagStatus,
    pub location: String,
    pub camera_profile_id: String,
    /// Its projects' names, newline-separated (removed links left out).
    pub projects: String,
}

impl FromRow for SearchMag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(SearchMag {
            id: r.text("id")?,
            folder: r.text("folder")?,
            status: r.parse("status")?,
            location: r.opt_text("location")?.unwrap_or_default(),
            camera_profile_id: r.opt_text("camera_profile_id")?.unwrap_or_default(),
            projects: r.opt_text("projects")?.unwrap_or_default(),
        })
    }
}

/// A clip with what Logging holds of it. The people and animals are ids: the search turns
/// them into the names the lists have now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchClip {
    pub mag_id: String,
    pub kind: Kind,
    /// Type, size, movements, location, description and notes, newline-separated.
    pub text: String,
    pub people: Vec<String>,
    pub animals: Vec<String>,
}

impl FromRow for SearchClip {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let text = ["clip_type", "shot_size", "movements", "location", "description", "notes"]
            .iter()
            .map(|c| r.opt_text(c).map(Option::unwrap_or_default))
            .collect::<Result<Vec<String>>>()?
            .join("\n");
        let ids = |c: &str| -> Result<Vec<String>> {
            Ok(r.opt_text(c)?.unwrap_or_default().lines().map(str::to_string).collect())
        };
        Ok(SearchClip {
            mag_id: r.text("mag_id")?,
            kind: r.parse("kind")?,
            text,
            people: ids("people")?,
            animals: ids("animals")?,
        })
    }
}

/// Every mag, by folder.
///
/// # Errors
/// A database error.
pub fn search_mags(db: &Db) -> Result<Vec<SearchMag>> {
    db.query_as(
        "SELECT m.id, m.folder, m.status, m.location, m.camera_profile_id,
                (SELECT GROUP_CONCAT(p.name, char(10)) FROM mag_projects l JOIN projects p ON p.id = l.project_id
                  WHERE l.mag_id = m.id AND l.removed_at IS NULL) AS projects
           FROM mags m ORDER BY m.folder",
        &[],
    )
}

/// Every clip with its logged text.
///
/// # Errors
/// A database error.
pub fn search_clips(db: &Db) -> Result<Vec<SearchClip>> {
    db.query_as(
        "SELECT c.mag_id, c.kind, c.clip_type, c.shot_size, c.location, c.description,
                (SELECT GROUP_CONCAT(m.movement, char(10)) FROM clip_movements m WHERE m.clip_id = c.id) AS movements,
                (SELECT GROUP_CONCAT(n.text, char(10)) FROM notes n WHERE n.clip_id = c.id) AS notes,
                (SELECT GROUP_CONCAT(p.person, char(10)) FROM clip_people p WHERE p.clip_id = c.id) AS people,
                (SELECT GROUP_CONCAT(a.animal, char(10)) FROM clip_animals a WHERE a.clip_id = c.id) AS animals
           FROM clips c",
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipType, Movement, Note, Size, Value};
    use crate::testkit;

    #[test]
    fn every_mag_and_clip_comes_with_its_words() {
        let s = testkit::server("store-search");
        let (p, m) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000b1");
        testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
        let clip = testkit::clip_id(m, 0);
        let person = "cce28b9f-0000-4000-8000-0000000000e1".to_string();
        let log = [
            Value::Type(Some(ClipType::BRoll)),
            Value::Size(Some(Size::Wide)),
            Value::Movements(vec![Movement::Pan]),
            Value::People(vec![person.clone()]),
            Value::Description("lion at dusk".into()),
        ];
        crate::mag::store::save_values(&s.db, &clip, &log, "op", "t").unwrap();
        let note = Note { at: "t".into(), by: "op".into(), text: "wind".into() };
        crate::mag::store::add_note(&s.db, m, Some(&clip), &note).unwrap();
        let mags = search_mags(&s.db).unwrap();
        assert_eq!((mags[0].projects.as_str(), mags[0].camera_profile_id.as_str()), ("Bamba", "sony-pxw-fs5"));
        let clips = search_clips(&s.db).unwrap();
        assert_eq!(clips[0].mag_id, m);
        assert_eq!(clips[0].text, "b-roll\nwide\npan\n\nlion at dusk\nwind");
        assert_eq!((clips[0].people.clone(), clips[0].animals.len()), (vec![person], 0));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
