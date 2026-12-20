//! A clip's logging in the database (PLAN.md "Logging module"): its fields in `clips`, its
//! tags and people (`clip_tags`, `clip_people`, from the shared `tags` and `people` lists),
//! who changed what (`clip_field_times`) and a mag's "logging complete" mark. Part of
//! [`super`], which owns these tables (rulebook §15).

use super::{s, Clip, MagStatus, PersonRole};
use crate::cliplog::{ClipLog, MagLogging, ShotType};
use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;

struct Name {
    name: String,
}

impl FromRow for Name {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Name { name: r.text("name")? })
    }
}

/// A clip's tags, by name (letter case ignored).
///
/// # Errors
/// A database error.
pub fn tags_of(db: &Db, clip: &str) -> Result<Vec<String>> {
    let rows: Vec<Name> = db
        .query_as("SELECT tag AS name FROM clip_tags WHERE clip_id = ?1 ORDER BY tag COLLATE NOCASE", &[clip.into()])?;
    Ok(rows.into_iter().map(|n| n.name).collect())
}

/// A clip's people in a role, by name (letter case ignored).
///
/// # Errors
/// A database error.
pub fn people_of(db: &Db, clip: &str, role: PersonRole) -> Result<Vec<String>> {
    let rows: Vec<Name> = db.query_as(
        "SELECT name FROM clip_people WHERE clip_id = ?1 AND role = ?2 ORDER BY name COLLATE NOCASE",
        &[clip.into(), s(role)],
    )?;
    Ok(rows.into_iter().map(|n| n.name).collect())
}

/// A clip's logging as the database has it; `None` when there is no such clip.
///
/// # Errors
/// A database error.
pub fn clip_log(db: &Db, clip: &str) -> Result<Option<ClipLog>> {
    let c: Option<Clip> = db.query_one_as(&format!("{SELECT_CLIP} WHERE id = ?1"), &[clip.into()])?;
    c.map(|c| log_of(db, &c)).transpose()
}

/// The clips of a mag, by path, each with its logging (the Logging screen's clip list).
///
/// # Errors
/// A database error.
pub fn mag_logs(db: &Db, mag: &str) -> Result<Vec<(Clip, ClipLog)>> {
    super::clips_of(db, mag)?
        .into_iter()
        .map(|c| {
            let l = log_of(db, &c)?;
            Ok((c, l))
        })
        .collect()
}

fn log_of(db: &Db, c: &Clip) -> Result<ClipLog> {
    Ok(ClipLog {
        description: c.description.clone(),
        technical_note: c.technical_note.clone(),
        rating: c.rating.and_then(|r| u8::try_from(r).ok()),
        slow_motion: c.slow_motion,
        // A word this build does not know reads as no shot type.
        shot_type: c.shot_type.parse().ok(),
        tags: tags_of(db, &c.id)?,
        camera_operators: people_of(db, &c.id, PersonRole::CameraOperator)?,
        directors: people_of(db, &c.id, PersonRole::DirectorProducer)?,
    })
}

/// Where a clip is: its mag and its path there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipPlace {
    pub mag: String,
    pub rel: String,
}

impl FromRow for ClipPlace {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(ClipPlace { mag: r.text("mag_id")?, rel: r.text("relative_path")? })
    }
}

/// The mag and path of a clip; `None` when there is no such clip.
///
/// # Errors
/// A database error.
pub fn clip_place(db: &Db, clip: &str) -> Result<Option<ClipPlace>> {
    db.query_one_as("SELECT mag_id, relative_path FROM clips WHERE id = ?1", &[clip.into()])
}

const SELECT_CLIP: &str = "SELECT id, relative_path, duration_ms, fps, width, height, rating, slow_motion, shot_type,
        description, technical_note, proxy_status FROM clips";

/// Store a clip's logging. Returns the fields that changed (named as on the mag card), each
/// also recorded in `clip_field_times` with who changed it and when. A new tag or name is
/// added to the shared list; one that is there already keeps its spelling there.
///
/// # Errors
/// No such clip, or a database error.
pub fn save_clip_log(db: &Db, clip: &str, log: &ClipLog, by: &str, now: &str) -> Result<Vec<&'static str>> {
    let Some(old) = clip_log(db, clip)? else {
        crate::bail!("no clip {clip}");
    };
    let changed = changed_fields(&old, log);
    if changed.is_empty() {
        return Ok(changed);
    }
    let opt = |v: &str| Value::from((!v.is_empty()).then_some(v));
    db.execute(
        "UPDATE clips SET description = ?2, technical_note = ?3, rating = ?4, slow_motion = ?5, shot_type = ?6,
                          updated_at = ?7
          WHERE id = ?1",
        &[
            clip.into(),
            opt(&log.description),
            opt(&log.technical_note),
            Value::from(log.rating.map(i64::from)),
            log.slow_motion.into(),
            Value::from(log.shot_type.map(ShotType::as_str)),
            now.into(),
        ],
    )?;
    db.execute("DELETE FROM clip_tags WHERE clip_id = ?1", &[clip.into()])?;
    for t in &log.tags {
        let name = shared_name(db, "tags", t, now)?;
        db.execute("INSERT OR IGNORE INTO clip_tags(clip_id, tag) VALUES (?1, ?2)", &[clip.into(), name.into()])?;
    }
    db.execute("DELETE FROM clip_people WHERE clip_id = ?1", &[clip.into()])?;
    for (role, names) in
        [(PersonRole::CameraOperator, &log.camera_operators), (PersonRole::DirectorProducer, &log.directors)]
    {
        for n in names {
            let name = shared_name(db, "people", n, now)?;
            db.execute(
                "INSERT OR IGNORE INTO clip_people(clip_id, role, name) VALUES (?1, ?2, ?3)",
                &[clip.into(), s(role), name.into()],
            )?;
        }
    }
    for f in &changed {
        db.execute(
            "INSERT INTO clip_field_times(clip_id, field, edited_at, edited_by) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(clip_id, field) DO UPDATE SET edited_at = excluded.edited_at, edited_by = excluded.edited_by",
            &[clip.into(), (*f).into(), now.into(), by.into()],
        )?;
    }
    Ok(changed)
}

/// The fields that differ, by their mag card names.
fn changed_fields(old: &ClipLog, new: &ClipLog) -> Vec<&'static str> {
    [
        ("description", old.description != new.description),
        ("technical_note", old.technical_note != new.technical_note),
        ("rating", old.rating != new.rating),
        ("slow_motion", old.slow_motion != new.slow_motion),
        ("shot_type", old.shot_type != new.shot_type),
        ("tags", old.tags != new.tags),
        ("camera_operator", old.camera_operators != new.camera_operators),
        ("director_producer", old.directors != new.directors),
    ]
    .into_iter()
    .filter_map(|(f, differs)| differs.then_some(f))
    .collect()
}

/// A name in the shared list `table` (`tags` or `people`), added when new; the spelling the
/// list has (letter case is ignored there).
fn shared_name(db: &Db, table: &str, name: &str, now: &str) -> Result<String> {
    let table = if table == "tags" { "tags" } else { "people" };
    db.execute(
        &format!("INSERT OR IGNORE INTO {table}(name, created_at) VALUES (?1, ?2)"),
        &[name.into(), now.into()],
    )?;
    let row: Option<Name> = db.query_one_as(&format!("SELECT name FROM {table} WHERE name = ?1"), &[name.into()])?;
    Ok(row.map(|n| n.name).unwrap_or_else(|| name.to_string()))
}

/// Every tag, by name (the type-ahead list).
///
/// # Errors
/// A database error.
pub fn tag_names(db: &Db) -> Result<Vec<String>> {
    let rows: Vec<Name> = db.query_as("SELECT name FROM tags ORDER BY name COLLATE NOCASE", &[])?;
    Ok(rows.into_iter().map(|n| n.name).collect())
}

/// Every camera operator and director / producer, by name (one list for both).
///
/// # Errors
/// A database error.
pub fn person_names(db: &Db) -> Result<Vec<String>> {
    let rows: Vec<Name> = db.query_as("SELECT name FROM people ORDER BY name COLLATE NOCASE", &[])?;
    Ok(rows.into_iter().map(|n| n.name).collect())
}

/// A mag in the Logging screen's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogMag {
    pub id: String,
    pub folder: String,
    pub project_id: String,
    /// Clips with any logging field set, and all clips.
    pub logged: i64,
    pub clips: i64,
    /// Marked "logging complete".
    pub complete: bool,
}

impl FromRow for LogMag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(LogMag {
            id: r.text("id")?,
            folder: r.text("folder")?,
            project_id: r.text("project_id")?,
            logged: r.int("logged")?,
            clips: r.int("clips")?,
            complete: r.int("logging_complete")? == 1,
        })
    }
}

/// A clip `c` with any logging field set (the logged count's rule, in SQL).
const LOGGED: &str = "c.rating IS NOT NULL OR c.slow_motion = 1 OR COALESCE(c.description, '') <> ''
     OR COALESCE(c.technical_note, '') <> '' OR COALESCE(c.shot_type, '') <> ''
     OR EXISTS (SELECT 1 FROM clip_tags t WHERE t.clip_id = c.id)
     OR EXISTS (SELECT 1 FROM clip_people p WHERE p.clip_id = c.id)";

/// A mag of a project, as the Project manager lists it (PLAN.md D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMag {
    pub id: String,
    pub folder: String,
    /// Its number in that project.
    pub number: i64,
    pub shoot_date: String,
    pub camera_profile_id: Option<String>,
    pub mixed_cameras: bool,
    pub status: MagStatus,
    /// The clips' frame rates, each once, in order (`25`, or `25, 50`).
    pub fps: Vec<String>,
    /// Clips with any logging field set, and all clips.
    pub logged: i64,
    pub clips: i64,
}

impl FromRow for ProjectMag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let mut fps: Vec<String> =
            r.opt_text("fps")?.unwrap_or_default().split(',').filter(|f| !f.is_empty()).map(str::to_string).collect();
        fps.sort_by(|a, b| a.parse::<f64>().unwrap_or(0.0).total_cmp(&b.parse::<f64>().unwrap_or(0.0)));
        Ok(ProjectMag {
            id: r.text("id")?,
            folder: r.text("folder")?,
            number: r.int("mag_number")?,
            shoot_date: r.text("shoot_date")?,
            camera_profile_id: r.opt_text("camera_profile_id")?.filter(|s| !s.is_empty()),
            mixed_cameras: r.int("mixed_cameras")? == 1,
            status: r.parse("status")?,
            fps,
            logged: r.int("logged")?,
            clips: r.int("clips")?,
        })
    }
}

/// The mags of a project by their number there, each with its frame rates and logged count.
///
/// # Errors
/// A database error.
pub fn project_mags(db: &Db, project: &str) -> Result<Vec<ProjectMag>> {
    db.query_as(
        &format!(
            "SELECT m.id, m.folder, l.mag_number, m.shoot_date, m.camera_profile_id, m.mixed_cameras, m.status,
                    COUNT(c.id) AS clips, COALESCE(SUM(CASE WHEN {LOGGED} THEN 1 ELSE 0 END), 0) AS logged,
                    GROUP_CONCAT(DISTINCT c.fps) AS fps
               FROM mag_projects l JOIN mags m ON m.id = l.mag_id LEFT JOIN clips c ON c.mag_id = m.id
              WHERE l.project_id = ?1 AND l.removed_at IS NULL
              GROUP BY m.id ORDER BY l.mag_number"
        ),
        &[project.into()],
    )
}

/// Online mags with clips, newest folder first, with how many of their clips are logged.
///
/// # Errors
/// A database error.
pub fn log_mags(db: &Db) -> Result<Vec<LogMag>> {
    db.query_as(
        &format!(
            "SELECT m.id, m.folder, {}, m.logging_complete, COUNT(c.id) AS clips,
                SUM(CASE WHEN {LOGGED} THEN 1 ELSE 0 END) AS logged
           FROM mags m JOIN clips c ON c.mag_id = m.id
          WHERE m.status = ?1
          GROUP BY m.id ORDER BY m.folder DESC",
            super::links::FIRST_PROJECT
        ),
        &[s(MagStatus::Online)],
    )
}

/// Mark a mag's logging complete, or open again.
///
/// # Errors
/// A database error.
pub fn mark_logging(db: &Db, mag: &str, state: MagLogging, now: &str) -> Result<()> {
    db.execute(
        "UPDATE mags SET logging_complete = ?2, updated_at = ?3 WHERE id = ?1",
        &[mag.into(), (state == MagLogging::Complete).into(), now.into()],
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{clip, db, mag};
    use super::*;

    fn logged() -> ClipLog {
        ClipLog {
            description: "Sun setting".into(),
            technical_note: "soft focus".into(),
            rating: Some(4),
            slow_motion: true,
            shot_type: Some(ShotType::Wide),
            tags: vec!["crowd".into(), "sunset".into()],
            camera_operators: vec!["Thabo".into()],
            directors: vec!["Naledi".into(), "Thabo".into()],
        }
    }

    #[test]
    fn a_clips_logging_is_saved_read_back_and_its_changes_recorded() {
        let (db, dir) = db("log-save");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "CLIP/C0001.MP4", None);
        assert_eq!(clip_log(&db, "c1").unwrap(), Some(ClipLog::default()));
        assert_eq!(clip_log(&db, "nope").unwrap(), None);
        let all = save_clip_log(&db, "c1", &logged(), "op", "t1").unwrap();
        assert_eq!(all.len(), 8, "{all:?}");
        assert_eq!(clip_log(&db, "c1").unwrap(), Some(logged()));
        // The same again changes nothing; one field records only that field.
        assert!(save_clip_log(&db, "c1", &logged(), "op", "t2").unwrap().is_empty());
        let less = ClipLog { rating: None, ..logged() };
        assert_eq!(save_clip_log(&db, "c1", &less, "ed", "t3").unwrap(), ["rating"]);
        struct Edit {
            by: String,
            at: String,
        }
        impl FromRow for Edit {
            fn from_row(r: &NamedRow) -> Result<Self> {
                Ok(Edit { by: r.text("edited_by")?, at: r.text("edited_at")? })
            }
        }
        let field = |f: &str| -> Edit {
            db.query_one_as(
                "SELECT edited_by, edited_at FROM clip_field_times WHERE clip_id = 'c1' AND field = ?1",
                &[f.into()],
            )
            .unwrap()
            .unwrap()
        };
        assert_eq!((field("rating").by.as_str(), field("rating").at.as_str()), ("ed", "t3"));
        assert_eq!((field("tags").by.as_str(), field("tags").at.as_str()), ("op", "t1"));
        // Cleared: empty texts read back empty, no tags or people left.
        assert_eq!(save_clip_log(&db, "c1", &ClipLog::default(), "op", "t4").unwrap().len(), 7);
        assert_eq!(clip_log(&db, "c1").unwrap(), Some(ClipLog::default()));
        assert!(save_clip_log(&db, "nope", &logged(), "op", "t").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn new_names_join_the_shared_lists_and_keep_their_first_spelling() {
        let (db, dir) = db("log-names");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "A", None);
        clip(&db, "c2", "m1", "B", None);
        save_clip_log(&db, "c1", &logged(), "op", "t1").unwrap();
        let shouting = ClipLog {
            tags: vec!["SUNSET".into(), "night".into()],
            camera_operators: vec!["naledi".into()],
            ..Default::default()
        };
        save_clip_log(&db, "c2", &shouting, "op", "t2").unwrap();
        assert_eq!(tag_names(&db).unwrap(), ["crowd", "night", "sunset"]);
        assert_eq!(person_names(&db).unwrap(), ["Naledi", "Thabo"], "one list for both roles");
        let c2 = clip_log(&db, "c2").unwrap().unwrap();
        assert_eq!((c2.tags, c2.camera_operators), (vec!["night".into(), "sunset".into()], vec!["Naledi".into()]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_mag_list_counts_logged_clips_and_carries_the_complete_mark() {
        let (db, dir) = db("log-mags");
        mag(&db, "m1", "p1", "20261203_A");
        mag(&db, "m2", "p1", "20261203_B");
        for (c, m, rel) in [("c1", "m1", "A"), ("c2", "m1", "B"), ("c3", "m1", "C"), ("c4", "m2", "A")] {
            clip(&db, c, m, rel, None);
        }
        save_clip_log(&db, "c1", &ClipLog { slow_motion: true, ..Default::default() }, "op", "t").unwrap();
        save_clip_log(&db, "c2", &ClipLog { tags: vec!["x".into()], ..Default::default() }, "op", "t").unwrap();
        mark_logging(&db, "m2", MagLogging::Complete, "t").unwrap();
        let list = log_mags(&db).unwrap();
        let rows: Vec<_> = list.iter().map(|m| (m.id.as_str(), m.logged, m.clips, m.complete)).collect();
        assert_eq!(rows, [("m2", 0, 1, true), ("m1", 2, 3, false)]);
        mark_logging(&db, "m2", MagLogging::Open, "t").unwrap();
        assert!(!log_mags(&db).unwrap()[0].complete);
        let logs = mag_logs(&db, "m1").unwrap();
        assert_eq!(
            logs.iter().map(|(c, l)| (c.id.as_str(), l.is_logged())).collect::<Vec<_>>(),
            [("c1", true), ("c2", true), ("c3", false)]
        );
        // The Project manager's list: by number, with the frame rates and the logged count.
        clip(&db, "c5", "m1", "D", Some("50"));
        clip(&db, "c6", "m1", "E", Some("25"));
        let pm = project_mags(&db, "p1").unwrap();
        let rows: Vec<_> = pm.iter().map(|m| (m.id.as_str(), m.number, m.fps.clone(), m.logged, m.clips)).collect();
        assert_eq!(rows, [("m1", 1, vec!["25".into(), "50".into()], 2, 5), ("m2", 2, vec![], 0, 1)]);
        assert!(project_mags(&db, "p2").unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
