//! A clip's logging in the database (PLAN.md D39): its fields in `clips`, its movements,
//! people and animals beside them in the order they were picked, who changed what
//! (`clip_field_times`) and a mag's "logging complete" mark. Part of [`super`], which owns
//! these tables (rulebook §15). Its notes are in `notes`.

use super::{s, text, Clip, MagStatus};
use crate::cliplog::values::Subject;
use crate::cliplog::{ClipLog, ClipType, Field, Held, Kind, MagLogging, SlowMotion, Value as Logged};
use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::{Error, Result};
use std::collections::BTreeMap;

/// The table and column of a list field.
fn list_table(f: Field) -> Option<(&'static str, &'static str)> {
    match f {
        Field::Movements => Some(("clip_movements", "movement")),
        Field::People => Some(("clip_people", "person")),
        Field::Animals => Some(("clip_animals", "animal")),
        _ => None,
    }
}

/// The single-value fields of a clip, as its row has them.
struct Single {
    id: String,
    log: ClipLog,
}

impl FromRow for Single {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let mut log = ClipLog::default();
        // A word a newer build wrote is an error, not an empty field: saving over it would lose it.
        for f in [Field::Type, Field::Size, Field::Location, Field::SlowMotion] {
            let word = text(r, column(f))?;
            log.set(Logged::from_words(f, &[word]).map_err(Error::new)?);
        }
        log.description = text(r, "description")?;
        log.rating = r.opt_int("rating")?.and_then(|n| u8::try_from(n).ok());
        Ok(Single { id: r.text("id")?, log })
    }
}

/// A single-value field's column in `clips`.
fn column(f: Field) -> &'static str {
    match f {
        Field::Type => "clip_type",
        Field::Size => "shot_size",
        Field::SlowMotion => "slow_motion_set",
        other => other.as_str(),
    }
}

struct Listed {
    clip: String,
    word: String,
}

impl FromRow for Listed {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Listed { clip: r.text("clip_id")?, word: r.text("word")? })
    }
}

/// The logging of the clips where `clips.<by>` is `key`, by clip id.
fn logs(db: &Db, by: By, key: &str) -> Result<BTreeMap<String, ClipLog>> {
    let by = match by {
        By::Clip => "id",
        By::Mag => "mag_id",
    };
    let rows: Vec<Single> = db.query_as(
        &format!(
            "SELECT id, clip_type, shot_size, location, slow_motion_set, description, rating FROM clips WHERE {by} = ?1"
        ),
        &[key.into()],
    )?;
    let mut out: BTreeMap<String, ClipLog> = rows.into_iter().map(|r| (r.id, r.log)).collect();
    for &f in Field::ALL {
        let Some((table, col)) = list_table(f) else { continue };
        let rows: Vec<Listed> = db.query_as(
            &format!(
                "SELECT l.clip_id, l.{col} AS word FROM {table} l JOIN clips c ON c.id = l.clip_id
                  WHERE c.{by} = ?1 ORDER BY l.clip_id, l.position"
            ),
            &[key.into()],
        )?;
        let mut words: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for r in rows {
            words.entry(r.clip).or_default().push(r.word);
        }
        for (clip, words) in words {
            if let Some(log) = out.get_mut(&clip) {
                log.set(Logged::from_words(f, &words).map_err(Error::new)?);
            }
        }
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum By {
    Clip,
    Mag,
}

/// A clip's logging as the database has it; `None` when there is no such clip.
///
/// # Errors
/// A database error.
pub fn clip_log(db: &Db, clip: &str) -> Result<Option<ClipLog>> {
    Ok(logs(db, By::Clip, clip)?.remove(clip))
}

/// The clips of a mag, by number, each with its logging (the Logging screen's clip list).
///
/// # Errors
/// A database error.
pub fn mag_logs(db: &Db, mag: &str) -> Result<Vec<(Clip, ClipLog)>> {
    let mut logs = logs(db, By::Mag, mag)?;
    let mut clips = super::clips_of(db, mag)?;
    clips.sort_by_key(|c| c.number);
    Ok(clips
        .into_iter()
        .map(|c| {
            let l = logs.remove(&c.id).unwrap_or_default();
            (c, l)
        })
        .collect())
}

/// Where a clip is: its mag, its path and number there, and its frame rates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipPlace {
    pub mag: String,
    pub rel: String,
    pub number: i64,
    pub kind: Kind,
    pub fps: Option<String>,
    pub recorded_fps: Option<String>,
}

impl FromRow for ClipPlace {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(ClipPlace {
            mag: r.text("mag_id")?,
            rel: r.text("relative_path")?,
            number: r.int("clip_number")?,
            kind: r.parse("kind")?,
            fps: r.opt_text("fps")?,
            recorded_fps: r.opt_text("recorded_fps")?,
        })
    }
}

/// The place of a clip; `None` when there is no such clip.
///
/// # Errors
/// A database error.
pub fn clip_place(db: &Db, clip: &str) -> Result<Option<ClipPlace>> {
    db.query_one_as(
        "SELECT mag_id, relative_path, clip_number, kind, fps, recorded_fps FROM clips WHERE id = ?1",
        &[clip.into()],
    )
}

/// Store the values a request names; the clip's other fields stay (D42). Returns the fields
/// that changed, each also recorded in `clip_field_times` with who changed it and when.
///
/// # Errors
/// No such clip, or a database error.
pub fn save_values(db: &Db, clip: &str, values: &[Logged], by: &str, now: &str) -> Result<Vec<Field>> {
    let (Some(old), Some(place)) = (clip_log(db, clip)?, clip_place(db, clip)?) else {
        crate::bail!("no clip {clip}");
    };
    let mut changed = Vec::new();
    for v in values.iter().filter(|v| old.value(v.field()) != **v) {
        let f = v.field();
        save_value(db, clip, v)?;
        if let Logged::SlowMotion(set) = v {
            set_slow(db, clip, *set, &place)?;
        }
        db.execute(
            "INSERT INTO clip_field_times(clip_id, field, edited_at, edited_by) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(clip_id, field) DO UPDATE SET edited_at = excluded.edited_at, edited_by = excluded.edited_by",
            &[clip.into(), s(f), now.into(), by.into()],
        )?;
        changed.push(f);
    }
    if !changed.is_empty() {
        db.execute("UPDATE clips SET updated_at = ?2 WHERE id = ?1", &[clip.into(), now.into()])?;
    }
    Ok(changed)
}

fn save_value(db: &Db, clip: &str, v: &Logged) -> Result<()> {
    let f = v.field();
    let words = v.words();
    if let Some((table, col)) = list_table(f) {
        db.execute(&format!("DELETE FROM {table} WHERE clip_id = ?1"), &[clip.into()])?;
        for (i, w) in words.iter().enumerate() {
            db.execute(
                &format!("INSERT INTO {table}(clip_id, position, {col}) VALUES (?1, ?2, ?3)"),
                &[clip.into(), (i as i64 + 1).into(), w.into()],
            )?;
        }
        return Ok(());
    }
    let word: Value = match v {
        Logged::Rating(r) => Value::from(r.map(i64::from)),
        Logged::Description(t) => Value::from((!t.is_empty()).then_some(t.as_str())),
        _ => words.first().cloned().unwrap_or_default().into(),
    };
    db.execute(&format!("UPDATE clips SET {} = ?2 WHERE id = ?1", column(f)), &[clip.into(), word]).map(drop)
}

/// `clips.slow_motion`: what everyone reads, from the correction and the two rates.
fn set_slow(db: &Db, clip: &str, set: SlowMotion, place: &ClipPlace) -> Result<()> {
    let slow = set.is_slow(crate::probe::slowed(place.recorded_fps.as_deref(), place.fps.as_deref()));
    db.execute("UPDATE clips SET slow_motion = ?2 WHERE id = ?1", &[clip.into(), slow.into()]).map(drop)
}

/// Work out a clip's slow motion again, after one of its rates changed.
///
/// # Errors
/// A database error.
pub(super) fn follow_rates(db: &Db, clip: &str) -> Result<()> {
    match (clip_log(db, clip)?, clip_place(db, clip)?) {
        (Some(log), Some(place)) => set_slow(db, clip, log.slow_motion, &place),
        _ => Ok(()),
    }
}

/// The mag's camera operator (a person's id, empty for none), corrected by a logger (D39).
///
/// # Errors
/// A database error.
pub fn set_operator(db: &Db, mag: &str, person: &str, now: &str) -> Result<()> {
    db.execute(
        "UPDATE mags SET camera_operator = ?2, updated_at = ?3 WHERE id = ?1",
        &[mag.into(), person.into(), now.into()],
    )
    .map(drop)
}

/// The place `from` is `to`: its mags, and the clips that name it. The mags whose cards say it.
///
/// # Errors
/// A database error.
pub fn move_place(db: &Db, from: &str, to: &str, now: &str) -> Result<Vec<super::MagRef>> {
    let mags = db.query_as(
        &format!(
            "SELECT m.id, m.folder, {} FROM mags m WHERE m.location = ?1
                OR EXISTS (SELECT 1 FROM clips c WHERE c.mag_id = m.id AND c.location = ?1) ORDER BY m.folder",
            super::FIRST_PROJECT
        ),
        &[from.into()],
    )?;
    db.execute("UPDATE clips SET location = ?2 WHERE location = ?1", &[from.into(), to.into()])?;
    db.execute(
        "UPDATE mags SET location = ?2, updated_at = ?3 WHERE location = ?1",
        &[from.into(), to.into(), now.into()],
    )?;
    Ok(mags)
}

/// The mag's location, as a mag card written later has it (a place from the field that was
/// merged). An old card has none, and changes nothing.
///
/// # Errors
/// A database error.
pub fn set_location(db: &Db, mag: &str, location: &str, now: &str) -> Result<()> {
    if location.is_empty() {
        return Ok(());
    }
    db.execute(
        "UPDATE mags SET location = ?2, updated_at = ?3 WHERE id = ?1",
        &[mag.into(), location.into(), now.into()],
    )
    .map(drop)
}

/// The animals logged on a project's mags, the most used first: the picker's short list.
///
/// # Errors
/// A database error.
pub fn project_animals(db: &Db, project: &str) -> Result<Vec<String>> {
    struct Animal(String);
    impl FromRow for Animal {
        fn from_row(r: &NamedRow) -> Result<Self> {
            r.text("animal").map(Animal)
        }
    }
    let rows: Vec<Animal> = db.query_as(
        "SELECT a.animal, COUNT(*) AS n FROM clip_animals a JOIN clips c ON c.id = a.clip_id
           JOIN mag_projects l ON l.mag_id = c.mag_id AND l.removed_at IS NULL
          WHERE l.project_id = ?1 GROUP BY a.animal ORDER BY n DESC, a.animal",
        &[project.into()],
    )?;
    Ok(rows.into_iter().map(|a| a.0).collect())
}

/// A mag in the Logging screen's list, with what every clip inherits from it (D39).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogMag {
    pub id: String,
    pub folder: String,
    pub project_id: String,
    pub shoot_date: String,
    pub location: String,
    pub camera_profile_id: String,
    pub mixed_cameras: bool,
    /// A person's id; empty for none.
    pub camera_operator: String,
    pub primary_project: String,
    /// The notes made at ingest.
    pub notes: String,
    /// Clips that are logged, and all clips.
    pub logged: i64,
    pub clips: i64,
    /// How many of them are photos.
    pub photos: i64,
    /// Marked "logging complete".
    pub complete: bool,
    /// Changed since it was marked complete.
    pub edited: bool,
}

impl LogMag {
    pub fn held(&self) -> Held {
        Held::of(self.clips, self.photos)
    }
}

impl FromRow for LogMag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(LogMag {
            id: r.text("id")?,
            folder: r.text("folder")?,
            project_id: r.text("project_id")?,
            shoot_date: r.text("shoot_date")?,
            location: text(r, "location")?,
            camera_profile_id: text(r, "camera_profile_id")?,
            mixed_cameras: r.int("mixed_cameras")? == 1,
            camera_operator: text(r, "camera_operator")?,
            primary_project: text(r, "primary_project_id")?,
            notes: text(r, "notes")?,
            logged: r.int("logged")?,
            clips: r.int("clips")?,
            photos: r.int("photos")?,
            complete: r.int("logging_complete")? == 1,
            edited: r.int("logging_edited")? == 1,
        })
    }
}

/// How many of the clips `c` are photos.
const PHOTOS: &str = "COUNT(CASE WHEN c.kind = 'photo' THEN 1 END) AS photos";

/// [`ClipLog::is_logged`] for a clip `c`, in SQL, made from the same types and subjects.
fn logged_rule() -> String {
    let needing = |subject| {
        let of: Vec<String> =
            ClipType::ALL.iter().filter(|t| t.subject() == subject).map(|t| format!("'{t}'")).collect();
        of.join(", ")
    };
    format!(
        "c.clip_type <> '' AND c.shot_size <> ''
         AND (c.clip_type NOT IN ({}) OR EXISTS (SELECT 1 FROM clip_people p WHERE p.clip_id = c.id))
         AND (c.clip_type NOT IN ({}) OR EXISTS (SELECT 1 FROM clip_animals a WHERE a.clip_id = c.id))",
        needing(Subject::Person),
        needing(Subject::Animal)
    )
}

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
    /// Clips that are logged, and all clips.
    pub logged: i64,
    pub clips: i64,
    /// How many of them are photos.
    pub photos: i64,
}

impl ProjectMag {
    pub fn held(&self) -> Held {
        Held::of(self.clips, self.photos)
    }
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
            photos: r.int("photos")?,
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
                    COUNT(c.id) AS clips, {PHOTOS}, COALESCE(SUM(CASE WHEN {} THEN 1 ELSE 0 END), 0) AS logged,
                    GROUP_CONCAT(DISTINCT c.fps) AS fps
               FROM mag_projects l JOIN mags m ON m.id = l.mag_id LEFT JOIN clips c ON c.mag_id = m.id
              WHERE l.project_id = ?1 AND l.removed_at IS NULL
              GROUP BY m.id ORDER BY l.mag_number",
            logged_rule()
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
            "SELECT m.id, m.folder, {}, m.shoot_date, m.location, m.camera_profile_id, m.mixed_cameras,
                m.camera_operator, m.primary_project_id, m.notes, m.logging_complete, m.logging_edited,
                COUNT(c.id) AS clips, {PHOTOS},
                SUM(CASE WHEN {} THEN 1 ELSE 0 END) AS logged
           FROM mags m JOIN clips c ON c.mag_id = m.id
          WHERE m.status = ?1
          GROUP BY m.id ORDER BY m.folder DESC",
            super::links::FIRST_PROJECT,
            logged_rule()
        ),
        &[s(MagStatus::Online)],
    )
}

/// The logging of `mag` changed: a mag marked complete says so until it is signed off again.
///
/// # Errors
/// A database error.
pub fn logging_edited(db: &Db, mag: &str) -> Result<()> {
    db.execute("UPDATE mags SET logging_edited = 1 WHERE id = ?1 AND logging_complete = 1", &[mag.into()]).map(drop)
}

/// Mark a mag's logging complete, or open again.
///
/// # Errors
/// A database error.
pub fn mark_logging(db: &Db, mag: &str, state: MagLogging, now: &str) -> Result<()> {
    db.execute(
        "UPDATE mags SET logging_complete = ?2, logging_edited = 0, updated_at = ?3 WHERE id = ?1",
        &[mag.into(), (state == MagLogging::Complete).into(), now.into()],
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{Movement, Size};
    use crate::mag::store::tests::{clip, db, mag};

    const JOHN: &str = "cce28b9f-0000-4000-8000-0000000000e1";
    const LION: &str = "cce28b9f-0000-4000-8000-0000000000e2";

    fn all(log: &ClipLog) -> Vec<Logged> {
        Field::ALL.iter().map(|&f| log.value(f)).collect()
    }

    #[test]
    fn values_are_stored_by_field_and_only_what_changed_is_named() {
        let (db, dir) = db("log-values");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "A/C1.MP4", Some("25/1"));
        assert_eq!(clip_log(&db, "c1").unwrap(), Some(ClipLog::default()));
        assert_eq!(clip_log(&db, "none").unwrap(), None);
        let full = ClipLog {
            kind: Some(ClipType::Wildlife),
            size: Some(Size::Tight),
            movements: vec![Movement::Zoom, Movement::Pan],
            people: vec![JOHN.into()],
            animals: vec![LION.into(), JOHN.into()],
            location: "Mana-Pools".into(),
            description: "Lions at dawn".into(),
            rating: Some(4),
            slow_motion: SlowMotion::Yes,
        };
        assert_eq!(save_values(&db, "c1", &all(&full), "op", "t1").unwrap(), Field::ALL);
        assert_eq!(clip_log(&db, "c1").unwrap(), Some(full.clone()), "every field, the lists in their order");
        assert!(save_values(&db, "c1", &all(&full), "op", "t2").unwrap().is_empty());
        let turned = Logged::Animals(vec![JOHN.into(), LION.into()]);
        assert_eq!(save_values(&db, "c1", &[turned, Logged::Rating(Some(4))], "ana", "t3").unwrap(), [Field::Animals]);
        let now = clip_log(&db, "c1").unwrap().unwrap();
        assert_eq!((now.animals[0].as_str(), now.description.as_str()), (JOHN, "Lions at dawn"), "the rest stays");
        let by =
            db.query("SELECT field FROM clip_field_times WHERE edited_by = 'ana' AND edited_at = 't3'", &[]).unwrap();
        assert_eq!((by.len(), by[0][0].s()), (1, "animals".into()));
        assert!(save_values(&db, "none", &[], "op", "t").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_count_in_sql_is_the_clips_own_rule() {
        let (db, dir) = db("log-rule");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "A/C1.MP4", None);
        let with = |people: &[&str], animals: &[&str]| ClipLog {
            people: people.iter().map(|p| p.to_string()).collect(),
            animals: animals.iter().map(|a| a.to_string()).collect(),
            rating: Some(5),
            ..Default::default()
        };
        let subjects = [with(&[], &[]), with(&[JOHN], &[]), with(&[], &[LION]), with(&[JOHN], &[LION])];
        for kind in ClipType::ALL.iter().copied().map(Some).chain([None]) {
            for size in [None, Some(Size::Wide)] {
                for sub in &subjects {
                    let log = ClipLog { kind, size, ..sub.clone() };
                    save_values(&db, "c1", &all(&log), "op", "t").unwrap();
                    let n = i64::from(log.is_logged());
                    assert_eq!(log_mags(&db).unwrap()[0].logged, n, "{log:?}");
                    assert_eq!(project_mags(&db, "p1").unwrap()[0].logged, n, "{log:?}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn slow_motion_is_what_the_rates_say_until_it_is_corrected() {
        let (db, dir) = db("log-slow");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "A/C1.MP4", Some("25/1"));
        db.execute("UPDATE clips SET recorded_fps = '100/1', slow_motion = 1", &[]).unwrap();
        let slow = || db.query_one("SELECT slow_motion FROM clips", &[]).unwrap().unwrap()[0].s();
        let set = |v| save_values(&db, "c1", &[Logged::SlowMotion(v)], "op", "t").unwrap();
        set(SlowMotion::No);
        assert_eq!(slow(), "0");
        set(SlowMotion::Auto);
        assert_eq!(slow(), "1", "back to what the rates say");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn mags_are_listed_with_their_facts_and_the_projects_animals_most_used_first() {
        let (db, dir) = db("log-mags");
        mag(&db, "m1", "p1", "20261203_B");
        mag(&db, "m2", "p1", "20261204_A");
        for (id, m, rel) in [("c2", "m1", "A/C2.MP4"), ("c1", "m1", "B/C1.MP4"), ("c3", "m2", "A/C1.MP4")] {
            clip(&db, id, m, rel, None);
        }
        let list = |a: &[&str]| [Logged::Animals(a.iter().map(|a| a.to_string()).collect())];
        save_values(&db, "c1", &list(&[JOHN, LION]), "op", "t").unwrap();
        save_values(&db, "c3", &list(&[LION]), "op", "t").unwrap();
        assert_eq!(project_animals(&db, "p1").unwrap(), [LION, JOHN]);
        assert!(project_animals(&db, "p2").unwrap().is_empty());
        set_operator(&db, "m1", JOHN, "t").unwrap();
        mark_logging(&db, "m1", MagLogging::Complete, "t").unwrap();
        let mags = log_mags(&db).unwrap();
        assert_eq!(mags.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["m2", "m1"], "newest first");
        let m = &mags[1];
        assert_eq!((m.camera_operator.as_str(), m.complete, m.logged, m.clips), (JOHN, true, 0, 2));
        assert_eq!((m.primary_project.as_str(), m.shoot_date.is_empty()), ("p1", false));
        let order: Vec<i64> = mag_logs(&db, "m1").unwrap().iter().map(|(c, _)| c.number).collect();
        assert_eq!(order, [1, 2], "by number, not by path");
        let _ = std::fs::remove_dir_all(dir);
    }
}
