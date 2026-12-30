//! The root helper's verbs for read access (PLAN.md D36, docs/app-access.md §2–§3):
//!
//! `<folders>`: <mags> <incoming> <proxies> <bins> <db> <logs> <config> <event folder>|-
//!
//!   readers-add <account> general|people <folders>
//!       everything `readers-setup` does, then the account into the group magvault-readers;
//!       with `people` also into magvault-library (the catalogue with the names of people),
//!       with `general` out of it. An account that writes anything of Magvault's is refused.
//!   readers-remove <account> <event folder>|-
//!       out of both groups, and without the right to ask for cold mags
//!   readers-pulls …                         that right: see `pull_rights.rs`
//!   readers-setup <folders>
//!       makes the two groups, and lets them read what is there: an ACL entry on every mag,
//!       proxy and export, and its default for what is made later. The uploads,
//!       the database, the logs, the config and `.magvault/` in a mag get an entry that keeps
//!       the readers out, whatever others may. The two catalogue
//!       folders get their groups. Running it again changes nothing that is right.
//!
//! The folders must be the caller's own, named without a link. Below them only files of the
//! caller and of the upload accounts are changed. Every step is taken through open handles
//! (`shared/reader_access.rs`), so nobody can swap a file for a link meanwhile.

use super::reader_access::{
    is_client_account, names, open_below, refusal, valid_account, Walk, Walked, LIBRARY_GROUP, READERS_GROUP,
    READER_USER,
};
use super::setup_rules::{shut_above, ACCOUNT, ADMINS};
use super::zmag_rules::{valid_mag_folder, STEP};
use super::{cmd, die, sys, tool, Cmd, TOOL_PATH};
use std::fs::File;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// A tool's output; `None` when it says no (an account or a group that is not there).
pub(super) fn ask(name: &str, args: &[&str]) -> Option<String> {
    let out = Cmd::new(tool(name))
        .args(args)
        .clear_env()
        .env("PATH", TOOL_PATH)
        .c_locale()
        .timeout(cmd::QUICK)
        .output()
        .unwrap_or_else(|e| die(&format!("cannot run {name}: {}", e.msg())));
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Run a tool that changes accounts or groups: its own words only when it fails.
pub(super) fn change(name: &str, args: &[&str]) {
    if ask(name, args).is_none() {
        die(&format!("{name} {} failed", args.join(" ")));
    }
}

/// The `n`th field of a line of `getent`, as a number.
fn id_field(line: &str, n: usize) -> Option<u32> {
    line.split(':').nth(n)?.parse().ok()
}

pub(super) fn uid_of(account: &str) -> Option<u32> {
    id_field(&ask("getent", &["passwd", account])?, 2)
}

/// The group's id; the group is made when it is not there.
pub(super) fn group(name: &str) -> u32 {
    let there = || ask("getent", &["group", name]).and_then(|l| id_field(&l, 2));
    if let Some(gid) = there() {
        return gid;
    }
    change("groupadd", &["-f", "--system", name]);
    println!("{STEP}the group {name} made");
    there().unwrap_or_else(|| die(&format!("the group {name} was not made")))
}

/// serve's account: the one that called sudo, or the one that a server's administrator acts
/// for (PLAN.md D68).
pub(super) fn caller() -> u32 {
    acting_for().map_or_else(|| sudo_id("SUDO_UID"), |(uid, _)| uid)
}

pub(super) fn caller_group() -> u32 {
    acting_for().map_or_else(|| sudo_id("SUDO_GID"), |(_, gid)| gid)
}

fn sudo_id(name: &str) -> u32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// The archive's account, when root itself or one of its administrators calls.
fn acting_for() -> Option<(u32, u32)> {
    let who = std::env::var("SUDO_USER").unwrap_or_default();
    if !(who.is_empty() || who == "root") {
        let admins = ask("getent", &["group", ADMINS]).filter(|_| valid_account(&who))?;
        if !member(&admins, &who) {
            return None;
        }
    }
    let account = ask("getent", &["passwd", ACCOUNT])?;
    Some((id_field(&account, 2)?, id_field(&account, 3)?))
}

/// Is this account in the group's line of `getent`?
fn member(group: &str, who: &str) -> bool {
    !who.is_empty() && group.split(':').nth(3).is_some_and(|m| m.split(',').any(|m| m == who))
}

/// The folders of the archive, each open.
struct Roots {
    mags: (File, PathBuf),
    incoming: (File, PathBuf),
    proxies: (File, PathBuf),
    bins: (File, PathBuf),
    /// The database, the logs and the config: no reader enters them.
    private: [(File, PathBuf); 3],
    event_folder: Option<(File, PathBuf)>,
}

/// One of the caller's own folders, named without a link anywhere in its path.
pub(super) fn own_folder(arg: &str) -> (File, PathBuf) {
    folder_of(caller(), "the caller", arg)
}

/// One of the archive's, whoever calls: only for a path that the account itself said, never
/// for one that came with the call. Who updates an older server is no administrator yet.
pub(super) fn archives_folder(arg: &str) -> (File, PathBuf) {
    let account = uid_of(ACCOUNT).unwrap_or_else(|| die(&format!("there is no account {ACCOUNT} here")));
    folder_of(account, ACCOUNT, arg)
}

fn folder_of(owner: u32, whose: &str, arg: &str) -> (File, PathBuf) {
    let path = PathBuf::from(arg);
    let real = std::fs::canonicalize(&path);
    match real {
        Ok(real) if real == path => {}
        Ok(_) => die(&format!("{arg:?} is not a folder's own full path")),
        Err(e) => die(&format!("cannot open {arg:?}: {e}")),
    }
    let f = sys::open_no_link(&path).unwrap_or_else(|e| die(&format!("cannot open {arg}: {e}")));
    match f.metadata() {
        Ok(m) if m.is_dir() && m.uid() == owner => (f, path),
        _ => die(&format!("{arg} is not {whose}'s own folder; nothing was changed")),
    }
}

fn roots(args: &[String]) -> Roots {
    let [mags, incoming, proxies, bins, db, logs, config, event_folder] = args else {
        die("usage: … <mags> <incoming> <proxies> <bins> <db> <logs> <config> <event folder>|-")
    };
    let private = [own_folder(db), own_folder(logs), own_folder(config)];
    // A private folder around one that is read would shut that too.
    for read in [mags, proxies, bins, event_folder] {
        if let Some((_, p)) = private.iter().find(|(_, p)| Path::new(read).starts_with(p)) {
            die(&format!("{read} is inside {}, which readers may not enter; nothing was changed", p.display()));
        }
    }
    Roots {
        private,
        mags: own_folder(mags),
        incoming: own_folder(incoming),
        proxies: own_folder(proxies),
        bins: own_folder(bins),
        event_folder: (event_folder != "-").then(|| own_folder(event_folder)),
    }
}

/// The uids uploads come in as.
fn upload_uids() -> Vec<u32> {
    let all = ask("getent", &["passwd"]).unwrap_or_default();
    all.lines()
        .filter(|l| is_client_account(l.split(':').next().unwrap_or("")))
        .filter_map(|l| id_field(l, 2))
        .collect()
}

/// Let the readers in; what is there and what comes later.
fn setup(r: &Roots) {
    let (readers, library) = (group(READERS_GROUP), group(LIBRARY_GROUP));
    let (serve, uploads) = (caller(), upload_uids());
    let ours = |uid: u32| uid == serve || uploads.contains(&uid);
    let mut walk = Walk::new(readers, &ours);
    if let Err(e) = archive(r, &mut walk) {
        die(&match e.kind() {
            std::io::ErrorKind::Unsupported => {
                "this file system has no ACLs; on ZFS set acltype=posixacl on its dataset, then try again".to_string()
            }
            _ => format!("the readers' access was not set everywhere: {e}; try again"),
        });
    }
    if let Some((dir, shown)) = &r.event_folder {
        for (name, gid) in [("readers", readers), ("library", library)] {
            if let Err(e) = give_group(dir, name, gid) {
                die(&format!("{}/{name} did not get its group: {e}", shown.display()));
            }
        }
    }
    if let Some((dir, shown)) = &r.event_folder {
        if let Err(e) = super::pull_rights::mend(dir, serve, caller_group()) {
            die(&format!("the programs' folders in {}/inbox were not set: {e}", shown.display()));
        }
    }
    let Walked { seen, set, left } = &walk.walked;
    println!("folders and files of the archive looked at: {seen}; ACL entries set: {set}");
    if let Some(first) = left.first() {
        println!("{} left without access, as they are not Magvault's own, the first: {first}", left.len());
    }
    for (_, path) in [&r.mags, &r.proxies, &r.bins].into_iter().chain(r.event_folder.as_ref()) {
        if let Some(shut) = shut_above(path) {
            println!(
                "{} is closed to other accounts, so no reader reaches {}: chmod o+x it",
                shut.display(),
                path.display()
            );
        }
    }
}

fn archive(r: &Roots, walk: &mut Walk) -> std::io::Result<()> {
    // What stays closed first, before anything opens.
    for (dir, shown) in &r.private {
        walk.closed(dir, shown)?;
    }
    let (incoming, shown) = &r.incoming;
    walk.closed(incoming, shown)?;
    below(incoming, shown, walk)?;
    let (mags, shown) = &r.mags;
    walk.folder(mags, shown)?;
    for name in names(mags)?.iter().filter(|n| valid_mag_folder(n)) {
        if let Some(mag) = open_below(mags, name)? {
            walk.tree(&mag, &shown.join(name))?;
        }
    }
    for (dir, shown) in [&r.proxies, &r.bins] {
        walk.tree(dir, shown)?;
    }
    Ok(())
}

/// Every folder of the uploads passes the entry on, so a mag arrives readable; no reader
/// gets below the closed folder above them.
fn below(dir: &File, shown: &Path, walk: &mut Walk) -> std::io::Result<()> {
    walk.later(dir, shown)?;
    for name in names(dir)? {
        let Some(f) = open_below(dir, &name)? else { continue };
        if f.metadata()?.is_dir() {
            below(&f, &shown.join(&name), walk)?;
        }
    }
    Ok(())
}

/// The folder `name` in the event folder, and the files in it, get group `gid`.
fn give_group(dir: &File, name: &str, gid: u32) -> std::io::Result<()> {
    let Some(f) = open_below(dir, name)? else { return Ok(()) };
    let mut all = Vec::new();
    for n in names(&f)? {
        all.extend(open_below(&f, &n)?);
    }
    for one in all.iter().chain([&f]) {
        let m = one.metadata()?;
        if m.uid() == caller() && m.gid() != gid {
            std::os::unix::fs::fchown(one, None, Some(gid))?;
            // A change of group may take setgid away; the group's files need it.
            one.set_permissions(std::fs::Permissions::from_mode(m.mode() & 0o7777))?;
        }
    }
    Ok(())
}

pub(super) fn is_member(account: &str, group: &str) -> bool {
    ask("getent", &["group", group])
        .is_some_and(|l| l.split(':').nth(3).is_some_and(|m| m.split(',').any(|a| a == account)))
}

fn leave(account: &str, group: &str) {
    if is_member(account, group) {
        change("gpasswd", &["-d", account, group]);
        println!("{STEP}{account} taken out of the group {group}");
    }
}

fn add(args: &[String]) {
    let [account, what, folders @ ..] = args else { die("usage: readers-add <account> general|people <folders>…") };
    let people = match what.as_str() {
        "general" => false,
        "people" => true,
        _ => die("say general or people"),
    };
    if !valid_account(account) {
        die(&format!("{account:?} is not an account name"));
    }
    let roots = roots(folders);
    let remote = account == READER_USER;
    if remote {
        remote_account(&roots);
    }
    let Some(uid) = uid_of(account) else { die(&format!("there is no account {account} on this machine")) };
    let groups = ask("id", &["-nG", account]).unwrap_or_else(|| die(&format!("cannot read the groups of {account}")));
    if let Some(why) = refusal(account, uid, &groups.split_whitespace().collect::<Vec<_>>(), caller()) {
        die(&why);
    }
    setup(&roots);
    if remote {
        remote_folders(&roots, uid);
    }
    change("usermod", &["-a", "-G", READERS_GROUP, account]);
    if people {
        change("usermod", &["-a", "-G", LIBRARY_GROUP, account]);
    } else {
        leave(account, LIBRARY_GROUP);
    }
    let catalogue = if people { "the catalogue with the names of people" } else { "the catalogue" };
    println!("{account} may read the mags, the proxies, the exports and {catalogue}, from its next start");
}

/// The shell of a shut account, and the one an SSH forced command needs.
const SHUT: &str = "/usr/sbin/nologin";
const OPEN: &str = "/bin/sh";
/// The reader keys' lines for the server log, in the event folder's inbox
/// (`layout::READER_MAILBOX`).
const MAILBOX: &str = ".reader-keys";

/// The one account all reader keys come in as (programs on other machines, D36): made when it
/// is not there. No password, and nothing of its own but the mailbox.
fn remote_account(r: &Roots) {
    if r.event_folder.is_none() {
        die("reader keys need an event folder; set event_folder: in Settings first");
    }
    if uid_of(READER_USER).is_some() {
        change("usermod", &["--shell", OPEN, READER_USER]);
        return;
    }
    reader_account();
}

/// Make it.
pub(super) fn reader_account() {
    let what = ["--system", "--user-group", "--no-create-home", "--home-dir", "/", "--shell", OPEN];
    // `*`: no password fits, and sshd does not call the account locked.
    change("useradd", &[&what[..], &["--password", "*", "--comment", "Magvault reader keys", READER_USER]].concat());
    println!("{STEP}the account {READER_USER} made");
}

/// What only that account gets: its mailbox, and the event files to read.
fn remote_folders(r: &Roots, uid: u32) {
    let Some((dir, shown)) = &r.event_folder else { return };
    let Some(own) = ask("id", &["-g", READER_USER]).and_then(|g| g.parse().ok()) else {
        die(&format!("cannot read the group of {READER_USER}"))
    };
    if let Err(e) = mailbox(dir, uid) {
        die(&format!("{}/inbox/{MAILBOX} was not made: {e}", shown.display()));
    }
    let serve = caller();
    let ours = |u: u32| u == serve;
    // Its own group, so no other account comes in with it, and not the events' group, whose
    // members may write.
    let mut walk = Walk::new(own, &ours);
    let events = open_below(dir, "events").and_then(|e| match e {
        Some(e) => walk.tree(&e, &shown.join("events")),
        None => Err(std::io::ErrorKind::NotFound.into()),
    });
    if let Err(e) = events {
        die(&format!("{}/events cannot be read by {READER_USER}: {e}; start `magvault serve` once", shown.display()));
    }
}

/// The mailbox: the reader account writes it, serve's group reads it and takes things out.
fn mailbox(event_folder: &File, uid: u32) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let inbox = open_below(event_folder, "inbox")?.ok_or(ErrorKind::NotFound)?;
    if let Err(e) = std::fs::create_dir(sys::path_of(&inbox).join(MAILBOX)) {
        if e.kind() != ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    let f = open_below(&inbox, MAILBOX)?.ok_or(ErrorKind::NotFound)?;
    let m = f.metadata()?;
    // One that is not the account's yet is taken only empty: nothing else is handed over.
    if !m.is_dir() || (m.uid() != uid && !names(&f)?.is_empty()) {
        return Err(Error::other("something else is there"));
    }
    std::os::unix::fs::fchown(&f, Some(uid), Some(caller_group()))?;
    f.set_permissions(std::fs::Permissions::from_mode(0o2770))
}

fn remove(args: &[String]) {
    let [account, event_folder] = args else { die("usage: readers-remove <account> <event folder>|-") };
    if !valid_account(account) {
        die(&format!("{account:?} is not an account name"));
    }
    if ![READERS_GROUP, LIBRARY_GROUP].iter().any(|g| is_member(account, g)) {
        die(&format!("{account} has no read access"));
    }
    if event_folder != "-" {
        let (dir, _) = own_folder(event_folder);
        if let Err(e) = super::pull_rights::take(&dir, account, caller()) {
            die(&format!("the right to ask for cold mags was not taken from {account}: {e}; nothing else was done"));
        }
    }
    leave(account, LIBRARY_GROUP);
    leave(account, READERS_GROUP);
    if account == READER_USER {
        // Every reader key's forced command runs through the account's shell.
        change("usermod", &["--shell", SHUT, account]);
        println!("no reader key can log in any more; a copy that runs goes on to its end");
        return;
    }
    println!("{account} has no read access any more, from its next start; stop it if it runs now");
}

/// A readers verb; `false` when `verb` is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    match verb {
        "readers-add" => add(args),
        "readers-remove" => remove(args),
        "readers-pulls" => super::pull_rights::pulls(args),
        "readers-setup" => setup(&roots(args)),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_named_member_of_the_admins_acts_for_the_archive() {
        let line = "magvault-admins:x:987:anna,joanna";
        assert!(member(line, "anna") && member(line, "joanna"));
        assert!(!member(line, "ann") && !member("magvault-admins:x:987:", "") && !member(line, "magvault"));
    }

    #[test]
    fn getent_lines_are_read_by_field_and_a_shut_folder_above_is_found() {
        assert_eq!(id_field("speciesnet:x:1200:1200::/srv/x:/usr/sbin/nologin", 2), Some(1200));
        assert_eq!(id_field("magvault-readers:x:990:a,b", 2), Some(990));
        assert_eq!(id_field("short", 2), None);
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/readers-shut-{}", std::process::id()));
        let at = top.join("shut/mags");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::set_permissions(top.join("shut"), std::fs::Permissions::from_mode(0o750)).unwrap();
        let found = shut_above(&at).unwrap();
        // The first from the top: a build folder of a private account comes before it.
        assert!(found == top.join("shut") || top.starts_with(&found), "{found:?}");
        let _ = std::fs::remove_dir_all(&top);
    }
}
