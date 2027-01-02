//! The Magvault schema and its migrations (PLAN.md "SQLite schema", "Phase 2 schema").
//! A schema change means a version bump, a migration and a docs update (rulebook §15).

use super::Db;
use crate::error::Result;

mod tables;
mod to_15;
use tables::SCHEMA;
use to_15::to_15;

pub const SCHEMA_VERSION: i64 = 20;

/// Run `f` in one transaction (rolled back on any error, a failed COMMIT included).
fn migrate(db: &Db, f: impl FnOnce() -> Result<()>) -> Result<()> {
    db.transaction(|_| f())
}

/// Create tables if missing and upgrade older schemas. Safe to run on every start.
///
/// The database is in rollback-journal mode (PLAN.md "Producer key": `magvault-producer`
/// opens it read-only, which WAL does not allow without write access to the folder).
pub fn ensure_schema(db: &Db) -> Result<()> {
    super::backups::before_upgrade(db)?;
    ensure_schema_of_copy(db)
}

/// [`ensure_schema`] for a file that is a copy itself (a restore): it is not copied again.
/// That copy would have today's name with yesterday's content, and be the newest one.
pub fn ensure_schema_of_copy(db: &Db) -> Result<()> {
    ensure_schema_from(db).map(drop)
}

/// [`ensure_schema`], logging an upgrade (INFO `system`: `database upgraded: schema 9 → 10`)
/// so the daily log says when the database changed shape.
pub fn ensure_schema_logged(db: &Db, log: &crate::log::Log) -> Result<()> {
    super::backups::before_upgrade(db)?;
    if let Some(from) = ensure_schema_from(db)? {
        log.info("system", &format!("database upgraded: schema {from} → {SCHEMA_VERSION}"));
    }
    Ok(())
}

/// The version the database was upgraded from, if it was.
fn ensure_schema_from(db: &Db) -> Result<Option<i64>> {
    db.exec("PRAGMA journal_mode = DELETE;")?;
    db.exec(SCHEMA)?;
    db.init_meta(SCHEMA_VERSION)?;
    let mut v = db.schema_version()?;
    let from = v;
    while let Some((_, step)) = STEPS.iter().find(|(from, _)| *from == v) {
        step(db)?;
        v += 1;
    }
    if v != SCHEMA_VERSION {
        crate::bail!("database schema version {v} is not supported by this build (expects {SCHEMA_VERSION})");
    }
    crate::projects::store::ensure_unassigned(db)?;
    Ok((from != v).then_some(from))
}

/// One upgrade: it starts at the version given beside it and sets the next one itself.
type Step = fn(&Db) -> Result<()>;

/// Each upgrade, from the version it starts at.
const STEPS: [(i64, Step); 19] = [
    (1, to_2),
    (2, to_3),
    (3, to_4),
    (4, to_5),
    (5, |db| migrate(db, || to_6(db))),
    (6, to_7),
    (7, to_8),
    (8, to_9),
    (9, to_10),
    (10, to_11),
    (11, to_12),
    (12, to_13),
    (13, to_14),
    (14, to_15),
    (15, to_16),
    (16, to_17),
    // What is known of a damaged mag (PLAN.md D66): its tables come from SCHEMA.
    (17, |db| migrate(db, || db.set_schema_version(18))),
    (18, to_19),
    (19, to_20),
];

/// 1 → 2: project requirements and the project log (PLAN.md "Project requirements
/// warning"). project_log comes from SCHEMA.
fn to_2(db: &Db) -> Result<()> {
    migrate(db, || {
        db.exec("ALTER TABLE projects ADD COLUMN requirements TEXT;")?;
        db.set_schema_version(2)
    })
}

/// 2 → 3 (PLAN.md "Phase 2 schema"): project kind (temp / real) and the producer's
/// approval. Every project that exists now migrates as real; new ones are temp unless
/// created in the Project manager.
fn to_3(db: &Db) -> Result<()> {
    migrate(db, || {
        db.exec(
            "ALTER TABLE projects ADD COLUMN kind TEXT NOT NULL DEFAULT 'temp' CHECK (kind IN ('temp','real'));
             ALTER TABLE projects ADD COLUMN approved_at TEXT;
             ALTER TABLE projects ADD COLUMN approved_by TEXT;
             UPDATE projects SET kind = 'real';",
        )?;
        db.set_schema_version(3)
    })
}

/// 3 → 4 (PLAN.md "Zmag manager"): drives SMART called failing, remembered by serial
/// (failing_drives comes from SCHEMA).
fn to_4(db: &Db) -> Result<()> {
    migrate(db, || db.set_schema_version(4))
}

/// 4 → 5 (PLAN.md D29): events for outside scripts, recorded with their step and written
/// out as files by serve (event_outbox comes from SCHEMA).
fn to_5(db: &Db) -> Result<()> {
    migrate(db, || db.set_schema_version(5))
}

/// 6 → 7 (PLAN.md D3, D4): projects are folders of mags. `mag_projects` (from SCHEMA)
/// gets one link per mag, numbered per project in ingest order; each project's
/// `next_mag_number` follows its last number; `kind` takes `unassigned`. SQLite cannot
/// change a CHECK in place, so `projects` is rebuilt, with foreign keys off for the
/// rebuild and checked before the commit (SQLite's own procedure; the pragma cannot change
/// inside a transaction).
fn to_7(db: &Db) -> Result<()> {
    with_foreign_keys_off(db, 7, || {
        rebuild(
            db,
            "projects",
            "id, name, season_or_year, notes, status, created_at, updated_at, seq, requirements, kind, \
             approved_at, approved_by, merged_into",
        )?;
        // A mags table SCHEMA made after an older upgrade has no mags, and no project_id.
        if has_column(db, "mags", "project_id")? {
            db.exec(
                "INSERT INTO mag_projects(mag_id, project_id, mag_number, added_at, added_by)
                   SELECT id, project_id,
                          ROW_NUMBER() OVER (PARTITION BY project_id ORDER BY ingested_at, folder),
                          ingested_at, ingested_by
                   FROM mags;
                 UPDATE projects SET next_mag_number = 1 +
                   (SELECT COALESCE(MAX(mag_number), 0) FROM mag_projects WHERE project_id = projects.id);",
            )?;
        }
        Ok(())
    })
}

/// 7 → 8 (PLAN.md D3): `mags.project_id` goes; a mag's projects are its links. A column
/// with a foreign key cannot be dropped, so `mags` is rebuilt as `projects` was.
fn to_8(db: &Db) -> Result<()> {
    with_foreign_keys_off(db, 8, || {
        if !has_column(db, "mags", "project_id")? {
            return Ok(());
        }
        rebuild(
            db,
            "mags",
            "id, folder, shoot_date, camera_profile_id, file_format, gamma, gamut, status, logging_complete, \
             size_bytes, file_count, source_label, ingested_by, ingested_at, notes, updated_at",
        )
    })
}

/// 8 → 9 (PLAN.md D2): `mags.mixed_cameras`, a card of several cameras, so a mag's name can
/// say `Mixed`. A mags table SCHEMA made, or schema 8 rebuilt from SCHEMA, has it already.
fn to_9(db: &Db) -> Result<()> {
    migrate(db, || {
        if !has_column(db, "mags", "mixed_cameras")? {
            db.exec("ALTER TABLE mags ADD COLUMN mixed_cameras INTEGER NOT NULL DEFAULT 0;")?;
        }
        db.set_schema_version(9)
    })
}

/// 9 → 10 (PLAN.md D37, D39, D40): a mag's facts from ingest. `location` (a name on the
/// locations list), `kind` (`video`, `photo`, `mixed`), `camera_operator` (a person's id on
/// the people list) are empty for mags made before; `primary_project_id` is each mag's first
/// project now. A mags table SCHEMA made has them already.
fn to_10(db: &Db) -> Result<()> {
    migrate(db, || {
        if !has_column(db, "mags", "kind")? {
            db.exec(
                "ALTER TABLE mags ADD COLUMN location TEXT NOT NULL DEFAULT '';
                 ALTER TABLE mags ADD COLUMN kind TEXT NOT NULL DEFAULT '' CHECK (kind IN ('','video','photo','mixed'));
                 ALTER TABLE mags ADD COLUMN camera_operator TEXT NOT NULL DEFAULT '';
                 ALTER TABLE mags ADD COLUMN primary_project_id TEXT REFERENCES projects(id);",
            )?;
        }
        db.exec(
            "UPDATE mags SET primary_project_id =
               (SELECT l.project_id FROM mag_projects l WHERE l.mag_id = mags.id AND l.removed_at IS NULL
                 ORDER BY l.added_at, l.rowid LIMIT 1)
             WHERE primary_project_id IS NULL;",
        )?;
        db.set_schema_version(10)
    })
}

/// 10 → 11 (PLAN.md D35): exports are whole mags. `export_mags` (from SCHEMA) replaces
/// `export_clips`; the clip-list exports made before (test data only) go with their rows and
/// their cold pulls. Their folders in the bins are cleared by hand.
fn to_11(db: &Db) -> Result<()> {
    migrate(db, || {
        db.exec(
            "DELETE FROM cold_pull_requests WHERE export_id IS NOT NULL;
             DELETE FROM copy_jobs WHERE export_id IS NOT NULL;
             DROP TABLE IF EXISTS export_clips;
             DELETE FROM exports;",
        )?;
        db.set_schema_version(11)
    })
}

/// 11 → 12 (PLAN.md D35): an export's mag may be `checking`,
/// there already and being checked before it is copied again. A CHECK cannot change in
/// place, so `export_mags` is rebuilt.
fn to_12(db: &Db) -> Result<()> {
    with_foreign_keys_off(db, 12, || rebuild(db, "export_mags", "export_id, mag_id, state, error, added_at, done_at"))
}

/// 12 → 13 (PLAN.md D38): what people did to an export in the bins. `exports.removed_at`:
/// its folder is gone; `export_mags`: how a copy differs, a full check's finding, and a full
/// check asked for. Tables SCHEMA made, or schema 12 rebuilt from it, have them already.
fn to_13(db: &Db) -> Result<()> {
    migrate(db, || {
        if !has_column(db, "exports", "removed_at")? {
            db.exec("ALTER TABLE exports ADD COLUMN removed_at TEXT;")?;
        }
        if !has_column(db, "export_mags", "changed")? {
            db.exec(
                "ALTER TABLE export_mags ADD COLUMN changed TEXT;
                 ALTER TABLE export_mags ADD COLUMN hash_error TEXT;
                 ALTER TABLE export_mags ADD COLUMN check_asked INTEGER NOT NULL DEFAULT 0;",
            )?;
        }
        db.set_schema_version(13)
    })
}

/// 13 → 14: a check asked for of a mag's copy on a zmag (`zmag-check`).
fn to_14(db: &Db) -> Result<()> {
    migrate(db, || {
        if !has_column(db, "placements", "check_asked")? {
            db.exec("ALTER TABLE placements ADD COLUMN check_asked INTEGER NOT NULL DEFAULT 0;")?;
        }
        db.set_schema_version(14)
    })
}

/// 15 → 16 (PLAN.md D60): a mag's logging changed after it was marked complete.
fn to_16(db: &Db) -> Result<()> {
    migrate(db, || {
        if !has_column(db, "mags", "logging_edited")? {
            db.exec("ALTER TABLE mags ADD COLUMN logging_edited INTEGER NOT NULL DEFAULT 0;")?;
        }
        db.set_schema_version(16)
    })
}

/// 16 → 17 (PLAN.md D31): what import files offer (`imports` and `import_values` come from
/// SCHEMA).
fn to_17(db: &Db) -> Result<()> {
    migrate(db, || db.set_schema_version(17))
}

/// 18 → 19 (PLAN.md D30, D40): photos. A clip is a video or a photo; what only a photo has
/// is empty for the clips there are, which are all video.
fn to_19(db: &Db) -> Result<()> {
    migrate(db, || {
        if !has_column(db, "clips", "kind")? {
            db.exec(
                "ALTER TABLE clips ADD COLUMN kind TEXT NOT NULL DEFAULT 'video' CHECK (kind IN ('video','photo'));
                 ALTER TABLE clips ADD COLUMN photo_files TEXT NOT NULL DEFAULT '';
                 ALTER TABLE clips ADD COLUMN taken_at TEXT NOT NULL DEFAULT '';
                 ALTER TABLE clips ADD COLUMN burst INTEGER;
                 ALTER TABLE clips ADD COLUMN camera_settings TEXT NOT NULL DEFAULT '';",
            )?;
        }
        db.set_schema_version(19)
    })
}

/// 19 → 20 (PLAN.md D83): who a mag was taken in by, and on which computer, as the server
/// knows it. Empty for the mags there are: nothing old is written again.
fn to_20(db: &Db) -> Result<()> {
    migrate(db, || {
        if !has_column(db, "mags", "taken_in_on")? {
            db.exec(
                "ALTER TABLE mags ADD COLUMN taken_in_by TEXT NOT NULL DEFAULT '';
                 ALTER TABLE mags ADD COLUMN taken_in_on TEXT NOT NULL DEFAULT '';",
            )?;
        }
        db.set_schema_version(20)
    })
}

/// Run `f` and set `version` in one transaction with foreign keys off, then check every
/// foreign key before the commit (SQLite's procedure for a table rebuild; the pragma cannot
/// change inside a transaction). Foreign keys are on again afterwards, whatever happened.
fn with_foreign_keys_off(db: &Db, version: i64, f: impl FnOnce() -> Result<()>) -> Result<()> {
    db.exec("PRAGMA foreign_keys = OFF;")?;
    let done = migrate(db, || {
        f()?;
        if let Some(row) = db.query_one("PRAGMA foreign_key_check", &[])? {
            crate::bail!("schema {version}: a foreign key no longer holds after the upgrade ({row:?})");
        }
        db.set_schema_version(version)
    });
    db.exec("PRAGMA foreign_keys = ON;")?;
    done
}

/// `table` made again as SCHEMA has it now, with its rows and the columns `cols` (those the
/// two have in common).
fn rebuild(db: &Db, table: &str, cols: &str) -> Result<()> {
    let head = format!("CREATE TABLE IF NOT EXISTS {table} (");
    let missing = || crate::error::Error::new(format!("schema: no whole {table} table in SCHEMA"));
    let at = SCHEMA.find(&head).ok_or_else(missing)?;
    // The table ends at the first `)` on a line of its own (a comment may hold one).
    let len = SCHEMA[at..].find("\n);").ok_or_else(missing)?;
    let create = SCHEMA[at..at + len + 3].replacen(&head, &format!("CREATE TABLE {table}_new ("), 1);
    db.exec(&format!(
        "{create}
         INSERT INTO {table}_new({cols}) SELECT {cols} FROM {table};
         DROP TABLE {table};
         ALTER TABLE {table}_new RENAME TO {table};"
    ))
}

/// 5 → 6 (PLAN.md D48): a merged temp names the project it went into, filled for earlier
/// merges from their project-log line; the unused `seq` on mags and clips goes.
fn to_6(db: &Db) -> Result<()> {
    db.exec("ALTER TABLE projects ADD COLUMN merged_into TEXT REFERENCES projects(id);")?;
    // Tables made by SCHEMA after an older upgrade never had it.
    for table in ["mags", "clips"] {
        if has_column(db, table, "seq")? {
            db.exec(&format!("ALTER TABLE {table} DROP COLUMN seq;"))?;
        }
    }
    fill_merged_into(db)?;
    db.set_schema_version(6)
}

/// Schema 5 → 6: each merged temp's target, read from its newest "Merged into <name>
/// [<uuid>] by <account>: …" project-log line, until schema 6 the only record of it. A line
/// whose UUID is not a project is left out, and that temp keeps `merged_into` empty.
fn fill_merged_into(db: &Db) -> Result<()> {
    use super::{FromRow, NamedRow};
    struct Line {
        project: String,
        message: String,
    }
    impl FromRow for Line {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Line { project: r.text("project_id")?, message: r.text("message")? })
        }
    }
    let lines: Vec<Line> = db.query_as(
        "SELECT l.project_id, l.message FROM project_log l JOIN projects p ON p.id = l.project_id
         WHERE p.kind = 'temp' AND l.message LIKE 'Merged into %' ORDER BY l.id",
        &[],
    )?;
    for line in &lines {
        if let Some(target) = merge_target(&line.message) {
            db.execute(
                "UPDATE projects SET merged_into = ?2 WHERE id = ?1 AND EXISTS (SELECT 1 FROM projects WHERE id = ?2)",
                &[line.project.as_str().into(), target.into()],
            )?;
        }
    }
    Ok(())
}

/// Whether `table` has the column `col` (both written in this file, never taken from input).
fn has_column(db: &Db, table: &str, col: &str) -> Result<bool> {
    let found = db.query_one(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"), &[col.into()])?;
    Ok(found.is_some())
}

/// The UUID in "Merged into <name> [<uuid>] by <account>: …". It ends at the last "] by "
/// (a name may hold brackets; an account name does not hold "] by ").
fn merge_target(line: &str) -> Option<&str> {
    let end = line.rfind("] by ")?;
    let id = line.get(end.checked_sub(36)?..end)?;
    crate::util::uuid_ok(id).then_some(id)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn an_upgrade_is_logged_once_and_a_current_database_says_nothing() {
        let dir = std::env::temp_dir().join(format!("mv-db-uplog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("m.sqlite")).unwrap();
        ensure_schema(&db).unwrap();
        // Back at 9 (the columns stay; the step adds only what is missing).
        db.exec("UPDATE meta SET value = '9' WHERE key = 'schema_version';").unwrap();
        let log = crate::log::Log::new(&dir.join("logs"));
        ensure_schema_logged(&db, &log).unwrap();
        ensure_schema_logged(&db, &log).unwrap();
        let text: String = std::fs::read_dir(dir.join("logs"))
            .unwrap()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap())
            .collect();
        let lines: Vec<&str> = text.lines().filter(|l| l.contains("database upgraded")).collect();
        assert_eq!(lines.len(), 1, "{text}");
        assert!(lines[0].contains("INFO   system    database upgraded: schema 9 → 20"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
