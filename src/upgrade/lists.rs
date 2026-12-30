//! Letting a computer in needs folders that can keep a list of who may read them (an ACL). The
//! datasets of an older server have that switched off. The account names the folders and tries
//! them out; the root helper switches it on (its `lists.rs`).

use super::Did;
use crate::config::Config;
use crate::error::{Context, Error, Result};
use crate::shared::acl::{set_group, Which};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The folders that who is let in reads and writes, as `access-setup` opens them. Not the
/// settings: the root helper knows whether they stay where they are.
pub fn places(cfg: &Config) -> Vec<PathBuf> {
    let p = &cfg.paths;
    [Some(&p.incoming), p.event_folder.as_ref(), Some(&p.proxies)].into_iter().flatten().cloned().collect()
}

/// Can `folder` keep such a list? Tried on a file of its own, which is taken away again.
///
/// # Errors
/// It cannot, and why.
pub fn tried(folder: &Path) -> Result<()> {
    let why = || format!("{} cannot keep a list of who may read it, which letting people in needs", folder.display());
    let file = crate::textfile::temp_name(&folder.join("try"))?;
    let made = std::fs::File::options().write(true).create_new(true).open(&file).ctx(why())?;
    let set = made.metadata().and_then(|m| set_group(&made, Which::Access, m.gid(), 4));
    std::fs::remove_file(&file).ctx(format!("cannot remove {}", file.display()))?;
    set.map(drop).ctx(why())
}

/// Every one of these can.
///
/// # Errors
/// All that cannot, and why.
pub fn all(folders: &[&Path]) -> Result<Did> {
    let bad: Vec<String> = folders.iter().filter_map(|f| tried(f).err()).map(Error::into_msg).collect();
    if !bad.is_empty() {
        crate::bail!("{}", bad.join("; "));
    }
    Ok(Did::nothing("every folder can say who may read it"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_tried_and_left_as_it_was() {
        let s = crate::testkit::server("upgrade-lists");
        let at = s.root.join("tried");
        std::fs::create_dir_all(&at).unwrap();
        tried(&at).unwrap();
        assert_eq!(std::fs::read_dir(&at).unwrap().count(), 0, "nothing stays");
        assert!(places(&s.cfg).contains(&s.cfg.paths.proxies));
        // The kernel's own: no lists there, and nothing to write.
        let why = all(&[&at, Path::new("/proc")]).unwrap_err().into_msg();
        assert!(why.starts_with("/proc cannot keep a list") && !why.contains("tried"), "{why}");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
