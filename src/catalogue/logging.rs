//! The logging in the catalogue (PLAN.md D42): what the logging clients pick from and show.
//! Each clip's readable name is worked out here; its fields are copied in `fill.sql`. The
//! names of people are in the fuller file only: in the general one a clip's name leaves the
//! person out.

use super::build::Files;
use crate::cliplog::{clip_name, Field, Kind, Lists, Movement, Size};
use crate::db::{Db, FromRow, NamedRow};
use crate::error::Result;
use crate::lists::species;
use std::collections::BTreeMap;

/// Clip id → its name in the general file, and in the fuller one.
pub struct ClipNames(BTreeMap<String, (String, String)>);

struct MagPlace {
    id: String,
    location: String,
}

impl FromRow for MagPlace {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagPlace { id: r.text("id")?, location: r.text("location")? })
    }
}

impl ClipNames {
    /// # Errors
    /// A database error, or a species list that does not read.
    pub fn read(live: &Db, files: &Files) -> Result<ClipNames> {
        let mut lists = Lists { species: species::catalogue()?, ..Lists::default() };
        let mags: Vec<MagPlace> = live.query_as("SELECT id, COALESCE(location, '') AS location FROM mags", &[])?;
        let mut logs = Vec::new();
        for m in mags {
            logs.extend(
                crate::mag::store::mag_logs(live, &m.id)?.into_iter().map(|(c, log)| (c, log, m.location.clone())),
            );
        }
        let named = |lists: &Lists| -> Vec<String> {
            logs.iter().map(|(c, log, place)| clip_name(log, c.kind(), c.number, place, lists)).collect()
        };
        let general = named(&lists);
        lists.people = files.people.clone();
        let fuller = named(&lists);
        let ids = logs.iter().map(|(c, _, _)| c.id.clone());
        Ok(ClipNames(ids.zip(general.into_iter().zip(fuller)).collect()))
    }

    /// For `fill.sql`: the names of the general file.
    pub fn insert(&self, db: &Db) -> Result<()> {
        db.exec("CREATE TEMP TABLE clip_names (clip TEXT PRIMARY KEY, name TEXT);")?;
        for (clip, (general, _)) in &self.0 {
            db.execute("INSERT INTO temp.clip_names VALUES (?1, ?2)", &[clip.into(), general.into()])?;
        }
        Ok(())
    }

    /// The names that have a person in them.
    fn with_people(&self) -> impl Iterator<Item = (&String, &String)> {
        self.0.iter().filter(|(_, (general, fuller))| general != fuller).map(|(clip, (_, fuller))| (clip, fuller))
    }
}

/// `logging_values.field` of the types a photo can have.
const PHOTO_TYPE: &str = "photo_type";

/// The fixed values and the species list, for the pickers of a client.
pub fn add_lists(db: &Db) -> Result<()> {
    let mut values: Vec<(&str, String, &str, String)> = Vec::new();
    let types = |k: Kind, field| k.types().iter().map(move |t| (field, t.to_string(), t.label(), t.key().to_string()));
    values.extend(types(Kind::Video, Field::Type.as_str()));
    let digit = |i: usize| (i + 1).to_string();
    values
        .extend(Size::ALL.iter().enumerate().map(|(i, s)| (Field::Size.as_str(), s.to_string(), s.label(), digit(i))));
    values.extend(
        Movement::ALL.iter().enumerate().map(|(i, m)| (Field::Movements.as_str(), m.to_string(), m.label(), digit(i))),
    );
    values.extend(types(Kind::Photo, PHOTO_TYPE));
    for (i, (field, value, label, key)) in values.into_iter().enumerate() {
        let row = [field.into(), value.into(), label.into(), key.into(), (i as i64).into()];
        db.execute("INSERT INTO logging_values VALUES (?1, ?2, ?3, ?4, ?5)", &row)?;
    }
    let mut list = species::catalogue()?;
    list.sort_by_key(|s| s.id);
    for s in &list {
        let row = [
            s.id.into(),
            s.name.into(),
            s.scientific.into(),
            s.others.join("; ").into(),
            s.other_ids().join("; ").into(),
            (!s.is_picked()).into(),
        ];
        db.execute("INSERT INTO species VALUES (?1, ?2, ?3, ?4, ?5, ?6)", &row)?;
    }
    Ok(())
}

/// The fuller file: who is in each clip, the clip names with a person in them, and the notes
/// with who wrote them.
pub fn add_people(db: &Db, names: &ClipNames) -> Result<()> {
    db.exec(
        "CREATE TABLE clip_people (
           clip_uuid TEXT NOT NULL, position INTEGER NOT NULL, person_id TEXT NOT NULL,
           PRIMARY KEY (clip_uuid, position)) WITHOUT ROWID;
         CREATE TABLE notes (
           mag_uuid TEXT NOT NULL, clip_uuid TEXT NOT NULL, position INTEGER NOT NULL,
           at TEXT NOT NULL, by TEXT NOT NULL, text TEXT NOT NULL,
           PRIMARY KEY (mag_uuid, clip_uuid, position)) WITHOUT ROWID;
         INSERT INTO clip_people SELECT p.clip_id, p.position, p.person
           FROM live.clip_people p JOIN clips c ON c.uuid = p.clip_id ORDER BY p.clip_id, p.position;
         INSERT INTO notes SELECT n.mag_id, COALESCE(n.clip_id, ''), n.id, n.at, n.by, n.text
           FROM live.notes n JOIN mags m ON m.uuid = n.mag_id ORDER BY n.mag_id, COALESCE(n.clip_id, ''), n.id;",
    )?;
    for (clip, name) in names.with_people() {
        db.execute("UPDATE clips SET name = ?2 WHERE uuid = ?1", &[clip.into(), name.into()])?;
    }
    Ok(())
}

/// The fuller file: who is logging which mag now.
pub fn add_claims(db: &Db, claims: &[crate::claims::Claim]) -> Result<()> {
    db.exec(
        "CREATE TABLE claims (
           mag_uuid TEXT PRIMARY KEY, holder TEXT NOT NULL, name TEXT NOT NULL,
           since TEXT NOT NULL, until TEXT NOT NULL) WITHOUT ROWID;",
    )?;
    for c in claims {
        let row = [&c.holder.id, &c.holder.name, &c.since, &c.until, &c.mag].map(Into::into);
        db.execute("INSERT INTO claims SELECT uuid, ?1, ?2, ?3, ?4 FROM mags WHERE folder = ?5", &row)?;
    }
    Ok(())
}

/// The fuller file: what outside tools offer for the mags' logging (PLAN.md D31).
pub fn add_imports(db: &Db) -> Result<()> {
    db.exec(
        "CREATE TABLE imports (
           mag_uuid TEXT NOT NULL, source TEXT NOT NULL, created TEXT NOT NULL,
           PRIMARY KEY (mag_uuid, source)) WITHOUT ROWID;
         CREATE TABLE import_values (
           mag_uuid TEXT NOT NULL, source TEXT NOT NULL, clip_uuid TEXT NOT NULL, species_id TEXT NOT NULL,
           confidence INTEGER, PRIMARY KEY (mag_uuid, source, clip_uuid, species_id)) WITHOUT ROWID;
         INSERT INTO imports SELECT i.mag_id, i.source, i.created
           FROM live.imports i JOIN mags m ON m.uuid = i.mag_id ORDER BY i.mag_id, i.source;
         INSERT INTO import_values SELECT i.mag_id, i.source, v.clip_id, v.animal, v.confidence
           FROM live.import_values v JOIN live.imports i ON i.file = v.file JOIN clips c ON c.uuid = v.clip_id
          ORDER BY i.mag_id, i.source, v.clip_id, v.animal;",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_gets_every_fixed_value_with_its_key_and_the_species_list() {
        let dir = crate::testkit::scratch("cat-values");
        let db = Db::create_unsynced(&dir.join("c.sqlite")).unwrap();
        db.exec(include_str!("tables.sql")).unwrap();
        add_lists(&db).unwrap();
        let rows = |sql: &str| -> Vec<String> {
            let line = |r: Vec<crate::db::Value>| r.iter().map(crate::db::Value::s).collect::<Vec<_>>().join("|");
            db.query(sql, &[]).unwrap().into_iter().map(line).collect()
        };
        let all = Kind::Video.types().len() + Kind::Photo.types().len() + Size::ALL.len() + Movement::ALL.len();
        assert_eq!(rows("SELECT COUNT(*) FROM logging_values"), [all.to_string()]);
        let first = "SELECT field, value, key FROM logging_values WHERE position IN (0, 7, 12, 18) ORDER BY position";
        assert_eq!(
            rows(first),
            ["type|interview|i", "size|extreme-wide|1", "movements|zoom|1", "photo_type|wildlife|w"]
        );
        assert_eq!(rows("SELECT scientific, retired FROM species WHERE name = 'Lion'"), ["Panthera leo|0"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
