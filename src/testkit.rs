//! Test fixtures, one kit for the unit tests and the integration tests (`tests/*.rs`, which
//! turn on the `testkit` feature through Cargo.toml's dev-dependency; maintainability audit
//! 2026-12-19, D14): scratch folders under cargo's target folder (never /tmp), a server
//! install made by `magvault init` that is removed when the test ends, and projects and mags
//! written through their stores. Nothing here is a test double. Not in a release build.
// Test fixtures: a failed setup step should stop the test where it happened.
#![allow(clippy::unwrap_used)]

use crate::cardinfo::Requirements;
use crate::cliplog::Lists;
use crate::config::Config;
use crate::db::Db;
use crate::log::Log;
use crate::projects::Kind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The time the fixtures write.
pub const NOW: &str = "2026-12-01T10:00:00Z";

/// A new, empty folder for one test, under `target/tmp`.
pub fn scratch(name: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("tmp");
    let dir = base.join(format!("magvault-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A server install: `magvault init` with its config in `<root>/config`, every data root
/// under `<root>/data` (starter camera and encoder profiles, schema), and the request
/// spools. Removed when it goes out of scope.
pub struct Server {
    pub root: PathBuf,
    pub cfg: Config,
    pub db: Db,
    /// The server log, in the install's log folder.
    pub log: Log,
}

impl Drop for Server {
    fn drop(&mut self) {
        // The test's own folder; a leftover is overwritten by the next run.
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub fn server(name: &str) -> Server {
    let root = scratch(name);
    crate::init::run(&root.join("config"), Some(&root.join("data")), crate::init::Folders::BelowRoot, false).unwrap();
    let cfg = crate::config::load(&root.join("config")).unwrap();
    let db = Db::open(&cfg.paths.db_file()).unwrap();
    crate::db::ensure_schema(&db).unwrap();
    let log = Log::new(&cfg.paths.logs);
    crate::event_folder::make_folders(&cfg, &log).unwrap();
    Server { root, cfg, db, log }
}

/// An open project. `fps` is the frame rate it asks for (none: no requirements).
pub fn project(db: &Db, id: &str, name: &str, kind: Kind, fps: Option<u32>) {
    let req = Requirements { fps, ..Default::default() };
    let p = crate::projects::store::NewProject {
        id,
        name,
        kind,
        notes: "",
        requirements: &req,
        order: crate::projects::store::next_order(db).unwrap(),
        now: NOW,
        approved_by: None,
    };
    crate::projects::store::create(db, &p).unwrap();
}

/// The folder name of a mag: `20261201_<id>`.
pub fn folder(id: &str) -> String {
    format!("20261201_{id}")
}

/// The id of the clip made from file `i` of mag `id`: a UUID when the mag's is one (the
/// mag's with a first group of its own; requests about a clip need one).
pub fn clip_id(id: &str, i: usize) -> String {
    match id.get(8..) {
        Some(rest) if id.len() == 36 => format!("c11b{i:04x}{rest}"),
        _ => format!("{id}-clip{i}"),
    }
}

/// SHA-256 of `bytes`, as the manifest stores it.
pub fn sha256(bytes: &[u8]) -> String {
    let mut h = crate::hash::Sha256::new();
    h.update(bytes);
    crate::hash::hex(&h.finalize())
}

/// A mag of `project` with these files (relative path, content): a database record whose
/// manifest holds each file's size and SHA-256, and a clip for each `.MP4` and each photo
/// in a `DCIM` folder (named by its file name, as ingest names it). Nothing is written to disk (see [`mag_on_disk`]).
pub fn mag(db: &Db, id: &str, project: &str, files: &[(&str, &[u8])]) {
    use crate::mag::store as mags;
    let folder = folder(id);
    let total: u64 = files.iter().map(|f| f.1.len() as u64).sum();
    let m = mags::NewMag {
        id,
        project_id: project,
        folder: &folder,
        shoot_date: "2026-12-01",
        camera_profile_id: Some("sony-pxw-fs5"),
        file_format: "XAVC HD",
        gamma: "S-Log2",
        gamut: "S-Gamut",
        size_bytes: total,
        file_count: files.len() as i64,
        source_label: "CARD1",
        ingested_by: "op@host",
        came: &Default::default(),
        now: NOW,
        notes: "",
        mixed_cameras: false,
        facts: &Default::default(),
    };
    mags::insert(db, &m).unwrap();
    let mut number = 0;
    for (i, (rel, bytes)) in files.iter().enumerate() {
        let sha = sha256(bytes);
        let photo =
            crate::probe::is_photo_path(rel).then(|| mags::Photo { files: "JPEG".into(), ..Default::default() });
        let clip = (rel.ends_with(".MP4") || photo.is_some()).then(|| clip_id(id, i));
        if let Some(c) = &clip {
            number += 1;
            let c = mags::NewClip {
                id: c,
                mag_id: id,
                relative_path: rel,
                number,
                original_filename: &crate::probe::file_name(rel),
                size: bytes.len() as u64,
                checksum: &sha,
                duration_ms: Some(1000),
                fps: Some("25"),
                recorded_fps: None,
                width: Some(1920),
                height: Some(1080),
                audio_streams: Some(1),
                audio_channels: Some("2"),
                proxy_status: mags::ProxyStatus::None,
                photo: photo.as_ref(),
                now: NOW,
            };
            mags::insert_clip(db, &c).unwrap();
        }
        let role = if clip.is_some() { crate::probe::Role::Media } else { crate::probe::Role::Other };
        let f = mags::NewFile {
            mag_id: id,
            rel,
            size: bytes.len() as u64,
            mtime: NOW,
            sha256: &sha,
            role,
            clip_id: clip.as_deref(),
        };
        mags::insert_file(db, &f).unwrap();
    }
}

/// The card's own list of `files` in the mag folder `dir`, as ingest makes it.
pub fn write_list(dir: &Path, files: &[(&str, &[u8])]) {
    let c4: Vec<String> = files.iter().map(|(_, b)| crate::hash::c4_of_bytes(b)).collect();
    let entries: Vec<crate::mhl::Entry> = files
        .iter()
        .zip(&c4)
        .map(|((rel, b), c4)| crate::mhl::Entry { rel, size: b.len() as u64, mtime: 0, c4 })
        .collect();
    crate::mhl::write_initial(dir, "f", &entries, 0, 0, "h").unwrap();
}

/// [`mag`], plus its folder in `mags/`: the files, the card's own list and a `magcard.txt`
/// rendered from the database record. Returns the folder's path.
pub fn mag_on_disk(s: &Server, id: &str, project: &str, files: &[(&str, &[u8])]) -> PathBuf {
    mag(&s.db, id, project, files);
    let dir = s.cfg.paths.mags.join(folder(id));
    for (rel, bytes) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, bytes).unwrap();
        // The date the database has, as rsync keeps the card's.
        let at = crate::time::parse_iso(NOW).unwrap() as u64;
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(at);
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(date).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    write_list(&dir, files);
    let rec = crate::catalog::load_record(&s.db, &crate::cliplog::Lists::load(&s.cfg).unwrap(), id).unwrap().unwrap();
    let card = crate::catalog::card_from_record(&rec, None).render().unwrap();
    std::fs::write(dir.join(crate::magcard::FILE_NAME), card).unwrap();
    dir
}

/// A starter camera profile of the install (`magvault init` ships them).
pub fn camera(s: &Server, id: &str) -> crate::profiles::CameraProfile {
    crate::profiles::load_cameras(&s.cfg.paths.cameras).profiles.into_iter().find(|c| c.id == id).unwrap()
}

/// Everything in the daily log files of `dir` (empty when there are none).
pub fn log_text(dir: &Path) -> String {
    let Ok(rd) = std::fs::read_dir(dir) else { return String::new() };
    let mut files: Vec<PathBuf> =
        rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "log")).collect();
    files.sort();
    files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect()
}

/// Two people of [`lists`].
pub const JOHN: &str = "cce28b9f-0000-4000-8000-0000000000e1";
pub const ANA: &str = "cce28b9f-0000-4000-8000-0000000000e2";

/// The lists: John Smith and Ana on the people list, two locations, the shipped animals.
pub fn lists() -> Lists {
    use crate::lists::{self, species, Location, Person};
    let person =
        |id: &str, name: &str| Person { id: id.into(), name: name.into(), added_at: "t".into(), added_by: "op".into() };
    let place = |name: &str, state| Location { name: name.into(), state, added_at: "t".into(), added_by: "op".into() };
    Lists {
        people: vec![person(ANA, "Ana"), person(JOHN, "John Smith")],
        locations: vec![place("Mana-Pools", lists::State::InUse), place("Old-Camp", lists::State::Retired)],
        species: species::catalogue().unwrap(),
    }
}

/// The id of a shipped animal, by its name.
pub fn animal(l: &Lists, name: &str) -> String {
    crate::lists::species::find(&l.species, name).unwrap().id.to_string()
}

thread_local! {
    static UNREADABLE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// From now on this thread cannot read the files under `path` (a bad sector; root reads
/// past any mode, so a mode cannot stand in for it). `None`: all can be read again.
pub fn unreadable(path: Option<&Path>) {
    UNREADABLE.with(|u| *u.borrow_mut() = path.map(Path::to_path_buf));
}

/// The error a drive gives for a file named to [`unreadable`].
///
/// # Errors
/// `EIO` for such a file.
pub fn read_fault(path: &Path) -> std::io::Result<()> {
    const EIO: i32 = 5;
    let bad = UNREADABLE.with(|u| u.borrow().as_ref().is_some_and(|b| path.starts_with(b)));
    if bad {
        Err(std::io::Error::from_raw_os_error(EIO))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_install_is_a_loadable_server_config_with_a_schema_removed_at_the_end() {
        let s = server("kit");
        let root = s.root.clone();
        assert!(s.cfg.paths.mags.starts_with(s.root.join("data")));
        assert!(s.cfg.unknown_keys.is_empty(), "{:?}", s.cfg.unknown_keys);
        project(&s.db, "p1", "ACME", Kind::Real, Some(25));
        let dir = mag_on_disk(&s, "m1", "p1", &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        assert!(dir.join(crate::magcard::FILE_NAME).is_file());
        assert_eq!(crate::mag::store::clips_of(&s.db, "m1").unwrap().len(), 1);
        let named = s.db.query("SELECT original_filename FROM clips WHERE mag_id = 'm1'", &[]).unwrap();
        assert_eq!(named[0][0], crate::db::Value::Text("C1.MP4".into()), "the file name, as ingest stores it");
        drop(s);
        assert!(!root.exists(), "removed when the test ends");
    }
}
