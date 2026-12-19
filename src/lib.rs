//! Magvault: archive and retrieval for camera media mags. The `magvault` binary is a thin
//! entry point (`src/main.rs`) into [`cli::run`]; every module lives in this library so
//! integration tests in `tests/` can reach it (rulebook §2, §7).

pub mod camera_meta;
pub mod cardinfo;
pub mod catalog;
pub mod client;
pub mod cliplog;
pub mod cmd;
pub mod config;
pub mod db;
pub mod discover;
pub mod fieldset;
#[macro_use]
pub mod error;
pub mod about;
pub mod cli;
pub mod encoder;
pub mod events;
pub mod gate;
pub mod hash;
pub mod hash_consts;
pub mod health;
pub mod ingest;
pub mod init;
pub mod interrupt;
pub mod keys;
pub mod layout;
pub mod library;
pub mod log;
pub mod logretention;
pub mod logview;
pub mod mag;
pub mod magcard;
pub mod mhl;
pub mod out;
pub mod probe;
pub mod profile_edit;
pub mod profiles;
pub mod projects;
pub mod published;
pub mod reconcile;
pub mod serve;
pub mod shared;
pub mod sys;
pub mod textfile;
pub mod time;
pub mod tui;
pub mod ui;
pub mod util;
pub mod zmag;

/// Fixtures for the unit tests: scratch folders, a server install made by `magvault init`,
/// and projects and mags written through their stores. Nothing here is a test double; each
/// test sets up its own install and removes nothing it did not create.
#[cfg(test)]
pub mod testkit {
    use crate::cardinfo::Requirements;
    use crate::config::Config;
    use crate::db::Db;
    use crate::ingest::Kind;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    /// A new, empty folder for one test under the system temp folder.
    pub fn scratch(name: &str) -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("magvault-unit-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A server install: `magvault init` with its config in `<root>/config` and every data
    /// root under `<root>/data` (starter camera and encoder profiles, schema).
    pub struct Server {
        pub root: PathBuf,
        pub cfg: Config,
        pub db: Db,
    }

    pub fn server(name: &str) -> Server {
        let root = scratch(name);
        crate::init::run(&root.join("config"), Some(&root.join("data")), false).unwrap();
        let cfg = crate::config::load(&root.join("config")).unwrap();
        let db = Db::open(&cfg.paths.db_file()).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        Server { root, cfg, db }
    }

    /// An open project. `fps` is its required frame rate (none: no requirements).
    pub fn project(db: &Db, id: &str, name: &str, kind: Kind, fps: Option<u32>) {
        let req = Requirements { fps, ..Default::default() };
        let p = crate::projects::store::NewProject {
            id,
            name,
            kind,
            notes: "",
            requirements: &req,
            seq: crate::projects::store::next_seq(db).unwrap(),
            now: "2026-12-01T10:00:00Z",
            approved_by: None,
        };
        crate::projects::store::create(db, &p).unwrap();
    }

    /// The folder name of a mag: `20261201_<id>`.
    pub fn folder(id: &str) -> String {
        format!("20261201_{id}")
    }

    /// A mag of `project` with these files (relative path, content): a database record
    /// whose manifest holds each file's size and SHA-256, and a clip for each `.MP4`. Nothing
    /// is written to disk (see [`mag_on_disk`]).
    pub fn mag(db: &Db, id: &str, project: &str, files: &[(&str, &[u8])]) {
        use crate::mag::store as mags;
        let folder = folder(id);
        let now = "2026-12-01T10:00:00Z";
        let total: u64 = files.iter().map(|f| f.1.len() as u64).sum();
        mags::insert(
            db,
            &mags::NewMag {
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
                now,
                notes: "",
                seq: 1,
            },
        )
        .unwrap();
        for (i, (rel, bytes)) in files.iter().enumerate() {
            let sha = crate::hash::sha256_hex(bytes);
            let clip = rel.ends_with(".MP4").then(|| clip_id(id, i));
            if let Some(c) = &clip {
                mags::insert_clip(
                    db,
                    &mags::NewClip {
                        id: c,
                        mag_id: id,
                        relative_path: rel,
                        original_filename: Path::new(rel).file_name().unwrap().to_str().unwrap(),
                        size: bytes.len() as u64,
                        checksum: &sha,
                        duration_ms: Some(1000),
                        fps: Some("25"),
                        width: Some(1920),
                        height: Some(1080),
                        audio_streams: Some(1),
                        audio_channels: Some("2"),
                        proxy_status: mags::ProxyStatus::None,
                        now,
                        seq: 1,
                    },
                )
                .unwrap();
            }
            let role = if clip.is_some() { crate::probe::Role::Media } else { crate::probe::Role::Other };
            mags::insert_file(
                db,
                &mags::NewFile {
                    mag_id: id,
                    rel,
                    size: bytes.len() as u64,
                    mtime: now,
                    sha256: &sha,
                    role,
                    clip_id: clip.as_deref(),
                },
            )
            .unwrap();
        }
    }

    /// [`mag`], plus its folder in `mags/`: the files and a `magcard.txt` rendered from the
    /// database record. Returns the folder's path.
    /// The id of the clip made from file `i` of mag `id`: a UUID when the mag's is one (the
    /// mag's with a first group of its own; requests about a clip need one).
    pub fn clip_id(id: &str, i: usize) -> String {
        match id.get(8..) {
            Some(rest) if id.len() == 36 => format!("c11b{i:04x}{rest}"),
            _ => format!("{id}-clip{i}"),
        }
    }

    pub fn mag_on_disk(s: &Server, id: &str, project: &str, files: &[(&str, &[u8])]) -> PathBuf {
        mag(&s.db, id, project, files);
        let dir = s.cfg.paths.mags.join(folder(id));
        for (rel, bytes) in files {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, bytes).unwrap();
        }
        let rec = crate::catalog::load_record(&s.db, id).unwrap().unwrap();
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

    #[test]
    fn a_test_install_is_a_loadable_server_config_with_a_schema() {
        let s = server("kit");
        assert!(s.cfg.paths.mags.starts_with(s.root.join("data")));
        assert!(s.cfg.unknown_keys.is_empty(), "{:?}", s.cfg.unknown_keys);
        project(&s.db, "p1", "ACME", Kind::Real, Some(25));
        let dir = mag_on_disk(&s, "m1", "p1", &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        assert!(dir.join(crate::magcard::FILE_NAME).is_file());
        assert_eq!(crate::mag::store::clips_of(&s.db, "m1").unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
