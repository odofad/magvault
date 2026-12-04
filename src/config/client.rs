//! A client config directory (`mode: client`): `path.conf` (staging, logs, cameras, how the
//! server is reached, the USB helper) and the client's `magvault.conf` settings.

use super::{debug_setting, resolve, unknown_keys};
use crate::error::{Context, Error, Result};
use crate::textfile;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    use super::super::tests::write;
    use super::*;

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
}
