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
/// Every key the client's `path.conf` may hold.
pub const CLIENT_PATH_KEYS: &[&str] = &[
    "format",
    "mode",
    "staging",
    "logs",
    "cameras",
    "server_transport",
    "server_host",
    "server_user",
    "server_key",
    "local_spool",
    "local_results",
    "local_label",
    "usb_helper",
];
/// Every key the client's `magvault.conf` may hold.
pub const CLIENT_SETTINGS_KEYS: &[&str] =
    &["format", "debug", "committer_wait", "staging_autoclean", "date_format", "time_format", "ffprobe", "ffmpeg"];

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

/// How the client reaches the server.
#[derive(Debug, Clone)]
pub enum ServerLink {
    /// `ssh <user>@<host>`; the server forces `magvault gate` for this key.
    Ssh { user: String, host: String, key: Option<PathBuf> },
    /// Test transport: run `magvault gate` locally and rsync straight into the spool.
    /// Only for tests on one machine; documented in docs/phase1.md.
    Local { spool: PathBuf, results: PathBuf, label: String },
}

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub dir: PathBuf,
    /// Local staging (card → staging → server). Mags here are pending until the server
    /// confirms; they are removed (autoclean) once two backups exist (server + field set).
    /// Never /tmp.
    pub staging: PathBuf,
    pub logs: PathBuf,
    pub cameras: PathBuf,
    /// None = no server configured (offline only).
    pub server: Option<ServerLink>,
    pub usb_helper: PathBuf,
    /// `debug: yes` in the client's magvault.conf.
    pub debug: bool,
    /// How long ingest and sync wait for a server committer that is down
    /// (`committer_wait` seconds in magvault.conf, default 120).
    pub committer_wait: u64,
    /// `staging_autoclean: yes|no` (default yes): remove a staged mag once two backups
    /// exist (PLAN.md "Client staging cache"). Never when staging is the only copy.
    pub staging_autoclean: bool,
    /// `date_format` / `time_format` (PLAN.md "Time display").
    pub display: crate::time::DisplayStyle,
    /// Unknown keys in `path.conf` and `magvault.conf`, one warning each (logged at start).
    pub unknown_keys: Vec<String>,
}

pub const DEFAULT_COMMITTER_WAIT: u64 = 120;

#[cfg(test)]
impl ClientConfig {
    /// A client config rooted at `dir` (unit tests; nothing is read from disk).
    pub fn for_tests(dir: &Path) -> ClientConfig {
        ClientConfig {
            dir: dir.to_path_buf(),
            staging: dir.join("staging"),
            logs: dir.join("logs"),
            cameras: dir.join("cameras"),
            server: None,
            usb_helper: dir.join("helper"),
            debug: false,
            committer_wait: DEFAULT_COMMITTER_WAIT,
            staging_autoclean: true,
            display: Default::default(),
            unknown_keys: Vec::new(),
        }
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

pub const DEFAULT_HELPER: &str = "/usr/lib/magvault/magvault-helper";

#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn load_client(dir: &Path) -> Result<ClientConfig> {
    let dir = if dir.is_absolute() { dir.to_path_buf() } else { std::env::current_dir()?.join(dir) };
    let path_conf = dir.join("path.conf");
    let text = std::fs::read_to_string(&path_conf).ctx(format!("cannot read {}", path_conf.display()))?;
    let kv: BTreeMap<String, String> = textfile::parse_config(&text).into_iter().collect();
    let mut unknown = unknown_keys(&path_conf, &text, CLIENT_PATH_KEYS);
    let get = |k: &str| kv.get(k).filter(|v| !v.is_empty()).cloned();
    let missing: Vec<&str> = ["staging", "logs", "cameras"].into_iter().filter(|k| get(k).is_none()).collect();
    if !missing.is_empty() {
        crate::bail!("{} is missing required keys: {}", path_conf.display(), missing.join(", "));
    }
    let server = match get("server_transport").as_deref() {
        Some("local") => {
            let need = |k: &str| {
                get(k).ok_or_else(|| Error::new(format!("{}: server_transport local needs {k}", path_conf.display())))
            };
            Some(ServerLink::Local {
                spool: resolve(&dir, &need("local_spool")?),
                results: resolve(&dir, &need("local_results")?),
                label: need("local_label")?,
            })
        }
        None | Some("ssh") => get("server_host").map(|host| ServerLink::Ssh {
            user: get("server_user").unwrap_or_else(|| "magvaultclient".into()),
            host,
            key: get("server_key").map(|k| resolve(&dir, &k)),
        }),
        Some(other) => crate::bail!("{}: server_transport {other:?} must be ssh", path_conf.display()),
    };
    let mv_conf = dir.join("magvault.conf");
    let mut settings = BTreeMap::new();
    if mv_conf.exists() {
        let text = std::fs::read_to_string(&mv_conf).ctx(format!("cannot read {}", mv_conf.display()))?;
        settings.extend(textfile::parse_config(&text));
        unknown.extend(unknown_keys(&mv_conf, &text, CLIENT_SETTINGS_KEYS));
    }
    let debug = debug_setting(&settings, &mv_conf)?;
    crate::probe::configure_ffprobe(settings.get("ffprobe").map(String::as_str));
    crate::encoder::configure_ffmpeg(settings.get("ffmpeg").map(String::as_str));
    let committer_wait = match settings.get("committer_wait").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        None => DEFAULT_COMMITTER_WAIT,
        Some(v) => v.parse().map_err(|_| {
            Error::new(format!("{}: committer_wait must be a number of seconds, not {v:?}", mv_conf.display()))
        })?,
    };
    let staging_autoclean = match settings.get("staging_autoclean").map(|s| s.trim()) {
        None | Some("") | Some("yes") => true,
        Some("no") => false,
        Some(other) => crate::bail!("{}: staging_autoclean must be yes or no, not {other:?}", mv_conf.display()),
    };
    let display = crate::time::DisplayStyle::parse(
        settings.get("date_format").map(String::as_str),
        settings.get("time_format").map(String::as_str),
    )
    .map_err(|e| Error::new(format!("{}: {e}", mv_conf.display())))?;
    let cfg = ClientConfig {
        debug,
        committer_wait,
        staging_autoclean,
        display,
        staging: resolve(&dir, &get("staging").unwrap()),
        logs: resolve(&dir, &get("logs").unwrap()),
        cameras: resolve(&dir, &get("cameras").unwrap()),
        server,
        usb_helper: get("usb_helper").map(|h| resolve(&dir, &h)).unwrap_or_else(|| PathBuf::from(DEFAULT_HELPER)),
        dir,
        unknown_keys: unknown,
    };
    Ok(cfg)
}

/// Staging rule (PLAN.md Implementation defaults): never a temporary filesystem.
pub fn check_not_tmp(what: &str, p: &Path) -> Result<()> {
    std::fs::create_dir_all(p).ctx(format!("cannot create {}", p.display()))?;
    let c = std::fs::canonicalize(p).ctx(format!("{what} {}", p.display()))?;
    for bad in ["/tmp", "/var/tmp", "/dev/shm"] {
        if c.starts_with(bad) {
            crate::bail!("{what} {} is under {bad}; staging must not live in a temporary filesystem", c.display());
        }
    }
    Ok(())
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

    fn write(dir: &Path, name: &str, text: &str) {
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

    const CLIENT_PATHS: &str =
        "format: magvault-client-path/1\nmode: client\nstaging: staging\nlogs: logs\ncameras: cameras\n";

    #[test]
    fn a_client_config_has_its_defaults_when_magvault_conf_is_silent() {
        let dir = crate::testkit::scratch("config-client");
        write(&dir, "path.conf", &format!("{CLIENT_PATHS}server_host: courage\n"));
        let cc = load_client(&dir).unwrap();
        assert_eq!(cc.staging, dir.join("staging"));
        match &cc.server {
            Some(ServerLink::Ssh { user, host, key: None }) => {
                assert_eq!((user.as_str(), host.as_str()), ("magvaultclient", "courage"), "the gate account by default")
            }
            other => panic!("expected ssh to courage, got {other:?}"),
        }
        assert_eq!(cc.usb_helper, PathBuf::from(DEFAULT_HELPER));
        assert_eq!((cc.debug, cc.committer_wait, cc.staging_autoclean), (false, DEFAULT_COMMITTER_WAIT, true));
        write(&dir, "path.conf", CLIENT_PATHS);
        assert!(load_client(&dir).unwrap().server.is_none(), "no server_host: no server");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn client_settings_are_read_and_a_bad_value_is_refused_not_defaulted() {
        let dir = crate::testkit::scratch("config-client-settings");
        write(&dir, "path.conf", CLIENT_PATHS);
        write(&dir, "magvault.conf", "format: magvault/1\ndebug: yes\ncommitter_wait: 5\nstaging_autoclean: no\n");
        let cc = load_client(&dir).unwrap();
        assert_eq!((cc.debug, cc.committer_wait, cc.staging_autoclean), (true, 5, false));
        for bad in ["debug: maybe", "committer_wait: soon", "staging_autoclean: sometimes", "date_format: YY"] {
            write(&dir, "magvault.conf", &format!("format: magvault/1\n{bad}\n"));
            assert!(load_client(&dir).is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_local_test_transport_needs_its_three_keys() {
        let dir = crate::testkit::scratch("config-local");
        let local = "server_transport: local\nlocal_spool: spool\nlocal_results: results\nlocal_label: dit-a\n";
        write(&dir, "path.conf", &format!("{CLIENT_PATHS}{local}"));
        match load_client(&dir).unwrap().server {
            Some(ServerLink::Local { spool, results, label }) => {
                assert_eq!((spool, results, label.as_str()), (dir.join("spool"), dir.join("results"), "dit-a"))
            }
            other => panic!("expected the local transport, got {other:?}"),
        }
        for key in ["local_spool", "local_results", "local_label"] {
            let text: String = local.lines().filter(|l| !l.starts_with(key)).map(|l| format!("{l}\n")).collect();
            write(&dir, "path.conf", &format!("{CLIENT_PATHS}{text}"));
            assert!(load_client(&dir).is_err(), "{key} missing");
        }
        write(&dir, "path.conf", &format!("{CLIENT_PATHS}server_transport: ftp\n"));
        assert!(load_client(&dir).is_err(), "an unknown transport is refused");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn given_a_client_path_conf_without_staging_when_loaded_then_refused() {
        let dir = crate::testkit::scratch("config-client-missing");
        write(&dir, "path.conf", "mode: client\nlogs: logs\ncameras: cameras\n");
        assert!(load_client(&dir).is_err());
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
