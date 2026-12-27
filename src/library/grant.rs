//! `magvault bins grant` (PLAN.md D38): the group `magvault-bins` may read and delete the
//! exports in the bins. The bins folder gets `group:magvault-bins:rwx` and its default entry,
//! so every export folder made there later inherits it; the exports already there get it
//! too: their folders `rwx` with the default entry, their files read only and 0640. A folder
//! without an export card Magvault reads (an old clip-list export) is named and left alone.
//! The group is made when this runs as root (Phase 9's install will); otherwise the admin is
//! asked to make it. A step that cannot be done fails the command, saying what is left.

use crate::cmd::Cmd;
use crate::error::{Error, ErrorKind, Result};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The group of the people who may take exports from the bins over Samba (D38).
pub const BINS_GROUP: &str = "magvault-bins";

/// `setfacl` takes this many paths at a time.
const CHUNK: usize = 200;

/// Grant the bins and the exports in it; what was done, one line each.
///
/// # Errors
/// The group is not there (and this is not root), or it cannot be made, or `setfacl` is
/// missing or refused (ACLs off on the filesystem): said in the error.
pub fn grant_bins(bins: &Path) -> Result<Vec<String>> {
    let has_group = Cmd::new("getent").args(["group", BINS_GROUP]).run().is_ok();
    let mut out = Vec::new();
    match grant_step(Machine { has_group, root: crate::sys::is_root() }) {
        Grant::AskForGroup => return Err(Error::new(ask_for_group())),
        Grant::MakeGroup => {
            Cmd::new("groupadd")
                .args(["-f", BINS_GROUP])
                .run()
                .map_err(|e| Error::new(format!("the group {BINS_GROUP} was not made: {}", e.msg())))?;
            out.push(format!("the group {BINS_GROUP} made"));
        }
        Grant::SetAcl => {}
    }
    let dirs = format!("g:{BINS_GROUP}:rwx,d:g:{BINS_GROUP}:rwx");
    setfacl(&dirs, std::slice::from_ref(&bins.to_path_buf())).map_err(|e| Error::new(acl_note(bins, Err(e))))?;
    out.push(acl_note(bins, Ok(String::new())));
    // The exports made before (only folders with an export card Magvault reads): read for
    // their files, read and delete in their folders.
    let (exports, others): (Vec<PathBuf>, Vec<PathBuf>) =
        folders(bins).into_iter().partition(|d| super::card::ExportCard::read(d).is_some());
    for x in &exports {
        let (dirs_in, files_in) = tree(x);
        setfacl(&dirs, &dirs_in)
            .map_err(|e| Error::new(format!("the ACL on the folders of {} was not set: {}", x.display(), e.msg())))?;
        // No mask recalculation, then 0640: the group reads and nobody gains execute (an
        // `rX` would give `r-x` where an inherited entry has it).
        let read = format!("g:{BINS_GROUP}:r--");
        setfacl_files(&read, &files_in)
            .map_err(|e| Error::new(format!("the ACL on the files of {} was not set: {}", x.display(), e.msg())))?;
        for f in &files_in {
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(FILE_MODE))
                .map_err(|e| Error::new(format!("cannot set the mode of {}: {e}", f.display())))?;
        }
    }
    out.push(format!(
        "{exports} already in the bins granted too",
        exports = crate::util::count(exports.len(), "export")
    ));
    for o in &others {
        let name = o.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        out.push(format!("{name}: not an export (no export card Magvault reads), left as it is"));
    }
    Ok(out)
}

/// Files of an export: read by the group, as the export worker writes them.
const FILE_MODE: u32 = 0o640;

fn setfacl_files(entry: &str, paths: &[PathBuf]) -> Result<()> {
    for chunk in paths.chunks(CHUNK) {
        Cmd::new("setfacl").args(["-n", "-m", entry]).args(chunk).run()?;
    }
    Ok(())
}

/// Files Magvault just wrote in an export (a mag's copy, the card): where they inherited the
/// bins folder's default entry (`rwx`, held to read by the mask only), the group's entry is
/// set to `r--`, as a grant leaves it, so no later mask change gives the group write. Where
/// the folder has no such entry (no grant yet, no ACLs, no `getfacl`) nothing is done.
///
/// # Errors
/// The entry is there but `setfacl` cannot set it.
pub fn read_only(dir: &Path, files: &[PathBuf]) -> Result<()> {
    let has = Cmd::new("getfacl").args(["-c", "-p", "--"]).arg(dir).run();
    if !has.is_ok_and(|acl| inherits(&acl)) {
        return Ok(());
    }
    setfacl_files(&format!("g:{BINS_GROUP}:r--"), files)
        .map_err(|e| Error::new(format!("cannot make {} read-only for {BINS_GROUP}: {}", dir.display(), e.msg())))
}

/// `getfacl`'s text names the group's default entry: what new files take.
fn inherits(acl: &str) -> bool {
    acl.lines().any(|l| l.trim().starts_with(&format!("default:group:{BINS_GROUP}:")))
}

fn setfacl(entry: &str, paths: &[PathBuf]) -> Result<()> {
    for chunk in paths.chunks(CHUNK) {
        Cmd::new("setfacl").arg("-m").arg(entry).args(chunk).run()?;
    }
    Ok(())
}

/// The folders in `dir`, by name; links are not followed.
fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

/// A folder and every folder under it (parents first), and every file in them; links are
/// neither followed nor listed.
fn tree(top: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut dirs, mut files) = (vec![top.to_path_buf()], Vec::new());
    let mut i = 0;
    while let Some(dir) = dirs.get(i).cloned() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => dirs.push(e.path()),
                Ok(t) if t.is_file() => files.push(e.path()),
                _ => {}
            }
        }
        i += 1;
    }
    files.sort();
    (dirs, files)
}

/// What [`grant_bins`] does first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grant {
    /// No group, and not root: the admin is asked to make it.
    AskForGroup,
    /// No group, as root (the install): made, then the ACL.
    MakeGroup,
    SetAcl,
}

/// What [`grant_bins`] finds on this machine.
#[derive(Debug, Clone, Copy)]
struct Machine {
    has_group: bool,
    root: bool,
}

fn grant_step(m: Machine) -> Grant {
    match (m.has_group, m.root) {
        (true, _) => Grant::SetAcl,
        (false, true) => Grant::MakeGroup,
        (false, false) => Grant::AskForGroup,
    }
}

fn ask_for_group() -> String {
    format!(
        "the group {BINS_GROUP} is not there: `sudo groupadd {BINS_GROUP}`, then `magvault bins grant` again (docs/sop/samba-exports.md); nothing was changed"
    )
}

/// What `setfacl` came to on the bins folder, in one line.
fn acl_note(bins: &Path, r: Result<String>) -> String {
    match r {
        Ok(_) => format!("{}: the group {BINS_GROUP} may read and delete exports (ACL)", bins.display()),
        Err(e) if e.kind() == ErrorKind::ToolMissing => format!(
            "setfacl not found: install the acl package, then `magvault bins grant` again ({BINS_GROUP} has no access to {} yet)",
            bins.display()
        ),
        Err(e) => format!("the ACL on {} was not set ({BINS_GROUP} has no access yet): {}", bins.display(), e.msg()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn granting_the_bins_makes_the_group_only_as_root_and_says_what_is_left() {
        // The steps and notes only: a test never makes a group or sets an ACL here.
        let on = |has_group, root| grant_step(Machine { has_group, root });
        assert_eq!(on(true, false), Grant::SetAcl);
        assert_eq!(on(false, true), Grant::MakeGroup, "the install runs as root");
        assert_eq!(on(false, false), Grant::AskForGroup);
        let ask = ask_for_group();
        assert!(ask.contains("sudo groupadd magvault-bins") && ask.ends_with("nothing was changed"));
        let bins = Path::new("/srv/exports/magvault");
        assert!(acl_note(bins, Ok(String::new())).ends_with("magvault-bins may read and delete exports (ACL)"));
        let missing = Err(Error::with(ErrorKind::ToolMissing, "setfacl not found"));
        assert!(acl_note(bins, missing).contains("install the acl package"));
        let refused = Err(Error::with(ErrorKind::ToolFailed, "setfacl failed (exit 1): Operation not supported"));
        assert!(acl_note(bins, refused).contains("Operation not supported"));
    }

    #[test]
    fn only_a_folder_with_the_groups_default_entry_has_its_new_files_made_read_only() {
        let granted = "user::rwx\ngroup::r-x\ngroup:magvault-bins:rwx\nmask::rwx\nother::---\ndefault:user::rwx\ndefault:group:magvault-bins:rwx\n";
        assert!(inherits(granted));
        assert!(!inherits("user::rwx\ngroup::r-x\ngroup:magvault-bins:rwx\nother::---\n"), "no default entry");
        assert!(!inherits("user::rwx\ngroup::r-x\nother::---\n"));
        // Here there is no getfacl, or no entry: nothing to do, no error.
        let dir = std::env::temp_dir();
        assert!(read_only(&dir, &[]).is_ok());
    }

    #[test]
    fn every_export_and_its_folders_and_files_are_found_and_links_are_not_followed() {
        let root = std::env::temp_dir().join(format!("mv-grant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["Cuts/MAG1/A/sub", "Cuts/MAG2", ".exporting-New/MAG3", "elsewhere"] {
            std::fs::create_dir_all(root.join("bins").join(d)).unwrap();
        }
        for f in ["Cuts/exportcard.txt", "Cuts/MAG1/A/C1.MP4", "Cuts/MAG1/A/sub/C1.XML"] {
            std::fs::write(root.join("bins").join(f), "x").unwrap();
        }
        std::os::unix::fs::symlink(root.join("bins/elsewhere"), root.join("bins/Cuts/link")).unwrap();
        let bins = root.join("bins");
        let names: Vec<String> =
            folders(&bins).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, [".exporting-New", "Cuts", "elsewhere"]);
        let rel = |v: Vec<PathBuf>| -> Vec<String> {
            v.iter().map(|p| p.strip_prefix(&bins).unwrap().display().to_string()).collect()
        };
        let (dirs, files) = tree(&bins.join("Cuts"));
        let mut dirs = rel(dirs);
        dirs[1..3].sort();
        assert_eq!(dirs, ["Cuts", "Cuts/MAG1", "Cuts/MAG2", "Cuts/MAG1/A", "Cuts/MAG1/A/sub"], "no link");
        assert_eq!(rel(files), ["Cuts/MAG1/A/C1.MP4", "Cuts/MAG1/A/sub/C1.XML", "Cuts/exportcard.txt"]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
