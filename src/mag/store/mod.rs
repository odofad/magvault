//! The `mags` and `clips` tables, a mag's `files` and a clip's tags and people
//! (`clip_tags`, `clip_people`). Only this module reads or writes them (rulebook §15); states
//! and roles are the enums below, bound as parameters (§14), and rows are read by column
//! name.

use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;
use std::collections::BTreeMap;

mod links;
mod logging;
mod rates;
mod search;
pub use links::{link_mag, mag_number, named_links, projects_of, unlink_mag, MagProject, NamedLink};
use links::{FIRST_PROJECT, IN_PROJECT};
pub use logging::{
    clip_log, clip_place, log_mags, mag_logs, mark_logging, people_of, person_names, project_mags, save_clip_log,
    tag_names, tags_of, ClipPlace, LogMag, ProjectMag,
};
pub use rates::{half_rates, set_fps, HalfRate};
pub use search::{search_clips, search_mags, SearchClip, SearchMag};

crate::text_enum! {
    /// `mags.status`.
    pub enum MagStatus {
        Ingesting = "ingesting",
        Online = "online",
        Cold = "cold",
        Pulling = "pulling",
        Failed = "failed",
    }
}

crate::text_enum! {
    /// `clips.proxy_status` and `clips.hq_status`.
    pub enum ProxyStatus {
        None = "none",
        Pending = "pending",
        Ready = "ready",
        Failed = "failed",
    }
}

crate::text_enum! {
    /// `clip_people.role`.
    pub enum PersonRole {
        CameraOperator = "camera_operator",
        DirectorProducer = "director_producer",
    }
}

fn s(v: impl std::fmt::Display) -> Value {
    v.to_string().into()
}

fn text(r: &NamedRow, c: &str) -> Result<String> {
    r.opt_text(c).map(Option::unwrap_or_default)
}

// ---- mags -------------------------------------------------------------------------------------

/// A mag row (what its magcard is rewritten from).
#[derive(Debug, Clone, PartialEq)]
pub struct Mag {
    pub facts: MagFacts,
    pub id: String,
    pub folder: String,
    pub project_id: String,
    pub shoot_date: String,
    pub camera_profile_id: Option<String>,
    pub file_format: String,
    pub gamma: String,
    pub gamut: String,
    pub source_label: String,
    pub ingested_by: String,
    pub ingested_at: String,
    pub updated_at: String,
    pub notes: String,
    pub status: MagStatus,
    /// A card of several cameras the operator accepted (schema 9): `Mixed` in its name (D2).
    pub mixed_cameras: bool,
}

/// A mag's facts from ingest (schema 10, PLAN.md D37, D39, D40); empty for mags made before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MagFacts {
    /// A name on the locations list.
    pub location: String,
    /// `video`, `photo` or `mixed` (`ingest::MagKind`).
    pub kind: String,
    /// A person's id on the people list; empty: not known at ingest.
    pub camera_operator: String,
    /// The project the card was shot for (D39); a merge moves it to its target.
    pub primary_project: String,
}

impl FromRow for Mag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Mag {
            facts: MagFacts {
                location: text(r, "location")?,
                kind: text(r, "kind")?,
                camera_operator: text(r, "camera_operator")?,
                primary_project: text(r, "primary_project_id")?,
            },
            id: r.text("id")?,
            folder: r.text("folder")?,
            project_id: r.text("project_id")?,
            shoot_date: text(r, "shoot_date")?,
            camera_profile_id: r.opt_text("camera_profile_id")?.filter(|s| !s.is_empty()),
            file_format: text(r, "file_format")?,
            gamma: text(r, "gamma")?,
            gamut: text(r, "gamut")?,
            source_label: text(r, "source_label")?,
            ingested_by: text(r, "ingested_by")?,
            ingested_at: text(r, "ingested_at")?,
            updated_at: text(r, "updated_at")?,
            notes: text(r, "notes")?,
            status: r.parse("status")?,
            mixed_cameras: r.int("mixed_cameras")? == 1,
        })
    }
}

/// A mag's columns, its first project as `project_id` (schema 8 keeps a mag's projects in
/// `mag_projects`, PLAN.md D3).
fn select_mag() -> String {
    format!(
        "SELECT m.id, m.folder, {FIRST_PROJECT}, m.shoot_date, m.camera_profile_id, m.file_format, m.gamma, m.gamut,
                m.source_label, m.ingested_by, m.ingested_at, m.updated_at, m.notes, m.status, m.mixed_cameras,
                m.location, m.kind, m.camera_operator, m.primary_project_id
           FROM mags m"
    )
}

/// # Errors
/// A database error.
pub fn get(db: &Db, id: &str) -> Result<Option<Mag>> {
    db.query_one_as(&format!("{} WHERE m.id = ?1", select_mag()), &[id.into()])
}

/// A mag by full UUID or folder name.
///
/// # Errors
/// A database error.
pub fn by_id_or_folder(db: &Db, key: &str) -> Result<Option<Mag>> {
    db.query_one_as(&format!("{} WHERE m.id = ?1 OR m.folder = ?1", select_mag()), &[key.into()])
}

/// The mag (id, folder) of a project, by folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagRef {
    pub id: String,
    pub folder: String,
    pub project_id: String,
}

impl FromRow for MagRef {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagRef { id: r.text("id")?, folder: r.text("folder")?, project_id: r.text("project_id")? })
    }
}

/// Every mag, by folder.
///
/// # Errors
/// A database error.
pub fn all(db: &Db) -> Result<Vec<MagRef>> {
    db.query_as(&format!("SELECT m.id, m.folder, {FIRST_PROJECT} FROM mags m ORDER BY m.folder"), &[])
}

/// The mags in this state, by folder.
///
/// # Errors
/// A database error.
pub fn with_status(db: &Db, status: MagStatus) -> Result<Vec<MagRef>> {
    db.query_as(
        &format!("SELECT m.id, m.folder, {FIRST_PROJECT} FROM mags m WHERE m.status = ?1 ORDER BY m.folder"),
        &[s(status)],
    )
}

/// A mag of a project with its state (the Library's mag list).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagState {
    pub id: String,
    pub folder: String,
    pub status: MagStatus,
}

impl FromRow for MagState {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagState { id: r.text("id")?, folder: r.text("folder")?, status: r.parse("status")? })
    }
}

/// A project's mags with their state, newest folder first.
///
/// # Errors
/// A database error.
pub fn states_of_project(db: &Db, project: &str) -> Result<Vec<MagState>> {
    db.query_as(
        &format!("SELECT m.id, m.folder, m.status FROM mags m WHERE {IN_PROJECT} ORDER BY m.folder DESC"),
        &[project.into()],
    )
}

/// Every mag's state by its folder (the Export bins browser matches card clips by folder).
///
/// # Errors
/// A database error.
pub fn states_by_folder(db: &Db) -> Result<BTreeMap<String, MagStatus>> {
    let all: Vec<MagState> = db.query_as("SELECT id, folder, status FROM mags", &[])?;
    Ok(all.into_iter().map(|m| (m.folder, m.status)).collect())
}

/// A mag with its project, state and size (the Zmag manager's mag list and auto-backup).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagSize {
    pub id: String,
    pub folder: String,
    pub project_id: String,
    pub status: MagStatus,
    pub size: u64,
}

impl FromRow for MagSize {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagSize {
            id: r.text("id")?,
            folder: r.text("folder")?,
            project_id: r.text("project_id")?,
            status: r.parse("status")?,
            size: r.int("size_bytes")?.max(0) as u64,
        })
    }
}

/// A mag's state changes (the Zmag manager: evict to cold, back online, being pulled).
///
/// # Errors
/// A database error.
pub fn set_status(db: &Db, mag: &str, status: MagStatus, now: &str) -> Result<()> {
    db.execute(
        "UPDATE mags SET status = ?2, updated_at = ?3 WHERE id = ?1",
        &[mag.into(), status.as_str().into(), now.into()],
    )
    .map(drop)
}

/// Every mag with its size and state, newest folder first.
///
/// # Errors
/// A database error.
pub fn sizes(db: &Db) -> Result<Vec<MagSize>> {
    db.query_as(
        &format!("SELECT m.id, m.folder, {FIRST_PROJECT}, m.status, m.size_bytes FROM mags m ORDER BY m.folder DESC"),
        &[],
    )
}

/// A project's mags, by folder.
///
/// # Errors
/// A database error.
pub fn of_project(db: &Db, project: &str) -> Result<Vec<MagRef>> {
    db.query_as(
        &format!("SELECT m.id, m.folder, {FIRST_PROJECT} FROM mags m WHERE {IN_PROJECT} ORDER BY m.folder"),
        &[project.into()],
    )
}

/// How many mags each project holds (projects without mags are absent).
///
/// # Errors
/// A database error.
pub fn count_by_project(db: &Db) -> Result<BTreeMap<String, i64>> {
    struct Count {
        project: String,
        n: i64,
    }
    impl FromRow for Count {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Count { project: r.text("project_id")?, n: r.int("n")? })
        }
    }
    let rows: Vec<Count> = db.query_as(
        "SELECT project_id, COUNT(*) AS n FROM mag_projects WHERE removed_at IS NULL GROUP BY project_id",
        &[],
    )?;
    Ok(rows.into_iter().map(|c| (c.project, c.n)).collect())
}

/// The folder exists in the database.
///
/// # Errors
/// A database error.
pub fn folder_exists(db: &Db, folder: &str) -> Result<bool> {
    let m: Option<MagRef> = db.query_one_as(
        &format!("SELECT m.id, m.folder, {FIRST_PROJECT} FROM mags m WHERE m.folder = ?1"),
        &[folder.into()],
    )?;
    Ok(m.is_some())
}

/// Move every mag of one project to another (a merge, PLAN.md D3): each is linked to `to`
/// with its next numbers, in shoot-day then ingest order, and unlinked from `from`.
///
/// # Errors
/// A database error.
pub fn move_project(db: &Db, from: &str, to: &str, now: &str, by: &str) -> Result<()> {
    let ids: Vec<MagRef> = db.query_as(
        &format!(
            "SELECT m.id, m.folder, {FIRST_PROJECT} FROM mags m WHERE {IN_PROJECT}
             ORDER BY m.shoot_date, m.ingested_at, m.folder"
        ),
        &[from.into()],
    )?;
    for m in &ids {
        link_mag(db, &m.id, to, now, by)?;
        unlink_mag(db, &m.id, from, now, by)?;
        db.execute("UPDATE mags SET updated_at = ?2 WHERE id = ?1", &[m.id.as_str().into(), now.into()])?;
    }
    // A mag shot for the merged project was shot for its target (D39).
    db.execute("UPDATE mags SET primary_project_id = ?2 WHERE primary_project_id = ?1", &[from.into(), to.into()])?;
    Ok(())
}

/// One mag moves from one project to another (the Library's `m`, PLAN.md D7): linked to `to`
/// (its old number back if it was there before), unlinked from `from`; shot for `from`, it
/// counts as shot for `to` (D39, as a merge does).
///
/// # Errors
/// A database error.
pub fn move_mag(db: &Db, mag: &str, from: &str, to: &str, now: &str, by: &str) -> Result<i64> {
    let n = link_mag(db, mag, to, now, by)?;
    unlink_mag(db, mag, from, now, by)?;
    db.execute(
        "UPDATE mags SET updated_at = ?2,
                primary_project_id = CASE WHEN primary_project_id = ?3 THEN ?4 ELSE primary_project_id END
          WHERE id = ?1",
        &[mag.into(), now.into(), from.into(), to.into()],
    )?;
    Ok(n)
}

/// A mag to insert (ingest's commit); it is online at once.
pub struct NewMag<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub folder: &'a str,
    pub shoot_date: &'a str,
    pub camera_profile_id: Option<&'a str>,
    pub file_format: &'a str,
    pub gamma: &'a str,
    pub gamut: &'a str,
    pub size_bytes: u64,
    pub file_count: i64,
    pub source_label: &'a str,
    pub ingested_by: &'a str,
    pub now: &'a str,
    /// Empty notes are stored as NULL.
    pub notes: &'a str,
    /// A card of several cameras (the magcard's `mixed_cameras`).
    pub mixed_cameras: bool,
    /// Location, kind and camera operator; the primary project is `project_id`.
    pub facts: &'a MagFacts,
}

/// # Errors
/// A database error.
pub fn insert(db: &Db, m: &NewMag) -> Result<()> {
    db.execute(
        "INSERT INTO mags(id, folder, shoot_date, camera_profile_id, file_format, gamma, gamut, status,
                          logging_complete, size_bytes, file_count, source_label, ingested_by, ingested_at, notes,
                          updated_at, mixed_cameras, location, kind, camera_operator, primary_project_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, ?12, ?13, ?14, ?13, ?15, ?16, ?17, ?18, ?19)",
        &[
            m.id.into(),
            m.folder.into(),
            m.shoot_date.into(),
            Value::from(m.camera_profile_id),
            m.file_format.into(),
            m.gamma.into(),
            m.gamut.into(),
            s(MagStatus::Online),
            m.size_bytes.into(),
            m.file_count.into(),
            m.source_label.into(),
            m.ingested_by.into(),
            m.now.into(),
            Value::from(Some(m.notes).filter(|n| !n.is_empty())),
            i64::from(m.mixed_cameras).into(),
            m.facts.location.as_str().into(),
            m.facts.kind.as_str().into(),
            m.facts.camera_operator.as_str().into(),
            m.project_id.into(),
        ],
    )?;
    // Its first project, and its number there (PLAN.md D3).
    link_mag(db, m.id, m.project_id, m.now, m.ingested_by).map(drop)
}

// ---- clips ------------------------------------------------------------------------------------

/// A clip row: its media details and its logging.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub id: String,
    pub relative_path: String,
    pub duration_ms: Option<i64>,
    pub fps: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub rating: Option<i64>,
    pub slow_motion: bool,
    pub shot_type: String,
    pub description: String,
    pub technical_note: String,
    /// The 320p proxy.
    pub proxy_status: ProxyStatus,
}

impl FromRow for Clip {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Clip {
            id: r.text("id")?,
            relative_path: r.text("relative_path")?,
            duration_ms: r.opt_int("duration_ms")?,
            fps: r.opt_text("fps")?,
            width: r.opt_int("width")?,
            height: r.opt_int("height")?,
            rating: r.opt_int("rating")?,
            slow_motion: r.opt_int("slow_motion")? == Some(1),
            shot_type: text(r, "shot_type")?,
            description: text(r, "description")?,
            technical_note: text(r, "technical_note")?,
            proxy_status: r.parse("proxy_status")?,
        })
    }
}

/// A mag's clips, by path.
///
/// # Errors
/// A database error.
pub fn clips_of(db: &Db, mag: &str) -> Result<Vec<Clip>> {
    db.query_as(
        "SELECT id, relative_path, duration_ms, fps, width, height, rating, slow_motion, shot_type, description,
                technical_note, proxy_status
           FROM clips WHERE mag_id = ?1 ORDER BY relative_path",
        &[mag.into()],
    )
}

/// Online mags that hold clips, newest folder first, with their clip count (the ad-hoc
/// job's mag list).
///
/// # Errors
/// A database error.
pub fn online_with_clips(db: &Db) -> Result<Vec<(MagRef, i64)>> {
    struct Row {
        mag: MagRef,
        n: i64,
    }
    impl FromRow for Row {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Row { mag: MagRef::from_row(r)?, n: r.int("n")? })
        }
    }
    let rows: Vec<Row> = db.query_as(
        &format!(
            "SELECT m.id, m.folder, {FIRST_PROJECT}, (SELECT COUNT(*) FROM clips c WHERE c.mag_id = m.id) AS n
               FROM mags m WHERE m.status = ?1 AND n > 0 ORDER BY m.folder DESC"
        ),
        &[s(MagStatus::Online)],
    )?;
    Ok(rows.into_iter().map(|r| (r.mag, r.n)).collect())
}

/// A clip to insert (ingest's commit).
pub struct NewClip<'a> {
    pub id: &'a str,
    pub mag_id: &'a str,
    pub relative_path: &'a str,
    pub original_filename: &'a str,
    pub size: u64,
    pub checksum: &'a str,
    pub duration_ms: Option<i64>,
    pub fps: Option<&'a str>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub audio_streams: Option<i64>,
    pub audio_channels: Option<&'a str>,
    pub proxy_status: ProxyStatus,
    pub now: &'a str,
}

/// # Errors
/// A database error.
pub fn insert_clip(db: &Db, c: &NewClip) -> Result<()> {
    db.execute(
        "INSERT INTO clips(id, mag_id, relative_path, original_filename, size, checksum, duration_ms, fps, width, height,
                           audio_streams, audio_channels, proxy_status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
        &[
            c.id.into(),
            c.mag_id.into(),
            c.relative_path.into(),
            c.original_filename.into(),
            c.size.into(),
            c.checksum.into(),
            c.duration_ms.into(),
            Value::from(c.fps),
            c.width.into(),
            c.height.into(),
            c.audio_streams.into(),
            Value::from(c.audio_channels),
            s(c.proxy_status),
            c.now.into(),
        ],
    )
    .map(drop)
}

/// One clip's 320p proxy state.
///
/// # Errors
/// A database error.
pub fn set_proxy_status(db: &Db, clip: &str, status: ProxyStatus, now: &str) -> Result<()> {
    db.execute(
        "UPDATE clips SET proxy_status = ?2, updated_at = ?3 WHERE id = ?1",
        &[clip.into(), s(status), now.into()],
    )
    .map(drop)
}

/// The 320p proxy state of these clips.
///
/// # Errors
/// A database error.
pub fn set_proxy_statuses(db: &Db, clips: &[String], status: ProxyStatus, now: &str) -> Result<()> {
    for c in clips {
        set_proxy_status(db, c, status, now)?;
    }
    Ok(())
}

/// The 320p proxy state of every clip of a mag.
///
/// # Errors
/// A database error.
pub fn set_mag_proxy_status(db: &Db, mag: &str, status: ProxyStatus, now: &str) -> Result<()> {
    db.execute(
        "UPDATE clips SET proxy_status = ?2, updated_at = ?3 WHERE mag_id = ?1",
        &[mag.into(), s(status), now.into()],
    )
    .map(drop)
}

// ---- files, tags and people --------------------------------------------------------------

/// A file of a mag, as its manifest lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub rel: String,
    pub size: u64,
    pub sha256: String,
    pub mtime: String,
}

impl FromRow for File {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(File {
            rel: r.text("relative_path")?,
            size: r.opt_int("size")?.unwrap_or(0).max(0) as u64,
            sha256: text(r, "sha256")?,
            mtime: text(r, "mtime")?,
        })
    }
}

/// A mag's files, by path.
///
/// # Errors
/// A database error.
pub fn files_of(db: &Db, mag: &str) -> Result<Vec<File>> {
    db.query_as(
        "SELECT relative_path, size, sha256, mtime FROM files WHERE mag_id = ?1 ORDER BY relative_path",
        &[mag.into()],
    )
}

/// A file to insert (ingest's commit).
pub struct NewFile<'a> {
    pub mag_id: &'a str,
    pub rel: &'a str,
    pub size: u64,
    pub mtime: &'a str,
    pub sha256: &'a str,
    pub role: crate::probe::Role,
    /// The clip the file is (media), if any.
    pub clip_id: Option<&'a str>,
}

/// # Errors
/// A database error.
pub fn insert_file(db: &Db, f: &NewFile) -> Result<()> {
    db.execute(
        "INSERT INTO files(mag_id, relative_path, size, mtime, sha256, role, clip_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            f.mag_id.into(),
            f.rel.into(),
            f.size.into(),
            f.mtime.into(),
            f.sha256.into(),
            f.role.as_str().into(),
            Value::from(f.clip_id),
        ],
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn db(name: &str) -> (Db, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("magvault-mags-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        for (id, kind) in [("p1", crate::projects::store::Kind::Real), ("p2", crate::projects::store::Kind::Temp)] {
            let req = crate::cardinfo::Requirements::default();
            let p = crate::projects::store::NewProject {
                id,
                name: id,
                kind,
                notes: "",
                requirements: &req,
                order: 1,
                now: "t",
                approved_by: None,
            };
            crate::projects::store::create(&db, &p).unwrap();
        }
        (db, dir)
    }

    pub(super) fn mag(db: &Db, id: &str, project: &str, folder: &str) {
        let m = NewMag {
            id,
            project_id: project,
            folder,
            shoot_date: "2026-12-03",
            camera_profile_id: Some("sony-a7siii"),
            file_format: "XAVC S",
            gamma: "S-Log3",
            gamut: "S-Gamut3.Cine",
            size_bytes: 10,
            file_count: 2,
            source_label: "A7SIII_128",
            ingested_by: "op@dit",
            now: "2026-12-03T10:00:00Z",
            notes: "",
            mixed_cameras: false,
            facts: &Default::default(),
        };
        insert(db, &m).unwrap();
    }

    pub(super) fn clip(db: &Db, id: &str, mag: &str, rel: &str, fps: Option<&str>) {
        let c = NewClip {
            id,
            mag_id: mag,
            relative_path: rel,
            original_filename: rel,
            size: 5,
            checksum: id,
            duration_ms: Some(1000),
            fps,
            width: Some(1920),
            height: Some(1080),
            audio_streams: Some(1),
            audio_channels: Some("2"),
            proxy_status: ProxyStatus::None,
            now: "t",
        };
        insert_clip(db, &c).unwrap();
    }

    #[test]
    fn mags_and_clips_are_written_and_read_by_name() {
        let (db, dir) = db("rw");
        mag(&db, "m1", "p1", "20261203_B");
        mag(&db, "m2", "p2", "20261203_A");
        clip(&db, "c2", "m1", "CLIP/C0002.MP4", Some("25/1"));
        clip(&db, "c1", "m1", "CLIP/C0001.MP4", None);
        let m = get(&db, "m1").unwrap().unwrap();
        assert_eq!((m.folder.as_str(), m.status, m.notes.as_str()), ("20261203_B", MagStatus::Online, ""));
        assert_eq!(m.camera_profile_id.as_deref(), Some("sony-a7siii"));
        assert_eq!(by_id_or_folder(&db, "20261203_A").unwrap().unwrap().id, "m2");
        assert!(folder_exists(&db, "20261203_A").unwrap() && !folder_exists(&db, "nope").unwrap());
        assert_eq!(all(&db).unwrap().iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["m2", "m1"], "by folder");
        assert_eq!(with_status(&db, MagStatus::Cold).unwrap().len(), 0);
        let clips = clips_of(&db, "m1").unwrap();
        assert_eq!(clips.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["c1", "c2"], "by path");
        assert_eq!(
            (clips[1].fps.as_deref(), clips[1].width, clips[0].fps.as_deref()),
            (Some("25/1"), Some(1920), None)
        );
        assert_eq!(
            online_with_clips(&db).unwrap().iter().map(|(m, n)| (m.id.as_str(), *n)).collect::<Vec<_>>(),
            [("m1", 2)]
        );
        assert_eq!(count_by_project(&db).unwrap().get("p1"), Some(&1));
        assert_eq!(get(&db, "m2").unwrap().unwrap().facts.primary_project, "p2", "the project it came in with");
        move_project(&db, "p2", "p1", "t2", "op").unwrap();
        assert_eq!(of_project(&db, "p1").unwrap().len(), 2);
        assert_eq!(get(&db, "m2").unwrap().unwrap().facts.primary_project, "p1", "a merge moves it (D39)");
        assert!(!count_by_project(&db).unwrap().contains_key("p2"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn files_tags_and_people_are_written_and_read_in_order() {
        let (db, dir) = db("files");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "CLIP/C0001.MP4", None);
        for (rel, clip) in [("XML/C0001M01.XML", None), ("CLIP/C0001.MP4", Some("c1"))] {
            let f = NewFile {
                mag_id: "m1",
                rel,
                size: 7,
                mtime: "2026-12-03T09:00:00Z",
                sha256: "ab",
                role: if clip.is_some() { crate::probe::Role::Media } else { crate::probe::Role::Sidecar },
                clip_id: clip,
            };
            insert_file(&db, &f).unwrap();
        }
        let files = files_of(&db, "m1").unwrap();
        assert_eq!(files.iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(), ["CLIP/C0001.MP4", "XML/C0001M01.XML"]);
        assert_eq!((files[0].size, files[0].mtime.as_str()), (7, "2026-12-03T09:00:00Z"));
        // Logging is written by a later phase; the rows here are what it will write.
        db.exec(
            "INSERT INTO tags(name, created_at) VALUES ('night', 't'), ('Aerial', 't');
             INSERT INTO people(name, created_at) VALUES ('wium', 't'), ('Ana', 't');
             INSERT INTO clip_tags(clip_id, tag) VALUES ('c1', 'night'), ('c1', 'Aerial');
             INSERT INTO clip_people(clip_id, role, name) VALUES ('c1', 'camera_operator', 'wium'),
                    ('c1', 'camera_operator', 'Ana'), ('c1', 'director_producer', 'wium');",
        )
        .unwrap();
        assert_eq!(tags_of(&db, "c1").unwrap(), ["Aerial", "night"], "letter case ignored");
        assert_eq!(people_of(&db, "c1", PersonRole::CameraOperator).unwrap(), ["Ana", "wium"]);
        assert_eq!(people_of(&db, "c1", PersonRole::DirectorProducer).unwrap(), ["wium"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn proxy_states_are_set_per_clip_and_per_mag() {
        let (db, dir) = db("proxy");
        mag(&db, "m1", "p1", "20261203_B");
        clip(&db, "c1", "m1", "A", None);
        clip(&db, "c2", "m1", "B", None);
        struct State {
            p: ProxyStatus,
        }
        impl FromRow for State {
            fn from_row(r: &NamedRow) -> Result<Self> {
                Ok(State { p: r.parse("proxy_status")? })
            }
        }
        let states = || -> Vec<ProxyStatus> {
            db.query_as::<State>("SELECT proxy_status FROM clips ORDER BY id", &[])
                .unwrap()
                .into_iter()
                .map(|s| s.p)
                .collect()
        };
        set_mag_proxy_status(&db, "m1", ProxyStatus::Pending, "t1").unwrap();
        assert_eq!(states(), [ProxyStatus::Pending, ProxyStatus::Pending]);
        set_proxy_status(&db, "c1", ProxyStatus::Ready, "t2").unwrap();
        set_proxy_statuses(&db, &["c2".to_string()], ProxyStatus::Failed, "t3").unwrap();
        assert_eq!(states(), [ProxyStatus::Ready, ProxyStatus::Failed]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
