//! Config directory, `path.conf` and `magvault.conf`.
//!
//! Resolution order (tech spec §5.3): `--config <dir>` → `MAGVAULT_CONFIG` → pointer file
//! (`~/.config/magvault/config-dir`, then `/etc/magvault/config-dir`) containing one
//! absolute path. Relative paths inside `path.conf` resolve against the config directory.
//!
//! Files: `server` (a server's `path.conf`, the roots, [`Config`]), `client` (a client's
//! `path.conf`, [`ClientConfig`]), `settings` (both `magvault.conf` files, typed, and the
//! unknown-key warning), `playing` (a client's proxies and player); finding the config directory and its mode are here.

use crate::error::{Context, Error, Result};
use crate::textfile;
use std::path::{Path, PathBuf};

mod client;
mod playing;
pub mod roots;
mod server;
mod settings;
pub use client::{
    check_host, check_not_tmp, check_setting, check_user, editable, load_client, save_settings, typed_host,
    ClientConfig, ServerLink, SshKeys, CLIENT_PATH_KEYS, DEFAULT_HELPER, DEFAULT_PROXY_CACHE, PROXY_CACHE, SERVER_HOST,
    SERVER_KEY, SERVER_KNOWN, SERVER_USER,
};
pub use playing::{
    check_playing, Fetch, Playing, AUTOPLAY, MIRROR_PROJECTS, PLAYING_KEYS, PROXY_CACHE_GB, PROXY_FETCH,
};
pub use server::{check_incoming, ensure_roots, load, Config, Paths, EVENT_FOLDER, REQUIRED_ROOTS, SERVER_PATH_KEYS};
pub use settings::{
    claim_hours, read_settings, unknown_keys, ClientSettings, Encoder, Settings, CLIENT_SETTINGS_KEYS,
    DEFAULT_COMMITTER_WAIT, SERVER_SETTINGS_KEYS,
};

pub fn home_pointer() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("magvault").join("config-dir"))
}

pub const SYSTEM_POINTER: &str = "/etc/magvault/config-dir";

/// The settings file in a config folder, server's or client's.
pub const CONF_FILE: &str = "magvault.conf";

/// The text of `<dir>/magvault.conf` now (some settings are read fresh, without a restart):
/// empty when there is no file.
///
/// # Errors
/// The file is there but cannot be read: never taken as "unset", which would quietly turn a
/// setting off.
pub fn read_conf(dir: &Path) -> Result<String> {
    let path = dir.join(CONF_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => {
            Err(crate::error::Error::with(crate::error::ErrorKind::Io, format!("cannot read {}: {e}", path.display())))
        }
    }
}

/// The config folder in use.
///
/// # Errors
/// None is named, or a pointer file holds no full path.
pub fn resolve_dir(arg: Option<&str>) -> Result<PathBuf> {
    let dir = named_dir(arg)?;
    if dir.is_symlink() {
        // An older server's old place, which leads to the new one (`upgrade/home.rs`).
        return std::fs::canonicalize(&dir).ctx(format!("cannot open {}", dir.display()));
    }
    Ok(dir)
}

fn named_dir(arg: Option<&str>) -> Result<PathBuf> {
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

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn write(dir: &Path, name: &str, text: &str) {
        std::fs::write(dir.join(name), text).unwrap();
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
}
