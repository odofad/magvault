//! The Settings module's server side (PLAN.md "Settings module"): the nine `path.conf`
//! roots, each checked (it exists and this account may write it, it can be created, or what
//! is wrong), and the save that rewrites `path.conf` with new values (serve applies it, as
//! every change: a `settings-save` request from the admin).
//!
//! A save changes where Magvault looks; it moves no data. A root that does not exist yet is
//! created by the save. Every running Magvault process keeps the roots it started with, so
//! serve is restarted to use the new ones.

use super::server::{EVENT_FOLDER, REQUIRED_ROOTS};
use crate::error::Result;
use crate::textfile::atomic_write;
use std::path::{Path, PathBuf};

/// The roots the Settings screen edits, in its order (PLAN.md lists them): the required
/// ones, then the event folder, which an install from before it does not have yet (D42).
pub const ROOTS: &[&str] = &[
    REQUIRED_ROOTS[0],
    REQUIRED_ROOTS[1],
    REQUIRED_ROOTS[2],
    REQUIRED_ROOTS[3],
    REQUIRED_ROOTS[4],
    REQUIRED_ROOTS[5],
    REQUIRED_ROOTS[6],
    REQUIRED_ROOTS[7],
    EVENT_FOLDER,
];

/// A root's check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootCheck {
    /// It exists and this account may write it.
    Exists,
    /// It does not exist; the save creates it.
    WillCreate,
    /// An optional root with no value: what holds until it has one.
    NotSet,
    /// What is wrong (the save is refused).
    Error(String),
}

impl RootCheck {
    pub fn ok(&self) -> bool {
        !matches!(self, RootCheck::Error(_))
    }
}

/// A value as Magvault uses it: relative to the config folder unless absolute.
pub fn resolved(config: &Path, value: &str) -> PathBuf {
    super::resolve(config, value.trim())
}

/// Check `value` for root `key` (relative to the config folder `config`).
pub fn check(config: &Path, key: &str, value: &str) -> RootCheck {
    let value = value.trim();
    if value.is_empty() && key == EVENT_FOLDER {
        return RootCheck::NotSet;
    }
    if value.is_empty() {
        return RootCheck::Error("a path is required".into());
    }
    if let Err(e) = crate::textfile::check_card_field(key, value) {
        return RootCheck::Error(e.into_msg());
    }
    // Quotes are a shell's, not the path's: `""` would make a folder named `""`.
    if value.contains(['"', '\'']) {
        return RootCheck::Error("has a quote character: give the path without quotes".into());
    }
    let path = resolved(config, value);
    if path.exists() {
        return if !path.is_dir() {
            RootCheck::Error("not a folder".into())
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
    let text = std::fs::read_to_string(&path).map_err(|e| {
        crate::error::Error::with(crate::error::ErrorKind::Io, format!("cannot read {}: {e}", path.display()))
    })?;
    let kv = crate::textfile::parse_config(&text);
    Ok(ROOTS
        .iter()
        .map(|k| (k.to_string(), kv.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default()))
        .collect())
}

/// serve: save `changes` (root key, new value) into `path.conf`. Every change is checked
/// first; nothing is written when one has an error. Missing roots are created; the other
/// lines of `path.conf` (comments, other keys) stay as they are. Returns what changed, as
/// `key: old → new`, with ", folder created" when the save made the folder.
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
        match check(config, k, v) {
            RootCheck::Error(e) => crate::bail!("{k}: {e}; nothing was saved"),
            // Requests and answers have moved there: nothing moves them back.
            RootCheck::NotSet => crate::bail!("{k}: a path is required; nothing was saved"),
            RootCheck::Exists | RootCheck::WillCreate => {}
        }
        let old = now.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str()).unwrap_or("");
        let old = if old.is_empty() { "(not set)" } else { old };
        said.push(format!("{k}: {old} → {}", v.trim()));
    }
    for ((_, v), line) in changes.iter().zip(said.iter_mut()) {
        let p = resolved(config, v);
        if !p.exists() {
            std::fs::create_dir_all(&p).map_err(|e| {
                crate::error::Error::with(crate::error::ErrorKind::Io, format!("cannot create {}: {e}", p.display()))
            })?;
            line.push_str(", folder created");
        }
    }
    let path = config.join("path.conf");
    let text = std::fs::read_to_string(&path).map_err(|e| {
        crate::error::Error::with(crate::error::ErrorKind::Io, format!("cannot read {}: {e}", path.display()))
    })?;
    atomic_write(&path, crate::textfile::set_keys(&text, changes).as_bytes())?;
    Ok(said)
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
        assert_eq!(
            check(c, "bins", "\"\""),
            RootCheck::Error("has a quote character: give the path without quotes".into()),
            "a shell's empty string is not a path"
        );
        assert!(matches!(check(c, "bins", &format!("'{root}/data'")), RootCheck::Error(_)));
        assert_eq!(check(c, "event_folder", ""), RootCheck::NotSet, "an install from before it");
        assert!(save(c, &[("event_folder".into(), " ".into())]).is_err(), "set, it stays set");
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
        assert!(
            said[0].starts_with("logs: ") && said[0].ends_with(&format!(" → {new_logs}, folder created")),
            "{said:?}"
        );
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
