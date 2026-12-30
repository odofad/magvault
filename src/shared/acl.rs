//! POSIX ACLs on a folder or a file, set through its open handle (PLAN.md D36): one named
//! group's entry, put in or changed, everything else kept. The kernel's own form of an ACL
//! (the extended attributes `system.posix_acl_access` and `system.posix_acl_default`) is
//! read and written, so no `setfacl` is needed, and never a path that someone could swap for
//! a link between a look and a change.
//!
//! The root helper compiles this file too.

use crate::sys;
use std::fs::File;
use std::io::{Error, ErrorKind, Result};
use std::os::unix::fs::MetadataExt;

/// Which of a folder's two ACLs. A file has only the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// Who may do what with it.
    Access,
    /// What is made in it later starts with.
    Default,
}

impl Which {
    fn attribute(self) -> &'static std::ffi::CStr {
        match self {
            Which::Access => c"system.posix_acl_access",
            Which::Default => c"system.posix_acl_default",
        }
    }
}

const VERSION: u32 = 2;
const NO_ID: u32 = u32::MAX;
// The tags, in the order the kernel wants the entries.
const USER_OBJ: u16 = 0x01;
const USER: u16 = 0x02;
const GROUP_OBJ: u16 = 0x04;
const GROUP: u16 = 0x08;
const MASK: u16 = 0x10;
const OTHER: u16 = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    tag: u16,
    id: u32,
    perm: u16,
}

/// An ACL as the kernel keeps it: its entries, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Acl(Vec<Entry>);

impl Acl {
    /// The three entries a plain mode stands for.
    fn of_mode(mode: u32) -> Acl {
        let e = |tag, shift: u32| Entry { tag, id: NO_ID, perm: (mode >> shift & 7) as u16 };
        Acl(vec![e(USER_OBJ, 6), e(GROUP_OBJ, 3), e(OTHER, 0)])
    }

    fn parse(raw: &[u8]) -> Option<Acl> {
        let (head, rest) = raw.split_at_checked(4)?;
        if u32::from_le_bytes(head.try_into().ok()?) != VERSION || rest.len() % 8 != 0 {
            return None;
        }
        let entry = |b: &[u8]| {
            Some(Entry {
                tag: u16::from_le_bytes(b.get(..2)?.try_into().ok()?),
                perm: u16::from_le_bytes(b.get(2..4)?.try_into().ok()?),
                id: u32::from_le_bytes(b.get(4..)?.try_into().ok()?),
            })
        };
        rest.chunks_exact(8).map(entry).collect::<Option<Vec<_>>>().map(Acl)
    }

    fn render(&self) -> Vec<u8> {
        let mut out = VERSION.to_le_bytes().to_vec();
        for e in &self.0 {
            out.extend(e.tag.to_le_bytes());
            out.extend(e.perm.to_le_bytes());
            out.extend(e.id.to_le_bytes());
        }
        out
    }

    fn perm(&self, tag: u16, id: u32) -> Option<u16> {
        self.0.iter().find(|e| (e.tag, e.id) == (tag, id)).map(|e| e.perm)
    }

    /// What `gid`'s entry gives: its own bits, held back by the mask. `None`: no entry.
    fn gives(&self, gid: u32) -> Option<u16> {
        self.perm(GROUP, gid).map(|p| p & self.perm(MASK, NO_ID).unwrap_or(7))
    }

    /// `gid`'s entry is `perm`. The mask grows only by what that needs, so an entry it holds
    /// back (another group's, inherited too wide) is still held back.
    fn set_group(&mut self, gid: u32, perm: u16) {
        let mask = self.perm(MASK, NO_ID).or(self.perm(GROUP_OBJ, NO_ID)).unwrap_or(0) | perm;
        self.0.retain(|e| (e.tag, e.id) != (GROUP, gid) && e.tag != MASK);
        self.0.push(Entry { tag: GROUP, id: gid, perm });
        self.0.push(Entry { tag: MASK, id: NO_ID, perm: mask });
        self.0.sort();
    }
}

/// Whose numbers an entry's becomes: `None` takes the entry out.
pub type Renumber<'a> = &'a dyn Fn(u32) -> Option<u32>;

impl Acl {
    /// The entries of named accounts and groups under their new numbers.
    fn renumbered(&self, user: Renumber, group: Renumber) -> Acl {
        let one = |e: &Entry| match e.tag {
            USER => user(e.id).map(|id| Entry { id, ..*e }),
            GROUP => group(e.id).map(|id| Entry { id, ..*e }),
            _ => Some(*e),
        };
        let mut all: Vec<Entry> = self.0.iter().filter_map(one).collect();
        all.sort();
        all.dedup_by_key(|e| (e.tag, e.id));
        Acl(all)
    }
}

/// Give the entries of `f`'s ACL new numbers; false when nothing changed.
///
/// # Errors
/// The ACL cannot be read or set.
pub fn renumber(f: &File, which: Which, user: Renumber, group: Renumber) -> Result<bool> {
    let Some(now) = read(f, which)? else { return Ok(false) };
    let new = now.renumbered(user, group);
    if new == now {
        return Ok(false);
    }
    sys::set_attribute(f, which.attribute(), &new.render())?;
    Ok(true)
}

impl Acl {
    /// For a folder that only its owner and its group read: whoever this names may at most
    /// pass through it, and is kept out where this keeps them out. `None`: it names nobody.
    fn passing(&self) -> Option<Acl> {
        let mask = self.perm(MASK, NO_ID).unwrap_or(7);
        let named = self.0.iter().filter(|e| matches!(e.tag, USER | GROUP));
        let named: Vec<Entry> = named.map(|e| Entry { perm: e.perm & mask & 1, ..*e }).collect();
        let mut acl = Acl::of_mode(0o750);
        acl.0.push(Entry { tag: MASK, id: NO_ID, perm: 5 });
        acl.0.extend(&named);
        acl.0.sort();
        (!named.is_empty()).then_some(acl)
    }
}

/// Folder `to` takes the place of `from`: the accounts and groups that `from` names may pass
/// through it, no more, and others nothing. False when `from` names nobody.
///
/// # Errors
/// An ACL cannot be read or set.
pub fn let_pass(from: &File, to: &File, which: Which) -> Result<bool> {
    let Some(acl) = read(from, which)?.and_then(|a| a.passing()) else { return Ok(false) };
    sys::set_attribute(to, which.attribute(), &acl.render())?;
    Ok(true)
}

fn read(f: &File, which: Which) -> Result<Option<Acl>> {
    let Some(raw) = sys::get_attribute(f, which.attribute())? else { return Ok(None) };
    if raw.is_empty() {
        return Ok(None);
    }
    Acl::parse(&raw).map(Some).ok_or_else(|| Error::new(ErrorKind::InvalidData, "an ACL this Magvault cannot read"))
}

/// What the entry of group `gid` gives on `f` (read 4, write 2, enter 1), the mask counted
/// in; `None` without an entry.
///
/// # Errors
/// The ACL cannot be read. A file system without ACLs has none: `None`.
pub fn group_gives(f: &File, which: Which, gid: u32) -> Result<Option<u16>> {
    Ok(read(f, which)?.and_then(|a| a.gives(gid)))
}

/// Give group `gid` exactly `perm` on `f`; false when it has that already.
///
/// # Errors
/// The file system has no ACLs, or this account may not change `f`.
pub fn set_group(f: &File, which: Which, gid: u32, perm: u16) -> Result<bool> {
    let now = read(f, which)?;
    if now.as_ref().is_some_and(|a| a.perm(GROUP, gid) == Some(perm) && a.gives(gid) == Some(perm)) {
        return Ok(false);
    }
    // A default ACL starts as the folder's own access has it, as `setfacl` does.
    let base = match (now, which) {
        (Some(a), _) => Some(a),
        (None, Which::Default) => read(f, Which::Access)?
            .map(|a| Acl(a.0.into_iter().filter(|e| matches!(e.tag, USER_OBJ | GROUP_OBJ | OTHER)).collect())),
        (None, Which::Access) => None,
    };
    let mut acl = match base {
        Some(a) => a,
        None => Acl::of_mode(f.metadata()?.mode()),
    };
    acl.set_group(gid, perm);
    sys::set_attribute(f, which.attribute(), &acl.render())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn e(tag: u16, id: u32, perm: u16) -> Entry {
        Entry { tag, id, perm }
    }

    #[test]
    fn an_entry_is_put_in_and_what_the_mask_holds_back_stays_held_back() {
        let mut a = Acl::of_mode(0o640);
        a.set_group(42, 4);
        assert_eq!(
            a.0,
            [e(USER_OBJ, NO_ID, 6), e(GROUP_OBJ, NO_ID, 4), e(GROUP, 42, 4), e(MASK, NO_ID, 4), e(OTHER, NO_ID, 0)]
        );
        // Another group's rwx, held to read by the mask: still read after this.
        let mut b = Acl(vec![
            e(USER_OBJ, NO_ID, 6),
            e(GROUP_OBJ, NO_ID, 4),
            e(GROUP, 7, 7),
            e(MASK, NO_ID, 4),
            e(OTHER, NO_ID, 0),
        ]);
        b.set_group(42, 4);
        assert_eq!((b.gives(7), b.gives(42), b.gives(99)), (Some(4), Some(4), None));
        b.set_group(42, 0);
        assert_eq!(b.gives(42), Some(0), "an entry that gives nothing: the group is kept out");
        assert_eq!(Acl::parse(&b.render()), Some(b.clone()));
        assert!(b.0.is_sorted());
        for bad in [&b""[..], b"\x01\0\0\0", b"\x02\0\0\0\x01"] {
            assert_eq!(Acl::parse(bad), None);
        }
    }

    #[test]
    fn named_entries_get_their_new_numbers_and_a_stranger_goes() {
        let rest = [e(USER_OBJ, NO_ID, 6), e(GROUP_OBJ, NO_ID, 4), e(MASK, NO_ID, 5), e(OTHER, NO_ID, 0)];
        let mut before = rest.to_vec();
        before.extend([e(USER, 20, 4), e(USER, 30, 5), e(USER, 77, 5), e(GROUP, 20, 5)]);
        before.sort();
        let swap = |id: u32| [(20, 30), (30, 20)].iter().find(|(a, _)| *a == id).map(|(_, b)| *b);
        let after = Acl(before).renumbered(&swap, &|g| Some(g + 1));
        let mut want = rest.to_vec();
        want.extend([e(USER, 20, 5), e(USER, 30, 4), e(GROUP, 21, 5)]);
        want.sort();
        assert_eq!(after.0, want);
    }

    #[test]
    fn who_is_named_may_pass_through_at_most_and_who_is_kept_out_stays_out() {
        let of = |named: &[Entry], mask, others| {
            let mut all =
                vec![e(USER_OBJ, NO_ID, 7), e(GROUP_OBJ, NO_ID, 5), e(MASK, NO_ID, mask), e(OTHER, NO_ID, others)];
            all.extend(named);
            all.sort();
            Acl(all)
        };
        let old = of(&[e(USER, 20, 1), e(USER, 30, 7), e(GROUP, 40, 0), e(GROUP, 50, 5)], 7, 5);
        let new = of(&[e(USER, 20, 1), e(USER, 30, 1), e(GROUP, 40, 0), e(GROUP, 50, 1)], 5, 0);
        assert_eq!(old.passing(), Some(new));
        assert_eq!(of(&[e(USER, 30, 7)], 4, 5).passing(), Some(of(&[e(USER, 30, 0)], 5, 0)), "the mask counts");
        assert_eq!(Acl::of_mode(0o775).passing(), None);
    }

    #[test]
    fn the_kernel_takes_it_and_new_files_start_with_the_default() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/acl-kernel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = File::open(&dir).unwrap();
        match set_group(&d, Which::Access, 4242, 5) {
            Err(e) if e.kind() == ErrorKind::Unsupported => return, // no ACLs on this file system
            r => assert!(r.unwrap()),
        }
        assert!(set_group(&d, Which::Default, 4242, 5).unwrap());
        assert!(!set_group(&d, Which::Default, 4242, 5).unwrap(), "already so");
        assert_eq!(group_gives(&d, Which::Access, 4242).unwrap(), Some(5));
        std::fs::write(dir.join("f"), b"x").unwrap();
        let f = File::open(dir.join("f")).unwrap();
        assert_eq!(group_gives(&f, Which::Access, 4242).unwrap(), Some(4), "never x on a plain file");
        assert_eq!(group_gives(&f, Which::Access, 4243).unwrap(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
