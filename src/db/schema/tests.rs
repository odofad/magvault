//! The upgrades, each from the schema it starts at.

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
    use crate::library::store::{ExportState, PullStatus};
    assert_eq!(check_values("export_mags", "state"), names(ExportState::ALL, ExportState::as_str));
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
    db.execute("INSERT INTO project_log(project_id, at, level, message) VALUES ('p1','t','WARN','x')", &[]).unwrap();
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
        .query("SELECT id, kind, approved_at, requirements FROM projects WHERE kind <> 'unassigned' ORDER BY id", &[])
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
         CREATE TABLE tags (name TEXT PRIMARY KEY COLLATE NOCASE, created_at TEXT NOT NULL);
         CREATE TABLE clip_tags (clip_id TEXT NOT NULL REFERENCES clips(id), tag TEXT NOT NULL REFERENCES tags(name),
           PRIMARY KEY (clip_id, tag));
         CREATE TABLE people (name TEXT PRIMARY KEY COLLATE NOCASE, created_at TEXT NOT NULL);
         CREATE TABLE clip_people (clip_id TEXT NOT NULL REFERENCES clips(id), role TEXT NOT NULL,
           name TEXT NOT NULL REFERENCES people(name), PRIMARY KEY (clip_id, role, name));
         INSERT INTO projects(id,name,status,created_at,updated_at,kind) VALUES
           ('{r1}','Night [B]','open','t','t','real'), ('{r2}','ACME','open','t','t','real'),
           ('t1','Twice','closed','t','t','temp'), ('t2','Lost','closed','t','t','temp'),
           ('t3','Open','open','t','t','temp');
         INSERT INTO project_log(project_id,at,level,message) VALUES
           ('t1','t','INFO','Merged into Night [B] [{r1}] by anna: 2 mags'),
           ('t1','t','INFO','Merged into ACME [{r2}] by anna: 1 mag'),
           ('t2','t','INFO','Merged into Gone [{gone}] by anna: 1 mag'),
           ('{r1}','t','INFO','Merged into ACME [{r2}] by anna: written on a real project'),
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
        db.query(&format!("SELECT name FROM pragma_table_info('{t}')"), &[]).unwrap().iter().map(|r| r[0].s()).collect()
    };
    assert!(!cols("mags").contains(&"seq".to_string()) && !cols("clips").contains(&"seq".to_string()));
    assert!(cols("projects").contains(&"seq".to_string()), "a project's place in the order stays");
    assert_eq!(db.query_one("SELECT folder FROM mags WHERE id='m1'", &[]).unwrap().unwrap()[0].s(), "f");
    assert_eq!(db.query_one("SELECT relative_path FROM clips WHERE id='c1'", &[]).unwrap().unwrap()[0].s(), "A.mov");
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION, "and on through the later steps");
    assert!(db.execute("UPDATE projects SET merged_into = 'nope' WHERE id = 't3'", &[]).is_err(), "a foreign key");
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_merge_line_names_its_target() {
    let id = "cce28b9f-0000-4000-8000-0000000000d2";
    assert_eq!(merge_target(&format!("Merged into Night [B] [{id}] by anna: 2 mags")), Some(id));
    assert_eq!(merge_target("Merged into Night [not-a-uuid] by anna: 1 mag"), None);
    assert_eq!(merge_target("Merged into Night"), None);
}

#[test]
fn schema_12_lets_an_exports_mag_be_checking_and_keeps_the_rows() {
    use crate::projects::Request;
    let s = crate::testkit::server("db-to12");
    let (p, m, x) = (
        "cce28b9f-0000-4000-8000-0000000000a1",
        "cce28b9f-0000-4000-8000-0000000000b1",
        "cce28b9f-0000-4000-8000-0000000000c1",
    );
    crate::testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, Some(25));
    crate::testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
    for r in [Request::export_create(x, p, "Cuts").unwrap(), Request::export_add(x, m).unwrap()] {
        crate::library::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "t").unwrap();
    }
    // export_mags as schema 11 made it, with its row.
    s.db.exec(
        "PRAGMA foreign_keys = OFF;
         CREATE TABLE em_old AS SELECT export_id, mag_id, state, error, added_at, done_at FROM export_mags;
         DROP TABLE export_mags;
         CREATE TABLE export_mags (
           export_id TEXT NOT NULL REFERENCES exports(id), mag_id TEXT NOT NULL REFERENCES mags(id),
           state TEXT NOT NULL DEFAULT 'queued' CHECK (state IN ('queued','pulling','copying','done','failed')),
           error TEXT, added_at TEXT NOT NULL, done_at TEXT, PRIMARY KEY (export_id, mag_id));
         INSERT INTO export_mags SELECT * FROM em_old;
         DROP TABLE em_old;
         PRAGMA foreign_keys = ON;
         UPDATE meta SET value = '11' WHERE key = 'schema_version';",
    )
    .unwrap();
    assert!(s.db.exec("UPDATE export_mags SET state = 'checking'").is_err(), "11 refuses it");
    ensure_schema(&s.db).unwrap();
    assert_eq!(s.db.schema_version().unwrap(), SCHEMA_VERSION, "and on through the later steps");
    let set = crate::library::store::ExportState::Checking;
    crate::library::store::set_state(&s.db, x, m, set, None, "t2").unwrap();
    let rows = crate::library::store::mags(&s.db, x).unwrap();
    assert_eq!((rows.len(), rows[0].state), (1, set), "the row kept, and checking taken");
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn schema_13_keeps_the_exports_and_can_say_what_people_did_to_them() {
    use crate::library::store::{self, ExportState};
    let s = crate::testkit::server("db-to13");
    let (p, m, x) = (
        "cce28b9f-0000-4000-8000-0000000000a1",
        "cce28b9f-0000-4000-8000-0000000000b1",
        "cce28b9f-0000-4000-8000-0000000000c1",
    );
    crate::testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, Some(25));
    crate::testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
    // Both tables as schema 12 made them, with a row each.
    s.db.exec(&format!(
        "ALTER TABLE exports DROP COLUMN removed_at;
         ALTER TABLE export_mags DROP COLUMN changed;
         ALTER TABLE export_mags DROP COLUMN hash_error;
         ALTER TABLE export_mags DROP COLUMN check_asked;
         INSERT INTO exports (id, name, project_id, created_by, created_at, updated_at)
           VALUES ('{x}', 'Cuts', '{p}', 'op', 't', 't');
         INSERT INTO export_mags (export_id, mag_id, state, added_at) VALUES ('{x}', '{m}', 'done', 't');
         UPDATE meta SET value = '12' WHERE key = 'schema_version';"
    ))
    .unwrap();
    ensure_schema(&s.db).unwrap();
    assert_eq!(s.db.schema_version().unwrap(), SCHEMA_VERSION);
    let (e, mags) = (store::get(&s.db, x).unwrap().unwrap(), store::mags(&s.db, x).unwrap());
    assert_eq!((e.name.as_str(), e.removed_at.as_str()), ("Cuts", ""), "kept, and not removed");
    assert_eq!((mags.len(), mags[0].state, mags[0].changed.as_str()), (1, ExportState::Done, ""));
    store::set_changed(&s.db, x, m, "A/C1.MP4 is missing").unwrap();
    assert!(store::set_removed(&s.db, x, Some("t2")).unwrap());
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn schema_14_keeps_the_copies_with_no_check_asked() {
    use crate::zmag::store::{self, PlacementStatus};
    let s = crate::testkit::server("db-to14");
    let (p, m) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000b1");
    crate::testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, Some(25));
    crate::testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
    store::seen(&s.db, "zmag-01", crate::zmag::Role::Primary, "g", 1, "t").unwrap();
    store::placement_copying(&s.db, "c1", m, "zmag-01").unwrap();
    store::placement_complete(&s.db, m, "zmag-01", "t").unwrap();
    s.db.exec(
        "ALTER TABLE placements DROP COLUMN check_asked;
         UPDATE meta SET value = '13' WHERE key = 'schema_version';",
    )
    .unwrap();
    ensure_schema(&s.db).unwrap();
    let on = store::placements(&s.db).unwrap();
    assert_eq!((on.len(), on[0].status, on[0].check_asked), (1, PlacementStatus::Complete, false));
    assert_eq!(store::ask_check(&s.db, "zmag-01", &[]).unwrap(), 1);
    let _ = std::fs::remove_dir_all(&s.root);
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
           ('pa','Field','open','t','t','real','anna'), ('pb','Night','open','t','t','temp',NULL),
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
            "anna",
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
        // Schema 10: each mag's first project is its primary one; its facts are empty.
        let facts: Vec<String> = db
            .query("SELECT id, primary_project_id, kind, location, camera_operator FROM mags ORDER BY id", &[])
            .unwrap()
            .iter()
            .map(|r| format!("{} {} [{}{}{}]", r[0].s(), r[1].s(), r[2].s(), r[3].s(), r[4].s()))
            .collect();
        assert_eq!(facts, ["m1 pa []", "m2 pa []", "m3 pb []", "m4 pa []"]);
        assert!(db.execute("UPDATE mags SET kind = 'audio' WHERE id = 'm1'", &[]).is_err(), "kind is checked");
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

#[test]
fn schema_19_takes_every_clip_there_is_for_a_video() {
    let s = crate::testkit::server("db-to19");
    let (p, m) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000b1");
    crate::testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, Some(25));
    crate::testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
    s.db.exec(
        "ALTER TABLE clips DROP COLUMN kind; ALTER TABLE clips DROP COLUMN photo_files;
         ALTER TABLE clips DROP COLUMN taken_at; ALTER TABLE clips DROP COLUMN burst;
         ALTER TABLE clips DROP COLUMN camera_settings;
         UPDATE meta SET value = '18' WHERE key = 'schema_version';",
    )
    .unwrap();
    ensure_schema(&s.db).unwrap();
    assert_eq!(s.db.schema_version().unwrap(), SCHEMA_VERSION);
    let clips = crate::mag::store::clips_of(&s.db, m).unwrap();
    assert_eq!((clips.len(), clips[0].photo.is_none()), (1, true));
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn schema_20_leaves_the_mags_there_are_without_a_name() {
    let s = crate::testkit::server("db-to20");
    let (p, m) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000a2");
    crate::testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, None);
    crate::testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
    s.db.exec(
        "ALTER TABLE mags DROP COLUMN taken_in_by; ALTER TABLE mags DROP COLUMN taken_in_on;
         UPDATE meta SET value = '19' WHERE key = 'schema_version';",
    )
    .unwrap();
    ensure_schema(&s.db).unwrap();
    assert_eq!(s.db.schema_version().unwrap(), SCHEMA_VERSION);
    let mag = crate::mag::store::get(&s.db, m).unwrap().unwrap();
    assert!(!mag.came.is_known() && mag.ingested_by == "op@host", "{mag:?}");
    let _ = std::fs::remove_dir_all(&s.root);
}
