//! The upgrade to schema 15, where Logging got its fields (PLAN.md D39, D60).

use super::{has_column, rebuild, with_foreign_keys_off, SCHEMA};
use crate::db::Db;
use crate::error::Result;

/// 14 → 15 (PLAN.md D39, D60): Logging's absolutes. Each clip gets its number, by path. What
/// has no field any more (technical note, shot type, tags, people by name) goes into the
/// clip's notes; the lists it came from go. A mag signed off by the old rule is open again:
/// none of its clips has a type yet. Tables SCHEMA made have all of it already.
pub(super) fn to_15(db: &Db) -> Result<()> {
    with_foreign_keys_off(db, 15, || {
        if !has_column(db, "clips", "technical_note")? {
            return Ok(());
        }
        db.exec(OLD_LOGGING_TO_NOTES)?;
        db.exec(
            "DROP TABLE clip_tags;
             DROP TABLE clip_people;
             DROP TABLE tags;
             DROP TABLE people;
             DELETE FROM clip_field_times WHERE field NOT IN ('description', 'rating', 'slow_motion');
             UPDATE mags SET logging_complete = 0 WHERE id IN (SELECT mag_id FROM clips);
             ALTER TABLE clips ADD COLUMN clip_number INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE clips ADD COLUMN slow_motion_set TEXT NOT NULL DEFAULT 'auto';
             UPDATE clips SET slow_motion_set = 'yes' WHERE slow_motion = 1;
             UPDATE clips SET clip_number = n.number FROM
               (SELECT id, ROW_NUMBER() OVER (PARTITION BY mag_id ORDER BY relative_path) AS number FROM clips) n
              WHERE n.id = clips.id;",
        )?;
        rebuild(
            db,
            "clips",
            "id, mag_id, relative_path, original_filename, size, checksum, duration_ms, fps, width, height, \
             audio_streams, audio_channels, proxy_status, hq_status, clip_number, description, rating, slow_motion, \
             slow_motion_set, created_at, updated_at",
        )?;
        // SCHEMA ran before this step: the new clip_people, and the index the rebuild dropped.
        db.exec(SCHEMA)
    })
}

/// Schema 14 → 15: the technical note as the note it was, by who wrote it; the rest in one
/// note after it.
const OLD_LOGGING_TO_NOTES: &str = "
INSERT INTO notes(mag_id, clip_id, at, by, text)
SELECT c.mag_id, c.id, COALESCE(t.edited_at, c.updated_at), COALESCE(t.edited_by, 'magvault'), c.technical_note
  FROM clips c LEFT JOIN clip_field_times t ON t.clip_id = c.id AND t.field = 'technical_note'
 WHERE COALESCE(c.technical_note, '') <> '' ORDER BY c.mag_id, c.relative_path;
INSERT INTO notes(mag_id, clip_id, at, by, text)
SELECT mag_id, id, updated_at, 'magvault',
       'Logged before: ' || SUBSTR(COALESCE('; shot type ' || shot, '') || COALESCE('; tags ' || tags, '')
         || COALESCE('; camera operator ' || operators, '') || COALESCE('; director / producer ' || directors, ''), 3)
  FROM (SELECT c.id, c.mag_id, c.relative_path, c.updated_at, NULLIF(c.shot_type, '') AS shot,
          (SELECT GROUP_CONCAT(tag, ', ') FROM clip_tags WHERE clip_id = c.id) AS tags,
          (SELECT GROUP_CONCAT(name, ', ') FROM clip_people WHERE clip_id = c.id AND role = 'camera_operator')
            AS operators,
          (SELECT GROUP_CONCAT(name, ', ') FROM clip_people WHERE clip_id = c.id AND role = 'director_producer')
            AS directors
        FROM clips c)
 WHERE COALESCE(shot, tags, operators, directors) IS NOT NULL ORDER BY mag_id, relative_path;";

#[cfg(test)]
mod tests {
    use super::super::{ensure_schema, SCHEMA_VERSION};
    use super::*;
    use crate::db::Value;

    #[test]
    fn schema_15_numbers_the_clips_and_keeps_the_old_logging_as_notes() {
        let s = crate::testkit::server("db-to15");
        let (p, m) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000b1");
        crate::testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, Some(25));
        crate::testkit::mag(&s.db, m, p, &[("B/C2.MP4", b"two"), ("A/C1.MP4", b"one"), ("C/C3.MP4", b"three")]);
        // The logging tables as schema 14 had them.
        s.db.exec(
            "PRAGMA foreign_keys = OFF;
             CREATE TABLE old AS SELECT * FROM clips;
             DROP TABLE clips; DROP TABLE clip_people; DROP TABLE notes;
             DROP TABLE clip_movements; DROP TABLE clip_animals;
             CREATE TABLE clips (id TEXT PRIMARY KEY, mag_id TEXT NOT NULL REFERENCES mags(id), relative_path TEXT NOT NULL,
               original_filename TEXT NOT NULL, size INTEGER NOT NULL, checksum TEXT NOT NULL, duration_ms INTEGER, fps TEXT,
               width INTEGER, height INTEGER, audio_streams INTEGER, audio_channels TEXT,
               proxy_status TEXT NOT NULL DEFAULT 'none', hq_status TEXT NOT NULL DEFAULT 'none', description TEXT,
               rating INTEGER, slow_motion INTEGER NOT NULL DEFAULT 0, technical_note TEXT, shot_type TEXT,
               created_at TEXT NOT NULL, updated_at TEXT NOT NULL, UNIQUE (mag_id, relative_path));
             INSERT INTO clips(id, mag_id, relative_path, original_filename, size, checksum, created_at, updated_at)
               SELECT id, mag_id, relative_path, original_filename, size, checksum, created_at, 'then' FROM old;
             DROP TABLE old;
             CREATE TABLE tags (name TEXT PRIMARY KEY COLLATE NOCASE, created_at TEXT NOT NULL);
             CREATE TABLE clip_tags (clip_id TEXT NOT NULL REFERENCES clips(id), tag TEXT NOT NULL REFERENCES tags(name),
               PRIMARY KEY (clip_id, tag));
             CREATE TABLE people (name TEXT PRIMARY KEY COLLATE NOCASE, created_at TEXT NOT NULL);
             CREATE TABLE clip_people (clip_id TEXT NOT NULL REFERENCES clips(id), role TEXT NOT NULL,
               name TEXT NOT NULL REFERENCES people(name), PRIMARY KEY (clip_id, role, name));
             UPDATE clips SET technical_note = 'wind', shot_type = 'wide', slow_motion = 1, rating = 4, description = 'Sun'
              WHERE relative_path = 'A/C1.MP4';
             UPDATE clips SET shot_type = 'close' WHERE relative_path = 'B/C2.MP4';
             INSERT INTO tags VALUES ('dusk', 't');
             INSERT INTO people VALUES ('Thabo', 't');
             INSERT INTO clip_tags SELECT id, 'dusk' FROM clips WHERE relative_path = 'A/C1.MP4';
             INSERT INTO clip_people SELECT id, 'director_producer', 'Thabo' FROM clips WHERE relative_path = 'A/C1.MP4';
             INSERT INTO clip_field_times SELECT id, 'technical_note', 'noted', 'op' FROM clips WHERE relative_path = 'A/C1.MP4';
             INSERT INTO clip_field_times SELECT id, 'rating', 'rated', 'op' FROM clips WHERE relative_path = 'A/C1.MP4';
             UPDATE mags SET logging_complete = 1;
             PRAGMA foreign_keys = ON;
             UPDATE meta SET value = '14' WHERE key = 'schema_version';",
        )
        .unwrap();
        ensure_schema(&s.db).unwrap();
        assert_eq!(s.db.schema_version().unwrap(), SCHEMA_VERSION);
        let text = |sql: &str| -> Vec<String> {
            let row = |r: &Vec<Value>| r.iter().map(Value::s).collect::<Vec<_>>().join(" / ");
            s.db.query(sql, &[]).unwrap().iter().map(row).collect()
        };
        assert_eq!(
            text("SELECT clip_number, relative_path, slow_motion_set, clip_type FROM clips ORDER BY clip_number"),
            ["1 / A/C1.MP4 / yes / ", "2 / B/C2.MP4 / auto / ", "3 / C/C3.MP4 / auto / "]
        );
        assert_eq!(text("SELECT description, rating FROM clips WHERE clip_number = 1"), ["Sun / 4"]);
        assert_eq!(
            text(
                "SELECT c.clip_number, n.at, n.by, n.text FROM notes n JOIN clips c ON c.id = n.clip_id ORDER BY n.id"
            ),
            [
                "1 / noted / op / wind",
                "1 / then / magvault / Logged before: shot type wide; tags dusk; director / producer Thabo",
                "2 / then / magvault / Logged before: shot type close",
            ]
        );
        assert_eq!(text("SELECT field FROM clip_field_times"), ["rating"]);
        assert_eq!(text("SELECT logging_complete FROM mags"), ["0"], "no clip has a type: open again");
        assert!(
            !has_column(&s.db, "clips", "shot_type").unwrap() && !has_column(&s.db, "clip_people", "role").unwrap()
        );
        assert_eq!(text("SELECT COUNT(*) FROM sqlite_master WHERE name IN ('tags', 'people', 'clip_tags')"), ["0"]);
        assert_eq!(text("SELECT COUNT(*) FROM sqlite_master WHERE name = 'clips_by_mag'"), ["1"], "the index is back");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
