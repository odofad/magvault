//! Folders on a zmag, checked before serve copies into or out of them (security review
//! 2026-12-12, S4). A zmag is untrusted: its `mags/` or a mag folder in it could be a symlink
//! back to the server's own mags folder, so a "copy" would land on the original and verify
//! against itself, and evict and clear would then delete the only copy. A folder counts only
//! when it is a real directory (not a symlink) on the zmag's own file system.

use crate::error::Result;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// `<mount>/mags`, and `mags/<folder>` when one is named: real folders on the zmag itself.
///
/// # Errors
/// A folder that is missing, a symlink, or on another file system than the mount point.
pub fn folder(mount: &Path, mag: Option<&str>) -> Result<PathBuf> {
    let dev = real_dir(mount, None)?;
    let mags = mount.join(super::MAGS_DIR);
    real_dir(&mags, Some(dev))?;
    match mag {
        Some(m) => {
            let path = mags.join(m);
            real_dir(&path, Some(dev))?;
            Ok(path)
        }
        None => Ok(mags),
    }
}

/// `<mount>/mags`, made when it is missing, then checked as [`folder`] does.
///
/// # Errors
/// As [`folder`], or the folder cannot be made.
pub fn mags(mount: &Path) -> Result<PathBuf> {
    own_folder(mount, super::MAGS_DIR)
}

/// `<mount>/<name>`, made when it is missing: a real folder on the zmag itself.
///
/// # Errors
/// As [`folder`], or the folder cannot be made.
pub fn own_folder(mount: &Path, name: &str) -> Result<PathBuf> {
    let dev = real_dir(mount, None)?;
    let path = mount.join(name);
    if std::fs::symlink_metadata(&path).is_err() {
        std::fs::create_dir(&path)?;
    }
    real_dir(&path, Some(dev))?;
    Ok(path)
}

/// A mag's folder on the zmag, ready for a copy: made when missing. A folder already there
/// with anything in it that is not a plain file or folder on the zmag (a symlink, a device,
/// another file system) is removed first (without following anything) and made again.
///
/// # Errors
/// As [`folder`], or the folder cannot be removed or made.
pub fn copy_target(mount: &Path, mag: &str) -> Result<PathBuf> {
    let mags = mags(mount)?;
    let dev = real_dir(mount, None)?;
    let path = mags.join(mag);
    if let Ok(m) = std::fs::symlink_metadata(&path) {
        if !m.file_type().is_dir() || m.dev() != dev || !clean(&path, dev) {
            // remove_dir_all does not follow symlinks; a symlink itself is just unlinked.
            if m.file_type().is_dir() {
                std::fs::remove_dir_all(&path)?;
            } else {
                std::fs::remove_file(&path)?;
            }
        }
    }
    if std::fs::symlink_metadata(&path).is_err() {
        std::fs::create_dir(&path)?;
    }
    folder(mount, Some(mag))
}

/// Every entry under `dir` is a plain file or folder on device `dev`.
fn clean(dir: &Path, dev: u64) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    rd.flatten().all(|e| match std::fs::symlink_metadata(e.path()) {
        Ok(m) if m.dev() != dev => false,
        Ok(m) if m.file_type().is_dir() => clean(&e.path(), dev),
        Ok(m) => m.file_type().is_file(),
        Err(_) => false,
    })
}

/// A real directory (on `dev` when given); its device.
fn real_dir(path: &Path, dev: Option<u64>) -> Result<u64> {
    let m = std::fs::symlink_metadata(path)
        .map_err(|e| crate::error::Error::new(format!("{} is not there: {e}", path.display())))?;
    if !m.file_type().is_dir() {
        crate::bail!("{} is not a folder on the zmag itself (a link or a file)", path.display());
    }
    if dev.is_some_and(|d| d != m.dev()) {
        crate::bail!("{} is on another file system than the zmag", path.display());
    }
    Ok(m.dev())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zmag_folder_that_is_a_link_back_to_the_server_is_refused() {
        let root = crate::testkit::scratch("zmag-onzmag");
        let (mount, server) = (root.join("zmag"), root.join("server-mags"));
        std::fs::create_dir_all(server.join("20250101_m/A")).unwrap();
        std::fs::write(server.join("20250101_m/A/C1.MP4"), b"original").unwrap();
        std::fs::create_dir_all(&mount).unwrap();
        // mags/ a link back to the server: refused, and copy_target does not use it.
        std::os::unix::fs::symlink(&server, mount.join("mags")).unwrap();
        assert!(folder(&mount, None).unwrap_err().msg().contains("not a folder on the zmag itself"));
        assert!(mags(&mount).is_err(), "never made through the link");
        std::fs::remove_file(mount.join("mags")).unwrap();
        // A mag folder that is a link: removed (not followed) and made again for a copy.
        std::fs::create_dir(mount.join("mags")).unwrap();
        std::os::unix::fs::symlink(server.join("20250101_m"), mount.join("mags/20250101_m")).unwrap();
        assert!(folder(&mount, Some("20250101_m")).is_err());
        let target = copy_target(&mount, "20250101_m").unwrap();
        assert!(std::fs::symlink_metadata(&target).unwrap().file_type().is_dir());
        // A folder with a link inside: made again, empty; the server's file is untouched.
        std::os::unix::fs::symlink(server.join("20250101_m/A"), target.join("A")).unwrap();
        let target = copy_target(&mount, "20250101_m").unwrap();
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
        assert_eq!(std::fs::read(server.join("20250101_m/A/C1.MP4")).unwrap(), b"original");
        // A plain folder with plain files stays as it is (a copy carries on).
        std::fs::create_dir(target.join("A")).unwrap();
        std::fs::write(target.join("A/C1.MP4"), b"half").unwrap();
        copy_target(&mount, "20250101_m").unwrap();
        assert!(target.join("A/C1.MP4").is_file());
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&root);
    }
}
