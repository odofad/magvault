//! The notes of a mag and its clips (PLAN.md D39, D41): what fits no list, and what is not on
//! a list yet. They are only ever added, so anyone may add one at any time.

use crate::cliplog::Note;
use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;

/// A note and what it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnClip {
    /// The clip's id; `None` for a note on the mag.
    pub clip: Option<String>,
    pub note: Note,
}

impl FromRow for OnClip {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(OnClip {
            clip: r.opt_text("clip_id")?,
            note: Note { at: r.text("at")?, by: r.text("by")?, text: r.text("text")? },
        })
    }
}

/// Add a note to a clip of `mag`, or to the mag itself.
///
/// # Errors
/// A database error.
pub fn add_note(db: &Db, mag: &str, clip: Option<&str>, note: &Note) -> Result<()> {
    db.execute(
        "INSERT INTO notes(mag_id, clip_id, at, by, text) VALUES (?1, ?2, ?3, ?4, ?5)",
        &[mag.into(), Value::from(clip), (&note.at).into(), (&note.by).into(), (&note.text).into()],
    )
    .map(drop)
}

/// Every note of a mag and its clips, in the order they were added.
///
/// # Errors
/// A database error.
pub fn notes_of(db: &Db, mag: &str) -> Result<Vec<OnClip>> {
    db.query_as("SELECT clip_id, at, by, text FROM notes WHERE mag_id = ?1 ORDER BY id", &[mag.into()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mag::store::tests::{clip, db, mag};

    #[test]
    fn notes_are_kept_in_order_on_the_mag_and_its_clips() {
        let (db, dir) = db("notes");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "A/C1.MP4", None);
        let note = |text: &str| Note { at: "t".into(), by: "op".into(), text: text.into() };
        add_note(&db, "m1", Some("c1"), &note("who is this ranger?")).unwrap();
        add_note(&db, "m1", None, &note("wind all day")).unwrap();
        let got = notes_of(&db, "m1").unwrap();
        assert_eq!((got[0].clip.as_deref(), got[0].note.text.as_str()), (Some("c1"), "who is this ranger?"));
        assert_eq!((got[1].clip.as_deref(), got[1].note.clone()), (None, note("wind all day")));
        assert!(add_note(&db, "m1", Some("gone"), &note("x")).is_err(), "a clip that is there");
        let _ = std::fs::remove_dir_all(dir);
    }
}
