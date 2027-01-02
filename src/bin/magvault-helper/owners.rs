//! The files of a pool that comes from another server are handed to this computer's accounts
//! (PLAN.md D19, D69). Files carry numbers, not names, and the same account has another
//! number on every computer. The pool's record (`shared/server_record.rs`) says which was
//! whose; the people with access keep theirs, so their accounts are made first (`access.rs`).
//! What is nobody's of Magvault's becomes the archive's, and its entries in ACLs go:
//! that number may be anybody here.
//!
//! It may stop at any file and be run again. One pass does when no number changes hands;
//! else a pass to numbers nobody has, and a second to the right ones, with the pass kept on
//! the pool ([`PASS_PROP`]) so a second pass is never taken for a first.

use super::access::{bring, CLIENTS};
use super::acl::{renumber, Which};
use super::moved::read_record;
use super::reader_access::{names, open_below, LIBRARY_GROUP, READERS_GROUP, READER_USER};
use super::readers::{ask, group, reader_account, uid_of};
use super::rules::devices_of;
use super::server_record::{FILE, GROUPS, USERS};
use super::setup_rules::{config_dir, ACCOUNT, EXPORTS, HOME};
use super::zmag::capture;
use super::zmag_rules::STEP;
use super::{die, read, run, sys};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Result;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

const PASS_PROP: &str = "magvault:owners";
/// Numbers no account has: a pass may leave files under them for a moment.
const BETWEEN: u32 = 3_000_000_000;

type Numbers = BTreeMap<u32, u32>;

/// Old number to new, for accounts or for groups.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Map {
    to: Numbers,
    /// What a number that is nobody's of Magvault's becomes.
    rest: u32,
}

impl Map {
    /// Some new number is another's old one: one pass, begun again, would mix them.
    fn crosses(&self) -> bool {
        self.to.iter().any(|(old, new)| old != new && self.to.contains_key(new))
    }

    fn known(&self, id: u32) -> bool {
        id == 0 || id >= BETWEEN || self.to.contains_key(&id) || self.to.values().any(|v| *v == id)
    }

    /// The number a file's owner has after this pass.
    fn owner(&self, pass: &Pass, id: u32) -> u32 {
        match self.known(id) {
            true => pass.of(self, id),
            false => self.rest,
        }
    }

    /// The number of an ACL's entry; a stranger has none.
    fn entry(&self, pass: &Pass, id: u32) -> Option<u32> {
        self.known(id).then(|| pass.of(self, id))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    Whole,
    Away,
    Back,
}

impl Pass {
    fn of(self, map: &Map, id: u32) -> u32 {
        let new = |id: u32| map.to.get(&id).copied();
        match self {
            Pass::Whole => new(id).unwrap_or(id),
            Pass::Away => new(id).map_or(id, |_| BETWEEN + id),
            Pass::Back => id.checked_sub(BETWEEN).and_then(new).unwrap_or(id),
        }
    }
}

struct Walk {
    users: Map,
    groups: Map,
    pass: Pass,
    /// The file systems of the pool: what else is mounted below its folders is somebody else's.
    own: BTreeSet<u64>,
    /// Places where something else is mounted.
    left: BTreeSet<String>,
    changed: u64,
}

impl Walk {
    /// Magvault's two places, each as far as the pool goes.
    fn places(&mut self) {
        for top in [HOME, EXPORTS] {
            let walked =
                sys::open_no_link(Path::new(top)).and_then(|d| match self.own.contains(&d.metadata()?.dev()) {
                    true => self.tree(&d),
                    false => Err(std::io::Error::other("something else is mounted there")),
                });
            if let Err(e) = walked {
                die(&format!("not everything in {top} was handed over: {e}; try again"));
            }
        }
    }

    fn tree(&mut self, dir: &File) -> Result<()> {
        self.one(dir)?;
        for name in names(dir)? {
            let Some(f) = open_below(dir, &name)? else { continue };
            let m = f.metadata()?;
            if !self.own.contains(&m.dev()) {
                self.left.insert(std::fs::read_link(sys::path_of(dir))?.join(&name).display().to_string());
            } else if m.is_dir() {
                self.tree(&f)?;
            } else {
                self.one(&f)?;
            }
        }
        Ok(())
    }

    fn one(&mut self, f: &File) -> Result<()> {
        let m = f.metadata()?;
        let to = (self.users.owner(&self.pass, m.uid()), self.groups.owner(&self.pass, m.gid()));
        let mut changed = to != (m.uid(), m.gid());
        if changed {
            std::os::unix::fs::fchown(f, Some(to.0), Some(to.1))?;
            // A change of owner may take setgid away; the shared folders need it.
            f.set_permissions(std::fs::Permissions::from_mode(m.mode() & 0o7777))?;
        }
        let user = |id: u32| self.users.entry(&self.pass, id);
        let group = |id: u32| self.groups.entry(&self.pass, id);
        changed |= renumber(f, Which::Access, &user, &group)?;
        if m.is_dir() {
            changed |= renumber(f, Which::Default, &user, &group)?;
        }
        self.changed += u64::from(changed);
        Ok(())
    }
}

/// This computer's numbers for the accounts the record names. Those that a server makes when
/// they are first needed are made now.
fn here(names: &[(String, u32)], of: fn(&str) -> Option<u32>, rest: &str) -> Map {
    let to = names.iter().filter_map(|(n, old)| Some((*old, of(n)?))).collect();
    match of(rest) {
        Some(rest) => Map { to, rest },
        None => die(&format!("there is no account {rest:?} on this computer; install magvault-server again")),
    }
}

fn gid_of(name: &str) -> Option<u32> {
    ask("getent", &["group", name])?.split(':').nth(2)?.parse().ok()
}

/// Hand everything below Magvault's two places to this computer's accounts, when the record
/// on the pool is another's.
pub(super) fn hand_over(pool: &str) {
    let config = config_dir();
    let Some(mut record) = read_record(Path::new(&config)).unwrap_or_else(|why| die(&why)) else { return };
    let was = |names: &[(String, u32)], n: &str| names.iter().any(|(name, _)| name == n);
    if was(&record.users, READER_USER) && uid_of(READER_USER).is_none() {
        reader_account();
    }
    let people = bring(Path::new(&config));
    for name in [READERS_GROUP, LIBRARY_GROUP, CLIENTS].into_iter().filter(|n| was(&record.groups, n)) {
        group(name);
    }
    let mut users = here(&record.users, uid_of, ACCOUNT);
    let mut groups = here(&record.groups, gid_of, ACCOUNT);
    for own in [&mut users, &mut groups] {
        own.to.extend(people.iter().map(|u| (u.number, u.number)));
    }
    let (_, begun) = capture("zfs", &["get", "-H", "-o", "value", PASS_PROP, pool]);
    let same = |m: &Map| m.to.iter().all(|(old, new)| old == new);
    // As serve writes it in the record.
    let host = read(Path::new("/proc/sys/kernel/hostname"));
    if begun.trim() == "-" && same(&users) && same(&groups) && record.host == host {
        return;
    }
    let passes: &[Pass] = match begun.trim() {
        "back" => &[Pass::Back],
        _ if users.crosses() || groups.crosses() => &[Pass::Away, Pass::Back],
        _ => &[Pass::Whole],
    };
    strangers_folders(&users);
    let own = devices(pool);
    let (mut changed, mut left) = (0, BTreeSet::new());
    for pass in passes {
        let word = if *pass == Pass::Back { "back" } else { "begun" };
        run("zfs", &["set", &format!("{PASS_PROP}={word}"), pool]);
        let mut walk = Walk {
            users: users.clone(),
            groups: groups.clone(),
            pass: *pass,
            own: own.clone(),
            left: BTreeSet::new(),
            changed: 0,
        };
        walk.places();
        (changed, left) = (walk.changed, walk.left);
    }
    for at in left {
        println!("{STEP}{at} is not on the pool {pool}: what is there stays as it is");
    }
    println!("{STEP}{changed} folders and files of {} were handed to this computer's accounts", record.host);
    let now = |names: &[&str], of: fn(&str) -> Option<u32>| -> Vec<(String, u32)> {
        names.iter().filter_map(|n| Some((n.to_string(), of(n)?))).collect()
    };
    (record.host, record.users, record.groups) = (host, now(&USERS, uid_of), now(&GROUPS, gid_of));
    keep(Path::new(&config), &record.render(), (users.rest, groups.rest));
    run("zfs", &["inherit", PASS_PROP, pool]);
}

fn devices(pool: &str) -> BTreeSet<u64> {
    match std::fs::read_to_string("/proc/self/mountinfo") {
        Ok(text) => devices_of(pool, &text),
        Err(e) => die(&format!("cannot read what is mounted: {e}")),
    }
}

/// A program of the other server may have had a folder in the inbox, under its own account.
/// It is taken away with its answers' when both are empty, so the program can be given its
/// right again here under its new account.
fn strangers_folders(users: &Map) {
    let top = Path::new(HOME).join("event_folder");
    let open = |name: &str| sys::open_no_link(&top.join(name));
    let (Ok(inbox), Ok(answers)) = (open("inbox"), open("answers")) else { return };
    let Ok(all) = names(&inbox) else { return };
    for name in all {
        let Ok(Some(f)) = open_below(&inbox, &name) else { continue };
        if f.metadata().is_ok_and(|m| !users.known(m.uid())) {
            for of in [&answers, &inbox] {
                // ignore: one with something in it stays, and becomes the archive's
                let _ = std::fs::remove_dir(sys::path_of(of).join(&name));
            }
        }
    }
}

/// The record with this computer's numbers, so the next look finds nothing to do.
fn keep(config: &Path, text: &str, (uid, gid): (u32, u32)) {
    let tmp = config.join(format!("{FILE}.new"));
    // ignore: one that was left by a run that stopped; most often there is none
    let _ = std::fs::remove_file(&tmp);
    let written = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).and_then(|mut f| {
        std::io::Write::write_all(&mut f, text.as_bytes())?;
        std::os::unix::fs::fchown(&f, Some(uid), Some(gid))?;
        f.set_permissions(std::fs::Permissions::from_mode(0o640))?;
        std::fs::rename(&tmp, config.join(FILE))
    });
    if let Err(e) = written {
        die(&format!("cannot write {}: {e}; try again", tmp.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(u32, u32)]) -> Map {
        Map { to: pairs.iter().copied().collect(), rest: 990 }
    }

    #[test]
    fn numbers_that_change_hands_go_by_numbers_that_nobody_has() {
        let m = map(&[(996, 990), (990, 995), (980, 980)]);
        assert!(m.crosses() && !map(&[(996, 990), (980, 980)]).crosses());
        let after = |id| m.owner(&Pass::Back, m.owner(&Pass::Away, id));
        assert_eq!((after(996), after(990), after(980), after(0)), (990, 995, 980, 0));
        // Either pass again, over what it did already, changes nothing more.
        for id in [996, 990, 980, 0] {
            let away = m.owner(&Pass::Away, id);
            assert_eq!(m.owner(&Pass::Away, away), away);
            let back = m.owner(&Pass::Back, away);
            assert_eq!(m.owner(&Pass::Back, back), back);
        }
    }

    #[test]
    fn a_strangers_file_becomes_the_archives_and_its_entry_goes() {
        let m = map(&[(996, 990)]);
        assert_eq!((m.owner(&Pass::Whole, 1000), m.entry(&Pass::Whole, 1000)), (990, None));
        assert_eq!((m.owner(&Pass::Whole, 990), m.entry(&Pass::Whole, 996)), (990, Some(990)));
    }

    #[test]
    fn a_walk_that_finds_every_number_right_changes_nothing() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/owners-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/f"), b"x").unwrap();
        let m = std::fs::metadata(&dir).unwrap();
        let same = |id: u32| Map { to: [(id, id)].into(), rest: id };
        let mut w = Walk {
            users: same(m.uid()),
            groups: same(m.gid()),
            pass: Pass::Whole,
            own: [m.dev()].into(),
            left: BTreeSet::new(),
            changed: 0,
        };
        w.tree(&File::open(&dir).unwrap()).unwrap();
        assert_eq!((w.changed, w.left.len()), (0, 0));
        // Of another file system nothing is looked at.
        w.own.clear();
        w.tree(&File::open(&dir).unwrap()).unwrap();
        assert!(w.left.len() == 1 && w.left.iter().all(|at| at.ends_with("/a")), "{:?}", w.left);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
