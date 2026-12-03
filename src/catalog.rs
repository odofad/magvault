//! A mag as the database knows it, and the magcard rendered from it
//! (database is authoritative for metadata: PLAN.md "Conflict handling").

use crate::db::{Db, Value};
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
    Ok(db.query_one("SELECT id FROM mags WHERE id = ?1 OR folder = ?1", &[key.into()])?.map(|r| r[0].s()))
}

pub fn load_record(db: &Db, mag_id: &str) -> Result<Option<MagRecord>> {
    let Some(m) = db.query_one(
        "SELECT m.id, m.folder, m.project_id, m.shoot_date, m.camera_profile_id, m.file_format, m.gamma, m.gamut,
                m.source_label, m.ingested_by, m.ingested_at, m.updated_at, m.notes, m.status
           FROM mags m WHERE m.id = ?1",
        &[mag_id.into()],
    )?
    else {
        return Ok(None);
    };
    let Some(project) = crate::projects::store::by_id(db, &m[2].s())? else {
        return Ok(None);
    };
    let manifest = db
        .query(
            "SELECT relative_path, size, sha256, mtime FROM files WHERE mag_id = ?1 ORDER BY relative_path",
            &[mag_id.into()],
        )?
        .into_iter()
        .map(|r| ManifestRow { rel: r[0].s(), size: r[1].int().unwrap_or(0) as u64, sha256: r[2].s(), mtime: r[3].s() })
        .collect();
    Ok(Some(MagRecord {
        mag_uuid: m[0].s(),
        folder: m[1].s(),
        project_status: project.status().as_str().to_string(),
        project_kind: project.kind.as_str().to_string(),
        project_uuid: project.id,
        project_name: project.name,
        shoot_date: m[3].s(),
        camera_profile_id: m[4].text().map(str::to_string).filter(|s| !s.is_empty()),
        file_format: m[5].s(),
        gamma: m[6].s(),
        gamut: m[7].s(),
        source_label: m[8].s(),
        ingested_by: m[9].s(),
        ingested_at: m[10].s(),
        updated_at: m[11].s(),
        notes: m[12].s(),
        status: m[13].s(),
        manifest,
        logging: load_logging(db, mag_id)?,
    }))
}

/// Logging rows for clips that have any logging field set, ordered by path.
fn load_logging(db: &Db, mag_id: &str) -> Result<Vec<LoggingRow>> {
    let clips = db.query(
        "SELECT id, relative_path, rating, slow_motion, shot_type, description, technical_note
           FROM clips WHERE mag_id = ?1 ORDER BY relative_path",
        &[mag_id.into()],
    )?;
    let mut out = Vec::new();
    for c in clips {
        let id = c[0].s();
        let list = |sql: &str| -> Result<String> {
            let rows = db.query(sql, &[Value::from(id.as_str())])?;
            Ok(rows.into_iter().map(|r| r[0].s()).collect::<Vec<_>>().join("; "))
        };
        let tags = list("SELECT tag FROM clip_tags WHERE clip_id = ?1 ORDER BY tag COLLATE NOCASE")?;
        let ops = list(
            "SELECT name FROM clip_people WHERE clip_id = ?1 AND role = 'camera_operator' ORDER BY name COLLATE NOCASE",
        )?;
        let dirs =
            list("SELECT name FROM clip_people WHERE clip_id = ?1 AND role = 'director_producer' ORDER BY name COLLATE NOCASE")?;
        let row = LoggingRow {
            rel: c[1].s(),
            rating: c[2].s(),
            slow_motion: if c[3].int() == Some(1) { "1".into() } else { "0".into() },
            shot_type: c[4].s(),
            tags,
            camera_operator: ops,
            director_producer: dirs,
            description: c[5].s(),
            technical_note: c[6].s(),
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
