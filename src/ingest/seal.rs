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
/// Before anything is moved: a file of `from` that has a second name (someone could reach it
/// by that one), or a folder serve may not write. Or an entry that cannot be moved.
/// Nothing is left in the sealing place: the client still has the mag and sends it again.
pub fn take_in(from: &Path, mags: &Path, folder: &str) -> Result<PathBuf> {
    let moved = look(from, &crate::sys::writable).and_then(|found| {
        found.movable()?;
        found.one_name_each()?;
        move_contents(from, mags, folder)
    });
    let half = place(mags, folder);
    if moved.is_err() && half.exists() {
        std::fs::remove_dir_all(&half).ctx(format!("cannot remove {}", half.display()))?;
    }
    moved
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
        if e.file_name() == crate::reconcile::BACKUP_DIR && old.is_dir() {
            internal(&old, &new)?;
            continue;
        }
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

/// Magvault's own folder in a mag gets a new folder of serve's own, which no reading program
/// enters (D36): serve may not close one that belongs to the upload account. What a cut-off
/// move brought there already stays.
fn internal(old: &Path, new: &Path) -> Result<()> {
    if !new.is_dir() {
        std::fs::create_dir(new).ctx(format!("cannot create {}", new.display()))?;
    }
    own(new, CHECKING_MODE)?;
    for e in std::fs::read_dir(old).ctx(format!("cannot read {}", old.display()))? {
        let e = e.ctx(format!("cannot read {}", old.display()))?;
        std::fs::rename(e.path(), new.join(e.file_name())).ctx(format!("cannot move {}", e.path().display()))?;
    }
    std::fs::remove_dir(old).ctx(format!("cannot remove {}", old.display()))
}

/// `dir` closed to every account but serve's and its group: the last step before a mag
/// folder is renamed into place.
///
/// # Errors
/// The folder is not serve's own.
pub fn close(dir: &Path) -> Result<()> {
    own(dir, SEALED_MODE)
}

/// Magvault's own folder in a mag that came back from a zmag, as serve makes it: no program
/// that reads the archive enters it (D36).
///
/// # Errors
/// The folder is not serve's own.
pub fn close_internal(mag: &Path) -> Result<()> {
    let dir = mag.join(crate::reconcile::BACKUP_DIR);
    if dir.is_dir() {
        own(&dir, CHECKING_MODE)?;
    }
    Ok(())
}

/// serve's own group (a folder made in a setgid one has another) and `mode`.
fn own(dir: &Path, mode: u32) -> Result<()> {
    let (_, gid) = crate::sys::own_ids();
    std::os::unix::fs::chown(dir, None, Some(gid))
        .and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)))
        .ctx(format!("cannot close {}", dir.display()))
}

/// What stands in the way of sealing a folder, by its path in it.
#[derive(Debug, Default, PartialEq, Eq)]
struct Found {
    /// A file with a second name (a hard link), by which it could be changed later.
    second_name: Option<String>,
    /// A folder serve may not write: moving a folder writes in it, so the move would stop there.
    shut: Option<String>,
}

impl Found {
    fn one_name_each(&self) -> Result<()> {
        match &self.second_name {
            Some(f) => crate::bail!("{f} has a second name (a hard link)"),
            None => Ok(()),
        }
    }

    fn movable(&self) -> Result<()> {
        match &self.shut {
            Some(d) => crate::bail!("the folder {d} is not writable by the server's group; send folders as 2770"),
            None => Ok(()),
        }
    }
}

/// Look through everything below `top` before a move. `can_write` is the system's answer.
fn look(top: &Path, can_write: &dyn Fn(&Path) -> bool) -> Result<Found> {
    let mut found = Found::default();
    let mut dirs = vec![top.to_path_buf()];
    let named = |p: &Path| match p.strip_prefix(top) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.display().to_string(),
        _ => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    while let Some(dir) = dirs.pop() {
        if !can_write(&dir) {
            found.shut.get_or_insert_with(|| named(&dir));
        }
        for e in std::fs::read_dir(&dir).ctx(format!("cannot read {}", named(&dir)))? {
            let path = e.ctx(format!("cannot read {}", named(&dir)))?.path();
            let m = std::fs::symlink_metadata(&path).ctx(format!("cannot read {}", named(&path)))?;
            if m.is_dir() {
                dirs.push(path);
            } else if m.nlink() > 1 {
                found.second_name.get_or_insert_with(|| named(&path));
            }
        }
    }
    Ok(found)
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
    let (mut moved, mut closed) = (0, 0);
    for m in &known {
        match seal_one(&cfg.paths.mags, &m.folder, log) {
            Ok(Did::Moved) => moved += 1,
            Ok(Did::Closed) => closed += 1,
            Ok(Did::Nothing) => {}
            Err(e) => log
                .warn("system", &format!("mag {} is not sealed: {}; tried again at the next start", m.folder, e.msg())),
        }
    }
    if moved + closed > 0 {
        let n = moved + closed;
        log.info(
            "system",
            &format!(
                "{folders} sealed ({moved} from the upload account, {closed} of serve's own that others could enter)",
                folders = crate::util::count(n, "mag folder")
            ),
        );
    }
    let known: std::collections::BTreeSet<&str> = known.iter().map(|m| m.folder.as_str()).collect();
    for folder in left_over(cfg, &known) {
        log.warn(
            "system",
            &format!(
                "{SEALING}{folder} in mags/ holds files of an upload that was never committed; it is left as it is"
            ),
        );
    }
}

/// Sealing places that no mag and no upload waiting for its commit accounts for: serve was
/// stopped in the middle of a commit and the request went. Said at every start, never removed.
fn left_over(cfg: &Config, known: &std::collections::BTreeSet<&str>) -> Vec<String> {
    // A spool that cannot be read: nothing can be said of what waits in it.
    let Ok(spool) = std::fs::read_dir(crate::layout::CLIENT_SPOOL.at(cfg)) else { return Vec::new() };
    let clients: Vec<PathBuf> = spool.flatten().map(|e| e.path()).collect();
    let waits = |folder: &str| clients.iter().any(|c| c.join(format!(".{folder}.ready")).exists());
    let Ok(rd) = std::fs::read_dir(&cfg.paths.mags) else { return Vec::new() };
    let mut out: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_prefix(SEALING).map(str::to_string))
        .filter(|f| !known.contains(f.as_str()) && !waits(f))
        .collect();
    out.sort();
    out
}

/// What [`seal_one`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Did {
    /// The mag is sealed already, or not on the server.
    Nothing,
    /// The contents moved out of the upload account's folder.
    Moved,
    /// serve's own folder, closed where it is.
    Closed,
}

/// Seal one committed mag. A mag that cannot be moved whole is not touched.
fn seal_one(mags: &Path, folder: &str, log: &Log) -> Result<Did> {
    let (dir, half) = (mags.join(folder), place(mags, folder));
    let cut_off = half.is_dir();
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() && (cut_off || is_open(&m)) => {
            if m.uid() == crate::sys::own_ids().0 && !cut_off {
                // serve's own (pulled back from a zmag): only its group and mode are open.
                return close(&dir).map(|()| Did::Closed);
            }
            let found = look(&dir, &crate::sys::writable)?;
            found.movable()?;
            // It is committed: a second name is said, and does not keep it open.
            if let Err(e) = found.one_name_each() {
                log.warn("system", &format!("mag {folder}: {}", e.msg()));
            }
            move_contents(&dir, mags, folder)?;
        }
        Ok(_) => return Ok(Did::Nothing),
        Err(_) if cut_off => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Did::Nothing),
        Err(e) => crate::bail!("cannot look at {}: {e}", dir.display()),
    }
    close(&half)?;
    std::fs::rename(&half, &dir).ctx(format!("cannot move {} into place", half.display()))?;
    Ok(Did::Moved)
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
        std::fs::create_dir(dir.join(".magvault")).unwrap();
        std::fs::write(dir.join(".magvault/magcard.old.backup"), b"old").unwrap();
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
        std::fs::create_dir(half.join(".magvault")).unwrap();
        std::fs::write(half.join(".magvault/first.backup"), b"older").unwrap();
        let ino = std::fs::metadata(from.join("A/C1.MP4")).unwrap().ino();
        let to = take_in(&from, mags, &folder).unwrap();
        assert_eq!((to.clone(), mode(&to)), (half, 0o700));
        assert!(!from.exists());
        assert_eq!(std::fs::metadata(to.join("A/C1.MP4")).unwrap().ino(), ino, "moved, not copied");
        assert!(to.join("other.txt").is_file() && to.join("magcard.txt").is_file());
        assert_eq!(mode(&to.join(".magvault")), 0o700, "no reader sees the old cards");
        assert!(to.join(".magvault/magcard.old.backup").is_file() && to.join(".magvault/first.backup").is_file());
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
    fn a_folder_serve_may_not_write_is_named_before_anything_moves() {
        // Root may write anywhere, so the system's answer is given here.
        let s = testkit::server("seal-shut");
        let from = upload(&s);
        let found = look(&from, &|p| !p.ends_with("A")).unwrap();
        assert_eq!(found, Found { second_name: None, shut: Some("A".into()) });
        let e = found.movable().unwrap_err().to_string();
        assert_eq!(e, "the folder A is not writable by the server's group; send folders as 2770");
        assert_eq!(look(&from, &|_| true).unwrap(), Found::default());
    }

    #[test]
    fn a_refused_upload_leaves_no_sealing_place_and_one_nobody_claims_is_said() {
        let s = testkit::server("seal-left");
        let (mags, folder) = (&s.cfg.paths.mags, testkit::folder(M));
        let from = upload(&s);
        // Files an earlier, cut-off move brought there: refused with the upload.
        std::fs::create_dir(place(mags, &folder)).unwrap();
        std::fs::write(place(mags, &folder).join("half"), b"x").unwrap();
        // While its request waits it is not left over; without one it is.
        let ready = from.parent().unwrap().join(format!(".{folder}.ready"));
        std::fs::write(&ready, b"").unwrap();
        seal_committed(&s.cfg, &s.db, &s.log);
        assert_eq!(testkit::log_text(&s.cfg.paths.logs), "");
        std::fs::remove_file(&ready).unwrap();
        seal_committed(&s.cfg, &s.db, &s.log);
        let text = testkit::log_text(&s.cfg.paths.logs);
        assert!(text.contains(&format!(".sealing-{folder} in mags/ holds files of an upload that was never committed")));
        assert!(place(mags, &folder).join("half").is_file(), "never removed");
        std::fs::hard_link(from.join("A/C1.MP4"), from.join("two")).unwrap();
        assert!(take_in(&from, mags, &folder).is_err());
        assert!(!place(mags, &folder).exists());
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
        assert_eq!(text.matches("1 mag folder sealed").count(), 2, "{text}");
        seal_committed(&s.cfg, &s.db, &s.log);
        assert_eq!(testkit::log_text(&s.cfg.paths.logs), text, "nothing left to seal, nothing said");
    }
}
