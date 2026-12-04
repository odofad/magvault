//! Config directory, `path.conf` and `magvault.conf`.
//!
//! Resolution order (tech spec §5.3): `--config <dir>` → `MAGVAULT_CONFIG` → pointer file
//! (`~/.config/magvault/config-dir`, then `/etc/magvault/config-dir`) containing one
//! absolute path. Relative paths inside `path.conf` resolve against the config directory.

use crate::error::{Context, Error, Result};
use crate::textfile;
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

mod client;
pub use client::{
    check_not_tmp, load_client, ClientConfig, ServerLink, CLIENT_PATH_KEYS, CLIENT_SETTINGS_KEYS,
    DEFAULT_COMMITTER_WAIT, DEFAULT_HELPER,
};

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
/// One warning per key of `text` that `known` does not list, each key once, in file order
/// (E3: a misspelled key used to fall back to the default without a word).
pub fn unknown_keys(file: &Path, text: &str, known: &[&str]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for (k, _) in textfile::parse_config(text) {
        if !known.contains(&k.as_str()) && !seen.contains(&k) {
            seen.push(k);
        }
    }
    seen.into_iter().map(|k| format!("{}: unknown key {k:?} ignored (check the spelling)", file.display())).collect()
}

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

pub fn home_pointer() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("magvault").join("config-dir"))
}

pub const SYSTEM_POINTER: &str = "/etc/magvault/config-dir";

pub fn resolve_dir(arg: Option<&str>) -> Result<PathBuf> {
    if let Some(a) = arg {
        return Ok(PathBuf::from(a));
    }
    if let Some(v) = std::env::var_os("MAGVAULT_CONFIG") {
        if !v.is_empty() {
            return Ok(PathBuf::from(v));
        }
    }
    let mut candidates = Vec::new();
    if let Some(p) = home_pointer() {
        candidates.push(p);
    }
    candidates.push(PathBuf::from(SYSTEM_POINTER));
    for p in candidates {
        if let Ok(text) = std::fs::read_to_string(&p) {
            let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'));
            if let Some(l) = line {
                let path = PathBuf::from(l);
                if !path.is_absolute() {
                    crate::bail!("pointer file {} must contain an absolute path, found {l:?}", p.display());
                }
                return Ok(path);
            }
        }
    }
    Err(Error::new(
        "no config directory: pass --config <dir>, set MAGVAULT_CONFIG, or write the path into \
         ~/.config/magvault/config-dir (see `magvault init`)"
            .into(),
    ))
}

fn resolve(dir: &Path, value: &str) -> PathBuf {
    let p = if let Some(rest) = value.strip_prefix("~/") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(rest)).unwrap_or_else(|| PathBuf::from(value))
    } else {
        PathBuf::from(value)
    };
    if p.is_absolute() {
        p
    } else {
        dir.join(p)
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

// ---- client mode (Phase 1) -------------------------------------------------------------

/// Which kind of installation a config directory describes (`mode: client` in path.conf).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Server,
    Client,
}

pub fn read_mode(dir: &Path) -> Result<Mode> {
    let path_conf = dir.join("path.conf");
    let text = std::fs::read_to_string(&path_conf).ctx(format!("cannot read {}", path_conf.display()))?;
    let mode = textfile::parse_config(&text).into_iter().find(|(k, _)| k == "mode").map(|(_, v)| v);
    match mode.as_deref() {
        None | Some("") | Some("server") => Ok(Mode::Server),
        Some("client") => Ok(Mode::Client),
        Some(other) => Err(Error::new(format!("{}: mode {other:?} must be server or client", path_conf.display()))),
    }
}

/// `debug: yes|no` (default no).
pub fn debug_setting(settings: &BTreeMap<String, String>, file: &Path) -> Result<bool> {
    match settings.get("debug").map(|s| s.trim()) {
        None | Some("") | Some("no") => Ok(false),
        Some("yes") => Ok(true),
        Some(other) => crate::bail!("{}: debug must be yes or no, not {other:?}", file.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_keys_are_reported_once_each_and_known_ones_not() {
        // Regression (E3): a misspelled key fell back to the default without a word.
        let f = Path::new("/srv/magvault/config/magvault.conf");
        let text = "format: magvault/1\nvaapi_devcie: /dev/dri/renderD129\n# ffmpeg: /x\nencoder: gpu\nvaapi_devcie: again\nautoclean_trehsold = 3\n";
        assert_eq!(
            unknown_keys(f, text, SERVER_SETTINGS_KEYS),
            vec![
                "/srv/magvault/config/magvault.conf: unknown key \"vaapi_devcie\" ignored (check the spelling)"
                    .to_string(),
                "/srv/magvault/config/magvault.conf: unknown key \"autoclean_trehsold\" ignored (check the spelling)"
                    .to_string(),
            ]
        );
        assert!(unknown_keys(f, "format: magvault/1\nencoder: cpu\nproducer_keys: dit-a\n", SERVER_SETTINGS_KEYS)
            .is_empty());
        // The test-only client transport keys are known keys.
        let local = "mode: client\nserver_transport: local\nlocal_spool: s\nlocal_results: r\nlocal_label: dit-a\n";
        assert!(unknown_keys(f, local, CLIENT_PATH_KEYS).is_empty());
    }

    pub(super) fn write(dir: &Path, name: &str, text: &str) {
        std::fs::write(dir.join(name), text).unwrap();
    }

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
    fn the_mode_line_names_a_server_or_a_client_install() {
        let dir = crate::testkit::scratch("config-mode");
        for (text, mode) in
            [("format: x\n", Mode::Server), ("mode: server\n", Mode::Server), ("mode: client\n", Mode::Client)]
        {
            write(&dir, "path.conf", text);
            assert_eq!(read_mode(&dir).unwrap(), mode, "{text:?}");
        }
        write(&dir, "path.conf", "mode: producer\n");
        assert!(read_mode(&dir).is_err(), "an unknown mode is refused, not taken as a server");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn staging_and_incoming_are_refused_in_temporary_filesystems() {
        // Under /tmp by name, whatever TMPDIR says.
        let dir = PathBuf::from(format!("/tmp/magvault-unit-config-tmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(check_not_tmp("staging", &dir.join("staging")).is_err());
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
