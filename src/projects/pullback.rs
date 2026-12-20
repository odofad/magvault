//! Assignment pull-back on the client (PLAN.md "Assignment pull-back").
//!
//! When the producer merges or approves a temp project, its mags belong to a real project.
//! The server rewrites its own magcards at once; it publishes `mag UUID → project` for
//! clients (gate `assignments`). On every sync the client fetches that mapping (cached in
//! `<config>/assignments.cache`) and rewrites the magcards it holds whose project differs:
//! in local staging and on every mounted field-set drive (master and slave). Only the
//! card's `# projects` change (named with the client's camera profiles, D2); the previous card is backed up next to it (`.magvault/`), the
//! folder name stays, media is not copied again. A set that is not mounted keeps its old
//! cards until it is (`magvault staging`/`cards` still show what the drive says).

use crate::client::Transport;
use crate::config::ClientConfig;
use crate::error::Result;
use crate::log::Log;
use crate::magcard::{self, MagCard};
use crate::profiles::CameraProfile;
use crate::projects::Kind;
use crate::published::{parse_assignments, Assignment, ASSIGNMENTS_FORMAT};
use crate::textfile::atomic_write;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The cache of the gate's answer: its version line first, also when the server sent none
/// (written by an older build). An answer in another version is kept as it came.
fn cache_text(answer: &str) -> String {
    match crate::textfile::versioned(answer, ASSIGNMENTS_FORMAT) {
        Ok(body) => format!("{}{body}", crate::textfile::version_line(ASSIGNMENTS_FORMAT)),
        Err(_) => answer.to_string(),
    }
}

/// The server's mapping (fetched and cached when online, else the cache).
pub fn fetch(cc: &ClientConfig, t: Option<&Transport>) -> BTreeMap<String, Assignment> {
    let path = crate::client::state::ASSIGNMENTS_CACHE.at(cc);
    if let Some(t) = t {
        if let Ok(text) = t.assignments() {
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&path, cache_text(&text).as_bytes());
            return parse_assignments(&text);
        }
    }
    parse_assignments(&std::fs::read_to_string(path).unwrap_or_default())
}

/// What one card rewrite changed, for the log.
#[derive(Debug, Clone, PartialEq)]
pub struct Rewritten {
    pub folder: String,
    pub place: String,
    pub project: String,
}

/// Rewrite the project keys of one mag folder's card if the mapping says otherwise.
fn apply_one(dir: &Path, map: &BTreeMap<String, Assignment>, cams: &[CameraProfile]) -> Result<Option<String>> {
    let path = dir.join(magcard::FILE_NAME);
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    // A newer card is said and left as it is (the version guard, PLAN.md D3); a card that
    // does not parse otherwise is left to reconcile.
    let mut card = match MagCard::parse(&text) {
        Ok(c) => c,
        Err(e) if magcard::newer(&text).is_some() => crate::bail!("{e}"),
        Err(_) => return Ok(None),
    };
    let Some(a) = card.get("mag_uuid").and_then(|m| map.get(m)) else { return Ok(None) };
    let first = card.first_project();
    let same = card.projects.len() == 1 && first.is_some_and(|p| p.uuid == a.project && p.name == a.name);
    if same {
        return Ok(None);
    }
    let bdir = dir.join(crate::reconcile::BACKUP_DIR);
    std::fs::create_dir_all(&bdir)
        .map_err(|e| crate::error::Error::new(format!("cannot create {}: {e}", bdir.display())))?;
    atomic_write(
        &bdir.join(format!("magcard.{}.backup", crate::time::backup_stamp(crate::time::now_secs()))),
        text.as_bytes(),
    )?;
    card.projects = crate::catalog::one_project(&a.project, &a.name);
    crate::catalog::name_card(&mut card, cams);
    if a.kind == Kind::Real {
        card.header.retain(|(k, _)| k != "project_requirements" && k != "project_notes");
    }
    atomic_write(&path, card.render()?.as_bytes())?;
    Ok(Some(format!("{}{}", a.name, a.kind.suffix())))
}

fn mag_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut v: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            (crate::ingest::is_mag_folder(&n) && e.path().is_dir()).then(|| (n, e.path()))
        })
        .collect();
    v.sort();
    v
}

/// Apply the mapping to staging and to every mounted field-set drive.
pub fn apply(
    cc: &ClientConfig,
    map: &BTreeMap<String, Assignment>,
    scan_roots: &[PathBuf],
    log: &Log,
) -> Vec<Rewritten> {
    let mut places: Vec<(String, PathBuf)> = vec![("local staging".into(), cc.staging.clone())];
    for s in crate::fieldset::sets(&crate::fieldset::drives(scan_roots)) {
        for (role, root) in [("master", &s.master), ("slave", &s.slave)] {
            if let Some(r) = root {
                places.push((format!("field set {} {role}", s.label), r.clone()));
            }
        }
    }
    let mut out = Vec::new();
    if map.is_empty() {
        return out;
    }
    let cams = crate::profiles::load_cameras(&cc.cameras).profiles;
    for (place, root) in places {
        for (folder, dir) in mag_dirs(&root) {
            match apply_one(&dir, map, &cams) {
                Ok(Some(project)) => {
                    log.info(
                        "sync",
                        &format!("Mag {folder}: magcard now in project {project} ({place}; previous card backed up)"),
                    );
                    out.push(Rewritten { folder, place: place.clone(), project });
                }
                Ok(None) => {}
                Err(e) => log.warn(
                    "sync",
                    &format!("Mag {folder}: magcard not updated to the server's project ({place}): {}", e.msg()),
                ),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAG: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const TEMP: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const REAL: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    #[test]
    fn the_cache_keeps_the_answer_with_its_version_line_first() {
        // Whether or not the server sent one.
        let text = format!("{MAG} | {TEMP} | T | temp\n");
        let with = format!("format: {ASSIGNMENTS_FORMAT}\n{text}");
        assert_eq!(cache_text(&text), with);
        assert_eq!(cache_text(&with), with);
        let newer = format!("format: magvault-assignments/2\n{text}");
        assert_eq!(cache_text(&newer), newer, "another version is kept as it came");
    }

    #[test]
    fn rewrites_only_the_projects_and_backs_up() {
        let dir = std::env::temp_dir().join(format!("mv-pullback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A card a client wrote before Phase 7 (/1): read, and written back as /2.
        let v1 = format!(
            "format: magvault-magcard/1\nmag_uuid: {MAG}\nproject_uuid: {TEMP}\nproject_name: Night\n\
             project_status: open\nproject_kind: temp\nshoot_date: 2026-12-01\ncamera_profile_id: sony-ilme-fx6\n\
             project_requirements: fps=25\nnotes: keep me\n"
        );
        std::fs::write(dir.join(magcard::FILE_NAME), v1).unwrap();
        let mut map = BTreeMap::new();
        map.insert(MAG.to_string(), Assignment { project: REAL.into(), name: "ACME".into(), kind: Kind::Real });
        let fx6 = crate::profiles::parse_camera(
            Path::new("sony-ilme-fx6.cam"),
            include_str!("../../share/cameras/sony-ilme-fx6.cam"),
        )
        .unwrap();
        assert_eq!(apply_one(&dir, &map, &[fx6]).unwrap().as_deref(), Some("ACME"));
        let text = std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap();
        assert!(text.starts_with("format: magvault-magcard/2\n"), "{text}");
        let after = MagCard::parse(&text).unwrap();
        let p = after.first_project().unwrap();
        assert_eq!(
            (p.uuid.as_str(), p.name.as_str(), p.number, p.display_name.as_str()),
            (REAL, "ACME", None, "2026_12_01_ACME_FX6_MagNew")
        );
        assert_eq!((after.get("notes"), after.get("project_requirements")), (Some("keep me"), None));
        let backups: Vec<_> = std::fs::read_dir(dir.join(crate::reconcile::BACKUP_DIR)).unwrap().flatten().collect();
        assert_eq!(backups.len(), 1);
        assert!(std::fs::read_to_string(backups[0].path()).unwrap().contains(TEMP));
        assert_eq!(apply_one(&dir, &map, &[]).unwrap(), None, "nothing to do the second time");
        // The version guard (PLAN.md D3): a newer card is said and left as it is.
        let newer = format!("format: magvault-magcard/3\nmag_uuid: {MAG}\n\n# projects\n{TEMP} | Night | 1 | x\n");
        std::fs::write(dir.join(magcard::FILE_NAME), &newer).unwrap();
        assert!(apply_one(&dir, &map, &[]).unwrap_err().msg().contains("newer than this build"));
        assert_eq!(std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap(), newer);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
