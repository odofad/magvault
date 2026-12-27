//! The mag cards' part of a restore: each card newer than the database copy is put into it.
//! A mag the copy does not know is adopted; one it knows gets what its card says.

use super::Restored;
use crate::catalog::{self, MagRecord};
use crate::cliplog::{names, Note};
use crate::config::Config;
use crate::db::Db;
use crate::error::{Context, Error, Result};
use crate::ingest::{self, FileEntry};
use crate::mag::store::{self as mags, MagStatus, ProxyStatus};
use crate::magcard::{self, MagCard};
use crate::probe::{self, ProbedFile};
use crate::projects::{store as projects, Kind};
use crate::time;
use crate::zmag::zfs::Pool;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Who the restored links and logging are recorded by.
const BY: &str = "restore";

/// A mag's folder with its card, on the server or on a zmag.
struct Found {
    dir: PathBuf,
    folder: String,
    status: MagStatus,
    card: MagCard,
    /// The card's `updated_at` (seconds since 1970); `None` when it cannot be read.
    written: Option<i64>,
}

/// The last change to a mag that this database knows of (seconds since 1970). A card written
/// after it says more than the database, whatever time the copy has in its name.
pub(super) fn newest_change(db: &Db) -> Result<Option<i64>> {
    let rows = db.query(
        "SELECT MAX(updated_at) FROM mags UNION ALL SELECT MAX(updated_at) FROM clips
           UNION ALL SELECT MAX(edited_at) FROM clip_field_times UNION ALL SELECT MAX(at) FROM notes
           UNION ALL SELECT MAX(added_at) FROM mag_projects UNION ALL SELECT MAX(removed_at) FROM mag_projects",
        &[],
    )?;
    Ok(rows.iter().flatten().filter_map(|v| time::parse_iso(&v.s())).max())
}

/// Read every card on the server and then on the zmags, oldest first, so of two names of a
/// project the later one stays. `since` is up to when the copy knows of changes; not known, every
/// card is newer. How many cards were read.
pub(super) fn read_all(
    cfg: &Config,
    db: &Db,
    zmags: &[Pool],
    since: Option<i64>,
    done: &mut Restored,
) -> Result<usize> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    look_in(&cfg.paths.mags, MagStatus::Online, &mut seen, &mut found, &mut done.problems)?;
    if found.is_empty() && !mags::with_status(db, MagStatus::Online)?.is_empty() {
        done.problems.push(format!(
            "{} is empty: the mags that are on a zmag are cold now. If its disk was only not mounted, mount it and restore again",
            cfg.paths.mags.display()
        ));
    }
    for z in zmags {
        let Some(mount) = &z.mountpoint else { continue };
        let on = crate::zmag::onzmag::folder(mount, None);
        let looked = on.and_then(|dir| look_in(&dir, MagStatus::Cold, &mut seen, &mut found, &mut done.problems));
        if let Err(e) = looked {
            done.problems.push(format!("the mags on {} were not read: {}", z.name, e.msg()));
        }
    }
    found.sort_by_key(|f| f.written);
    for f in &found {
        let id = f.card.get("mag_uuid").unwrap_or("");
        let known = mags::get(db, id)?;
        if known.as_ref().is_some_and(|m| m.status == MagStatus::Online) && f.status == MagStatus::Cold {
            // Cleared from the server after the copy was made.
            mags::set_status(db, id, MagStatus::Cold, &now())?;
        }
        let new = known.is_none();
        if !new && f.written.is_none() {
            done.problems.push(format!(
                "the card of {} does not say when it was written; what the copy says of the mag stays",
                f.folder
            ));
            continue;
        }
        if !new && f.written < since {
            continue;
        }
        match db.transaction(|db| if new { adopt(cfg, db, f) } else { update(db, f) }) {
            Ok(()) if new => done.adopted.push(f.folder.clone()),
            Ok(()) => done.updated.push(f.folder.clone()),
            Err(e) => done.problems.push(format!("{} is not restored: {}", f.folder, e.msg())),
        }
    }
    Ok(found.len())
}

fn now() -> String {
    time::iso_utc(time::now_secs())
}

/// The mag folders of `dir` not seen yet, each with its card; one that cannot be read is said.
fn look_in(
    dir: &Path,
    status: MagStatus,
    seen: &mut BTreeSet<String>,
    found: &mut Vec<Found>,
    problems: &mut Vec<String>,
) -> Result<()> {
    let cannot = || format!("cannot list {}", dir.display());
    for e in std::fs::read_dir(dir).ctx(cannot())? {
        let e = e.ctx(cannot())?;
        let folder = e.file_name().to_string_lossy().into_owned();
        let is_dir = e.file_type().ctx(cannot())?.is_dir();
        if !is_dir || folder.starts_with('.') || seen.contains(&folder) {
            continue;
        }
        match read_card(&e.path()) {
            Ok(card) => {
                let written = card.get("updated_at").and_then(time::parse_iso);
                seen.insert(folder.clone());
                found.push(Found { dir: e.path(), folder, status, card, written });
            }
            Err(e) => problems.push(format!("{folder} has no usable mag card: {}", e.msg())),
        }
    }
    Ok(())
}

fn read_card(dir: &Path) -> Result<MagCard> {
    let path = dir.join(magcard::FILE_NAME);
    let text = std::fs::read_to_string(&path).ctx(format!("cannot read {}", path.display()))?;
    MagCard::parse(&text).map_err(Error::new)
}

/// A mag the database does not know, from its card and folder. Its files are not hashed here
/// (`magvault reconcile --all --verify-hashes` does that); one that is gone is still listed,
/// as reconcile must be able to say so.
fn adopt(cfg: &Config, db: &Db, f: &Found) -> Result<()> {
    let mut rec = catalog::record_from_card(&f.card)?;
    if !catalog::card_names_folder(&rec, &f.folder) {
        crate::bail!("its card is of another folder");
    }
    if let Some(p) = f.card.get("primary_project").filter(|p| f.card.projects.iter().any(|c| c.uuid == *p)) {
        rec.facts.primary_project = p.to_string();
    }
    ensure_projects(db, f)?;
    let (entries, clips) = files(&f.dir, &rec)?;
    let ids = ingest::insert_known(db, &rec, &entries, &clips, &f.dir)?;
    link(db, f, &rec.mag_uuid)?;
    if f.status != MagStatus::Online {
        mags::set_status(db, &rec.mag_uuid, f.status, &rec.updated_at)?;
    }
    logging(db, f, &rec.mag_uuid)?;
    proxies(cfg, db, f, &rec, &ids)
}

/// The files as the card's manifest lists them, and the clips among them, probed where they
/// are there to be.
fn files(dir: &Path, rec: &MagRecord) -> Result<(Vec<FileEntry>, Vec<probe::Clip>)> {
    let mut files: Vec<ProbedFile> = rec
        .manifest
        .iter()
        .map(|m| ProbedFile {
            rel: m.rel.clone(),
            abs: dir.join(&m.rel),
            size: m.size,
            mtime: time::parse_iso(&m.mtime).unwrap_or(0),
            role: probe::Role::Other,
            clip: None,
        })
        .collect();
    let mut clips = probe::classify(&mut files);
    if probe::ffprobe_available() {
        for c in clips.iter_mut().filter(|c| files[c.file].abs.is_file()) {
            c.info = probe::ffprobe(&files[c.file].abs);
        }
    }
    let entry = |(f, m): (ProbedFile, &magcard::ManifestRow)| FileEntry {
        rel: f.rel,
        size: f.size,
        mtime: f.mtime,
        sha256: m.sha256.clone(),
        role: f.role,
        clip: f.clip,
    };
    Ok((files.into_iter().zip(&rec.manifest).map(entry).collect(), clips))
}

/// The card's projects are there under the names it gives. A new one is real, unless the card
/// still has the requirements a temp project's mag carries.
fn ensure_projects(db: &Db, f: &Found) -> Result<()> {
    let at = f.card.get("updated_at").unwrap_or("");
    for (i, p) in f.card.projects.iter().enumerate() {
        match projects::by_id(db, &p.uuid)? {
            Some(known) if known.name == p.name || known.kind == Kind::Unassigned => {}
            Some(_) => projects::rename(db, &p.uuid, &p.name, at)?,
            None => {
                let temp = f.card.get("project_requirements").filter(|_| i == 0);
                let new = projects::NewProject {
                    id: &p.uuid,
                    name: &p.name,
                    kind: if temp.is_some() { Kind::Temp } else { Kind::Real },
                    notes: f.card.get("project_notes").filter(|_| i == 0).unwrap_or(""),
                    requirements: &temp.map(crate::cardinfo::Requirements::parse).unwrap_or_default(),
                    order: projects::next_order(db)?,
                    now: at,
                    approved_by: None,
                };
                projects::create(db, &new)?;
            }
        }
    }
    Ok(())
}

/// The mag is in the card's projects, with the numbers it has there, and in no other.
fn link(db: &Db, f: &Found, mag: &str) -> Result<()> {
    let at = f.card.get("ingested_at").unwrap_or("");
    for p in &f.card.projects {
        mags::restore_link(db, mag, &p.uuid, p.number, at, BY)?;
    }
    for old in mags::projects_of(db, mag)? {
        if !f.card.projects.iter().any(|p| p.uuid == old.project_id) {
            mags::unlink_mag(db, mag, &old.project_id, f.card.get("updated_at").unwrap_or(""), BY)?;
        }
    }
    Ok(())
}

/// A mag the copy knows, with a card written later: what can be changed on a mag is the
/// card's. Its files are fixed at ingest and stay.
fn update(db: &Db, f: &Found) -> Result<()> {
    let rec = catalog::record_from_card(&f.card)?;
    ensure_projects(db, f)?;
    link(db, f, &rec.mag_uuid)?;
    mags::set_operator(db, &rec.mag_uuid, &rec.facts.camera_operator, &rec.updated_at)?;
    logging(db, f, &rec.mag_uuid)
}

/// The clips' logging and the notes, as the card has them. A card from before Logging says
/// nothing of them, and changes nothing.
fn logging(db: &Db, f: &Found, mag: &str) -> Result<()> {
    if f.card.get("format") != Some(magcard::FORMAT) {
        return Ok(());
    }
    let at = f.card.get("updated_at").unwrap_or("");
    let clips = mags::mag_logs(db, mag)?;
    for (c, _) in &clips {
        let by_rates = probe::slowed(c.recorded_fps.as_deref(), c.fps.as_deref());
        let log = match f.card.logging.iter().find(|r| r.rel == c.relative_path) {
            Some(row) => names::read_card_row(row, by_rates).map_err(|e| Error::new(format!("{}: {e}", row.rel)))?,
            None => Default::default(),
        };
        let values: Vec<_> = crate::cliplog::Field::ALL.iter().map(|x| log.value(*x)).collect();
        mags::save_values(db, &c.id, &values, BY, at)?;
    }
    let mut there: Vec<_> = mags::notes_of(db, mag)?.into_iter().map(|n| (n.clip, n.note)).collect();
    for n in &f.card.notes {
        let clip = clips.iter().find(|(c, _)| c.relative_path == n.rel).map(|(c, _)| c.id.clone());
        let note = (clip, Note { at: n.at.clone(), by: n.by.clone(), text: n.text.clone() });
        match there.iter().position(|t| *t == note) {
            Some(i) => drop(there.swap_remove(i)),
            None => mags::add_note(db, mag, note.0.as_deref(), &note.1)?,
        }
    }
    Ok(())
}

/// A proxy file that is there is used; for the others a mag on the server gets a job.
fn proxies(cfg: &Config, db: &Db, f: &Found, rec: &MagRecord, clips: &[String]) -> Result<()> {
    let root = cfg.paths.proxies.join("db").join(&f.folder);
    let mut wanted = Vec::new();
    for c in mags::clips_of(db, &rec.mag_uuid)?.into_iter().filter(|c| clips.contains(&c.id)) {
        let there = crate::library::gate::proxy_ext(&root, &c.relative_path).ctx("cannot read its proxies")?;
        match there {
            Some(_) => mags::set_proxy_status(db, &c.id, ProxyStatus::Ready, &rec.updated_at)?,
            None => wanted.push(c.id),
        }
    }
    if wanted.is_empty() || f.status != MagStatus::Online {
        return Ok(());
    }
    mags::set_proxy_statuses(db, &wanted, ProxyStatus::Pending, &rec.updated_at)?;
    let profile = ingest::proxy_profile_id(cfg)?;
    crate::encoder::queue::create_proxy_job(db, &rec.mag_uuid, &f.folder, &profile, BY, &now(), &wanted).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000a1";

    #[test]
    fn a_mag_with_a_file_gone_is_listed_whole_so_reconcile_can_say_which() {
        let s = testkit::server("restore-file-gone");
        testkit::project(&s.db, P, "Field", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        std::fs::remove_file(dir.join("A/C1.MP4")).unwrap();
        let rec = catalog::record_from_card(&read_card(&dir).unwrap()).unwrap();
        let (entries, clips) = files(&dir, &rec).unwrap();
        let rels: Vec<_> = entries.iter().map(|e| (e.rel.as_str(), e.size, e.clip)).collect();
        assert_eq!(rels, [("A/C1.MP4", 3, Some(0)), ("A/C1.XML", 4, Some(0))]);
        assert_eq!(clips.len(), 1);
    }

    #[test]
    fn hidden_folders_and_files_are_not_mags_and_a_folder_with_no_card_is_said() {
        let s = testkit::server("restore-look");
        let dir = &s.cfg.paths.mags;
        std::fs::create_dir_all(dir.join(".incoming/x")).unwrap();
        std::fs::create_dir_all(dir.join("20261201_no-card")).unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let (mut seen, mut found, mut problems) = (BTreeSet::new(), Vec::new(), Vec::new());
        look_in(dir, MagStatus::Online, &mut seen, &mut found, &mut problems).unwrap();
        assert!(found.is_empty() && seen.is_empty());
        assert!(problems.len() == 1 && problems[0].starts_with("20261201_no-card has no usable"), "{problems:?}");
    }
}
