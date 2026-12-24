//! Read access for other programs on this machine (PLAN.md D36, docs/app-access.md §2–§3):
//! the two groups, who may not be in them, and the ACL entries that let the readers in. The
//! root helper sets them on what is there; serve checks each new mag with the same walk.
//!
//! A reader gets read and list, never more. It is kept out of the uploads (`incoming`) and
//! of `.magvault/` in a mag by an entry that gives nothing.
//!
//! Every folder and file is opened below its parent's open handle and never through a link,
//! as part of what is walked belongs to the upload account, and the helper is root.

use super::acl::{group_gives, set_group, Which};
use crate::sys;
use std::fs::File;
use std::io::Result;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// Programs that read the mags, the proxies, the exports and the general catalogue.
pub const READERS_GROUP: &str = "magvault-readers";
/// Readers that also read the catalogue with the names of people.
pub const LIBRARY_GROUP: &str = "magvault-library";
/// The senders in the event folder's inbox that are roles (PLAN.md D42): no program and no
/// client key takes these names.
pub const ROLES: [&str; 2] = ["admin", "producer"];
/// Groups that write something of Magvault's: their members are never readers.
const WRITING: [&str; 5] =
    ["magvault-spool", "magvault-producer", "magvault-producers", "magvault-admins", "magvault-bins"];
/// The account all client keys come in as, and the start of the accounts of single keys.
const CLIENT_USER: &str = "magvaultclient";
const KEY_USERS: &str = "mg_";
/// The account all reader keys come in as (programs on other machines). The helper makes it.
pub const READER_USER: &str = "magvaultreader";

/// Magvault's own folder in a mag (card backups).
const INTERNAL: &str = ".magvault";

/// Read, for a file; read and enter, for a folder.
const FILE: u16 = 4;
const FOLDER: u16 = 5;
const NOTHING: u16 = 0;

/// An account's name: what `getent` and `usermod` are given.
pub fn valid_account(name: &str) -> bool {
    let b = name.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && (b[0].is_ascii_lowercase() || b[0] == b'_')
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
}

/// Is this one of the accounts uploads come in as?
pub fn is_client_account(name: &str) -> bool {
    name == CLIENT_USER || name.starts_with(KEY_USERS)
}

/// Why an account may not read as another program does. `serve`: serve's own uid.
pub fn refusal(name: &str, uid: u32, groups: &[&str], serve: u32) -> Option<String> {
    if uid == 0 || uid == serve {
        return Some(format!("{name} can write everything of Magvault's; a reader has its own account"));
    }
    if is_client_account(name) {
        return Some(format!("{name} is the account clients upload with; a reader has its own account"));
    }
    let writes = groups.iter().find(|g| WRITING.contains(g))?;
    Some(format!("{name} is in the group {writes}, which writes; a reader only reads"))
}

/// What a walk did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Walked {
    /// Folders and files looked at.
    pub seen: u64,
    /// Entries set.
    pub set: u64,
    /// Left without access: not Magvault's, or a file with a second name.
    pub left: Vec<String>,
}

/// A walk that lets the group in.
pub struct Walk<'a> {
    pub gid: u32,
    /// Whose files may be changed. Another account's are named in `left`.
    pub ours: &'a dyn Fn(u32) -> bool,
    pub walked: Walked,
}

impl<'a> Walk<'a> {
    pub fn new(gid: u32, ours: &'a dyn Fn(u32) -> bool) -> Walk<'a> {
        Walk { gid, ours, walked: Walked::default() }
    }

    /// The group may read `dir` and everything in it, now and what is made in it later.
    ///
    /// # Errors
    /// A folder that cannot be read, or ACLs that cannot be set.
    pub fn tree(&mut self, dir: &File, shown: &Path) -> Result<()> {
        self.folder(dir, shown)?;
        for name in names(dir)? {
            let at = shown.join(&name);
            let Some(f) = open_below(dir, &name)? else { continue };
            let m = f.metadata()?;
            if m.is_dir() && name == INTERNAL {
                self.closed(&f, &at)?;
            } else if m.is_dir() {
                self.tree(&f, &at)?;
            } else if m.is_file() {
                self.walked.seen += 1;
                self.entry(&f, &at, Which::Access, FILE)?;
            }
        }
        Ok(())
    }

    /// The group may read and list `dir`, and what is made in it later.
    pub fn folder(&mut self, dir: &File, shown: &Path) -> Result<()> {
        self.walked.seen += 1;
        self.entry(dir, shown, Which::Access, FOLDER)?;
        self.entry(dir, shown, Which::Default, FOLDER)
    }

    /// The group may not enter `dir`, whatever others may.
    pub fn closed(&mut self, dir: &File, shown: &Path) -> Result<()> {
        self.walked.seen += 1;
        self.entry(dir, shown, Which::Access, NOTHING)
    }

    /// What is made in `dir` later starts readable; `dir` itself stays as it is.
    pub fn later(&mut self, dir: &File, shown: &Path) -> Result<()> {
        self.entry(dir, shown, Which::Default, FOLDER)
    }

    fn entry(&mut self, f: &File, shown: &Path, which: Which, perm: u16) -> Result<()> {
        let has = group_gives(f, which, self.gid)?;
        // Inherited `r-x` on a file reads as `r`: the mask holds the rest back.
        if has.is_some_and(|p| p & 5 == perm && p & 2 == 0) {
            return Ok(());
        }
        let m = f.metadata()?;
        if !(self.ours)(m.uid()) || (m.is_file() && m.nlink() > 1) {
            self.walked.left.push(shown.display().to_string());
            return Ok(());
        }
        if set_group(f, which, self.gid, perm)? {
            self.walked.set += 1;
        }
        Ok(())
    }
}

/// The names in an open folder, sorted.
pub fn names(dir: &File) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(sys::path_of(dir))? {
        // A name that is not UTF-8 is not Magvault's: ingest refuses it.
        if let Ok(name) = e?.file_name().into_string() {
            out.push(name);
        }
    }
    out.sort();
    Ok(out)
}

/// `name` in the open folder `dir`, itself: `None` for a link, or when it is gone by now.
pub fn open_below(dir: &File, name: &str) -> Result<Option<File>> {
    match sys::open_no_link(&sys::path_of(dir).join(name)) {
        Ok(f) => Ok(Some(f)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound || sys::is_link_error(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_that_writes_or_uploads_is_never_a_reader() {
        let r = |name: &str, uid, groups: &[&str]| refusal(name, uid, groups, 1001);
        assert_eq!(r("speciesnet", 1200, &["speciesnet", "video"]), None);
        assert_eq!(r("speciesnet", 1200, &["speciesnet", "magvault-readers", "magvault-scripts"]), None);
        for (name, uid, groups) in [
            ("root", 0, &["root"][..]),
            ("magvault", 1001, &["magvault"]),
            ("magvaultclient", 1100, &["magvaultclient"]),
            ("mg_dit-a", 1101, &["mg_dit-a"]),
            ("someone", 1102, &["someone", "magvault-spool"]),
            ("someone", 1102, &["magvault-bins"]),
        ] {
            assert!(r(name, uid, groups).is_some(), "{name} {groups:?}");
        }
        assert!(valid_account("speciesnet") && valid_account("_app-2"));
        for bad in ["", "-x", "a b", "A", "a;b", "0x", &"a".repeat(33)] {
            assert!(!valid_account(bad), "{bad:?}");
        }
    }

    #[test]
    fn a_walk_lets_the_group_in_but_not_through_links_or_into_the_internal_folder() {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/reader-walk-{}", std::process::id()));
        let dir = top.join("mag");
        std::fs::create_dir_all(dir.join("A")).unwrap();
        std::fs::create_dir_all(dir.join(INTERNAL)).unwrap();
        for f in ["A/C1.MP4", "A/two", ".magvault/old", "../outside"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        std::fs::hard_link(dir.join("A/two"), top.join("second")).unwrap();
        std::os::unix::fs::symlink(top.join("outside"), dir.join("link")).unwrap();
        let gives = |p: &str| group_gives(&File::open(dir.join(p)).unwrap(), Which::Access, 4242).unwrap();
        let open = File::open(&dir).unwrap();
        if set_group(&open, Which::Access, 1, 0).is_err() {
            return; // no ACLs on this file system
        }
        let mine = sys::own_ids().0;
        let ours = |uid| uid == mine;
        let mut w = Walk::new(4242, &ours);
        w.tree(&open, &dir).unwrap();
        assert_eq!((gives(""), gives("A"), gives("A/C1.MP4")), (Some(5), Some(5), Some(4)));
        assert_eq!(gives(INTERNAL), Some(0), "kept out");
        assert_eq!(gives(".magvault/old"), None, "nobody gets there: not looked at");
        assert_eq!(gives("../outside"), None, "a link is not followed");
        assert_eq!(w.walked.left, [dir.join("A/two").display().to_string()], "it has a second name");
        // Again: nothing to set. What is made later is readable at once.
        std::fs::write(dir.join("A/new"), b"x").unwrap();
        let mut again = Walk::new(4242, &ours);
        again.tree(&open, &dir).unwrap();
        assert_eq!((again.walked.set, gives("A/new")), (0, Some(4)));
        // Another account's file is not touched, only named.
        let nobody = |_| false;
        let mut w = Walk::new(4343, &nobody);
        w.tree(&open, &dir).unwrap();
        assert!(w.walked.set == 0 && !w.walked.left.is_empty());
        let _ = std::fs::remove_dir_all(&top);
    }
}
