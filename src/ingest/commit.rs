//! The commit stage: one database transaction (a new project, the mag, its clips and files,
//! the 320p job) in which the staging folder is renamed into `mags/`; and which 320p
//! profile the job names.

use super::*;

/// One database transaction for a new mag: project (if new: a temp project), mag, clips,
/// files, and a queued 320p job for a mag with clips, whatever its project (PLAN.md D5: a
/// proxy belongs to the mag). `staging` is renamed to `final_dir` inside the transaction; the transaction is
/// committed only after the rename succeeded, and the rename is undone if the commit fails.
#[allow(clippy::too_many_arguments)]
pub fn commit_db(
    db: &Db,
    rec: &MagRecord,
    entries: &[FileEntry],
    clips: &[Clip],
    proxy_profile: &str,
    project: &ProjectChoice,
    staging: &Path,
    final_dir: &Path,
) -> Result<bool> {
    // The folder is published (renamed into mags/) as the transaction's last step; if the
    // COMMIT then fails, Db::transaction rolls back and the folder is taken back out.
    let published = std::cell::Cell::new(false);
    let res = db.transaction(|db| -> Result<bool> {
        let now_iso = rec.ingested_at.as_str();
        if let ProjectChoice::New { .. } = project {
            insert_temp_project(db, rec, project)?;
        }
        crate::mag::store::insert(db, &mag_row(rec, entries))?;
        number_card(db, rec, staging)?;
        take_rate(db, rec, clips)?;
        let queue_proxy = !clips.is_empty();
        let clip_ids = insert_clips_and_files(db, rec, entries, clips, staging, queue_proxy)?;
        if queue_proxy {
            crate::encoder::queue::create_proxy_job(
                db,
                &rec.mag_uuid,
                &rec.folder,
                proxy_profile,
                &rec.by(),
                now_iso,
                &clip_ids,
            )?;
        }
        // The event for outside scripts commits with the mag, or not at all (PLAN.md D29).
        crate::events::record(
            db,
            crate::events::Event::MagCommitted,
            &committed_fields(rec, entries, clips, final_dir),
        )?;
        // Close the folder to every account but serve's (D36), publish it, then commit. If the
        // commit fails, take the folder back out.
        super::seal::close(staging)?;
        crate::log::dbg(
            "ingest",
            &format!("rename {} → {}", esc(&staging.display().to_string()), esc(&final_dir.display().to_string())),
        );
        std::fs::rename(staging, final_dir).ctx(format!(
            "cannot move {} into {}",
            staging.display(),
            final_dir.display()
        ))?;
        published.set(true);
        Ok(queue_proxy)
    });
    match res {
        Ok(q) => {
            if let Some(parent) = final_dir.parent() {
                sync_dir(parent);
            }
            Ok(q)
        }
        Err(e) => {
            if published.get() {
                // Best effort: the COMMIT failed after the rename; the error below is what
                // the caller reports, and a folder left in mags/ is found by reconcile.
                let _ = std::fs::rename(final_dir, staging);
            }
            Err(e)
        }
    }
}

/// The `mag-committed` event's fields (docs/formats.md "Event files").
fn committed_fields(
    rec: &MagRecord,
    entries: &[FileEntry],
    clips: &[Clip],
    final_dir: &Path,
) -> Vec<(&'static str, String)> {
    let photos = clips.iter().filter(|c| c.photo.is_some()).count();
    let mut fields = vec![
        ("mag", rec.folder.clone()),
        ("mag_id", rec.mag_uuid.clone()),
        ("mag_path", final_dir.display().to_string()),
        ("project", rec.project_name.clone()),
        ("project_id", rec.project_uuid.clone()),
        ("project_kind", rec.project_kind.clone()),
        ("camera", rec.camera_profile_id.clone().unwrap_or_default()),
        ("clips", (clips.len() - photos).to_string()),
        ("photos", photos.to_string()),
        ("files", entries.len().to_string()),
        ("bytes", entries.iter().map(|e| e.size).sum::<u64>().to_string()),
        ("by", rec.ingested_by.clone()),
    ];
    if rec.came.is_known() {
        fields.extend([("taken_in_by", rec.came.person.clone()), ("taken_in_on", rec.came.computer.clone())]);
    }
    fields
}

/// Put who took the mag in, and its number in each of its projects, on the staged card (PLAN.md D2: `MagNew`
/// until serve has committed it), so the card that appears in `mags/` has it. In the
/// transaction: if the card cannot be written, nothing is committed.
fn number_card(db: &Db, rec: &MagRecord, staging: &Path) -> Result<()> {
    let path = staging.join(crate::magcard::FILE_NAME);
    let text = std::fs::read_to_string(&path).ctx(format!("cannot read {}", path.display()))?;
    let mut card =
        crate::magcard::MagCard::parse(&text).map_err(|e| crate::error::Error::new(format!("magcard.txt: {e}")))?;
    crate::catalog::name_who(&mut card, &rec.came);
    for p in &mut card.projects {
        if let Some(n) = crate::mag::store::mag_number(db, &rec.mag_uuid, &p.uuid)? {
            p.number = Some(n);
            p.display_name = crate::mag::names::numbered(&p.display_name, n);
        }
    }
    crate::textfile::atomic_write(&path, card.render()?.as_bytes())
}

/// A project with no frame rate yet takes the one of this mag, the first with video in it
/// (Forgejo issue 81); its log says so.
fn take_rate(db: &Db, rec: &MagRecord, clips: &[Clip]) -> Result<()> {
    let rates: Vec<_> = clips.iter().filter(|c| c.photo.is_none()).map(|c| (c.info.fps.clone(), None, None)).collect();
    let card = cardinfo::summarize_stored(&rates);
    crate::projects::take_rate(db, &rec.project_uuid, &card, (&rec.mag_uuid, &rec.folder), &rec.ingested_at)
}

/// A new temp project, created with its first mag (and the line in its log).
fn insert_temp_project(db: &Db, rec: &MagRecord, project: &ProjectChoice) -> Result<()> {
    let ProjectChoice::New { id, name, req, notes } = project else { return Ok(()) };
    use crate::projects::store;
    let now_iso = rec.ingested_at.as_str();
    let p = store::NewProject {
        id,
        name,
        kind: Kind::Temp,
        notes,
        requirements: req,
        // The same order as the Project manager's projects (PLAN.md D46).
        order: store::next_order(db)?,
        now: now_iso,
        approved_by: None,
    };
    store::create(db, &p)?;
    let msg = format!("Made in the field, with mag {} (by {})", rec.folder, rec.by());
    store::add_log(db, id, Some(&rec.mag_uuid), Level::Info, &msg, now_iso)
}

/// The rows of a mag that is in its place already (a restore): the mag, its clips and its
/// files, with no project linked and no job queued. The clips' new ids, in order.
pub fn insert_known(
    db: &Db,
    rec: &MagRecord,
    entries: &[FileEntry],
    clips: &[Clip],
    dir: &Path,
) -> Result<Vec<String>> {
    crate::mag::store::insert_row(db, &mag_row(rec, entries))?;
    insert_clips_and_files(db, rec, entries, clips, dir, false)
}

/// The mag's row.
fn mag_row<'a>(rec: &'a MagRecord, entries: &[FileEntry]) -> crate::mag::store::NewMag<'a> {
    crate::mag::store::NewMag {
        id: &rec.mag_uuid,
        project_id: &rec.project_uuid,
        folder: &rec.folder,
        shoot_date: &rec.shoot_date,
        camera_profile_id: rec.camera_profile_id.as_deref(),
        file_format: &rec.file_format,
        gamma: &rec.gamma,
        gamut: &rec.gamut,
        size_bytes: entries.iter().map(|e| e.size).sum(),
        file_count: entries.len() as i64,
        source_label: &rec.source_label,
        ingested_by: &rec.ingested_by,
        came: &rec.came,
        now: rec.ingested_at.as_str(),
        notes: &rec.notes,
        mixed_cameras: rec.mixed_cameras,
        facts: &rec.facts,
    }
}

/// The clips (a proxy pending when the 320p job is queued) and every file with its clip.
/// The clips' new ids, in order.
fn insert_clips_and_files(
    db: &Db,
    rec: &MagRecord,
    entries: &[FileEntry],
    clips: &[Clip],
    staging: &Path,
    queue_proxy: bool,
) -> Result<Vec<String>> {
    use crate::mag::store as mags;
    let now_iso = rec.ingested_at.as_str();
    let mut clip_ids = Vec::with_capacity(clips.len());
    // The clips in the manifest's order get the numbers 1, 2, 3 … for good (D9).
    let mut in_manifest: Vec<usize> = clips.iter().map(|c| c.file).collect();
    in_manifest.sort_unstable();
    let number = |c: &Clip| in_manifest.partition_point(|&file| file < c.file) as i64 + 1;
    for (i, c) in clips.iter().enumerate() {
        let f = &entries[c.file];
        let recorded = entries
            .iter()
            .filter(|e| e.clip == Some(i) && crate::probe::recorded::is_sidecar(&e.rel))
            .find_map(|e| crate::probe::recorded::of_sidecar(&staging.join(&e.rel)));
        let item = Item {
            mag: &rec.mag_uuid,
            rel: &f.rel,
            size: f.size,
            sha256: &f.sha256,
            clip: c,
            number: number(c),
            burst: c.photo.as_ref().and_then(|p| p.burst).map(|first| number(&clips[first])),
            recorded,
            proxy: if queue_proxy { mags::ProxyStatus::Pending } else { mags::ProxyStatus::None },
            now: now_iso,
        };
        let id = item.insert(db)?;
        clip_ids.push(id);
    }
    insert_files(db, rec, entries, &clip_ids)?;
    Ok(clip_ids)
}

/// A clip or a photo for the database, with what its file says.
pub(super) struct Item<'a> {
    pub mag: &'a str,
    pub rel: &'a str,
    pub size: u64,
    pub sha256: &'a str,
    pub clip: &'a Clip,
    pub number: i64,
    /// The number of its burst's first photo.
    pub burst: Option<i64>,
    pub recorded: Option<String>,
    pub proxy: crate::mag::store::ProxyStatus,
    pub now: &'a str,
}

impl Item<'_> {
    /// Its new id.
    pub(super) fn insert(&self, db: &Db) -> Result<String> {
        let id = util::uuid_v4()?;
        let info = &self.clip.info;
        let photo = self.clip.photo.as_ref().map(|p| crate::mag::store::Photo {
            files: p.files.clone(),
            taken_at: p.taken_at.clone().unwrap_or_default(),
            burst: self.burst,
            settings: p.settings.clone(),
        });
        let row = crate::mag::store::NewClip {
            id: &id,
            mag_id: self.mag,
            relative_path: self.rel,
            number: self.number,
            original_filename: &crate::probe::file_name(self.rel),
            size: self.size,
            checksum: self.sha256,
            duration_ms: info.duration_ms,
            fps: info.fps.as_deref(),
            recorded_fps: self.recorded.as_deref(),
            width: info.width,
            height: info.height,
            audio_streams: info.audio_streams,
            audio_channels: info.audio_channels.as_deref(),
            proxy_status: self.proxy,
            photo: photo.as_ref(),
            now: self.now,
        };
        crate::mag::store::insert_clip(db, &row)?;
        Ok(id)
    }
}

/// Every file, with its clip's id.
fn insert_files(db: &Db, rec: &MagRecord, entries: &[FileEntry], clip_ids: &[String]) -> Result<()> {
    use crate::mag::store as mags;
    for f in entries {
        mags::insert_file(
            db,
            &mags::NewFile {
                mag_id: &rec.mag_uuid,
                rel: &f.rel,
                size: f.size,
                mtime: &time::iso_utc(f.mtime),
                sha256: &f.sha256,
                role: f.role,
                clip_id: f.clip.map(|i| clip_ids[i].as_str()),
            },
        )?;
    }
    Ok(())
}

pub(super) fn resolve_320p_profile<'a>(cfg: &Config, encs: &'a [EncoderProfile]) -> Result<&'a EncoderProfile> {
    if let Some(id) = cfg.settings.default_profile_320p.as_deref() {
        return encs.iter().find(|e| e.id == id && e.library()).ok_or_else(|| {
            Error::new(format!(
                "default_profile_320p {id:?} (magvault.conf) is not a valid type: 320p profile in {}",
                cfg.paths.encoders.display()
            ))
        });
    }
    let list: Vec<&EncoderProfile> = encs.iter().filter(|e| e.library()).collect();
    match list.as_slice() {
        [one] => Ok(one),
        [] => Err(Error::new(format!(
            "no valid encoder profile with `type: 320p` in {}; the 320p proxy job cannot be queued",
            cfg.paths.encoders.display()
        ))),
        many => Err(Error::new(format!(
            "several 320p encoder profiles ({}); set default_profile_320p in magvault.conf",
            many.iter().map(|e| e.id.as_str()).collect::<Vec<_>>().join(", ")
        ))),
    }
}

pub fn proxy_profile_id(cfg: &Config) -> Result<String> {
    let encs = profiles::load_encoders(&cfg.paths.encoders);
    Ok(resolve_320p_profile(cfg, &encs.profiles)?.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn the_320p_profile_is_the_configured_one_or_else_the_only_one() {
        let mut s = testkit::server("ingest-320p");
        let encs = profiles::load_encoders(&s.cfg.paths.encoders).profiles;
        assert_eq!(resolve_320p_profile(&s.cfg, &encs).unwrap().id, "default-320p", "init's default_profile_320p");
        for wrong in ["default-hq", "no-such-profile"] {
            s.cfg.settings.default_profile_320p = Some(wrong.into());
            assert!(resolve_320p_profile(&s.cfg, &encs).is_err(), "{wrong}");
        }
        s.cfg.settings.default_profile_320p = None;
        assert!(resolve_320p_profile(&s.cfg, &encs).is_err(), "unset with two 320p profiles (CPU and GPU)");
        let cpu: Vec<EncoderProfile> = encs.iter().filter(|e| e.id == "default-320p").cloned().collect();
        assert_eq!(resolve_320p_profile(&s.cfg, &cpu).unwrap().id, "default-320p", "unset with one");
        assert!(resolve_320p_profile(&s.cfg, &[]).is_err(), "none");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
