//! What the checked import files offer, in the database while each file is there: the
//! Logging screen reads it from here, never from the folder (PLAN.md D31). Nothing searches
//! it, and it goes with its file.

use super::{Import, Offer};
use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;

/// A stored import without its values.
pub struct Held {
    pub file: String,
    pub sha256: String,
}

impl FromRow for Held {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Held { file: r.text("file")?, sha256: r.text("sha256")? })
    }
}

struct Row {
    file: String,
    import: Import,
}

impl FromRow for Row {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let import = Import {
            source: r.text("source")?,
            created: r.text("created")?,
            sha256: r.text("sha256")?,
            offers: Vec::new(),
        };
        Ok(Row { file: r.text("file")?, import })
    }
}

impl FromRow for Offer {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let sure = r.opt_int("confidence")?.and_then(|n| u8::try_from(n).ok());
        Ok(Offer { clip: r.text("clip_id")?, animal: r.text("animal")?, confidence: sure })
    }
}

/// Every import held.
///
/// # Errors
/// A database error.
pub fn held(db: &Db) -> Result<Vec<Held>> {
    db.query_as("SELECT file, sha256 FROM imports ORDER BY file", &[])
}

/// Hold what `file` offers for `mag`, in place of what it offered before.
///
/// # Errors
/// A database error.
pub fn put(db: &Db, file: &str, mag: &str, i: &Import) -> Result<()> {
    remove(db, file)?;
    db.execute(
        "INSERT INTO imports(file, source, mag_id, created, sha256) VALUES (?1, ?2, ?3, ?4, ?5)",
        &[file.into(), (&i.source).into(), mag.into(), (&i.created).into(), (&i.sha256).into()],
    )?;
    for o in &i.offers {
        let sure = Value::from(o.confidence.map(i64::from));
        db.execute(
            "INSERT INTO import_values(file, clip_id, animal, confidence) VALUES (?1, ?2, ?3, ?4)",
            &[file.into(), (&o.clip).into(), (&o.animal).into(), sure],
        )?;
    }
    Ok(())
}

/// The file is gone, or applied.
///
/// # Errors
/// A database error.
pub fn remove(db: &Db, file: &str) -> Result<()> {
    db.execute("DELETE FROM import_values WHERE file = ?1", &[file.into()])?;
    db.execute("DELETE FROM imports WHERE file = ?1", &[file.into()]).map(drop)
}

/// What is offered for a mag, an import a source: from the live database or a client's copy.
/// The surest animal of a clip first.
///
/// # Errors
/// A database error.
pub fn of_mag(db: &Db, mag: &str) -> Result<Vec<Import>> {
    let rows: Vec<Row> = db.query_as(
        "SELECT file, source, created, sha256 FROM imports WHERE mag_id = ?1 ORDER BY source",
        &[mag.into()],
    )?;
    rows.into_iter()
        .map(|Row { file, import }| {
            let offers = db.query_as(
                "SELECT v.clip_id, v.animal, v.confidence FROM import_values v JOIN clips c ON c.id = v.clip_id
                  WHERE v.file = ?1 ORDER BY c.clip_number, COALESCE(v.confidence, 101) DESC, v.animal",
                &[file.into()],
            )?;
            Ok(Import { offers, ..import })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::fixtures::{install, M};
    use crate::testkit::clip_id;

    #[test]
    fn a_mags_offers_come_by_clip_the_surest_first_and_go_with_their_file() {
        let (s, _) = install("imports-store");
        let o =
            |clip: usize, animal: &str, confidence| Offer { clip: clip_id(M, clip), animal: animal.into(), confidence };
        let import = |offers| Import { source: "speciesnet".into(), sha256: "x".into(), offers, ..Import::default() };
        put(&s.db, "a.txt", M, &import(vec![o(1, "z", Some(10))])).unwrap();
        put(&s.db, "a.txt", M, &import(vec![o(1, "a", Some(50)), o(0, "b", Some(90)), o(0, "c", None)])).unwrap();
        let got = of_mag(&s.db, M).unwrap();
        assert_eq!(got, [import(vec![o(0, "c", None), o(0, "b", Some(90)), o(1, "a", Some(50))])]);
        assert_eq!(held(&s.db).unwrap()[0].sha256, "x");
        remove(&s.db, "a.txt").unwrap();
        assert!(of_mag(&s.db, M).unwrap().is_empty() && held(&s.db).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
