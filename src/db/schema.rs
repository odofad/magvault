//! The Magvault schema and its migrations (PLAN.md "SQLite schema", "Phase 2 schema").
//! A schema change means a version bump, a migration and a docs update (rulebook §15).

use super::Db;
use crate::error::Result;

pub const SCHEMA_VERSION: i64 = 9;

/// Run `f` in one transaction (rolled back on any error, a failed COMMIT included).
fn migrate(db: &Db, f: impl FnOnce() -> Result<()>) -> Result<()> {
    db.transaction(|_| f())
}

/// Create tables if missing and upgrade older schemas. Safe to run on every start.
///
/// The database is in rollback-journal mode (PLAN.md "Producer key": `magvault-producer`
/// opens it read-only, which WAL does not allow without write access to the folder).
pub fn ensure_schema(db: &Db) -> Result<()> {
    db.exec("PRAGMA journal_mode = DELETE;")?;
    db.exec(SCHEMA)?;
    db.init_meta(SCHEMA_VERSION)?;
    let mut v = db.schema_version()?;
    while let Some((_, step)) = STEPS.iter().find(|(from, _)| *from == v) {
        step(db)?;
        v += 1;
    }
    if v != SCHEMA_VERSION {
        crate::bail!("database schema version {v} is not supported by this build (expects {SCHEMA_VERSION})");
    }
    crate::projects::store::ensure_unassigned(db)
}

/// One upgrade: it starts at the version given beside it and sets the next one itself.
type Step = fn(&Db) -> Result<()>;

/// Each upgrade, from the version it starts at.
const STEPS: [(i64, Step); 8] =
    [(1, to_2), (2, to_3), (3, to_4), (4, to_5), (5, |db| migrate(db, || to_6(db))), (6, to_7), (7, to_8), (8, to_9)];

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

/// The tables. `seq` is a project's place in the order (`projects::store::next_order`).
/// (Comments here, not in the SQL, keep the stored schema text the same for old and new
/// databases.)
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
  id              TEXT PRIMARY KEY,
  name            TEXT NOT NULL,
  season_or_year  TEXT,
  notes           TEXT,
  status          TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed')),
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL,
  seq             INTEGER NOT NULL DEFAULT 0,
  -- `fps=25 res=HD gop=intra`; FPS required for projects created from Phase 2 on.
  requirements    TEXT,
  -- temp: created by ingest `n` (or an unknown project on upload); not encoded.
  -- real: created in the Project manager. Projects from schema 2 migrate as real.
  kind            TEXT NOT NULL DEFAULT 'temp' CHECK (kind IN ('temp','real','unassigned')),
  approved_at     TEXT,
  approved_by     TEXT,
  merged_into     TEXT REFERENCES projects(id),
  -- The number the next mag to join gets (schema 7, PLAN.md D3), never lowered.
  next_mag_number INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS project_log (
  id          INTEGER PRIMARY KEY,
  project_id  TEXT NOT NULL REFERENCES projects(id),
  mag_id      TEXT,
  at          TEXT NOT NULL,
  level       TEXT NOT NULL CHECK (level IN ('INFO','WARN','ERROR')),
  message     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mags (
  id                TEXT PRIMARY KEY,
  folder            TEXT NOT NULL UNIQUE,
  shoot_date        TEXT NOT NULL,
  camera_profile_id TEXT,
  file_format       TEXT NOT NULL,
  gamma             TEXT NOT NULL,
  gamut             TEXT NOT NULL,
  status            TEXT NOT NULL CHECK (status IN ('ingesting','online','cold','pulling','failed')),
  logging_complete  INTEGER NOT NULL DEFAULT 0,
  size_bytes        INTEGER NOT NULL,
  file_count        INTEGER NOT NULL,
  source_label      TEXT,
  ingested_by       TEXT NOT NULL,
  ingested_at       TEXT NOT NULL,
  notes             TEXT,
  updated_at        TEXT NOT NULL,
  -- A card of several cameras the operator accepted (schema 9): `Mixed` in its name, D2.
  mixed_cameras     INTEGER NOT NULL DEFAULT 0
);

-- Which projects a mag is in, and its number in each (schema 7, PLAN.md D3). A link is
-- never deleted, only marked removed, so a mag that rejoins gets its old number back.
CREATE TABLE IF NOT EXISTS mag_projects (
  mag_id      TEXT NOT NULL REFERENCES mags(id),
  project_id  TEXT NOT NULL REFERENCES projects(id),
  mag_number  INTEGER NOT NULL,
  added_at    TEXT NOT NULL,
  added_by    TEXT NOT NULL,
  removed_at  TEXT,
  removed_by  TEXT,
  PRIMARY KEY (mag_id, project_id),
  UNIQUE (project_id, mag_number)
);

CREATE TABLE IF NOT EXISTS clips (
  id                TEXT PRIMARY KEY,
  mag_id            TEXT NOT NULL REFERENCES mags(id),
  relative_path     TEXT NOT NULL,
  original_filename TEXT NOT NULL,
  size              INTEGER NOT NULL,
  checksum          TEXT NOT NULL,
  duration_ms       INTEGER,
  fps               TEXT,
  width             INTEGER,
  height            INTEGER,
  audio_streams     INTEGER,
  audio_channels    TEXT,
  proxy_status      TEXT NOT NULL DEFAULT 'none' CHECK (proxy_status IN ('none','pending','ready','failed')),
  hq_status         TEXT NOT NULL DEFAULT 'none' CHECK (hq_status IN ('none','pending','ready','failed')),
  description       TEXT,
  rating            INTEGER CHECK (rating BETWEEN 1 AND 5),
  slow_motion       INTEGER NOT NULL DEFAULT 0,
  technical_note    TEXT,
  shot_type         TEXT,
  created_at        TEXT NOT NULL,
  updated_at        TEXT NOT NULL,
  UNIQUE (mag_id, relative_path)
);

CREATE TABLE IF NOT EXISTS files (
  mag_id         TEXT NOT NULL REFERENCES mags(id),
  relative_path  TEXT NOT NULL,
  size           INTEGER NOT NULL,
  mtime          TEXT NOT NULL,
  sha256         TEXT NOT NULL,
  role           TEXT NOT NULL CHECK (role IN ('media','sidecar','other')),
  clip_id        TEXT REFERENCES clips(id),
  PRIMARY KEY (mag_id, relative_path)
);

CREATE TABLE IF NOT EXISTS tags (
  name       TEXT PRIMARY KEY COLLATE NOCASE,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS clip_tags (
  clip_id TEXT NOT NULL REFERENCES clips(id),
  tag     TEXT NOT NULL REFERENCES tags(name),
  PRIMARY KEY (clip_id, tag)
);

CREATE TABLE IF NOT EXISTS people (
  name       TEXT PRIMARY KEY COLLATE NOCASE,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS clip_people (
  clip_id TEXT NOT NULL REFERENCES clips(id),
  role    TEXT NOT NULL CHECK (role IN ('camera_operator','director_producer')),
  name    TEXT NOT NULL REFERENCES people(name),
  PRIMARY KEY (clip_id, role, name)
);

CREATE TABLE IF NOT EXISTS clip_field_times (
  clip_id    TEXT NOT NULL REFERENCES clips(id),
  field      TEXT NOT NULL,
  edited_at  TEXT NOT NULL,
  edited_by  TEXT NOT NULL,
  PRIMARY KEY (clip_id, field)
);

-- Events for outside scripts (schema 5, PLAN.md D29): recorded in the step's own
-- transaction, written out as files in the events folder by serve, then deleted here.
-- AUTOINCREMENT: a seq is never given out twice, even after its row is gone.
CREATE TABLE IF NOT EXISTS event_outbox (
  seq    INTEGER PRIMARY KEY AUTOINCREMENT,
  at     TEXT NOT NULL,
  event  TEXT NOT NULL,
  body   TEXT NOT NULL
);

-- Drives the root helper refused because SMART calls them failing (schema 4): shown red and
-- skipped in the Zmag manager's drive lists. Kept by serial; the kernel name moves.
CREATE TABLE IF NOT EXISTS failing_drives (
  serial   TEXT PRIMARY KEY,
  said     TEXT NOT NULL,
  seen_at  TEXT NOT NULL,
  seen_by  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS zmags (
  id             TEXT PRIMARY KEY,
  role           TEXT NOT NULL CHECK (role IN ('primary','backup')),
  pool_guid      TEXT NOT NULL UNIQUE,
  station        TEXT NOT NULL DEFAULT 'local',
  capacity_bytes INTEGER,
  created_at     TEXT NOT NULL,
  last_seen_at   TEXT,
  notes          TEXT
);

CREATE TABLE IF NOT EXISTS placements (
  id          TEXT PRIMARY KEY,
  mag_id      TEXT NOT NULL REFERENCES mags(id),
  zmag_id     TEXT NOT NULL REFERENCES zmags(id),
  copy_number INTEGER,
  status      TEXT NOT NULL CHECK (status IN ('copying','complete','failed','suspect')),
  copied_at   TEXT,
  verified_at TEXT,
  error       TEXT,
  notes       TEXT,
  UNIQUE (mag_id, zmag_id)
);

CREATE TABLE IF NOT EXISTS exports (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL UNIQUE,
  project_id  TEXT REFERENCES projects(id),
  created_by  TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL,
  notes       TEXT
);

CREATE TABLE IF NOT EXISTS export_clips (
  export_id   TEXT NOT NULL REFERENCES exports(id),
  clip_id     TEXT NOT NULL REFERENCES clips(id),
  in_point    TEXT,
  out_point   TEXT,
  copy_status TEXT NOT NULL DEFAULT 'pending' CHECK (copy_status IN ('pending','copying','done','failed')),
  PRIMARY KEY (export_id, clip_id)
);

CREATE TABLE IF NOT EXISTS cold_pull_requests (
  id           TEXT PRIMARY KEY,
  mag_id       TEXT NOT NULL REFERENCES mags(id),
  zmag_id      TEXT REFERENCES zmags(id),
  export_id    TEXT REFERENCES exports(id),
  requested_by TEXT NOT NULL,
  status       TEXT NOT NULL CHECK (status IN ('pending','dock_needed','pulling','complete','failed','cancelled')),
  error        TEXT,
  created_at   TEXT NOT NULL,
  completed_at TEXT,
  notes        TEXT
);

CREATE TABLE IF NOT EXISTS encoder_jobs (
  id               TEXT PRIMARY KEY,
  type             TEXT NOT NULL CHECK (type IN ('320p','hq','custom')),
  mag_id           TEXT NOT NULL REFERENCES mags(id),
  profile_id       TEXT NOT NULL,
  priority         INTEGER NOT NULL DEFAULT 0,
  status           TEXT NOT NULL CHECK (status IN ('queued','running','done','failed','cancelled')),
  cancel_requested INTEGER NOT NULL DEFAULT 0,
  clips_total      INTEGER NOT NULL,
  clips_done       INTEGER NOT NULL DEFAULT 0,
  progress         INTEGER NOT NULL DEFAULT 0,
  output_root      TEXT NOT NULL,
  attempts         INTEGER NOT NULL DEFAULT 0,
  requested_by     TEXT NOT NULL,
  created_at       TEXT NOT NULL,
  started_at       TEXT,
  finished_at      TEXT,
  error            TEXT
);

CREATE TABLE IF NOT EXISTS encoder_job_clips (
  job_id  TEXT NOT NULL REFERENCES encoder_jobs(id),
  clip_id TEXT NOT NULL REFERENCES clips(id),
  status  TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','done','failed')),
  error   TEXT,
  PRIMARY KEY (job_id, clip_id)
);

CREATE TABLE IF NOT EXISTS copy_jobs (
  id               TEXT PRIMARY KEY,
  kind             TEXT NOT NULL CHECK (kind IN ('zmag_copy','export_copy','incoming_commit')),
  mag_id           TEXT REFERENCES mags(id),
  zmag_id          TEXT REFERENCES zmags(id),
  export_id        TEXT REFERENCES exports(id),
  status           TEXT NOT NULL CHECK (status IN ('queued','running','done','failed','cancelled')),
  cancel_requested INTEGER NOT NULL DEFAULT 0,
  bytes_total      INTEGER,
  bytes_done       INTEGER NOT NULL DEFAULT 0,
  attempts         INTEGER NOT NULL DEFAULT 0,
  requested_by     TEXT NOT NULL,
  created_at       TEXT NOT NULL,
  started_at       TEXT,
  finished_at      TEXT,
  error            TEXT
);

CREATE INDEX IF NOT EXISTS clips_by_mag      ON clips(mag_id);
CREATE INDEX IF NOT EXISTS files_by_clip     ON files(clip_id);
CREATE INDEX IF NOT EXISTS placements_by_mag ON placements(mag_id);
CREATE INDEX IF NOT EXISTS jobs_queue        ON encoder_jobs(status, priority DESC, created_at);
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Value;

    fn check_values(table: &str, col: &str) -> Vec<String> {
        let start = SCHEMA.find(&format!("CREATE TABLE IF NOT EXISTS {table} (")).expect("table in schema");
        let body = &SCHEMA[start..start + SCHEMA[start..].find("\n);").expect("table end")];
        let line = body.lines().find(|l| l.trim_start().starts_with(&format!("{col} "))).expect("column");
        let inside = &line[line.find("IN (").expect("CHECK IN") + 4..];
        inside[..inside.find(')').unwrap()].split(',').map(|v| v.trim().trim_matches('\'').to_string()).collect()
    }

    fn names<T: Copy>(all: &[T], f: impl Fn(T) -> &'static str) -> Vec<String> {
        all.iter().map(|v| f(*v).to_string()).collect()
    }

    #[test]
    fn typed_vocabulary_matches_the_schema_checks() {
        use crate::encoder::queue::{JobClipStatus, JobStatus, JobType};
        use crate::mag::store::{MagStatus, ProxyStatus};
        use crate::projects::store::{Kind, ProjectStatus};
        assert_eq!(check_values("projects", "status"), names(ProjectStatus::ALL, ProjectStatus::as_str));
        assert_eq!(check_values("projects", "kind"), names(Kind::ALL, Kind::as_str));
        assert_eq!(check_values("mags", "status"), names(MagStatus::ALL, MagStatus::as_str));
        assert_eq!(check_values("clips", "proxy_status"), names(ProxyStatus::ALL, ProxyStatus::as_str));
        assert_eq!(check_values("clips", "hq_status"), names(ProxyStatus::ALL, ProxyStatus::as_str));
        assert_eq!(check_values("encoder_jobs", "type"), names(JobType::ALL, JobType::as_str));
        assert_eq!(check_values("encoder_jobs", "status"), names(JobStatus::ALL, JobStatus::as_str));
        assert_eq!(check_values("encoder_job_clips", "status"), names(JobClipStatus::ALL, JobClipStatus::as_str));
        use crate::library::store::{CopyStatus, PullStatus};
        assert_eq!(check_values("export_clips", "copy_status"), names(CopyStatus::ALL, CopyStatus::as_str));
        assert_eq!(check_values("cold_pull_requests", "status"), names(PullStatus::ALL, PullStatus::as_str));
    }

    #[test]
    fn schema_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("mv-db-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite");
        let _ = std::fs::remove_file(&path);
        let db = Db::open(&path).unwrap();
        ensure_schema(&db).unwrap();
        ensure_schema(&db).unwrap(); // idempotent
        db.execute("INSERT INTO projects(id,name,status,created_at,updated_at,requirements) VALUES ('p0','R','open','t','t','fps=25')", &[]).unwrap();
        db.execute(
            "INSERT INTO projects(id,name,status,created_at,updated_at) VALUES (?1,?2,'open',?3,?3)",
            &["p1".into(), "Name with 'quote' | pipe".into(), "2026-01-01T00:00:00Z".into()],
        )
        .unwrap();
        let rows = db.query("SELECT name, seq FROM projects WHERE id = ?1", &["p1".into()]).unwrap();
        assert_eq!(rows[0][0], Value::Text("Name with 'quote' | pipe".into()));
        assert_eq!(rows[0][1], Value::Int(0));
        // foreign keys enforced
        assert!(db
            .execute(
                "INSERT INTO mags(id,project_id,folder,shoot_date,file_format,gamma,gamut,status,size_bytes,file_count,ingested_by,ingested_at,updated_at) VALUES ('m','nope','f','2026-01-01','a','b','c','online',0,0,'x','t','t')",
                &[]
            )
            .is_err());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn schema_1_is_upgraded() {
        let dir = std::env::temp_dir().join(format!("mv-db-up-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite");
        let _ = std::fs::remove_file(&path);
        let db = Db::open(&path).unwrap();
        db.exec("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT NOT NULL, season_or_year TEXT, notes TEXT,
                   status TEXT NOT NULL DEFAULT 'open', created_at TEXT NOT NULL, updated_at TEXT NOT NULL, seq INTEGER NOT NULL DEFAULT 0);
                 INSERT INTO meta VALUES ('schema_version','1');
                 INSERT INTO projects(id,name,status,created_at,updated_at) VALUES ('p1','Old','open','t','t');").unwrap();
        ensure_schema(&db).unwrap();
        db.execute("UPDATE projects SET requirements = 'res=HD' WHERE id = 'p1'", &[]).unwrap();
        db.execute("INSERT INTO project_log(project_id, at, level, message) VALUES ('p1','t','WARN','x')", &[])
            .unwrap();
        assert_eq!(
            db.query_one("SELECT value FROM meta WHERE key='schema_version'", &[]).unwrap().unwrap()[0].s(),
            SCHEMA_VERSION.to_string()
        );
        db.execute("INSERT INTO failing_drives VALUES ('Z1Z91EMK','x','t','magvault')", &[]).unwrap();
        db.execute("INSERT INTO event_outbox (at, event, body) VALUES ('t','problem','')", &[]).unwrap();
        assert_eq!(db.query_one("SELECT kind FROM projects WHERE id='p1'", &[]).unwrap().unwrap()[0].s(), "real");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn schema_2_projects_migrate_as_real() {
        let dir = std::env::temp_dir().join(format!("mv-db-up3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite");
        let _ = std::fs::remove_file(&path);
        let db = Db::open(&path).unwrap();
        db.exec("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT NOT NULL, season_or_year TEXT, notes TEXT,
                   status TEXT NOT NULL DEFAULT 'open', created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
                   seq INTEGER NOT NULL DEFAULT 0, requirements TEXT);
                 INSERT INTO meta VALUES ('schema_version','2');
                 INSERT INTO projects(id,name,status,created_at,updated_at,requirements) VALUES ('a','Old','open','t','t','res=HD');
                 INSERT INTO projects(id,name,status,created_at,updated_at) VALUES ('b','Closed','closed','t','t');").unwrap();
        ensure_schema(&db).unwrap();
        ensure_schema(&db).unwrap(); // idempotent at 3
        let rows = db
            .query(
                "SELECT id, kind, approved_at, requirements FROM projects WHERE kind <> 'unassigned' ORDER BY id",
                &[],
            )
            .unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r[1].s() == "real" && r[2] == Value::Null));
        assert_eq!(rows[0][3].s(), "res=HD", "requirements unchanged; FPS only required for new projects");
        // New rows default to temp; kind is checked.
        db.execute("INSERT INTO projects(id,name,status,created_at,updated_at) VALUES ('c','New','open','t','t')", &[])
            .unwrap();
        assert_eq!(db.query_one("SELECT kind FROM projects WHERE id='c'", &[]).unwrap().unwrap()[0].s(), "temp");
        assert!(db.execute("UPDATE projects SET kind='other' WHERE id='c'", &[]).is_err());
        let mode = db.query_one("PRAGMA journal_mode", &[]).unwrap().unwrap()[0].s();
        assert_eq!(mode, "delete", "rollback journal (producer opens it read-only)");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn schema_5_is_upgraded_to_6() {
        // D48: merged_into filled from the newest merge line of each temp; seq gone from mags
        // and clips. A schema-5 database is made by hand, as the tables were then.
        let dir = std::env::temp_dir().join(format!("mv-db-up6-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite");
        let _ = std::fs::remove_file(&path);
        let db = Db::open(&path).unwrap();
        let (r1, r2, gone) = (
            "cce28b9f-0000-4000-8000-0000000000a1",
            "cce28b9f-0000-4000-8000-0000000000a2",
            "cce28b9f-0000-4000-8000-0000000000ff",
        );
        db.exec(&format!(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta VALUES ('schema_version','5');
             CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT NOT NULL, season_or_year TEXT, notes TEXT,
               status TEXT NOT NULL DEFAULT 'open', created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
               seq INTEGER NOT NULL DEFAULT 0, requirements TEXT,
               kind TEXT NOT NULL DEFAULT 'temp' CHECK (kind IN ('temp','real')), approved_at TEXT, approved_by TEXT);
             CREATE TABLE project_log (id INTEGER PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id),
               mag_id TEXT, at TEXT NOT NULL, level TEXT NOT NULL, message TEXT NOT NULL);
             CREATE TABLE mags (id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id), folder TEXT NOT NULL UNIQUE,
               shoot_date TEXT NOT NULL, camera_profile_id TEXT, file_format TEXT NOT NULL, gamma TEXT NOT NULL, gamut TEXT NOT NULL,
               status TEXT NOT NULL, logging_complete INTEGER NOT NULL DEFAULT 0, size_bytes INTEGER NOT NULL,
               file_count INTEGER NOT NULL, source_label TEXT, ingested_by TEXT NOT NULL, ingested_at TEXT NOT NULL,
               notes TEXT, updated_at TEXT NOT NULL, seq INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE clips (id TEXT PRIMARY KEY, mag_id TEXT NOT NULL REFERENCES mags(id), relative_path TEXT NOT NULL,
               original_filename TEXT NOT NULL, size INTEGER NOT NULL, checksum TEXT NOT NULL, duration_ms INTEGER, fps TEXT,
               width INTEGER, height INTEGER, audio_streams INTEGER, audio_channels TEXT,
               proxy_status TEXT NOT NULL DEFAULT 'none', hq_status TEXT NOT NULL DEFAULT 'none', description TEXT,
               rating INTEGER, slow_motion INTEGER NOT NULL DEFAULT 0, technical_note TEXT, shot_type TEXT,
               created_at TEXT NOT NULL, updated_at TEXT NOT NULL, seq INTEGER NOT NULL DEFAULT 0,
               UNIQUE (mag_id, relative_path));
             INSERT INTO projects(id,name,status,created_at,updated_at,kind) VALUES
               ('{r1}','Night [B]','open','t','t','real'), ('{r2}','ACME','open','t','t','real'),
               ('t1','Twice','closed','t','t','temp'), ('t2','Lost','closed','t','t','temp'),
               ('t3','Open','open','t','t','temp');
             INSERT INTO project_log(project_id,at,level,message) VALUES
               ('t1','t','INFO','Merged into Night [B] [{r1}] by wium: 2 mag(s)'),
               ('t1','t','INFO','Merged into ACME [{r2}] by wium: 1 mag(s)'),
               ('t2','t','INFO','Merged into Gone [{gone}] by wium: 1 mag(s)'),
               ('{r1}','t','INFO','Merged into ACME [{r2}] by wium: written on a real project'),
               ('t3','t','INFO','Temp project created with mag x (by a@b)');
             INSERT INTO mags(id,project_id,folder,shoot_date,file_format,gamma,gamut,status,size_bytes,file_count,
               ingested_by,ingested_at,updated_at,seq) VALUES ('m1','{r1}','f','2026-01-01','a','b','c','online',0,0,'x','t','t',7);
             INSERT INTO clips(id,mag_id,relative_path,original_filename,size,checksum,created_at,updated_at,seq)
               VALUES ('c1','m1','A.mov','A.mov',1,'h','t','t',3);"
        ))
        .unwrap();
        ensure_schema(&db).unwrap();
        ensure_schema(&db).unwrap(); // idempotent
        let into =
            |id: &str| db.query_one("SELECT merged_into FROM projects WHERE id = ?1", &[id.into()]).unwrap().unwrap();
        assert_eq!(into("t1")[0].s(), r2, "the newest merge line wins");
        assert_eq!(into("t2")[0], Value::Null, "a target that is not a project is left out");
        assert_eq!(into("t3")[0], Value::Null);
        assert_eq!(into(r1)[0], Value::Null, "only temps are merged");
        let cols = |t: &str| -> Vec<String> {
            db.query(&format!("SELECT name FROM pragma_table_info('{t}')"), &[])
                .unwrap()
                .iter()
                .map(|r| r[0].s())
                .collect()
        };
        assert!(!cols("mags").contains(&"seq".to_string()) && !cols("clips").contains(&"seq".to_string()));
        assert!(cols("projects").contains(&"seq".to_string()), "a project's place in the order stays");
        assert_eq!(db.query_one("SELECT folder FROM mags WHERE id='m1'", &[]).unwrap().unwrap()[0].s(), "f");
        assert_eq!(
            db.query_one("SELECT relative_path FROM clips WHERE id='c1'", &[]).unwrap().unwrap()[0].s(),
            "A.mov"
        );
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION, "and on through the later steps");
        assert!(db.execute("UPDATE projects SET merged_into = 'nope' WHERE id = 't3'", &[]).is_err(), "a foreign key");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_merge_line_names_its_target() {
        let id = "cce28b9f-0000-4000-8000-0000000000d2";
        assert_eq!(merge_target(&format!("Merged into Night [B] [{id}] by wium: 2 mag(s)")), Some(id));
        assert_eq!(merge_target("Merged into Night [not-a-uuid] by wium: 1 mag(s)"), None);
        assert_eq!(merge_target("Merged into Night"), None);
    }

    #[test]
    fn schemas_7_and_8_link_each_mag_to_its_project_numbered_the_same_way_every_time() {
        // PLAN.md D3: one link per mag, numbered per project in ingest order; run on two
        // copies of the same schema-5 database, the numbers must come out the same.
        let dir = std::env::temp_dir().join(format!("mv-db-up7-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("a.sqlite");
        let db = Db::open(&first).unwrap();
        db.exec(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta VALUES ('schema_version','5');
             CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT NOT NULL, season_or_year TEXT, notes TEXT,
               status TEXT NOT NULL DEFAULT 'open', created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
               seq INTEGER NOT NULL DEFAULT 0, requirements TEXT,
               kind TEXT NOT NULL DEFAULT 'temp' CHECK (kind IN ('temp','real')), approved_at TEXT, approved_by TEXT);
             CREATE TABLE project_log (id INTEGER PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id),
               mag_id TEXT, at TEXT NOT NULL, level TEXT NOT NULL, message TEXT NOT NULL);
             CREATE TABLE mags (id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id), folder TEXT NOT NULL UNIQUE,
               shoot_date TEXT NOT NULL, camera_profile_id TEXT, file_format TEXT NOT NULL, gamma TEXT NOT NULL, gamut TEXT NOT NULL,
               status TEXT NOT NULL, logging_complete INTEGER NOT NULL DEFAULT 0, size_bytes INTEGER NOT NULL,
               file_count INTEGER NOT NULL, source_label TEXT, ingested_by TEXT NOT NULL, ingested_at TEXT NOT NULL,
               notes TEXT, updated_at TEXT NOT NULL, seq INTEGER NOT NULL DEFAULT 0);
             INSERT INTO projects(id,name,status,created_at,updated_at,kind,approved_by) VALUES
               ('pa','Field','open','t','t','real','wium'), ('pb','Night','open','t','t','temp',NULL),
               ('pc','Empty','closed','t','t','real',NULL);
             INSERT INTO mags(id,project_id,folder,shoot_date,file_format,gamma,gamut,status,size_bytes,file_count,
               ingested_by,ingested_at,updated_at) VALUES
               ('m1','pa','20260102_b','2026-01-02','a','b','c','online',0,0,'op','2026-01-05T10:00:00Z','t'),
               ('m2','pa','20260101_a','2026-01-01','a','b','c','online',0,0,'op','2026-01-04T10:00:00Z','t'),
               ('m3','pb','20260103_c','2026-01-03','a','b','c','online',0,0,'cart','2026-01-06T10:00:00Z','t'),
               ('m4','pa','20260102_a','2026-01-02','a','b','c','cold',0,0,'op','2026-01-05T10:00:00Z','t');",
        )
        .unwrap();
        drop(db);
        let second = dir.join("b.sqlite");
        std::fs::copy(&first, &second).unwrap();
        let links = |path: &std::path::Path| {
            let db = Db::open(path).unwrap();
            ensure_schema(&db).unwrap();
            let rows: Vec<String> = db
                .query(
                    "SELECT mag_id, project_id, mag_number, added_by FROM mag_projects ORDER BY project_id, mag_number",
                    &[],
                )
                .unwrap()
                .iter()
                .map(|r| format!("{} {} {} {}", r[0].s(), r[1].s(), r[2].s(), r[3].s()))
                .collect();
            let next: Vec<String> = db
                .query("SELECT id, next_mag_number FROM projects ORDER BY id", &[])
                .unwrap()
                .iter()
                .map(|r| format!("{} {}", r[0].s(), r[1].s()))
                .collect();
            assert!(db.query_one("PRAGMA foreign_key_check", &[]).unwrap().is_none());
            assert_eq!(
                db.query_one("SELECT approved_by FROM projects WHERE id = 'pa'", &[]).unwrap().unwrap()[0].s(),
                "wium",
                "every column kept by the rebuild"
            );
            assert!(db.execute("UPDATE projects SET kind = 'other' WHERE id = 'pc'", &[]).is_err(), "kind is checked");
            assert!(db.execute("INSERT INTO mag_projects VALUES ('nope','pa',9,'t','x',NULL,NULL)", &[]).is_err());
            // Schema 8: the links are a mag's projects; mags keeps every other column.
            let mag_cols: Vec<String> =
                db.query("SELECT name FROM pragma_table_info('mags')", &[]).unwrap().iter().map(|r| r[0].s()).collect();
            assert!(!mag_cols.contains(&"project_id".to_string()) && mag_cols.contains(&"ingested_by".to_string()));
            assert_eq!(
                db.query_one("SELECT status FROM mags WHERE id = 'm4'", &[]).unwrap().unwrap()[0].s(),
                "cold",
                "rows kept by the rebuild"
            );
            (rows, next)
        };
        let (rows, next) = links(&first);
        assert_eq!(
            rows,
            [
                // Ingest order; the two ingested at the same second by folder.
                "m2 pa 1 op",
                "m4 pa 2 op",
                "m1 pa 3 op",
                "m3 pb 1 cart",
            ]
        );
        assert_eq!(
            next,
            [format!("{} 1", crate::projects::store::UNASSIGNED_ID), "pa 4".into(), "pb 2".into(), "pc 1".into()]
        );
        assert_eq!(links(&second), (rows, next), "the same numbers on a second copy");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
