//! The cards stage: the mag record and its `magcard.txt` (with what the client adds) and
//! the ASC MHL, written into the staging folder before the commit.

use super::*;

/// Extra mag card header keys written at ingest (kept by reconcile).
#[derive(Debug, Clone, Default)]
pub struct CardExtras {
    /// `camera_model_hint`
    pub model_hint: Option<String>,
    /// `project_requirements`: a new temp project's requirements, so the server creates
    /// the project with them.
    pub project_requirements: Option<String>,
    /// `project_notes`: a new temp project's notes (same reason).
    pub project_notes: Option<String>,
    /// `requirements_warning`: what did not meet the project's requirements at ingest.
    pub requirements_warning: Option<String>,
    /// `mixed_cameras`: the operator accepted a card with clips of several cameras.
    pub mixed_cameras: Option<String>,
    /// `reingest_of`: the card was already dumped as this mag; ingested again on purpose.
    pub reingest_of: Option<String>,
}

impl CardExtras {
    pub fn new(d: &Details, project: &ProjectChoice, check: &Check) -> CardExtras {
        CardExtras {
            model_hint: d.model_hint.clone(),
            project_requirements: match project {
                ProjectChoice::New { req, .. } => Some(req.on_card()),
                _ => None,
            },
            project_notes: match project {
                ProjectChoice::New { notes, .. } if !notes.is_empty() => Some(notes.clone()),
                _ => None,
            },
            requirements_warning: (!check.ok()).then(|| check.line().replace('|', "/")),
            mixed_cameras: (!d.mixed.is_empty()).then(|| d.mixed.join(", ").replace('|', "/")),
            reingest_of: None,
        }
    }
}

pub fn build_record(
    folder: &str,
    mag_uuid: &str,
    project: &ProjectChoice,
    d: &Details,
    entries: &[FileEntry],
) -> MagRecord {
    let now_iso = time::iso_utc(time::now_secs());
    MagRecord {
        mag_uuid: mag_uuid.into(),
        folder: folder.into(),
        projects: crate::catalog::one_project(project.id(), project.name()),
        project_uuid: project.id().into(),
        project_name: project.name().into(),
        project_status: project.status().as_str().into(),
        project_kind: project.kind().as_str().into(),
        shoot_date: d.shoot_date.clone(),
        camera_profile_id: Some(d.cam.id.clone()),
        file_format: d.file_format.clone(),
        gamma: d.gamma.clone(),
        gamut: d.gamut.clone(),
        source_label: d.source_label.clone(),
        ingested_by: util::identity(),
        came: Default::default(),
        ingested_at: now_iso.clone(),
        updated_at: now_iso,
        notes: d.notes.clone(),
        status: "online".into(),
        mixed_cameras: !d.mixed.is_empty(),
        facts: crate::mag::store::MagFacts { primary_project: project.id().into(), ..d.facts.clone() },
        manifest: entries
            .iter()
            .map(|e| ManifestRow {
                rel: e.rel.clone(),
                size: e.size,
                sha256: e.sha256.clone(),
                mtime: time::iso_utc(e.mtime),
            })
            .collect(),
        logging: Vec::new(),
        note_rows: Vec::new(),
    }
}

/// Write `magcard.txt` and the ASC MHL into `dir`.
pub fn write_cards(
    dir: &Path,
    rec: &MagRecord,
    camera: &CameraProfile,
    extras: &CardExtras,
    entries: &[FileEntry],
    c4s: &[String],
) -> Result<()> {
    let mut card = card_from_record(rec, Some(camera));
    // Extra header keys (kept by reconcile); the database has no columns for them.
    for (k, v) in [
        ("camera_model_hint", &extras.model_hint),
        ("mixed_cameras", &extras.mixed_cameras),
        ("project_requirements", &extras.project_requirements),
        ("project_notes", &extras.project_notes),
        ("requirements_warning", &extras.requirements_warning),
        ("reingest_of", &extras.reingest_of),
    ] {
        if let Some(v) = v {
            card.set(k, v.as_str());
        }
    }
    atomic_write(&dir.join(magcard::FILE_NAME), card.render()?.as_bytes())?;
    let mhl_entries: Vec<mhl::Entry> =
        entries.iter().zip(c4s).map(|(e, c4)| mhl::Entry { rel: &e.rel, size: e.size, mtime: e.mtime, c4 }).collect();
    let now = time::now_secs();
    mhl::write_initial(dir, &rec.folder, &mhl_entries, now, now, &util::hostname())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{details, existing, fps, with_flags, REAL};
    use super::*;
    use crate::testkit;

    #[test]
    fn the_mag_record_carries_the_project_the_details_and_the_manifest_and_reads_back_from_its_card() {
        let s = testkit::server("ingest-record");
        let d = details(&s);
        let p = with_requirements(
            pick_project("Night", &[]).unwrap(),
            &with_flags(Some(fps(25))),
            &fps(25),
            &cardinfo::summarize_stored(&[]),
        )
        .unwrap();
        let (folder, uuid) = new_folder_name(&d.shoot_date).unwrap();
        let entries = vec![FileEntry {
            rel: "PRIVATE/XDROOT/Clip/Clip0001.MXF".into(),
            size: 10,
            mtime: 0,
            sha256: "ab".repeat(32),
            role: Role::Media,
            clip: Some(0),
        }];
        let rec = build_record(&folder, &uuid, &p, &d, &entries);
        assert_eq!(
            (rec.project_uuid.as_str(), rec.project_name.as_str(), rec.project_kind.as_str()),
            (p.id(), "Night", Kind::Temp.as_str())
        );
        assert_eq!(rec.camera_profile_id.as_deref(), Some("sony-pxw-fs5"));
        assert_eq!(
            (rec.file_format.as_str(), rec.gamma.as_str(), rec.gamut.as_str()),
            ("XAVC HD", "S-Log2", "S-Gamut")
        );
        assert_eq!(
            (rec.shoot_date.as_str(), rec.notes.as_str(), rec.source_label.as_str()),
            ("2026-12-01", "B cam", "CARD1")
        );
        assert_eq!(rec.manifest[0].mtime, "1970-01-01T00:00:00Z", "file times are stored as UTC");
        assert_eq!(rec.ingested_at, rec.updated_at);
        let back = crate::catalog::record_from_card(&card_from_record(&rec, Some(&d.cam))).unwrap();
        assert_eq!((back.folder, back.mag_uuid, back.manifest), (rec.folder, rec.mag_uuid, rec.manifest));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn card_extras_keep_a_new_temps_requirements_and_what_did_not_match() {
        let s = testkit::server("ingest-extras");
        let mut d = details(&s);
        d.model_hint = Some("PXW-FS5 (live media)".into());
        d.mixed = vec!["PXW-FS5|A".into(), "ILME-FX6".into()];
        let new = ProjectChoice::New { id: REAL.into(), name: "Night".into(), req: fps(25), notes: "B cam".into() };
        let bad = Check { mismatches: vec!["frame rate 50 (project requires 25 fps)".into()], unchecked: Vec::new() };
        let e = CardExtras::new(&d, &new, &bad);
        assert_eq!(e.project_requirements, Some(fps(25).render()));
        assert_eq!(e.project_notes.as_deref(), Some("B cam"));
        assert_eq!(e.requirements_warning, Some(bad.line()));
        assert_eq!(e.mixed_cameras.as_deref(), Some("PXW-FS5/A, ILME-FX6"), "the field separator is replaced");
        assert_eq!(e.model_hint, d.model_hint);
        assert_eq!(e.reingest_of, None, "set by client ingest only");
        let plain = CardExtras::new(&details(&s), &existing(REAL, Kind::Real), &Check::default());
        assert_eq!(
            (plain.project_requirements, plain.project_notes, plain.requirements_warning, plain.mixed_cameras),
            (None, None, None, None),
            "an existing project and a matching card add nothing"
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
