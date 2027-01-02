//! A mag as the database knows it, and the magcard rendered from it
//! (database is authoritative for metadata: PLAN.md "Conflict handling").

use crate::access::came::Came;
use crate::cliplog::names::SlowOnCard;
use crate::cliplog::{clip_name, Lists};
use crate::db::Db;
use crate::error::{Context, Error, Result};
use crate::mag::names::Camera;
use crate::mag::store::MagFacts;
use crate::magcard::{CardProject, LoggingRow, MagCard, ManifestRow, NoteRow, FORMAT, OLDER_FORMATS};
use crate::profiles::CameraProfile;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct MagRecord {
    pub mag_uuid: String,
    pub folder: String,
    /// Every project the mag is in, in the order it joined them (PLAN.md D3); the first is
    /// the one below. The names are filled when the card is written ([`card_from_record`]).
    pub projects: Vec<CardProject>,
    /// The mag's first project (D1): the one it came in with at ingest or upload.
    pub project_uuid: String,
    pub project_name: String,
    pub project_status: String,
    /// `temp` / `real` (empty on cards written before Phase 2). Written on the card, not a
    /// compared key: a producer's assignment changes it and the server rewrites the card.
    pub project_kind: String,
    pub shoot_date: String,
    pub camera_profile_id: Option<String>,
    pub file_format: String,
    pub gamma: String,
    pub gamut: String,
    pub source_label: String,
    /// What the computer that made the mag said of itself, `login@computer`.
    pub ingested_by: String,
    /// Who sent it, as the server knows it (PLAN.md D83).
    pub came: Came,
    pub ingested_at: String,
    pub updated_at: String,
    pub notes: String,
    pub status: String,
    /// The card is of several cameras (`mixed_cameras` on it; schema 9 in the database).
    pub mixed_cameras: bool,
    /// Location, kind, camera operator and primary project (schema 10, D37, D39, D40).
    pub facts: MagFacts,
    pub manifest: Vec<ManifestRow>,
    pub logging: Vec<LoggingRow>,
    /// The notes added in Logging, to the mag and its clips (D39).
    pub note_rows: Vec<NoteRow>,
}

impl MagRecord {
    /// Whose doing the mag is, for what is recorded beside it.
    pub fn by(&self) -> String {
        if self.came.is_known() {
            self.came.to_string()
        } else {
            self.ingested_by.clone()
        }
    }
}

/// The card's lines of who took the mag in (PLAN.md D83).
const TAKEN_IN_BY: &str = "taken_in_by";
const TAKEN_IN_ON: &str = "taken_in_on";

/// Header values that must match between card and database. `camera_model` is derived
/// from the profile file (not stored in the database) and `updated_at` is the card's own
/// write time, so neither counts as a metadata conflict.
pub const COMPARED_KEYS: &[&str] = &[
    "format",
    "mag_uuid",
    "mag_folder",
    "shoot_date",
    "camera_profile_id",
    "file_format",
    "gamma",
    "gamut",
    "location",
    "kind",
    "camera_operator",
    "primary_project",
    "source_label",
    "ingested_by",
    TAKEN_IN_BY,
    TAKEN_IN_ON,
    "ingested_at",
    "notes",
];

/// The card of a record. `camera` is the mag's camera profile when it is installed: its
/// `name:` is the card's `camera_model` and its `short_name:` is in each project's name (D2).
pub fn card_from_record(r: &MagRecord, camera: Option<&CameraProfile>) -> MagCard {
    let mut c = MagCard::default();
    c.set("format", FORMAT);
    c.set("mag_uuid", &r.mag_uuid);
    c.set("mag_folder", &r.folder);
    c.projects = named_projects(r, camera);
    c.set("shoot_date", &r.shoot_date);
    c.set("camera_profile_id", r.camera_profile_id.clone().unwrap_or_default());
    c.set("camera_model", camera.map_or("", |p| p.name.as_str()));
    c.set("file_format", &r.file_format);
    c.set("gamma", &r.gamma);
    c.set("gamut", &r.gamut);
    c.set("location", &r.facts.location);
    c.set("kind", &r.facts.kind);
    c.set("camera_operator", &r.facts.camera_operator);
    c.set("primary_project", &r.facts.primary_project);
    c.set("source_label", &r.source_label);
    c.set("ingested_by", &r.ingested_by);
    c.set("ingested_at", &r.ingested_at);
    c.set("updated_at", &r.updated_at);
    c.set("notes", &r.notes);
    name_who(&mut c, &r.came);
    c.manifest = r.manifest.clone();
    c.logging = r.logging.clone();
    c.notes = r.note_rows.clone();
    c
}

/// Write on the card who took the mag in, in place of whatever it said. A card of a mag of
/// which that is not known has no such line, as before.
pub fn name_who(card: &mut MagCard, came: &Came) {
    card.header.retain(|(k, _)| k != TAKEN_IN_BY && k != TAKEN_IN_ON);
    if came.is_known() {
        card.set(TAKEN_IN_BY, &came.person);
        card.set(TAKEN_IN_ON, &came.computer);
    }
}

/// The record's projects, each with the mag's name there (D2).
fn named_projects(r: &MagRecord, camera: Option<&CameraProfile>) -> Vec<CardProject> {
    let cam = match r.camera_profile_id.as_deref() {
        _ if r.mixed_cameras => Camera::Mixed,
        Some(id) => Camera::Profile(id),
        None => Camera::Unknown,
    };
    with_names(&r.projects, &r.shoot_date, cam, camera.cloned().as_slice())
}

/// Name the card's projects (D2) from its own shoot day and camera, with these camera
/// profiles: a client rewriting a card it holds.
pub fn name_card(card: &mut MagCard, cams: &[CameraProfile]) {
    let id = card.get("camera_profile_id").unwrap_or("");
    let cam = match id {
        _ if !card.get("mixed_cameras").unwrap_or("").is_empty() => Camera::Mixed,
        "" => Camera::Unknown,
        id => Camera::Profile(id),
    };
    card.projects = with_names(&card.projects, card.get("shoot_date").unwrap_or(""), cam, cams);
}

fn with_names(projects: &[CardProject], shoot_date: &str, cam: Camera, cams: &[CameraProfile]) -> Vec<CardProject> {
    use crate::mag::names::{camera_part, display_name, short_names, Parts};
    let camera = camera_part(cam, &short_names(cams));
    projects
        .iter()
        .map(|p| CardProject {
            display_name: display_name(&Parts { shoot_date, project: &p.name, camera: &camera, number: p.number }),
            ..p.clone()
        })
        .collect()
}

/// A record's projects when it has its one project (ingest and upload, before serve has
/// numbered the mag).
pub fn one_project(uuid: &str, name: &str) -> Vec<CardProject> {
    vec![CardProject { uuid: uuid.into(), name: name.into(), number: None, display_name: String::new() }]
}

/// Find a mag by full UUID or folder name.
pub fn find_mag_id(db: &Db, key: &str) -> Result<Option<String>> {
    let key = key.trim_end_matches('/');
    let key = key.rsplit('/').next().unwrap_or(key);
    Ok(crate::mag::store::by_id_or_folder(db, key)?.map(|m| m.id))
}

/// Find a mag by UUID, folder (also given as a path) or display name in any of its projects
/// (PLAN.md D3); `cams` make the names.
///
/// # Errors
/// A database error.
pub fn find_mag(db: &Db, cams: &[CameraProfile], key: &str) -> Result<Option<String>> {
    if let Some(id) = find_mag_id(db, key)? {
        return Ok(Some(id));
    }
    let names = crate::mag::names::Names::load(db, cams)?;
    Ok(names.find(key.trim_end_matches('/')).map(str::to_string))
}

/// A mag as the database has it. `lists` names the people and animals of its logging, as they
/// are named now.
///
/// # Errors
/// A database error.
pub fn load_record(db: &Db, lists: &Lists, mag_id: &str) -> Result<Option<MagRecord>> {
    let Some(m) = crate::mag::store::get(db, mag_id)? else {
        return Ok(None);
    };
    let Some(project) = crate::projects::store::by_id(db, &m.project_id)? else {
        return Ok(None);
    };
    let projects = crate::mag::store::projects_of(db, mag_id)?
        .into_iter()
        .map(|p| CardProject {
            uuid: p.project_id,
            name: p.project_name,
            number: Some(p.mag_number),
            display_name: String::new(),
        })
        .collect();
    let manifest = crate::mag::store::files_of(db, mag_id)?
        .into_iter()
        .map(|f| ManifestRow { rel: f.rel, size: f.size, sha256: f.sha256, mtime: f.mtime })
        .collect();
    let (logging, note_rows) = load_logging(db, lists, mag_id, &m.facts.location)?;
    Ok(Some(MagRecord {
        project_status: project.status().as_str().to_string(),
        project_kind: project.kind.as_str().to_string(),
        projects,
        project_uuid: project.id,
        project_name: project.name,
        mag_uuid: m.id,
        folder: m.folder,
        shoot_date: m.shoot_date,
        camera_profile_id: m.camera_profile_id,
        file_format: m.file_format,
        gamma: m.gamma,
        gamut: m.gamut,
        source_label: m.source_label,
        ingested_by: m.ingested_by,
        came: m.came,
        ingested_at: m.ingested_at,
        updated_at: m.updated_at,
        notes: m.notes,
        status: m.status.as_str().to_string(),
        mixed_cameras: m.mixed_cameras,
        facts: m.facts,
        manifest,
        logging,
        note_rows,
    }))
}

/// The card's logging lines, one for each clip with any field set, by clip number, and its
/// notes. `mag_location` names the clips that have no location of their own.
fn load_logging(db: &Db, lists: &Lists, mag_id: &str, mag_location: &str) -> Result<(Vec<LoggingRow>, Vec<NoteRow>)> {
    let clips = crate::mag::store::mag_logs(db, mag_id)?;
    let row = |(c, log): &(crate::mag::store::Clip, crate::cliplog::ClipLog)| {
        let slow = log.slow_motion.is_slow(crate::probe::slowed(c.recorded_fps.as_deref(), c.fps.as_deref()));
        let name = clip_name(log, c.kind(), c.number, mag_location, lists);
        lists.card_row(&c.relative_path, name, log, if slow { SlowOnCard::Yes } else { SlowOnCard::No })
    };
    let logging = clips.iter().filter(|(_, log)| !log.is_blank()).map(row).collect();
    let path = |id: &str| clips.iter().find(|(c, _)| c.id == id).map(|(c, _)| c.relative_path.clone());
    let notes = crate::mag::store::notes_of(db, mag_id)?
        .into_iter()
        .map(|n| NoteRow {
            at: n.note.at,
            by: n.note.by,
            rel: n.clip.as_deref().and_then(path).unwrap_or_default(),
            text: n.note.text,
        })
        .collect();
    Ok((logging, notes))
}

/// A client card's facts (D37, D39, D40), as the database takes them: a location in folder
/// form, a kind of [`crate::shared::rules::MAG_KINDS`], a person's id; each may be empty
/// (a card from before Phase 7).
fn check_facts(f: &MagFacts) -> Result<()> {
    if !f.location.is_empty() && crate::lists::location_name(&f.location).as_deref() != Ok(f.location.as_str()) {
        crate::bail!("magcard location {:?} is not a location", f.location);
    }
    if !f.kind.is_empty() && !crate::shared::rules::MAG_KINDS.contains(&f.kind.as_str()) {
        crate::bail!("magcard kind {:?} is not one of {}", f.kind, crate::shared::rules::MAG_KINDS.join(", "));
    }
    if !f.camera_operator.is_empty() && !crate::util::uuid_ok(&f.camera_operator) {
        crate::bail!("magcard camera_operator must be a person's id");
    }
    Ok(())
}

/// A mag record from a `magcard.txt` written by a client (server commit of an upload).
/// Every header value is checked; the manifest is taken as written (it is verified against
/// the files before anything is committed). A client's card names one project, its first
/// (an older card, from a client not yet updated, is read too); numbers are serve's to give.
pub fn record_from_card(card: &MagCard) -> Result<MagRecord> {
    let get = |k: &str| card.get(k).unwrap_or("").to_string();
    let format = get("format");
    if format != FORMAT && !OLDER_FORMATS.contains(&format.as_str()) {
        crate::bail!("magcard format must be {FORMAT} (or {})", OLDER_FORMATS.join(", "));
    }
    let Some(first) = card.first_project() else { crate::bail!("magcard names no project") };
    for (k, v) in &card.header {
        crate::textfile::check_card_field(&format!("magcard {k}"), v)?;
    }
    let rec = MagRecord {
        mag_uuid: get("mag_uuid"),
        folder: get("mag_folder"),
        projects: one_project(&first.uuid, &first.name),
        project_uuid: first.uuid.clone(),
        project_name: first.name.clone(),
        // The server's values (the project is looked up when the upload is committed).
        project_status: String::new(),
        project_kind: String::new(),
        shoot_date: get("shoot_date"),
        camera_profile_id: card.get("camera_profile_id").filter(|s| !s.is_empty()).map(str::to_string),
        file_format: get("file_format"),
        gamma: get("gamma"),
        gamut: get("gamut"),
        source_label: get("source_label"),
        ingested_by: get("ingested_by"),
        // As the server wrote it; from a client, serve puts what it knows itself in its place.
        came: Came { person: get(TAKEN_IN_BY), computer: get(TAKEN_IN_ON) },
        ingested_at: get("ingested_at"),
        updated_at: get("updated_at"),
        notes: get("notes"),
        status: "online".into(),
        mixed_cameras: !get("mixed_cameras").is_empty(),
        // A card from a client before Phase 7 has none; its project is the primary one.
        facts: MagFacts {
            location: get("location"),
            kind: get("kind"),
            camera_operator: get("camera_operator"),
            primary_project: first.uuid.clone(),
        },
        manifest: card.manifest.clone(),
        logging: Vec::new(),
        note_rows: Vec::new(),
    };
    check_record(&rec)?;
    Ok(rec)
}

/// The mag card is the folder's: its folder, its UUID at the end and its shoot day at the
/// front (D37: never a part found by position in the middle). Its location may be another one:
/// a place from the field keeps its typed name there after it was merged.
pub fn card_names_folder(rec: &MagRecord, folder: &str) -> bool {
    let Some(n) = crate::shared::rules::mag_folder(folder) else { return false };
    let fact = |named: Option<&str>, card: &str| named.is_none_or(|v| v == card);
    rec.folder == folder
        && n.uuid == rec.mag_uuid
        && n.date == rec.shoot_date.replace('-', "")
        && fact(n.kind, &rec.facts.kind)
}

/// A client card's record, checked value by value before anything is committed.
fn check_record(rec: &MagRecord) -> Result<()> {
    if !crate::util::uuid_ok(&rec.mag_uuid) || !crate::util::uuid_ok(&rec.project_uuid) {
        crate::bail!("magcard mag_uuid / project_uuid must be UUIDs");
    }
    if rec.project_name.trim().is_empty() {
        crate::bail!("magcard has no project_name");
    }
    if crate::time::parse_date(&rec.shoot_date).is_none() {
        crate::bail!("magcard shoot_date {:?} is not a date", rec.shoot_date);
    }
    if crate::time::parse_iso(&rec.ingested_at).is_none() {
        crate::bail!("magcard ingested_at {:?} is not a UTC time", rec.ingested_at);
    }
    if rec.manifest.is_empty() {
        crate::bail!("magcard manifest is empty");
    }
    check_facts(&rec.facts)?;
    for m in &rec.manifest {
        safe_rel(&m.rel)?;
        if crate::time::parse_iso(&m.mtime).is_none()
            || m.sha256.len() != 64
            || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            crate::bail!("magcard manifest line for {} is malformed", crate::util::esc(&m.rel));
        }
    }
    Ok(())
}

/// A relative path from a card or manifest: no leading `/`, no `.`/`..` or empty parts, no
/// control characters, and not one of Magvault's own files.
pub fn safe_rel(rel: &str) -> Result<()> {
    let bad = rel.is_empty()
        || rel.starts_with('/')
        || rel.chars().any(char::is_control)
        || rel.split('/').any(|p| p.is_empty() || p == "." || p == "..")
        || rel == crate::magcard::FILE_NAME
        || rel.starts_with("ascmhl/")
        || rel.starts_with(".magvault/");
    if bad {
        crate::bail!("unsafe or reserved path in manifest: {:?}", crate::util::esc(rel));
    }
    Ok(())
}

/// The mag and clip states (owned by the mags store; named here as before).
pub use crate::mag::store::{MagStatus, ProxyStatus};

/// Is what was handed over again the mag that is here? Its card lists the same files. A client
/// that finds a mag waiting on a field drive hands over its cards alone to ask this (PLAN.md
/// D86), and may empty the drive once the answer is yes.
///
/// # Errors
/// It has no readable card, or lists other files.
pub fn same_files(db: &Db, dir: &Path, folder: &str) -> Result<()> {
    let text =
        std::fs::read_to_string(dir.join(crate::magcard::FILE_NAME)).ctx("upload has no readable magcard.txt")?;
    let card = MagCard::parse(&text).map_err(|e| Error::new(format!("magcard.txt: {e}")))?;
    let rec = record_from_card(&card)?;
    let mag = crate::mag::store::by_id_or_folder(db, folder)?
        .ok_or_else(|| Error::new(format!("{folder} is not in the database")))?;
    let here = crate::mag::store::files_of(db, &mag.id)?;
    let here: BTreeSet<_> = here.iter().map(|f| (f.rel.as_str(), f.size, f.sha256.as_str())).collect();
    let theirs: BTreeSet<_> = rec.manifest.iter().map(|m| (m.rel.as_str(), m.size, m.sha256.as_str())).collect();
    if here != theirs {
        crate::bail!("the server has a mag {folder} with other files; this one is not on the server");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000c1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000c2";

    /// A client's card: the record of a mag in a temp project, rendered.
    fn client_card() -> MagCard {
        let s = testkit::server("catalog-card");
        testkit::project(&s.db, P, "Night", Kind::Temp, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        let rec = load_record(&s.db, &Lists::load(&s.cfg).unwrap(), M).unwrap().unwrap();
        let cam = testkit::camera(&s, "sony-pxw-fs5");
        let _ = std::fs::remove_dir_all(&s.root);
        MagCard::parse(&card_from_record(&rec, Some(&cam)).render().unwrap()).unwrap()
    }

    #[test]
    fn a_record_rendered_as_a_card_reads_back_as_the_same_record() {
        let card = client_card();
        let rec = record_from_card(&card).unwrap();
        assert_eq!((rec.mag_uuid.as_str(), rec.project_uuid.as_str(), rec.project_name.as_str()), (M, P, "Night"));
        assert_eq!(rec.projects, one_project(P, "Night"), "the number is serve's to give");
        assert_eq!(rec.folder, testkit::folder(M));
        assert_eq!(rec.manifest, card.manifest);
        assert_eq!(rec.status, MagStatus::Online.as_str(), "an upload is online once committed");
        assert_eq!(rec.facts.primary_project, P, "a client card's project is the primary one");
        let mut card = card;
        card.set("location", "Maasai-Mara");
        card.set("kind", "photo");
        card.set("camera_operator", M);
        let rec = record_from_card(&card).unwrap();
        assert_eq!((rec.facts.location.as_str(), rec.facts.kind.as_str()), ("Maasai-Mara", "photo"));
        card.set("primary_project", P);
        let again = card_from_record(&rec, None);
        for k in COMPARED_KEYS {
            assert_eq!(again.get(k), card.get(k), "{k}");
        }
        // A client not yet updated writes /1: its project is read the same way.
        let v1 = card.render().unwrap().replace("magvault-magcard/3", "magvault-magcard/1").replace(
            &format!(
                "# projects\n# {}\n{P} | Night | 1 | 2026_12_01_Night_FS5_Mag01\n",
                crate::magcard::PROJECTS_COLUMNS
            ),
            "",
        );
        let v1 = v1.replacen("shoot_date:", &format!("project_uuid: {P}\nproject_name: Night\nshoot_date:"), 1);
        let rec1 = record_from_card(&MagCard::parse(&v1).unwrap()).unwrap();
        assert_eq!((rec1.project_uuid.as_str(), rec1.projects.len()), (P, 1), "{v1}");
    }

    #[test]
    fn the_card_names_the_mag_in_each_of_its_projects() {
        let s = testkit::server("catalog-names");
        const R: &str = "cce28b9f-0000-4000-8000-0000000000c3";
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        testkit::project(&s.db, R, "Lions At Home", Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one")]);
        crate::mag::store::link_mag(&s.db, M, R, "2026-12-02T00:00:00Z", "op").unwrap();
        let rec = load_record(&s.db, &Lists::load(&s.cfg).unwrap(), M).unwrap().unwrap();
        let card = card_from_record(&rec, Some(&testkit::camera(&s, "sony-pxw-fs5")));
        let rows: Vec<_> = card.projects.iter().map(|p| (p.name.as_str(), p.number, p.display_name.as_str())).collect();
        assert_eq!(
            rows,
            [
                ("Night", Some(1), "2026_12_01_Night_FS5_Mag01"),
                ("Lions At Home", Some(1), "2026_12_01_Lions_At_Home_FS5_Mag01")
            ]
        );
        let unknown = card_from_record(&rec, None).projects[0].display_name.clone();
        assert_eq!(unknown, "2026_12_01_Night_sony-pxw-fs5_Mag01", "a profile not installed: its id");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_client_card_with_a_bad_value_is_refused_before_anything_is_committed() {
        type Change = fn(&mut MagCard);
        let bad: [(&str, Change); 15] = [
            ("no project", |c| c.projects.clear()),
            ("format", |c| c.set("format", "magvault-mag/0")),
            ("mag uuid", |c| c.set("mag_uuid", "not-a-uuid")),
            ("project uuid", |c| c.projects[0].uuid = "../x".into()),
            ("project name", |c| c.projects[0].name = "  ".into()),
            ("shoot date", |c| c.set("shoot_date", "2026-13-01")),
            ("ingested at", |c| c.set("ingested_at", "yesterday")),
            ("field separator", |c| c.header.push(("camera_model_hint".into(), "a | b".into()))),
            ("empty manifest", |c| c.manifest.clear()),
            ("unsafe path", |c| c.manifest[0].rel = "../etc/passwd".into()),
            ("short hash", |c| c.manifest[0].sha256 = "abc".into()),
            ("bad time", |c| c.manifest[0].mtime = "2026-12-01".into()),
            ("location", |c| c.set("location", "Maasai Mara")),
            ("kind", |c| c.set("kind", "audio")),
            ("camera operator", |c| c.set("camera_operator", "John Smith")),
        ];
        for (what, change) in bad {
            let mut card = client_card();
            change(&mut card);
            assert!(record_from_card(&card).is_err(), "{what}");
        }
    }

    #[test]
    fn manifest_paths_stay_inside_the_mag_and_off_magvaults_own_files() {
        for ok in ["A/C1.MP4", "PRIVATE/M4ROOT/CLIP/C0001.MP4", "with space.MOV", ".hidden"] {
            assert!(safe_rel(ok).is_ok(), "{ok}");
        }
        for bad in
            ["", "/abs", "a//b", "a/./b", "../x", "a/..", "a\nb", "magcard.txt", "ascmhl/0001.mhl", ".magvault/x"]
        {
            assert!(safe_rel(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_mag_is_found_by_uuid_or_folder_also_given_as_a_path() {
        let s = testkit::server("catalog-find");
        testkit::project(&s.db, P, "Night", Kind::Real, None);
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one")]);
        let folder = testkit::folder(M);
        for key in [M.to_string(), folder.clone(), format!("{folder}/"), format!("/srv/magvault/mags/{folder}")] {
            assert_eq!(find_mag_id(&s.db, &key).unwrap().as_deref(), Some(M), "{key}");
        }
        assert_eq!(find_mag_id(&s.db, "20261201_unknown").unwrap(), None);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_record_holds_the_projects_state_the_manifest_in_path_order_and_only_logged_clips() {
        let s = testkit::server("catalog-record");
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("B/C2.MP4", b"two"), ("A/C1.MP4", b"one")]);
        let rec = load_record(&s.db, &Lists::load(&s.cfg).unwrap(), M).unwrap().unwrap();
        assert_eq!((rec.project_name.as_str(), rec.project_kind.as_str()), ("Night", Kind::Real.as_str()));
        assert_eq!(rec.project_status, crate::projects::store::ProjectStatus::Open.as_str());
        assert_eq!(rec.manifest.iter().map(|m| m.rel.as_str()).collect::<Vec<_>>(), ["A/C1.MP4", "B/C2.MP4"]);
        assert!(rec.logging.is_empty(), "no clip is logged yet");
        s.db.exec(&format!("UPDATE clips SET rating = 4 WHERE mag_id = '{M}' AND relative_path = 'B/C2.MP4'")).unwrap();
        let rec = load_record(&s.db, &Lists::load(&s.cfg).unwrap(), M).unwrap().unwrap();
        assert_eq!(rec.logging.len(), 1);
        assert_eq!(
            (rec.logging[0].rel.as_str(), rec.logging[0].rating.as_str(), rec.logging[0].slow_motion.as_str()),
            ("B/C2.MP4", "4", "no")
        );
        assert!(load_record(&s.db, &Lists::load(&s.cfg).unwrap(), "cce28b9f-0000-4000-8000-0000000000ff")
            .unwrap()
            .is_none());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
