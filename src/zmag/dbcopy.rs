//! The database's daily copy on every mounted zmag (PLAN.md D62, gap 2): `magvault-db/`
//! beside `mags/`, so a zmag taken off the server holds the mags and the database that
//! knows them. A zmag is untrusted, as in `onzmag`: the folder must be its own.

use crate::db::backups::{self, Copy, Why};
use crate::error::{Context, Result};
use std::io::Write;
use std::path::Path;

/// The folder on a zmag, and how many copies it keeps.
pub const DIR: &str = "magvault-db";
const KEEP: usize = 3;

/// Put the newest daily copy in `from` on the zmag mounted at `mount`, when it is not there.
/// The name of the copy that was put there.
///
/// # Errors
/// The folder is not the zmag's own, or the copy cannot be written or reads back wrong.
pub fn put(from: &Path, mount: &Path) -> Result<Option<String>> {
    let Some(newest) = backups::newest_daily(from)? else { return Ok(None) };
    let dir = super::onzmag::own_folder(mount, DIR)?;
    if backups::list(&dir)?.iter().any(|c| c.name() == newest.name()) {
        return Ok(None);
    }
    write(&newest, &dir).ctx(format!("cannot put the database copy {} in {}", newest.name(), dir.display()))?;
    backups::prune(&dir, Why::Daily, KEEP)?;
    Ok(Some(newest.name()))
}

fn write(copy: &Copy, dir: &Path) -> Result<()> {
    crate::textfile::sweep_temps(dir);
    let to = dir.join(copy.name());
    let tmp = crate::textfile::temp_name(&to)?;
    let written = (|| {
        let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        std::io::copy(&mut std::fs::File::open(&copy.path)?, &mut out)?;
        out.flush()?;
        out.sync_all()?;
        let sum = |p: &Path| crate::hash::hash_file(p, false, &mut |_| true).map(|h| h.sha256);
        if sum(&copy.path)? != sum(&tmp)? {
            crate::bail!("it reads back different from what was written");
        }
        Ok(std::fs::rename(&tmp, &to)?)
    })();
    if written.is_err() {
        // Ours alone; the next copy sweeps what could not be removed.
        let _ = std::fs::remove_file(&tmp);
    }
    written?;
    crate::textfile::sync_dir(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;
    const T0: i64 = 1_798_243_200;

    #[test]
    fn a_zmag_gets_the_newest_copy_once_and_keeps_three() {
        let s = crate::testkit::server("zmag-dbcopy");
        let (from, mount) = (s.cfg.paths.db_dir.join(backups::DIR), s.root.join("zmag-01"));
        std::fs::create_dir(&mount).unwrap();
        assert_eq!(put(&from, &mount).unwrap(), None, "nothing to put there yet");
        for d in 0..5 {
            backups::make(&s.db, &from, Why::Daily, T0 + d * DAY).unwrap();
            assert!(put(&from, &mount).unwrap().is_some());
            assert_eq!(put(&from, &mount).unwrap(), None, "once");
        }
        let there = backups::list(&mount.join(DIR)).unwrap();
        assert_eq!((there.len(), there[0].taken), (3, Some(T0 + 4 * DAY)));
        there.iter().for_each(|c| backups::check(&c.path).unwrap());
        assert_eq!(std::fs::read_dir(mount.join(DIR)).unwrap().count(), 3, "no temp file is left");
    }

    #[test]
    fn a_folder_that_is_a_link_is_refused() {
        let s = crate::testkit::server("zmag-dbcopy-link");
        let (from, mount) = (s.cfg.paths.db_dir.join(backups::DIR), s.root.join("zmag-01"));
        let elsewhere = s.root.join("elsewhere");
        std::fs::create_dir(&mount).unwrap();
        std::fs::create_dir(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, mount.join(DIR)).unwrap();
        backups::make(&s.db, &from, Why::Daily, T0).unwrap();
        assert!(put(&from, &mount).unwrap_err().msg().contains("not a folder on the zmag itself"));
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
    }
}
