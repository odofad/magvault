//! A client config directory (`mode: client`): `path.conf` (staging, logs, cameras, the
//! proxy cache, how the server is reached, the USB helper) and the client's
//! `magvault.conf` settings.

use super::{resolve, unknown_keys, ClientSettings, CLIENT_SETTINGS_KEYS};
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
    PROXY_CACHE,
    "server_transport",
    "server_host",
    "server_user",
    SERVER_KEY,
    SERVER_KNOWN,
    "local_spool",
    "local_results",
    "local_label",
    "local_config",
    "local_exe",
    "usb_helper",
];

/// The proxy cache when `path.conf` names none: `client-proxies/` beside staging.
pub const DEFAULT_PROXY_CACHE: &str = "client-proxies";

/// What a connection to the server goes by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SshKeys {
    /// This computer's private key; `None`: ssh finds one by itself.
    pub own: Option<PathBuf>,
    /// The `known_hosts` that holds the server's own key, from when this computer was let in;
    /// `None`: the person's own.
    pub known: Option<PathBuf>,
}

/// How the client reaches the server.
#[derive(Debug, Clone)]
pub enum ServerLink {
    /// `ssh <user>@<host>`; the server forces `magvault gate` for this key.
    Ssh { user: String, host: String, keys: SshKeys },
    /// Test transport: run `magvault gate` locally and rsync straight into the spool.
    /// Only for tests on one machine; documented in docs/phase1.md. `config`
    /// (`local_config`): the server's config folder, for the Library (the gate's
    /// `--config`; proxies are copied from its `proxies/db`). `exe` (`local_exe`): the
    /// magvault binary to run as the gate, for a Rust test whose own binary is not it;
    /// otherwise this binary.
    Local { spool: PathBuf, results: PathBuf, label: String, config: Option<PathBuf>, exe: Option<PathBuf> },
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
    /// `proxy_cache`: this client's copies of the server's 320p proxies, as
    /// `<proxy_cache>/db/<mag folder>/<clip path>.<ext>` (PLAN.md D41).
    /// Default: `client-proxies/` beside staging.
    pub proxy_cache: PathBuf,
    /// How it fills, and how Logging plays from it.
    pub playing: super::Playing,
    /// None = no server configured (offline only).
    pub server: Option<ServerLink>,
    pub usb_helper: PathBuf,
    /// `debug: yes` in the client's magvault.conf.
    pub debug: bool,
    /// How long ingest and sync wait for a server committer that is down
    /// (`committer_wait` seconds in magvault.conf, default 120).
    pub committer_wait: u64,
    /// Unknown keys in `path.conf` and `magvault.conf`, one warning each (logged at start).
    pub unknown_keys: Vec<String>,
    /// The issue queue of this run, once the client command has started it (None when
    /// loaded: tests and `init` queue nothing).
    pub issues: Option<crate::client::Issues>,
}

#[cfg(test)]
impl ClientConfig {
    /// A client config rooted at `dir` (unit tests; nothing is read from disk).
    pub fn for_tests(dir: &Path) -> ClientConfig {
        ClientConfig {
            dir: dir.to_path_buf(),
            staging: dir.join("staging"),
            logs: dir.join("logs"),
            cameras: dir.join("cameras"),
            proxy_cache: dir.join(DEFAULT_PROXY_CACHE),
            playing: Default::default(),
            server: None,
            usb_helper: dir.join("helper"),
            debug: false,
            committer_wait: super::DEFAULT_COMMITTER_WAIT,
            unknown_keys: Vec::new(),
            issues: None,
        }
    }
}

pub const DEFAULT_HELPER: &str = "/usr/lib/magvault/magvault-helper";

pub fn load_client(dir: &Path) -> Result<ClientConfig> {
    let dir = if dir.is_absolute() { dir.to_path_buf() } else { std::env::current_dir()?.join(dir) };
    let path_conf = dir.join("path.conf");
    let text = std::fs::read_to_string(&path_conf).ctx(format!("cannot read {}", path_conf.display()))?;
    let kv: BTreeMap<String, String> = textfile::parse_config(&text).into_iter().collect();
    let mut unknown = unknown_keys(&path_conf, &text, CLIENT_PATH_KEYS);
    let get = |k: &str| kv.get(k).filter(|v| !v.is_empty()).cloned();
    let (staging, logs, cameras) = match (get("staging"), get("logs"), get("cameras")) {
        (Some(s), Some(l), Some(c)) => (s, l, c),
        _ => {
            let missing: Vec<&str> = ["staging", "logs", "cameras"].into_iter().filter(|k| get(k).is_none()).collect();
            crate::bail!("{} is missing required keys: {}", path_conf.display(), missing.join(", "));
        }
    };
    let server = server_link(&get, &dir, &path_conf)?;
    let mv_conf = dir.join(super::CONF_FILE);
    let mut text = String::new();
    if mv_conf.exists() {
        text = std::fs::read_to_string(&mv_conf).ctx(format!("cannot read {}", mv_conf.display()))?;
        unknown.extend(unknown_keys(&mv_conf, &text, CLIENT_SETTINGS_KEYS));
    }
    let ClientSettings { debug, committer_wait, playing, ffprobe, ffmpeg } = ClientSettings::parse(&text, &mv_conf)?;
    crate::probe::configure_ffprobe(ffprobe.as_deref());
    crate::encoder::configure_ffmpeg(ffmpeg.as_deref());
    let cfg = ClientConfig {
        debug,
        committer_wait,
        staging: resolve(&dir, &staging),
        logs: resolve(&dir, &logs),
        cameras: resolve(&dir, &cameras),
        proxy_cache: match get("proxy_cache") {
            Some(p) => resolve(&dir, &p),
            None => default_proxy_cache(&resolve(&dir, &staging)),
        },
        playing,
        server,
        usb_helper: get("usb_helper").map(|h| resolve(&dir, &h)).unwrap_or_else(|| PathBuf::from(DEFAULT_HELPER)),
        dir,
        unknown_keys: unknown,
        issues: None,
    };
    Ok(cfg)
}

/// How `path.conf` says the server is reached (`None`: no server, offline only).
fn server_link(get: &dyn Fn(&str) -> Option<String>, dir: &Path, path_conf: &Path) -> Result<Option<ServerLink>> {
    Ok(match get("server_transport").as_deref() {
        Some("local") => {
            let need = |k: &str| {
                get(k).ok_or_else(|| Error::new(format!("{}: server_transport local needs {k}", path_conf.display())))
            };
            Some(ServerLink::Local {
                spool: resolve(dir, &need("local_spool")?),
                results: resolve(dir, &need("local_results")?),
                label: need("local_label")?,
                config: get("local_config").map(|c| resolve(dir, &c)),
                exe: get("local_exe").map(|c| resolve(dir, &c)),
            })
        }
        None | Some("ssh") => get("server_host").map(|host| ServerLink::Ssh {
            user: get("server_user").unwrap_or_else(|| "magvaultclient".into()),
            host,
            keys: SshKeys {
                own: get(SERVER_KEY).map(|k| resolve(dir, &k)),
                known: get(SERVER_KNOWN).map(|k| resolve(dir, &k)),
            },
        }),
        Some(other) => crate::bail!("{}: server_transport {other:?} must be ssh", path_conf.display()),
    })
}

/// The client's `path.conf` keys its Settings screen edits (PLAN.md "Settings module",
/// client: "Local proxy cache path", "Server SSH host / user (limited edit)").
pub const PROXY_CACHE: &str = "proxy_cache";
pub const SERVER_HOST: &str = "server_host";
pub const SERVER_USER: &str = "server_user";
pub const SERVER_KEY: &str = "server_key";
pub const SERVER_KNOWN: &str = "server_known";

/// A server host as the client's Settings take it: a name or an address only (letters,
/// digits, `.`, `-`, `:`), not starting with `-` (it goes on ssh's command line). Empty: no
/// server, offline.
pub fn check_host(v: &str) -> super::roots::RootCheck {
    use super::roots::RootCheck;
    let v = v.trim();
    if v.starts_with('-')
        || v.len() > 253
        || !v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return RootCheck::Error("a host name or address only (letters, digits, . - :)".into());
    }
    RootCheck::Exists
}

/// [`check_host`] of a server somebody typed to join it.
///
/// # Errors
/// What is wrong with it.
pub fn typed_host(v: &str) -> Result<&str> {
    match check_host(v) {
        super::roots::RootCheck::Error(why) => crate::bail!("{why}"),
        _ => Ok(v.trim()),
    }
}

/// A server user: a Unix user name (`magvaultclient`).
pub fn check_user(v: &str) -> super::roots::RootCheck {
    use super::roots::RootCheck;
    let v = v.trim();
    let first_ok = v.starts_with(|c: char| c.is_ascii_lowercase() || c == '_');
    if !first_ok
        || v.len() > 32
        || !v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
    {
        return RootCheck::Error("a user name (lower-case letters, digits, _ -)".into());
    }
    RootCheck::Exists
}

/// What the client's Settings show, as (key, value): the proxy cache (as used: the default
/// when `path.conf` names none), how it fills and plays, and the server host and user (not
/// with the local test transport, whose gate is not reached over SSH).
pub fn editable(cc: &ClientConfig) -> Vec<(&'static str, String)> {
    let ssh = match &cc.server {
        Some(ServerLink::Local { .. }) => None,
        Some(ServerLink::Ssh { user, host, .. }) => Some((host.clone(), user.clone())),
        None => Some((String::new(), "magvaultclient".into())),
    };
    // As path.conf has it (relative stays relative); the default when it names none.
    let raw = std::fs::read_to_string(cc.dir.join("path.conf"))
        .ok()
        .and_then(|t| textfile::parse_config(&t).into_iter().rev().find(|(k, _)| k == PROXY_CACHE).map(|(_, v)| v))
        .filter(|v| !v.is_empty());
    let mut out = vec![(PROXY_CACHE, raw.unwrap_or_else(|| cc.proxy_cache.display().to_string()))];
    out.extend(super::PLAYING_KEYS.map(|k| (k, cc.playing.value(k))));
    if let Some((host, user)) = ssh {
        out.extend([(SERVER_HOST, host), (SERVER_USER, user)]);
    }
    out
}

/// A value's check, by its key.
pub fn check_setting(config: &Path, key: &str, value: &str) -> super::roots::RootCheck {
    match key {
        SERVER_HOST => check_host(value),
        SERVER_USER => check_user(value),
        _ => super::check_playing(key, value).unwrap_or_else(|| super::roots::check(config, key, value)),
    }
}

/// Save the client's Settings changes into its `path.conf` and `magvault.conf` (its own files;
/// nothing goes to the server). Every change is checked first; the proxy cache folder is created when
/// missing. Returns what changed, as `key: old → new`.
///
/// # Errors
/// A key the screen does not edit, a value with an error, or a file that cannot be written.
pub fn save_settings(cc: &ClientConfig, changes: &[(String, String)]) -> Result<Vec<String>> {
    use super::roots::RootCheck;
    let now = editable(cc);
    let mut said = Vec::new();
    for (k, v) in changes {
        let Some((_, old)) = now.iter().find(|(known, _)| known == k) else {
            crate::bail!("{k:?} is not a client setting");
        };
        if let RootCheck::Error(e) = check_setting(&cc.dir, k, v) {
            crate::bail!("{k}: {e}; nothing was saved");
        }
        let shown = |v: &str| if v.is_empty() { "(none)".to_string() } else { v.to_string() };
        said.push(format!("{k}: {} → {}", shown(old), shown(v.trim())));
    }
    if let Some((_, v)) = changes.iter().find(|(k, _)| k == PROXY_CACHE) {
        let p = super::roots::resolved(&cc.dir, v);
        std::fs::create_dir_all(&p).ctx(format!("cannot create {}", p.display()))?;
    }
    let is_playing = |c: &&(String, String)| super::PLAYING_KEYS.contains(&c.0.as_str());
    let (playing, paths): (Vec<_>, Vec<_>) = changes.iter().partition(is_playing);
    if !paths.is_empty() {
        let path = cc.dir.join("path.conf");
        let text = std::fs::read_to_string(&path).ctx(format!("cannot read {}", path.display()))?;
        textfile::atomic_write(&path, textfile::set_keys(&text, &owned(&paths)).as_bytes())?;
    }
    if !playing.is_empty() {
        let mut text = super::read_conf(&cc.dir)?;
        if text.is_empty() {
            text = "format: magvault/1\n".into();
        }
        let path = cc.dir.join(super::CONF_FILE);
        textfile::atomic_write(&path, textfile::set_keys(&text, &owned(&playing)).as_bytes())?;
    }
    Ok(said)
}

fn owned(changes: &[&(String, String)]) -> Vec<(String, String)> {
    changes.iter().copied().cloned().collect()
}

/// `client-proxies/` beside the staging folder (`/home/magvaultclient/staging` →
/// `/home/magvaultclient/client-proxies`, docs/test-checklist.md).
fn default_proxy_cache(staging: &Path) -> PathBuf {
    // Lexically: `config/../staging` gives `client-proxies` beside it, not `config/../`.
    let mut p = PathBuf::new();
    for c in staging.components() {
        match c {
            std::path::Component::ParentDir if p.file_name().is_some() => {
                p.pop();
            }
            c => p.push(c),
        }
    }
    p.parent().unwrap_or(&p).join(DEFAULT_PROXY_CACHE)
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
        write(&dir, "path.conf", &format!("{CLIENT_PATHS}server_host: archive\n"));
        let cc = load_client(&dir).unwrap();
        assert_eq!(cc.staging, dir.join("staging"));
        match &cc.server {
            Some(ServerLink::Ssh { user, host, keys }) => {
                assert_eq!(*keys, SshKeys::default());
                assert_eq!((user.as_str(), host.as_str()), ("magvaultclient", "archive"), "the gate account by default")
            }
            other => panic!("expected ssh to archive, got {other:?}"),
        }
        assert_eq!(cc.usb_helper, PathBuf::from(DEFAULT_HELPER));
        assert_eq!((cc.debug, cc.committer_wait), (false, super::super::DEFAULT_COMMITTER_WAIT));
        write(&dir, "path.conf", CLIENT_PATHS);
        assert!(load_client(&dir).unwrap().server.is_none(), "no server_host: no server");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn client_settings_are_read_and_a_bad_value_is_refused_not_defaulted() {
        let dir = crate::testkit::scratch("config-client-settings");
        write(&dir, "path.conf", CLIENT_PATHS);
        write(&dir, "magvault.conf", "format: magvault/1\ndebug: yes\ncommitter_wait: 5\n");
        let cc = load_client(&dir).unwrap();
        assert_eq!((cc.debug, cc.committer_wait), (true, 5));
        for bad in ["debug: maybe", "committer_wait: soon"] {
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
            Some(ServerLink::Local { spool, results, label, .. }) => {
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
    fn the_proxy_cache_is_the_named_folder_or_client_proxies_beside_staging() {
        let dir = crate::testkit::scratch("config-proxy-cache");
        write(&dir, "path.conf", "mode: client\nstaging: data/staging\nlogs: logs\ncameras: cameras\n");
        let cc = load_client(&dir).unwrap();
        assert_eq!(cc.proxy_cache, dir.join("data").join(DEFAULT_PROXY_CACHE));
        assert!(cc.unknown_keys.is_empty(), "{:?}", cc.unknown_keys);
        write(&dir, "path.conf", "mode: client\nstaging: ../staging\nlogs: l\ncameras: c\n");
        assert_eq!(load_client(&dir).unwrap().proxy_cache, dir.parent().unwrap().join(DEFAULT_PROXY_CACHE), "no ..");
        write(&dir, "path.conf", "mode: client\nstaging: s\nlogs: l\ncameras: c\nproxy_cache: /srv/px\n");
        assert_eq!(load_client(&dir).unwrap().proxy_cache, PathBuf::from("/srv/px"));
        let local = "server_transport: local\nlocal_spool: s\nlocal_results: r\nlocal_label: a\nlocal_config: server\n";
        write(&dir, "path.conf", &format!("mode: client\nstaging: s\nlogs: l\ncameras: c\n{local}"));
        match load_client(&dir).unwrap().server {
            Some(ServerLink::Local { config, .. }) => assert_eq!(config, Some(dir.join("server"))),
            other => panic!("expected the local transport, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_client_settings_save_checks_first_and_keeps_the_rest() {
        use super::super::roots::RootCheck;
        assert_eq!(check_host("archive.local"), RootCheck::Exists);
        assert_eq!(check_host(""), RootCheck::Exists, "no server: offline");
        for bad in ["-oProxyCommand=x", "a b", "host;rm", "user@host"] {
            assert!(!check_host(bad).ok(), "{bad}");
        }
        assert_eq!(check_user("magvaultclient"), RootCheck::Exists);
        for bad in ["", "Root", "1st", "a b", "-x"] {
            assert!(!check_user(bad).ok(), "{bad}");
        }
        let dir = crate::testkit::scratch("config-client-save");
        write(&dir, "path.conf", &format!("{CLIENT_PATHS}# a note\nserver_host: archive\n"));
        let cc = load_client(&dir).unwrap();
        let shown = editable(&cc);
        assert_eq!(shown[0], (PROXY_CACHE, dir.join(DEFAULT_PROXY_CACHE).display().to_string()));
        assert_eq!(shown[1], (super::super::PROXY_FETCH, "as-you-play".into()));
        assert_eq!(shown[5..], [(SERVER_HOST, "archive".into()), (SERVER_USER, "magvaultclient".to_string())]);
        let e = save_settings(&cc, &[(SERVER_USER.into(), "Bad".into())]).unwrap_err();
        assert!(e.msg().contains("server_user: a user name"), "{}", e.msg());
        assert!(save_settings(&cc, &[("staging".into(), "x".into())])
            .unwrap_err()
            .msg()
            .contains("not a client setting"));
        let said =
            save_settings(&cc, &[(PROXY_CACHE.into(), "px".into()), (SERVER_USER.into(), "dit".into())]).unwrap();
        assert_eq!(said[1], "server_user: magvaultclient → dit");
        assert!(dir.join("px").is_dir(), "created");
        let text = std::fs::read_to_string(dir.join("path.conf")).unwrap();
        assert!(text.contains("# a note\nserver_host: archive\nproxy_cache: px\nserver_user: dit\n"), "{text}");
        assert_eq!(editable(&load_client(&dir).unwrap())[0].1, "px", "as path.conf has it");
        // How it plays is in the other file, which may not be there yet.
        let said = save_settings(&cc, &[("proxy_cache_gb".into(), "9".into())]).unwrap();
        assert_eq!(said, ["proxy_cache_gb: (none) → 9"]);
        assert_eq!(std::fs::read_to_string(dir.join("path.conf")).unwrap(), text, "untouched");
        let cc = load_client(&dir).unwrap();
        assert_eq!((cc.playing.limit_gb, cc.unknown_keys.len()), (Some(9), 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn given_a_client_path_conf_without_staging_when_loaded_then_refused() {
        let dir = crate::testkit::scratch("config-client-missing");
        write(&dir, "path.conf", "mode: client\nlogs: logs\ncameras: cameras\n");
        let e = load_client(&dir).unwrap_err();
        assert!(e.msg().ends_with("path.conf is missing required keys: staging"), "{}", e.msg());
        write(&dir, "path.conf", "mode: client\nlogs:\n");
        let e = load_client(&dir).unwrap_err();
        assert!(e.msg().ends_with("is missing required keys: staging, logs, cameras"), "an empty value is missing too");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
