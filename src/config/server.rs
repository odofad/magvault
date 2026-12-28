//! A server config directory: `path.conf` (the data roots) and the server's `magvault.conf`
//! settings, and the checks on the roots (created at init, incoming on the mags filesystem).

use super::{resolve, unknown_keys, Settings, SERVER_SETTINGS_KEYS};
use crate::error::{Context, Result};
use crate::textfile;
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const REQUIRED_ROOTS: &[&str] = &["mags", "proxies", "bins", "db", "logs", "cameras", "encoders", "custom_encode"];

/// The event folder's key: a root that may be missing (an install from before it).
pub const EVENT_FOLDER: &str = "event_folder";

/// Every key the server's `path.conf` may hold (E3: any other key is reported).
pub const SERVER_PATH_KEYS: &[&str] = &[
    "format",
    "mode",
    "mags",
    "incoming",
    "event_folder",
    // Before `event_folder:` (PLAN D42): where the event files go without one.
    "events",
    "proxies",
    "bins",
    "db",
    "logs",
    "cameras",
    "encoders",
    "custom_encode",
    // Dropped on 18 December 2026 (machine health is Vitalstatistix's): files written
    // before still have these lines, which are read and ignored without a warning.
    "telemetry_live",
    "telemetry_disk",
];

#[derive(Debug, Clone)]
pub struct Paths {
    pub mags: PathBuf,
    /// Ingest copies land here first and are renamed into `mags/` once verified.
    /// Default `<mags>/.incoming` (PLAN.md "Incoming staging"): on the same filesystem as
    /// `mags` so the rename is atomic. Never /tmp.
    pub incoming: PathBuf,
    pub proxies: PathBuf,
    pub bins: PathBuf,
    pub db_dir: PathBuf,
    pub logs: PathBuf,
    pub cameras: PathBuf,
    pub encoders: PathBuf,
    pub custom_encode: PathBuf,
    /// The one folder for messages to and from Magvault (PLAN.md D42, MagStudio's
    /// layout). `None` (no `event_folder:` key): requests and answers stay in the hidden
    /// folders under `incoming`.
    pub event_folder: Option<PathBuf>,
    /// Event files for outside scripts (PLAN.md D29): `<event_folder>/events`, else the
    /// `events:` key. `None` (neither): no events.
    pub events: Option<PathBuf>,
    /// The `events:` key where the event folder has taken its place, to say so once.
    pub events_before: Option<PathBuf>,
}

impl Paths {
    pub fn db_file(&self) -> PathBuf {
        self.db_dir.join("magvault.sqlite")
    }

    /// Roots that hold data and must never contain an ingest source.
    pub fn data_roots(&self) -> Vec<&Path> {
        vec![&self.mags, &self.incoming, &self.proxies, &self.bins, &self.db_dir, &self.logs, &self.custom_encode]
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    /// The config directory (`path.conf`, `magvault.conf`).
    pub dir: PathBuf,
    pub paths: Paths,
    /// `magvault.conf`.
    pub settings: Settings,
    /// Unknown keys in `path.conf` and `magvault.conf`, one warning each (logged at start).
    pub unknown_keys: Vec<String>,
}

impl Config {
    /// Take the settings as `magvault.conf` has them now, so that nobody has to start serve
    /// again after a change. True: they changed. The data roots, the tools' paths and `debug`
    /// are those of the start.
    ///
    /// # Errors
    /// The file cannot be read, or a value is bad: the settings of before stay.
    pub fn look_again(&mut self) -> Result<bool> {
        let now = super::settings::read_settings(&self.dir)?;
        let changed = now != self.settings;
        self.settings = now;
        Ok(changed)
    }
}

pub fn load(dir: &Path) -> Result<Config> {
    let dir = if dir.is_absolute() { dir.to_path_buf() } else { std::env::current_dir()?.join(dir) };
    let path_conf = dir.join("path.conf");
    let text = std::fs::read_to_string(&path_conf).ctx(format!("cannot read {}", path_conf.display()))?;
    let kv: BTreeMap<String, String> = textfile::parse_config(&text).into_iter().collect();
    let mut unknown = unknown_keys(&path_conf, &text, SERVER_PATH_KEYS);

    let missing: Vec<&str> =
        REQUIRED_ROOTS.iter().copied().filter(|k| kv.get(*k).is_none_or(|v| v.is_empty())).collect();
    if !missing.is_empty() {
        crate::bail!("{} is missing required keys: {}", path_conf.display(), missing.join(", "));
    }
    let get = |k: &str| resolve(&dir, &kv[k]);
    let mags = get("mags");
    let incoming = match kv.get("incoming").filter(|v| !v.is_empty()) {
        Some(v) => resolve(&dir, v),
        None => mags.join(".incoming"),
    };
    let optional = |k: &str| kv.get(k).filter(|v| !v.is_empty()).map(|v| resolve(&dir, v));
    let event_folder = optional(EVENT_FOLDER);
    let events_key = optional("events");
    let events = event_folder.as_ref().map(|r| r.join("events")).or_else(|| events_key.clone());
    let paths = Paths {
        mags,
        incoming,
        proxies: get("proxies"),
        bins: get("bins"),
        db_dir: get("db"),
        logs: get("logs"),
        cameras: get("cameras"),
        encoders: get("encoders"),
        custom_encode: get("custom_encode"),
        events_before: events_key.filter(|k| Some(k) != events.as_ref()),
        event_folder,
        events,
    };

    let mut settings = Settings::default();
    let mv_conf = dir.join(super::CONF_FILE);
    if mv_conf.exists() {
        let text = std::fs::read_to_string(&mv_conf).ctx(format!("cannot read {}", mv_conf.display()))?;
        settings = Settings::parse(&text, &mv_conf)?;
        unknown.extend(unknown_keys(&mv_conf, &text, SERVER_SETTINGS_KEYS));
    }
    crate::probe::configure_ffprobe(settings.ffprobe.as_deref());
    crate::encoder::configure_ffmpeg(settings.ffmpeg.as_deref());
    Ok(Config { dir, paths, settings, unknown_keys: unknown })
}

/// Create the directory roots that Phase 0 writes to (and the others, so a fresh install
/// is complete).
pub fn ensure_roots(p: &Paths) -> Result<()> {
    for d in [
        &p.mags,
        &p.incoming,
        &p.proxies,
        &p.proxies.join("db"),
        &p.proxies.join("hq"),
        &p.bins,
        &p.db_dir,
        &p.logs,
        &p.cameras,
        &p.encoders,
        &p.custom_encode,
    ] {
        std::fs::create_dir_all(d).ctx(format!("cannot create {}", d.display()))?;
    }
    Ok(())
}

/// Ingest staging rules (PLAN.md Implementation defaults): never /tmp, and on the same
/// filesystem as `mags` so the final rename is atomic.
pub fn check_incoming(p: &Paths) -> Result<()> {
    let inc = std::fs::canonicalize(&p.incoming).ctx(format!("incoming root {}", p.incoming.display()))?;
    for bad in ["/tmp", "/var/tmp", "/dev/shm"] {
        if inc.starts_with(bad) {
            crate::bail!(
                "incoming root {} is under {bad}; staging must not live in a temporary filesystem",
                inc.display()
            );
        }
    }
    let a = std::fs::metadata(&p.mags).ctx(format!("mags root {}", p.mags.display()))?;
    let b = std::fs::metadata(&inc)?;
    if a.dev() != b.dev() {
        crate::bail!(
            "incoming root {} is not on the same filesystem as mags root {}; set `incoming:` in path.conf to a folder on the mags dataset",
            inc.display(),
            p.mags.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::write;
    use super::*;

    /// A server `path.conf` with every required root, relative to the config folder.
    const SERVER_PATHS: &str = "format: magvault-path/1\nmags: data/mags\nproxies: data/proxies\nbins: data/bins\n\
        db: data/db\nlogs: data/logs\ncameras: cameras\nencoders: encoders\ncustom_encode: data/custom\n";

    #[test]
    fn server_roots_resolve_against_the_config_folder_and_incoming_defaults_under_mags() {
        let dir = crate::testkit::scratch("config-roots");
        write(&dir, "path.conf", SERVER_PATHS);
        let cfg = load(&dir).unwrap();
        assert_eq!(cfg.paths.mags, dir.join("data/mags"));
        assert_eq!(cfg.paths.incoming, dir.join("data/mags/.incoming"), "incoming defaults inside mags");
        assert_eq!(cfg.paths.db_file(), dir.join("data/db").join("magvault.sqlite"));
        assert!(cfg.unknown_keys.is_empty(), "{:?}", cfg.unknown_keys);
        // A file from before the telemetry roots were dropped loads, without a warning.
        write(
            &dir,
            "path.conf",
            &format!("{SERVER_PATHS}telemetry_live: /dev/shm/t.json\ntelemetry_disk: data/t.json\n"),
        );
        assert!(load(&dir).unwrap().unknown_keys.is_empty(), "the old telemetry lines are ignored quietly");
        // The event folder holds the events; without one they are where `events:` says.
        write(&dir, "path.conf", &format!("{SERVER_PATHS}events: data/events\n"));
        let old = load(&dir).unwrap().paths;
        assert_eq!((old.event_folder, old.events), (None, Some(dir.join("data/events"))));
        write(&dir, "path.conf", &format!("{SERVER_PATHS}events: data/events\nevent_folder: data/ef\n"));
        let new = load(&dir).unwrap().paths;
        assert_eq!(new.events, Some(dir.join("data/ef/events")));
        assert_eq!(new.events_before, Some(dir.join("data/events")), "named, so serve can say so");
        write(&dir, "path.conf", &format!("{SERVER_PATHS}incoming: /srv/magvault/mags/.incoming\n"));
        assert_eq!(load(&dir).unwrap().paths.incoming, PathBuf::from("/srv/magvault/mags/.incoming"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn given_a_path_conf_without_a_required_root_when_loaded_then_refused() {
        let dir = crate::testkit::scratch("config-missing");
        for key in REQUIRED_ROOTS {
            let text: String =
                SERVER_PATHS.lines().filter(|l| !l.starts_with(&format!("{key}:"))).map(|l| format!("{l}\n")).collect();
            write(&dir, "path.conf", &text);
            assert!(load(&dir).is_err(), "{key} missing");
            write(&dir, "path.conf", &format!("{text}{key}:\n"));
            assert!(load(&dir).is_err(), "{key} empty");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_come_from_magvault_conf_and_comments_are_neither_settings_nor_unknown_keys() {
        let dir = crate::testkit::scratch("config-settings");
        write(&dir, "path.conf", &format!("{SERVER_PATHS}# a comment: here\nincomming: x\n"));
        write(
            &dir,
            "magvault.conf",
            "format: magvault/1\nencoder: cpu\n# ffmpeg: /opt/ffmpeg\nvaapi_devcie: /dev/dri/x\n",
        );
        let cfg = load(&dir).unwrap();
        assert_eq!(cfg.settings.encoder, super::super::Encoder::Cpu);
        assert_eq!(cfg.settings.ffmpeg, None, "a commented key is not set");
        assert_eq!(cfg.unknown_keys.len(), 2, "one per misspelled key, from both files: {:?}", cfg.unknown_keys);
        assert!(cfg.unknown_keys[0].starts_with(&dir.join("path.conf").display().to_string()));
        assert!(cfg.unknown_keys[1].starts_with(&dir.join("magvault.conf").display().to_string()));
        // D50: a bad value stops the load itself, so every command, naming the line.
        write(&dir, "magvault.conf", "format: magvault/1\nencoder: fast\n");
        let e = load(&dir).unwrap_err();
        assert!(e.msg().ends_with("magvault.conf line 2: encoder must be gpu or cpu, not \"fast\""), "{}", e.msg());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_magvault_conf_means_no_settings() {
        let dir = crate::testkit::scratch("config-nosettings");
        write(&dir, "path.conf", SERVER_PATHS);
        let cfg = load(&dir).unwrap();
        assert_eq!(cfg.settings, Settings::default());
        assert!(cfg.unknown_keys.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn staging_and_incoming_are_refused_in_temporary_filesystems() {
        // Under /tmp by name, whatever TMPDIR says.
        let dir = PathBuf::from(format!("/tmp/magvault-unit-config-tmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(super::super::check_not_tmp("staging", &dir.join("staging")).is_err());
        let p = Paths {
            mags: dir.join("mags"),
            incoming: dir.join("mags/.incoming"),
            proxies: dir.join("p"),
            bins: dir.join("b"),
            db_dir: dir.join("db"),
            logs: dir.join("l"),
            cameras: dir.join("c"),
            encoders: dir.join("e"),
            custom_encode: dir.join("ce"),
            event_folder: None,
            events: None,
            events_before: None,
        };
        ensure_roots(&p).unwrap();
        for d in [&p.mags, &p.incoming, &p.proxies.join("db"), &p.proxies.join("hq"), &p.custom_encode] {
            assert!(d.is_dir(), "{} created", d.display());
        }
        assert!(check_incoming(&p).is_err(), "incoming under /tmp");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_changed_setting_is_taken_and_a_bad_one_leaves_what_was() {
        let s = crate::testkit::server("config-look-again");
        let mut cfg = s.cfg.clone();
        assert!(!cfg.look_again().unwrap());
        std::fs::write(cfg.dir.join("magvault.conf"), "format: magvault/1\nencoder: cpu\n").unwrap();
        assert!(cfg.look_again().unwrap());
        assert_eq!(cfg.settings.encoder, super::super::Encoder::Cpu);
        std::fs::write(cfg.dir.join("magvault.conf"), "format: magvault/1\nencoder: fast\n").unwrap();
        assert!(cfg.look_again().is_err());
        assert_eq!(cfg.settings.encoder, super::super::Encoder::Cpu, "the one of before");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
