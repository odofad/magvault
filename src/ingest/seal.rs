//! Sealing (PLAN.md D36, option c): every mag folder in `mags/` is serve's own and closed to
//! the upload account, so a client that sent a mag can never change it again.
//!
//! An uploaded folder belongs to the upload account. Before serve checks it, its contents
//! are moved with `rename` into a folder serve made (`mags/.sealing-<folder>`), so what is
//! checked is what is committed. Renames only: no root, no second write. The files keep
//! their owner, but no path leads the upload account to them.
//!
//! A move cut off half way goes on the next time the upload is handled. Mags committed
//! before sealing get the same move once, when serve starts.

use crate::config::Config;
use crate::db::Db;
use crate::error::{Context, Result};
use crate::log::Log;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The start of the name of a folder being sealed, in `mags/`.
pub const SEALING: &str = ".sealing-";
/// A sealed mag folder: serve writes, its group reads, nobody else enters.
const SEALED_MODE: u32 = 0o750;
/// While it is being checked: serve only.
const CHECKING_MODE: u32 = 0o700;

/// Where `folder` is sealed.
pub fn place(mags: &Path, folder: &str) -> PathBuf {
    mags.join(format!("{SEALING}{folder}"))
}

/// Move the contents of `from` (an uploaded folder) into `folder`'s sealing place, and
/// remove `from`. What an earlier, cut-off move brought there stays, unless `from` has it
/// again.
///
/// # Errors
/// A file of `from` that has a second name (someone could reach it by that one), before
/// anything is moved; or an entry that cannot be moved.
pub fn take_in(from: &Path, mags: &Path, folder: &str) -> Result<PathBuf> {
    one_name_each(from)?;
    move_contents(from, mags, folder)
}

fn move_contents(from: &Path, mags: &Path, folder: &str) -> Result<PathBuf> {
    let to = place(mags, folder);
    if !to.exists() {
        std::fs::create_dir(&to).ctx(format!("cannot create {}", to.display()))?;
    }
    own(&to, CHECKING_MODE)?;
    for e in std::fs::read_dir(from).ctx(format!("cannot read {}", from.display()))? {
        let e = e.ctx(format!("cannot read {}", from.display()))?;
        let (old, new) = (e.path(), to.join(e.file_name()));
        match std::fs::symlink_metadata(&new) {
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&new).ctx(format!("cannot replace {}", new.display()))?,
            Ok(_) => std::fs::remove_file(&new).ctx(format!("cannot replace {}", new.display()))?,
            Err(_) => {}
        }
        std::fs::rename(&old, &new).ctx(format!("cannot move {} into {}", old.display(), to.display()))?;
    }
    std::fs::remove_dir(from).ctx(format!("cannot remove {}", from.display()))?;
    Ok(to)
}

/// `dir` closed to every account but serve's and its group: the last step before a mag
/// folder is renamed into place.
///
/// # Errors
/// The folder is not serve's own.
pub fn close(dir: &Path) -> Result<()> {
    own(dir, SEALED_MODE)
}

/// serve's own group (a folder made in a setgid one has another) and `mode`.
fn own(dir: &Path, mode: u32) -> Result<()> {
    let (_, gid) = crate::sys::own_ids();
    std::os::unix::fs::chown(dir, None, Some(gid))
        .and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)))
        .ctx(format!("cannot close {}", dir.display()))
}

/// No file below `dir` has a second name (a hard link) by which it could be changed later.
fn one_name_each(dir: &Path) -> Result<()> {
    for e in std::fs::read_dir(dir).ctx(format!("cannot read {}", dir.display()))? {
        let path = e.ctx(format!("cannot read {}", dir.display()))?.path();
        let m = std::fs::symlink_metadata(&path).ctx(format!("cannot read {}", path.display()))?;
        if m.is_dir() {
            one_name_each(&path)?;
        } else if m.nlink() > 1 {
            crate::bail!("{} has a second name (a hard link)", path.display());
        }
    }
    Ok(())
}

/// Can an account other than serve's change what is in this folder?
fn is_open(m: &std::fs::Metadata) -> bool {
    let (uid, gid) = crate::sys::own_ids();
    m.uid() != uid || (m.gid() != gid && m.mode() & 0o070 != 0) || m.mode() & 0o007 != 0
}

/// serve at its start, before anything reads the mags: each committed mag whose folder is
/// not sealed yet. A folder the database does not know is left as it is.
pub fn seal_committed(cfg: &Config, db: &Db, log: &Log) {
    let known = match crate::mag::store::all(db) {
        Ok(m) => m,
        Err(e) => return log.warn("system", &format!("the mags were not looked at for sealing: {}", e.msg())),
    };
    let mut sealed = 0;
    for m in known {
        match seal_one(&cfg.paths.mags, &m.folder, log) {
            Ok(true) => sealed += 1,
            Ok(false) => {}
            Err(e) => log
                .warn("system", &format!("mag {} is not sealed: {}; tried again at the next start", m.folder, e.msg())),
        }
    }
    if sealed > 0 {
        log.info("system", &format!("{sealed} mag folder(s) sealed: the upload account cannot reach them any more"));
    }
}

/// Seal one committed mag; false when it is sealed, or not on the server.
fn seal_one(mags: &Path, folder: &str, log: &Log) -> Result<bool> {
    let (dir, half) = (mags.join(folder), place(mags, folder));
    let cut_off = half.is_dir();
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() && (cut_off || is_open(&m)) => {
            if m.uid() == crate::sys::own_ids().0 && !cut_off {
                // serve's own (pulled back from a zmag): only its group and mode are open.
                return close(&dir).map(|()| true);
            }
            // It is committed: a second name is said, and does not keep it open.
            if let Err(e) = one_name_each(&dir) {
                log.warn("system", &format!("mag {folder}: {}", e.msg()));
            }
            move_contents(&dir, mags, folder)?;
        }
        Ok(_) => return Ok(false),
        Err(_) if cut_off => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => crate::bail!("cannot look at {}: {e}", dir.display()),
    }
    close(&half)?;
    std::fs::rename(&half, &dir).ctx(format!("cannot move {} into place", half.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000a2";

    fn mode(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().mode() & 0o7777
    }

    /// An uploaded folder: one clip, a card.
    fn upload(s: &testkit::Server) -> PathBuf {
        let dir = crate::layout::CLIENT_SPOOL.at(&s.cfg).join("dit-a").join(testkit::folder(M));
        std::fs::create_dir_all(dir.join("A")).unwrap();
        std::fs::write(dir.join("A/C1.MP4"), b"one").unwrap();
        std::fs::write(dir.join("magcard.txt"), b"card").unwrap();
        dir
    }

    #[test]
    fn an_upload_is_moved_into_a_folder_of_serves_own_and_a_cut_off_move_goes_on() {
        let s = testkit::server("seal-take");
        let (mags, folder) = (&s.cfg.paths.mags, testkit::folder(M));
        let from = upload(&s);
        // An earlier move was cut off: one entry is there already, one is there in an old version.
        let half = place(mags, &folder);
        std::fs::create_dir(&half).unwrap();
        std::fs::write(half.join("other.txt"), b"moved before").unwrap();
        std::fs::create_dir(half.join("A")).unwrap();
        let ino = std::fs::metadata(from.join("A/C1.MP4")).unwrap().ino();
        let to = take_in(&from, mags, &folder).unwrap();
        assert_eq!((to.clone(), mode(&to)), (half, 0o700));
        assert!(!from.exists());
        assert_eq!(std::fs::metadata(to.join("A/C1.MP4")).unwrap().ino(), ino, "moved, not copied");
        assert!(to.join("other.txt").is_file() && to.join("magcard.txt").is_file());
        close(&to).unwrap();
        assert_eq!(mode(&to), 0o750);
    }

    #[test]
    fn an_upload_with_a_file_of_two_names_is_refused_before_anything_moves() {
        let s = testkit::server("seal-link");
        let from = upload(&s);
        std::fs::hard_link(from.join("A/C1.MP4"), from.parent().unwrap().join("kept")).unwrap();
        let e = take_in(&from, &s.cfg.paths.mags, &testkit::folder(M)).unwrap_err().to_string();
        assert!(e.contains("C1.MP4 has a second name"), "{e}");
        assert!(from.join("magcard.txt").is_file() && !place(&s.cfg.paths.mags, &testkit::folder(M)).exists());
    }

    #[test]
    fn mags_from_before_are_sealed_once_at_the_start_and_unknown_folders_are_left() {
        let s = testkit::server("seal-old");
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        let open = std::fs::Permissions::from_mode(0o2777);
        std::fs::set_permissions(&dir, open.clone()).unwrap();
        let orphan = s.cfg.paths.mags.join("20261201_cce28b9f-0000-4000-8000-0000000000ff");
        std::fs::create_dir(&orphan).unwrap();
        std::fs::set_permissions(&orphan, open).unwrap();
        // A folder of another account, which only root can make in a test.
        if crate::sys::is_root() {
            std::os::unix::fs::chown(&dir, Some(4242), Some(4242)).unwrap();
        }
        seal_committed(&s.cfg, &s.db, &s.log);
        let (uid, gid) = crate::sys::own_ids();
        let m = std::fs::metadata(&dir).unwrap();
        assert_eq!((m.uid(), m.gid(), m.mode() & 0o7777), (uid, gid, 0o750));
        assert_eq!(std::fs::read(dir.join("A/C1.MP4")).unwrap(), b"one");
        assert_eq!(mode(&orphan), 0o2777, "not in the database: not touched");
        // Cut off between the move and the rename: the next start finishes it.
        std::fs::rename(&dir, place(&s.cfg.paths.mags, &testkit::folder(M))).unwrap();
        seal_committed(&s.cfg, &s.db, &s.log);
        assert!(dir.join("A/C1.MP4").is_file());
        let text = testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(text.matches("1 mag folder(s) sealed").count(), 2, "{text}");
        seal_committed(&s.cfg, &s.db, &s.log);
        assert_eq!(testkit::log_text(&s.cfg.paths.logs), text, "nothing left to seal, nothing said");
    }
}
