//! The Settings module's server side (PLAN.md "Settings module"): the ten `path.conf`
//! roots, each checked (it exists and this account may write it, it can be created, or what
//! is wrong), and the save that rewrites `path.conf` with new values (serve applies it, as
//! every change: a `settings-save` request from the admin).
//!
//! A save changes where Magvault looks; it moves no data. A root that does not exist yet is
//! created by the save. Every running Magvault process keeps the roots it started with, so
//! serve is restarted to use the new ones.

use super::server::REQUIRED_ROOTS;
use crate::error::{Error, Result};
use crate::textfile::atomic_write;
use std::path::{Path, PathBuf};

/// The roots the Settings screen edits, in its order (PLAN.md lists them).
pub const ROOTS: &[&str] = REQUIRED_ROOTS;

/// A root's check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootCheck {
    /// It exists and this account may write it.
    Exists,
    /// It does not exist; the save creates it.
    WillCreate,
    /// What is wrong (the save is refused).
    Error(String),
}

impl RootCheck {
    pub fn ok(&self) -> bool {
        !matches!(self, RootCheck::Error(_))
    }
}

/// Telemetry roots are files (only their folder is created); the others are folders.
pub fn is_file_root(key: &str) -> bool {
    key.starts_with("telemetry_")
}

/// A value as Magvault uses it: relative to the config folder unless absolute.
pub fn resolved(config: &Path, value: &str) -> PathBuf {
    super::resolve(config, value.trim())
}

/// Check `value` for root `key` (relative to the config folder `config`).
pub fn check(config: &Path, key: &str, value: &str) -> RootCheck {
    let value = value.trim();
    if value.is_empty() {
        return RootCheck::Error("a path is required".into());
    }
    if let Err(e) = crate::textfile::check_card_field(key, value) {
        return RootCheck::Error(e.into_msg());
    }
    let path = resolved(config, value);
    if path.exists() {
        let kind_ok = if is_file_root(key) { !path.is_dir() } else { path.is_dir() };
        return if !kind_ok {
            RootCheck::Error(if is_file_root(key) { "is a folder, not a file".into() } else { "not a folder".into() })
        } else if crate::sys::writable(&path) {
            RootCheck::Exists
        } else {
            RootCheck::Error("not writable by this account".into())
        };
    }
    // Not there: the nearest folder that is must be writable, so the save can create it.
    match path.ancestors().skip(1).find(|a| a.exists()) {
        Some(a) if !a.is_dir() => RootCheck::Error(format!("{} is not a folder", a.display())),
        Some(a) if crate::sys::writable(a) => RootCheck::WillCreate,
        Some(a) => RootCheck::Error(format!("cannot be created: {} is not writable", a.display())),
        None => RootCheck::Error("cannot be created".into()),
    }
}

/// The roots as `path.conf` in `config` has them: `(key, value)` in [`ROOTS`] order, a
/// missing key with an empty value.
///
/// # Errors
/// `path.conf` cannot be read.
pub fn read(config: &Path) -> Result<Vec<(String, String)>> {
    let path = config.join("path.conf");
    let text =
        std::fs::read_to_string(&path).map_err(|e| Error::new(format!("cannot read {}: {e}", path.display())))?;
    let kv = crate::textfile::parse_config(&text);
    Ok(ROOTS
        .iter()
        .map(|k| (k.to_string(), kv.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default()))
        .collect())
}

/// serve: save `changes` (root key, new value) into `path.conf`. Every change is checked
/// first; nothing is written when one has an error. Missing roots are created; the other
/// lines of `path.conf` (comments, other keys) stay as they are. Returns what changed, as
/// `key: old → new`.
///
/// # Errors
/// An unknown key, a root with an error, or a folder or `path.conf` that cannot be written.
pub fn save(config: &Path, changes: &[(String, String)]) -> Result<Vec<String>> {
    if changes.is_empty() {
        crate::bail!("nothing to save");
    }
    let now = read(config)?;
    let mut said = Vec::new();
    for (k, v) in changes {
        if !ROOTS.contains(&k.as_str()) {
            crate::bail!("{k:?} is not a path.conf root");
        }
        if let RootCheck::Error(e) = check(config, k, v) {
            crate::bail!("{k}: {e}; nothing was saved");
        }
        let old = now.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str()).unwrap_or("");
        said.push(format!("{k}: {old} → {}", v.trim()));
    }
    for (k, v) in changes {
        let p = resolved(config, v);
        let dir = if is_file_root(k) { p.parent().map(Path::to_path_buf) } else { Some(p) };
        if let Some(d) = dir.filter(|d| !d.exists()) {
            std::fs::create_dir_all(&d).map_err(|e| Error::new(format!("cannot create {}: {e}", d.display())))?;
        }
    }
    let path = config.join("path.conf");
    let text =
        std::fs::read_to_string(&path).map_err(|e| Error::new(format!("cannot read {}: {e}", path.display())))?;
    atomic_write(&path, rewrite(&text, changes).as_bytes())?;
    Ok(said)
}

/// `path.conf` with each changed key's line replaced (a key not there is added at the end).
fn rewrite(text: &str, changes: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut done: Vec<&str> = Vec::new();
    for line in text.lines() {
        let key = line.split_once(':').map(|(k, _)| k.trim()).filter(|_| !line.trim_start().starts_with('#'));
        match key.and_then(|k| changes.iter().find(|(c, _)| c == k)) {
            Some((k, v)) => {
                out.push_str(&format!("{k}: {}\n", v.trim()));
                done.push(k);
            }
            None => out.push_str(&format!("{line}\n")),
        }
    }
    for (k, v) in changes.iter().filter(|(k, _)| !done.contains(&k.as_str())) {
        out.push_str(&format!("{k}: {}\n", v.trim()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_root_exists_can_be_created_or_says_what_is_wrong() {
        let s = testkit::server("roots-check");
        let c = &s.cfg.dir;
        let root = s.root.display().to_string();
        assert_eq!(check(c, "mags", &format!("{root}/data/mags")), RootCheck::Exists);
        assert_eq!(check(c, "mags", &format!("{root}/new/deeper")), RootCheck::WillCreate);
        assert_eq!(check(c, "mags", " "), RootCheck::Error("a path is required".into()));
        std::fs::write(s.root.join("afile"), b"x").unwrap();
        assert!(
            matches!(check(c, "mags", &format!("{root}/afile")), RootCheck::Error(e) if e.contains("not a folder"))
        );
        assert!(
            matches!(check(c, "mags", &format!("{root}/afile/below")), RootCheck::Error(e) if e.contains("is not a folder"))
        );
        // A telemetry root is a file: a folder there is wrong, a missing file is created.
        assert_eq!(check(c, "telemetry_disk", &format!("{root}/t/disk.json")), RootCheck::WillCreate);
        assert!(!check(c, "telemetry_disk", &format!("{root}/data")).ok());
        if !crate::sys::is_root() {
            let ro = s.root.join("ro");
            std::fs::create_dir_all(&ro).unwrap();
            std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
            assert!(
                matches!(check(c, "logs", &ro.display().to_string()), RootCheck::Error(e) if e.contains("not writable"))
            );
            assert!(
                matches!(check(c, "logs", &format!("{}/x", ro.display())), RootCheck::Error(e) if e.contains("cannot be created"))
            );
            std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // Relative values are under the config folder.
        assert_eq!(resolved(c, "cams"), c.join("cams"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn save_rewrites_only_the_changed_lines_creates_folders_and_refuses_an_error() {
        let s = testkit::server("roots-save");
        let c = &s.cfg.dir;
        let before = std::fs::read_to_string(c.join("path.conf")).unwrap();
        let new_logs = s.root.join("var/log/magvault").display().to_string();
        let said = save(c, &[("logs".into(), new_logs.clone())]).unwrap();
        assert!(said[0].starts_with("logs: ") && said[0].ends_with(&format!(" → {new_logs}")), "{said:?}");
        assert!(s.root.join("var/log/magvault").is_dir(), "created");
        let after = std::fs::read_to_string(c.join("path.conf")).unwrap();
        assert_eq!(before.lines().count(), after.lines().count(), "comments and other keys kept");
        assert!(after.contains(&format!("\nlogs: {new_logs}\n")));
        assert_eq!(read(c).unwrap().iter().find(|(k, _)| k == "logs").unwrap().1, new_logs);
        assert!(crate::config::load(c).is_ok(), "still a valid config");
        let e = save(c, &[("mags".into(), "".into()), ("bins".into(), "/tmp/x".into())]).unwrap_err();
        assert!(e.msg().contains("mags: a path is required; nothing was saved"), "{}", e.msg());
        assert_eq!(std::fs::read_to_string(c.join("path.conf")).unwrap(), after, "nothing written");
        assert!(save(c, &[("incoming".into(), "/x".into())]).unwrap_err().msg().contains("not a path.conf root"));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
