//! `magvault bins grant` (PLAN.md D38): the group `magvault-bins` may read and delete the
//! exports in the bins. The bins folder gets `group:magvault-bins:rwx` and its default entry,
//! so every export folder made there later inherits it; the exports already there get it
//! too: their folders `rwx` with the default entry, their files read only (they are 0640).
//! The group is made when this runs as root (Phase 9's install will); otherwise the admin is
//! asked to make it. A step that cannot be done fails the command, saying what is left.

use crate::cmd::Cmd;
use crate::error::{Error, ErrorKind, Result};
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
    // The exports made before: read for their files, read and delete in their folders.
    let exports = folders(bins);
    for x in &exports {
        let read = format!("g:{BINS_GROUP}:rX");
        let files = Cmd::new("setfacl").args(["-R", "-P", "-m", read.as_str()]).arg(x).run();
        files.map_err(|e| Error::new(format!("the ACL on {} was not set: {}", x.display(), e.msg())))?;
        setfacl(&dirs, &folders_in(x))
            .map_err(|e| Error::new(format!("the ACL on the folders of {} was not set: {}", x.display(), e.msg())))?;
    }
    out.push(format!("{} export(s) already in the bins granted too", exports.len()));
    Ok(out)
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

/// A folder and every folder under it, parents first; links are not followed.
fn folders_in(top: &Path) -> Vec<PathBuf> {
    let mut out = vec![top.to_path_buf()];
    let mut i = 0;
    while let Some(dir) = out.get(i).cloned() {
        out.extend(folders(&dir));
        i += 1;
    }
    out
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
    fn every_export_and_its_folders_are_found_parents_first_and_links_are_not_followed() {
        let root = std::env::temp_dir().join(format!("mv-grant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["Cuts/MAG1/A/sub", "Cuts/MAG2", ".exporting-New/MAG3", "elsewhere"] {
            std::fs::create_dir_all(root.join("bins").join(d)).unwrap();
        }
        std::fs::write(root.join("bins/Cuts/exportcard.txt"), "x").unwrap();
        std::os::unix::fs::symlink(root.join("bins/elsewhere"), root.join("bins/Cuts/link")).unwrap();
        let bins = root.join("bins");
        let names: Vec<String> =
            folders(&bins).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, [".exporting-New", "Cuts", "elsewhere"]);
        let rel: Vec<String> = folders_in(&bins.join("Cuts"))
            .iter()
            .map(|p| p.strip_prefix(&bins).unwrap().display().to_string())
            .collect();
        assert_eq!(rel, ["Cuts", "Cuts/MAG1", "Cuts/MAG2", "Cuts/MAG1/A", "Cuts/MAG1/A/sub"], "no link, no file");
        let _ = std::fs::remove_dir_all(&root);
    }
}
