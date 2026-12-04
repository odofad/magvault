//! A mag as the database knows it, and the magcard rendered from it
//! (database is authoritative for metadata: PLAN.md "Conflict handling").

use crate::db::Db;
use crate::error::Result;
use crate::magcard::{LoggingRow, MagCard, ManifestRow, FORMAT};

#[derive(Debug, Clone)]
pub struct MagRecord {
    pub mag_uuid: String,
    pub folder: String,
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
    pub ingested_by: String,
    pub ingested_at: String,
    pub updated_at: String,
    pub notes: String,
    pub status: String,
    pub manifest: Vec<ManifestRow>,
    pub logging: Vec<LoggingRow>,
}

/// Header values that must match between card and database. `camera_model` is derived
/// from the profile file (not stored in the database) and `updated_at` is the card's own
/// write time, so neither counts as a metadata conflict.
pub const COMPARED_KEYS: &[&str] = &[
    "format",
    "mag_uuid",
    "mag_folder",
    "project_uuid",
    "project_name",
    "project_status",
    "shoot_date",
    "camera_profile_id",
    "file_format",
    "gamma",
    "gamut",
    "source_label",
    "ingested_by",
    "ingested_at",
    "notes",
];

pub fn card_from_record(r: &MagRecord, camera_model: Option<&str>) -> MagCard {
    let mut c = MagCard::default();
    c.set("format", FORMAT);
    c.set("mag_uuid", &r.mag_uuid);
    c.set("mag_folder", &r.folder);
    c.set("project_uuid", &r.project_uuid);
    c.set("project_name", &r.project_name);
    c.set("project_status", &r.project_status);
    if !r.project_kind.is_empty() {
        c.set("project_kind", &r.project_kind);
    }
    c.set("shoot_date", &r.shoot_date);
    c.set("camera_profile_id", r.camera_profile_id.clone().unwrap_or_default());
    c.set("camera_model", camera_model.unwrap_or(""));
    c.set("file_format", &r.file_format);
    c.set("gamma", &r.gamma);
    c.set("gamut", &r.gamut);
    c.set("source_label", &r.source_label);
    c.set("ingested_by", &r.ingested_by);
    c.set("ingested_at", &r.ingested_at);
    c.set("updated_at", &r.updated_at);
    c.set("notes", &r.notes);
    c.manifest = r.manifest.clone();
    c.logging = r.logging.clone();
    c
}

/// Find a mag by full UUID or folder name.
pub fn find_mag_id(db: &Db, key: &str) -> Result<Option<String>> {
    let key = key.trim_end_matches('/');
    let key = key.rsplit('/').next().unwrap_or(key);
    Ok(crate::mag::store::by_id_or_folder(db, key)?.map(|m| m.id))
}

pub fn load_record(db: &Db, mag_id: &str) -> Result<Option<MagRecord>> {
    let Some(m) = crate::mag::store::get(db, mag_id)? else {
        return Ok(None);
    };
    let Some(project) = crate::projects::store::by_id(db, &m.project_id)? else {
        return Ok(None);
    };
    let manifest = crate::mag::store::files_of(db, mag_id)?
        .into_iter()
        .map(|f| ManifestRow { rel: f.rel, size: f.size, sha256: f.sha256, mtime: f.mtime })
        .collect();
    Ok(Some(MagRecord {
        project_status: project.status().as_str().to_string(),
        project_kind: project.kind.as_str().to_string(),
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
        ingested_at: m.ingested_at,
        updated_at: m.updated_at,
        notes: m.notes,
        status: m.status.as_str().to_string(),
        manifest,
        logging: load_logging(db, mag_id)?,
    }))
}

/// Logging rows for clips that have any logging field set, ordered by path.
fn load_logging(db: &Db, mag_id: &str) -> Result<Vec<LoggingRow>> {
    let clips = crate::mag::store::clips_of(db, mag_id)?;
    let mut out = Vec::new();
    for c in clips {
        use crate::mag::store::{people_of, tags_of, PersonRole};
        let tags = tags_of(db, &c.id)?.join("; ");
        let ops = people_of(db, &c.id, PersonRole::CameraOperator)?.join("; ");
        let dirs = people_of(db, &c.id, PersonRole::DirectorProducer)?.join("; ");
        let row = LoggingRow {
            rel: c.relative_path,
            rating: c.rating.map(|r| r.to_string()).unwrap_or_default(),
            slow_motion: if c.slow_motion { "1".into() } else { "0".into() },
            shot_type: c.shot_type,
            tags,
            camera_operator: ops,
            director_producer: dirs,
            description: c.description,
            technical_note: c.technical_note,
        };
        let logged = !row.rating.is_empty()
            || row.slow_motion == "1"
            || !row.shot_type.is_empty()
            || !row.tags.is_empty()
            || !row.camera_operator.is_empty()
            || !row.director_producer.is_empty()
            || !row.description.is_empty()
            || !row.technical_note.is_empty();
        if logged {
            out.push(row);
        }
    }
    Ok(out)
}

/// A mag record from a `magcard.txt` written by a client (server commit of an upload).
/// Every header value is checked; the manifest is taken as written (it is verified against
/// the files before anything is committed).
pub fn record_from_card(card: &MagCard) -> Result<MagRecord> {
    let get = |k: &str| card.get(k).unwrap_or("").to_string();
    if get("format") != FORMAT {
        crate::bail!("magcard format must be {FORMAT}");
    }
    for (k, v) in &card.header {
        crate::textfile::check_card_field(&format!("magcard {k}"), v)?;
    }
    let rec = MagRecord {
        mag_uuid: get("mag_uuid"),
        folder: get("mag_folder"),
        project_uuid: get("project_uuid"),
        project_name: get("project_name"),
        project_status: get("project_status"),
        project_kind: get("project_kind"),
        shoot_date: get("shoot_date"),
        camera_profile_id: card.get("camera_profile_id").filter(|s| !s.is_empty()).map(str::to_string),
        file_format: get("file_format"),
        gamma: get("gamma"),
        gamut: get("gamut"),
        source_label: get("source_label"),
        ingested_by: get("ingested_by"),
        ingested_at: get("ingested_at"),
        updated_at: get("updated_at"),
        notes: get("notes"),
        status: "online".into(),
        manifest: card.manifest.clone(),
        logging: Vec::new(),
    };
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
    for m in &rec.manifest {
        safe_rel(&m.rel)?;
        if crate::time::parse_iso(&m.mtime).is_none()
            || m.sha256.len() != 64
            || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            crate::bail!("magcard manifest line for {} is malformed", crate::util::esc(&m.rel));
        }
    }
    Ok(rec)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000c1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000c2";

    /// A client's card: the record of a mag in a temp project, rendered.
    fn client_card() -> MagCard {
        let s = testkit::server("catalog-card");
        testkit::project(&s.db, P, "Night", Kind::Temp, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        let rec = load_record(&s.db, M).unwrap().unwrap();
        let _ = std::fs::remove_dir_all(&s.root);
        MagCard::parse(&card_from_record(&rec, Some("Sony PXW-FS5")).render().unwrap()).unwrap()
    }

    #[test]
    fn a_record_rendered_as_a_card_reads_back_as_the_same_record() {
        let card = client_card();
        let rec = record_from_card(&card).unwrap();
        assert_eq!(
            (rec.mag_uuid.as_str(), rec.project_uuid.as_str(), rec.project_kind.as_str()),
            (M, P, Kind::Temp.as_str())
        );
        assert_eq!(rec.folder, testkit::folder(M));
        assert_eq!(rec.manifest, card.manifest);
        assert_eq!(rec.status, MagStatus::Online.as_str(), "an upload is online once committed");
        let again = card_from_record(&rec, card.get("camera_model"));
        for k in COMPARED_KEYS {
            assert_eq!(again.get(k), card.get(k), "{k}");
        }
    }

    #[test]
    fn a_client_card_with_a_bad_value_is_refused_before_anything_is_committed() {
        type Change = fn(&mut MagCard);
        let bad: [(&str, Change); 11] = [
            ("format", |c| c.set("format", "magvault-mag/0")),
            ("mag uuid", |c| c.set("mag_uuid", "not-a-uuid")),
            ("project uuid", |c| c.set("project_uuid", "../x")),
            ("project name", |c| c.set("project_name", "  ")),
            ("shoot date", |c| c.set("shoot_date", "2026-13-01")),
            ("ingested at", |c| c.set("ingested_at", "yesterday")),
            ("field separator", |c| c.header.push(("camera_model_hint".into(), "a | b".into()))),
            ("empty manifest", |c| c.manifest.clear()),
            ("unsafe path", |c| c.manifest[0].rel = "../etc/passwd".into()),
            ("short hash", |c| c.manifest[0].sha256 = "abc".into()),
            ("bad time", |c| c.manifest[0].mtime = "2026-12-01".into()),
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
        let rec = load_record(&s.db, M).unwrap().unwrap();
        assert_eq!((rec.project_name.as_str(), rec.project_kind.as_str()), ("Night", Kind::Real.as_str()));
        assert_eq!(rec.project_status, crate::projects::store::ProjectStatus::Open.as_str());
        assert_eq!(rec.manifest.iter().map(|m| m.rel.as_str()).collect::<Vec<_>>(), ["A/C1.MP4", "B/C2.MP4"]);
        assert!(rec.logging.is_empty(), "no clip is logged yet");
        // Logging is written by a later phase; this row is what it will write.
        s.db.exec(&format!("UPDATE clips SET rating = 4 WHERE mag_id = '{M}' AND relative_path = 'B/C2.MP4'")).unwrap();
        let rec = load_record(&s.db, M).unwrap().unwrap();
        assert_eq!(rec.logging.len(), 1);
        assert_eq!(
            (rec.logging[0].rel.as_str(), rec.logging[0].rating.as_str(), rec.logging[0].slow_motion.as_str()),
            ("B/C2.MP4", "4", "0")
        );
        assert!(load_record(&s.db, "cce28b9f-0000-4000-8000-0000000000ff").unwrap().is_none());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
