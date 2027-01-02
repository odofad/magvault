//! A mag on a field drive that every login of a computer may read (PLAN.md D86): the login
//! that filled the drive opens its own, and the root helper one that another login filled.
//!
//! Only reading is given, and only to others: nothing becomes writable and no owner changes.
//! Nothing is opened through a link or on another file system, as the helper is root and the
//! drive came from somewhere else.

use super::reader_access::{names, open_below};
use crate::sys;
use std::fs::{File, Metadata, Permissions};
use std::io::{Error, ErrorKind, Result};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

/// Read, for a file; read and enter, for a folder.
const FILE: u32 = 0o004;
const FOLDER: u32 = 0o005;

/// No card has folders this deep.
const DEEPEST: usize = 64;

/// What others miss to read this. `None`: nothing, or it is not a mag's (a link, a device, a
/// file with a second name, which may be somewhere else too).
fn missing(m: &Metadata, dev: u64) -> Option<u32> {
    let wants = match () {
        _ if m.dev() != dev => return None,
        _ if m.is_dir() => FOLDER,
        _ if m.is_file() && m.nlink() == 1 => FILE,
        _ => return None,
    };
    (m.mode() & wants != wants).then_some(wants)
}

/// Is something in the mag folder `mag` closed to other logins? Its first level is looked at:
/// [`open`] opens a folder after everything in it. A mag that is not there is not closed.
///
/// # Errors
/// The folder cannot be read, other than for want of the right to.
pub fn closed(mag: &Path) -> Result<bool> {
    match closed_in(mag) {
        Err(e) if e.kind() == ErrorKind::PermissionDenied => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound || sys::is_link_error(&e) => Ok(false),
        r => r,
    }
}

/// Is this one file or folder closed to other logins, whatever is in it?
///
/// # Errors
/// It is not there, or cannot be looked at.
pub fn closed_itself(path: &Path) -> Result<bool> {
    let m = std::fs::symlink_metadata(path)?;
    Ok(missing(&m, m.dev()).is_some())
}

fn closed_in(mag: &Path) -> Result<bool> {
    let dir = sys::open_no_link(mag)?;
    let m = dir.metadata()?;
    if !m.is_dir() {
        return Ok(false);
    }
    if missing(&m, m.dev()).is_some() {
        return Ok(true);
    }
    for name in names(&dir)? {
        if missing(&std::fs::symlink_metadata(sys::path_of(&dir).join(name))?, m.dev()).is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Every login may read `dir` and all that is in it. How many files and folders were opened.
///
/// # Errors
/// Something cannot be read or changed. What was opened stays open, and [`closed`] says that
/// the rest is not.
pub fn open(dir: &File) -> Result<u64> {
    folder(dir, dir.metadata()?.dev(), 0)
}

fn folder(dir: &File, dev: u64, depth: usize) -> Result<u64> {
    if depth > DEEPEST {
        return Err(Error::other("its folders are too deep"));
    }
    let mut opened = 0;
    for name in names(dir)? {
        // Looked at before it is opened: opening a device does something.
        let m = std::fs::symlink_metadata(sys::path_of(dir).join(&name))?;
        if m.dev() != dev || !(m.is_dir() || missing(&m, dev).is_some()) {
            continue;
        }
        let Some(f) = open_below(dir, &name)? else { continue };
        opened += if f.metadata()?.is_dir() { folder(&f, dev, depth + 1)? } else { one(&f, dev)? };
    }
    Ok(opened + one(dir, dev)?)
}

/// This file or folder itself.
///
/// # Errors
/// It is not this account's to change.
pub fn one(f: &File, dev: u64) -> Result<u64> {
    let m = f.metadata()?;
    let Some(wants) = missing(&m, dev) else { return Ok(0) };
    f.set_permissions(Permissions::from_mode((m.mode() & 0o7777) | wants))?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn mode(p: &Path) -> u32 {
        std::fs::symlink_metadata(p).unwrap().mode() & 0o7777
    }

    fn set(p: &Path, m: u32) {
        std::fs::set_permissions(p, Permissions::from_mode(m)).unwrap();
    }

    /// A mag as an older build left it: `C/D/x.mp4` and the card's folders closed to others.
    fn mag(name: &str) -> PathBuf {
        let top = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("target/tmp/open-reading-{name}-{}", std::process::id()));
        // From a run before; there is none as a rule.
        let _ = std::fs::remove_dir_all(&top);
        let dir = top.join("mag");
        std::fs::create_dir_all(dir.join("C/D")).unwrap();
        for f in ["C/D/x.mp4", "magcard.txt", "../private"] {
            std::fs::write(dir.join(f), b"x").unwrap();
            set(&dir.join(f), 0o640);
        }
        for d in ["C/D", "C", ""] {
            set(&dir.join(d), 0o750);
        }
        dir
    }

    #[test]
    fn a_closed_mag_is_opened_for_reading_only_and_once() {
        let dir = mag("once");
        assert!(closed(&dir).unwrap());
        assert_eq!(open(&File::open(&dir).unwrap()).unwrap(), 5);
        for (p, want) in [("", 0o755), ("C", 0o755), ("C/D", 0o755), ("C/D/x.mp4", 0o644), ("magcard.txt", 0o644)] {
            assert_eq!(mode(&dir.join(p)), want, "{p}");
        }
        assert!(!closed(&dir).unwrap());
        assert_eq!(open(&File::open(&dir).unwrap()).unwrap(), 0, "nothing left to do");
        assert!(!closed(&dir.join("not-there")).unwrap());
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn an_opening_that_was_stopped_is_seen() {
        let dir = mag("stopped");
        // Stopped inside C: the files deep in it are open, C is not yet.
        set(&dir.join("C/D/x.mp4"), 0o644);
        set(&dir.join("magcard.txt"), 0o644);
        set(&dir, 0o755);
        assert!(closed(&dir).unwrap());
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn links_and_files_with_a_second_name_are_left_alone() {
        let dir = mag("links");
        let outside = dir.join("../private");
        std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
        std::fs::hard_link(&outside, dir.join("second")).unwrap();
        open(&File::open(&dir).unwrap()).unwrap();
        assert_eq!(mode(&outside), 0o640, "it is somewhere else too");
        assert!(!closed(&dir).unwrap(), "and does not keep the mag closed");
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
