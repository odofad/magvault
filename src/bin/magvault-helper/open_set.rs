//! usb-open <mount> [<mount>]
//!     Every login of this computer may read the mags on a mounted field drive that another
//!     login filled (PLAN.md D86). Only the drive's list and the mag folders it names are
//!     opened, for reading, never through a link; nothing becomes writable and no owner
//!     changes.

use super::{die, mounted_drive, open_reading, parse_backup, sys, BACKUP_FILE};
use std::fs::File;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

pub fn usb_open(args: &[String]) {
    if args.is_empty() || args.len() > 2 {
        die("usage: usb-open <mount> [<mount>]");
    }
    let roots: Vec<_> = args.iter().map(|a| mounted_drive(a)).collect();
    // Every drive is checked before anything is opened.
    let drives: Vec<_> = roots.iter().map(|r| (r, checked(r))).collect();
    let mut opened = 0;
    for (root, (dir, list)) in &drives {
        opened +=
            open_drive(root, dir, list).unwrap_or_else(|e| die(&format!("{} was not opened: {e}", root.display())));
    }
    println!("opened {opened}");
}

/// The drive's top folder and its list, when they are the same account's: a list that somebody
/// else put on a drive names nothing on it.
fn checked(root: &Path) -> (File, File) {
    let not_ours = || -> ! { die(&format!("{} has no {BACKUP_FILE} of its owner's", root.display())) };
    let Ok(dir) = sys::open_no_link(root) else { not_ours() };
    let Ok(Some(list)) = super::reader_access::open_below(&dir, BACKUP_FILE) else { not_ours() };
    match (dir.metadata(), list.metadata()) {
        (Ok(d), Ok(l)) if l.is_file() && l.uid() == d.uid() && l.dev() == d.dev() => (dir, list),
        _ => not_ours(),
    }
}

fn open_drive(root: &Path, dir: &File, list: &File) -> std::io::Result<u64> {
    let dev = dir.metadata()?.dev();
    let mut opened = 0;
    for (folder, _) in parse_backup(root).mags {
        let mag = match sys::open_no_link(&sys::path_of(dir).join(&folder)) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound || sys::is_link_error(&e) => continue,
            Err(e) => return Err(e),
        };
        let m = mag.metadata()?;
        if m.is_dir() && m.dev() == dev {
            opened += open_reading::open(&mag)?;
        }
    }
    Ok(opened + open_reading::one(list, dev)? + open_reading::one(dir, dev)?)
}
