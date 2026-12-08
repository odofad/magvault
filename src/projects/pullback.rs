//! Assignment pull-back on the client (PLAN.md "Assignment pull-back").
//!
//! When the producer merges or approves a temp project, its mags belong to a real project.
//! The server rewrites its own magcards at once; it publishes `mag UUID → project` for
//! clients (gate `assignments`). On every sync the client fetches that mapping (cached in
//! `<config>/assignments.cache`) and rewrites the magcards it holds whose project differs:
//! in local staging and on every mounted field-set drive (master and slave). Only the
//! project keys change; the previous card is backed up next to it (`.magvault/`), the
//! folder name stays, media is not copied again. A set that is not mounted keeps its old
//! cards until it is (`magvault staging`/`cards` still show what the drive says).

use crate::client::Transport;
use crate::config::ClientConfig;
use crate::error::Result;
use crate::ingest::Kind;
use crate::log::Log;
use crate::magcard::{self, MagCard};
use crate::textfile::atomic_write;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const CACHE: &str = "assignments.cache";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub project: String,
    pub name: String,
    pub kind: Kind,
}

/// The version line (rulebook §17) of the server's `assignments.txt` and the client's
/// cache of it (the gate's answer, with its version line first). Readers also accept a
/// file without it (written before Wave 6).
pub const FORMAT: &str = "magvault-assignments/1";

/// `mag_uuid | project_uuid | project_name | kind` lines. A list in another format version
/// reads as empty.
pub fn parse(text: &str) -> BTreeMap<String, Assignment> {
    let Ok(text) = crate::textfile::versioned(text, FORMAT) else { return BTreeMap::new() };
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(" | ").collect();
            let [mag, project, name @ .., kind] = f.as_slice() else { return None };
            let name = name.join(" | ");
            let kind = Kind::parse(kind)?;
            (crate::util::uuid_ok(mag) && crate::util::uuid_ok(project) && !name.is_empty())
                .then(|| (mag.to_string(), Assignment { project: project.to_string(), name, kind }))
        })
        .collect()
}

/// The cache of the gate's answer: its version line first, also when the server sent none
/// (written before Wave 6). An answer in another version is kept as it came.
fn cache_text(answer: &str) -> String {
    match crate::textfile::versioned(answer, FORMAT) {
        Ok(body) => format!("{}{body}", crate::textfile::version_line(FORMAT)),
        Err(_) => answer.to_string(),
    }
}

/// The server's mapping (fetched and cached when online, else the cache).
pub fn fetch(cc: &ClientConfig, t: Option<&Transport>) -> BTreeMap<String, Assignment> {
    let path = cc.dir.join(CACHE);
    if let Some(t) = t {
        if let Ok(text) = t.assignments() {
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&path, cache_text(&text).as_bytes());
            return parse(&text);
        }
    }
    parse(&std::fs::read_to_string(path).unwrap_or_default())
}

/// What one card rewrite changed, for the log.
#[derive(Debug, Clone, PartialEq)]
pub struct Rewritten {
    pub folder: String,
    pub place: String,
    pub project: String,
}

/// Rewrite the project keys of one mag folder's card if the mapping says otherwise.
fn apply_one(dir: &Path, map: &BTreeMap<String, Assignment>) -> Result<Option<String>> {
    let path = dir.join(magcard::FILE_NAME);
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    let Ok(mut card) = MagCard::parse(&text) else { return Ok(None) };
    let Some(a) = card.get("mag_uuid").and_then(|m| map.get(m)) else { return Ok(None) };
    let same = card.get("project_uuid") == Some(a.project.as_str())
        && card.get("project_name") == Some(a.name.as_str())
        && card.get("project_kind").unwrap_or("") == a.kind.as_str();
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
    card.set("project_uuid", a.project.clone());
    card.set("project_name", a.name.clone());
    card.set("project_kind", a.kind.as_str());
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
    for (place, root) in places {
        for (folder, dir) in mag_dirs(&root) {
            match apply_one(&dir, map) {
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
    fn parse_lines() {
        let m = parse(&format!("{MAG} | {REAL} | A | b | real\nbad line\n{MAG}x | {REAL} | X | real\n"));
        assert_eq!(m.len(), 1);
        assert_eq!(m[MAG], Assignment { project: REAL.into(), name: "A | b".into(), kind: Kind::Real });
        // The client's cache: the gate's answer with its version line first, whether or not
        // the server sent one.
        let text = format!("{MAG} | {TEMP} | T | temp\n");
        let with = format!("format: {FORMAT}\n{text}");
        assert_eq!(cache_text(&text), with);
        assert_eq!(cache_text(&with), with);
        assert_eq!(parse(&with), parse(&text));
        assert!(parse(&format!("format: magvault-assignments/2\n{text}")).is_empty());
    }

    #[test]
    fn rewrites_only_project_keys_and_backs_up() {
        let dir = std::env::temp_dir().join(format!("mv-pullback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut card = MagCard::default();
        for (k, v) in [
            ("format", "magcard/1"),
            ("mag_uuid", MAG),
            ("project_uuid", TEMP),
            ("project_name", "Night"),
            ("project_status", "open"),
            ("project_kind", "temp"),
            ("project_requirements", "fps=25"),
            ("notes", "keep me"),
        ] {
            card.set(k, v);
        }
        std::fs::write(dir.join(magcard::FILE_NAME), card.render().unwrap()).unwrap();
        let mut map = BTreeMap::new();
        map.insert(MAG.to_string(), Assignment { project: REAL.into(), name: "ACME".into(), kind: Kind::Real });
        assert_eq!(apply_one(&dir, &map).unwrap().as_deref(), Some("ACME"));
        let after = MagCard::parse(&std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap()).unwrap();
        assert_eq!(
            (after.get("project_uuid"), after.get("project_name"), after.get("project_kind")),
            (Some(REAL), Some("ACME"), Some("real"))
        );
        assert_eq!((after.get("notes"), after.get("project_requirements")), (Some("keep me"), None));
        let backups: Vec<_> = std::fs::read_dir(dir.join(crate::reconcile::BACKUP_DIR)).unwrap().flatten().collect();
        assert_eq!(backups.len(), 1);
        assert!(std::fs::read_to_string(backups[0].path()).unwrap().contains(TEMP));
        assert_eq!(apply_one(&dir, &map).unwrap(), None, "nothing to do the second time");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
