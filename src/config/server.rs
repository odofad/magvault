//! A server config directory: `path.conf` (the data roots) and the server's `magvault.conf`
//! settings, and the checks on the roots (created at init, incoming on the mags filesystem).

use super::{resolve, unknown_keys};
use crate::error::{Context, Result};
use crate::textfile;
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const REQUIRED_ROOTS: &[&str] = &[
    "mags",
    "proxies",
    "bins",
    "db",
    "logs",
    "cameras",
    "encoders",
    "custom_encode",
    "telemetry_live",
    "telemetry_disk",
];

/// Every key the server's `path.conf` may hold (E3: any other key is reported).
pub const SERVER_PATH_KEYS: &[&str] = &[
    "format",
    "mode",
    "mags",
    "incoming",
    "proxies",
    "bins",
    "db",
    "logs",
    "cameras",
    "encoders",
    "custom_encode",
    "telemetry_live",
    "telemetry_disk",
];

/// Every key the server's `magvault.conf` may hold.
pub const SERVER_SETTINGS_KEYS: &[&str] = &[
    "format",
    "log_retention_days",
    "default_profile_320p",
    "encoder",
    "default_profile_320p_gpu",
    "vaapi_device",
    "debug",
    "ffprobe",
    "ffmpeg",
    "producer_keys",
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
    pub telemetry_live: PathBuf,
    pub telemetry_disk: PathBuf,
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
    #[allow(dead_code)] // used by later phases (Settings)
    pub dir: PathBuf,
    pub paths: Paths,
    /// `magvault.conf` key/values.
    pub settings: BTreeMap<String, String>,
    /// Unknown keys in `path.conf` and `magvault.conf`, one warning each (logged at start).
    pub unknown_keys: Vec<String>,
}

impl Config {
    pub fn setting(&self, key: &str) -> Option<&str> {
        self.settings.get(key).map(|s| s.as_str()).filter(|s| !s.is_empty())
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
        telemetry_live: get("telemetry_live"),
        telemetry_disk: get("telemetry_disk"),
    };

    let mut settings = BTreeMap::new();
    let mv_conf = dir.join("magvault.conf");
    if mv_conf.exists() {
        let text = std::fs::read_to_string(&mv_conf).ctx(format!("cannot read {}", mv_conf.display()))?;
        settings.extend(textfile::parse_config(&text));
        unknown.extend(unknown_keys(&mv_conf, &text, SERVER_SETTINGS_KEYS));
    }
    crate::probe::configure_ffprobe(settings.get("ffprobe").map(String::as_str));
    crate::encoder::configure_ffmpeg(settings.get("ffmpeg").map(String::as_str));
    Ok(Config { dir, paths, settings, unknown_keys: unknown })
}

/// Create the directory roots that Phase 0 writes to (and the others, so a fresh install
/// is complete). Telemetry entries are files; only their parent folders are created.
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
    for f in [&p.telemetry_live, &p.telemetry_disk] {
        if let Some(parent) = f.parent() {
            std::fs::create_dir_all(parent).ctx(format!("cannot create {}", parent.display()))?;
        }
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
        db: data/db\nlogs: data/logs\ncameras: cameras\nencoders: encoders\ncustom_encode: data/custom\n\
        telemetry_live: /dev/shm/t.json\ntelemetry_disk: data/state/t.json\n";

    #[test]
    fn server_roots_resolve_against_the_config_folder_and_incoming_defaults_under_mags() {
        let dir = crate::testkit::scratch("config-roots");
        write(&dir, "path.conf", SERVER_PATHS);
        let cfg = load(&dir).unwrap();
        assert_eq!(cfg.paths.mags, dir.join("data/mags"));
        assert_eq!(cfg.paths.incoming, dir.join("data/mags/.incoming"), "incoming defaults inside mags");
        assert_eq!(cfg.paths.db_file(), dir.join("data/db").join("magvault.sqlite"));
        assert_eq!(cfg.paths.telemetry_live, PathBuf::from("/dev/shm/t.json"), "absolute paths stay as given");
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
        assert_eq!(cfg.setting("encoder"), Some("cpu"));
        assert_eq!(cfg.setting("ffmpeg"), None, "a commented key is not set");
        assert_eq!(cfg.unknown_keys.len(), 2, "one per misspelled key, from both files: {:?}", cfg.unknown_keys);
        assert!(cfg.unknown_keys[0].starts_with(&dir.join("path.conf").display().to_string()));
        assert!(cfg.unknown_keys[1].starts_with(&dir.join("magvault.conf").display().to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_magvault_conf_means_no_settings() {
        let dir = crate::testkit::scratch("config-nosettings");
        write(&dir, "path.conf", SERVER_PATHS);
        let cfg = load(&dir).unwrap();
        assert!(cfg.settings.is_empty());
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
            telemetry_live: dir.join("t/live.json"),
            telemetry_disk: dir.join("t/disk.json"),
        };
        ensure_roots(&p).unwrap();
        for d in [&p.mags, &p.incoming, &p.proxies.join("db"), &p.proxies.join("hq"), &p.custom_encode, &dir.join("t")]
        {
            assert!(d.is_dir(), "{} created", d.display());
        }
        assert!(!p.telemetry_live.exists(), "telemetry entries are files, not folders");
        assert!(check_incoming(&p).is_err(), "incoming under /tmp");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
