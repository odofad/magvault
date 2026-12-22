//! What the Library's basic search reads (PLAN.md D35): every mag with the words it is
//! known by, and every clip with what Logging holds. The matching is `library::search`.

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

/// A clip with what Logging holds of it: description, technical note, shot type, tags and
/// people, newline-separated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchClip {
    pub mag_id: String,
    pub text: String,
}

impl FromRow for SearchClip {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let text = ["description", "technical_note", "shot_type", "tags", "people"]
            .iter()
            .map(|c| r.opt_text(c).map(Option::unwrap_or_default))
            .collect::<Result<Vec<String>>>()?
            .join("\n");
        Ok(SearchClip { mag_id: r.text("mag_id")?, text })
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
        "SELECT c.mag_id, c.description, c.technical_note, c.shot_type,
                (SELECT GROUP_CONCAT(t.tag, char(10)) FROM clip_tags t WHERE t.clip_id = c.id) AS tags,
                (SELECT GROUP_CONCAT(p.name, char(10)) FROM clip_people p WHERE p.clip_id = c.id) AS people
           FROM clips c",
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn every_mag_and_clip_comes_with_its_words() {
        let s = testkit::server("store-search");
        let (p, m) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000b1");
        testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
        s.db.execute("UPDATE clips SET description = 'lion at dusk', shot_type = 'wide'", &[]).unwrap();
        s.db.execute("INSERT INTO tags (name, created_at) VALUES ('pride', 't')", &[]).unwrap();
        s.db.execute("INSERT INTO clip_tags (clip_id, tag) SELECT id, 'pride' FROM clips", &[]).unwrap();
        let mags = search_mags(&s.db).unwrap();
        assert_eq!((mags[0].projects.as_str(), mags[0].camera_profile_id.as_str()), ("Bamba", "sony-pxw-fs5"));
        let clips = search_clips(&s.db).unwrap();
        assert_eq!(clips[0].mag_id, m);
        assert_eq!(clips[0].text, "lion at dusk\n\nwide\npride\n");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
