//! The root helper's verbs for the accounts of the people and the shared computers that have
//! access (PLAN.md D32, D72). The names, the numbers and the flags they may have are in
//! `shared/access_rules.rs`; no verb touches another account of the computer.
//!
//! `<folders>`: <config> <where each client uploads> <event folder> <proxies>, each the archive account's own
//!
//!   access-setup <folders>
//!       the group of every client, and what it may read: the two settings files a client's
//!       gate needs, the published lists and the catalogue, the 320p proxies. It writes the
//!       claims of the loggers, and nothing else. And sshd's lines for the accounts: keys
//!       only, asked of Magvault. And the account of the door that a waiting code opens, with
//!       its mailbox.
//!   access-add <account> <number>
//!       the account, with no password. Done already when it is there with that number.
//!       Only when sshd keeps to Magvault's lines, as for a password.
//!   access-computer <account> <label> <folders>
//!       the folders of one of its computers: uploads and requests are the account's, answers
//!       are for it to read. No other client enters them.
//!   access-flags <account> producer|- admin|-
//!       in or out of the two groups; never the last administrator out
//!   access-password <account>
//!       the password on the line of its input that names it (`access_rules::new_password`),
//!       for an administrator: sudo asks for it. Never while sshd could take it, too.
//!   access-logins <account>
//!       everything it runs is ended, but for the login this is asked from: for one of several
//!       computers whose key is gone; the others connect again by themselves
//!   access-gone <account>
//!       out of every group, no login any more, and everything it runs is ended
//!
//! Every folder is reached through open handles (`shared/reader_access.rs`), so nobody can
//! swap one for a link meanwhile.

use super::access_rules::{new_password, parse, password_refusal, valid_account, valid_number, User, FILE};
use super::acl::{set_group, Which};
use super::reader_access::{names, open_below, Walk};
use super::readers::{ask, caller, caller_group, change, group, is_member, own_folder, uid_of};
use super::setup_rules::{config_dir, ADMINS, HOME, PRODUCERS, PROGRAM};
use super::sshd::{keys_only, open_door};
use super::zmag_rules::STEP;
use super::{cmd, die, sys, tool, Cmd, TOOL_PATH};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result};
use std::os::unix::fs::{fchown, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Every account of this kind is in it; what it may read is in [`setup`].
pub(super) const CLIENTS: &str = "magvault-clients";
/// A thousand people are less than this.
const USERS_MAX: u64 = 256 * 1024;
const PASSWORD_LINES: u64 = 4096;
/// The accounts' shell is Magvault itself, which runs a key's own command and no other
/// (`cli/shell.rs`); one that is gone has this.
const SHUT: &str = "/usr/sbin/nologin";
/// The files of the settings that a client's gate reads.
const SETTINGS: [&str; 2] = ["path.conf", "magvault.conf"];
/// A computer's own folders: the account writes them and serve's group; it reads its answers.
const OWN: u32 = 0o2770;
const ANSWERS: u32 = 0o2750;

/// The account that a computer with a waiting code logs in as, once (`src/join/`).
pub(super) const JOIN: &str = "magvault-join";
/// Its two folders, beside the ones of every computer.
const JOIN_FOLDER: &str = ".join";

struct Folders {
    config: (File, PathBuf),
    uploads: (File, PathBuf),
    events: (File, PathBuf),
    proxies: (File, PathBuf),
}

fn folders(args: &[String]) -> Folders {
    let [config, uploads, events, proxies] = args else {
        die("usage: … <config> <uploads> <event folder> <proxies>")
    };
    Folders {
        config: own_folder(config),
        uploads: own_folder(uploads),
        events: own_folder(events),
        proxies: own_folder(proxies),
    }
}

/// A folder or a file that has to be there.
fn there(dir: &File, name: &str) -> Result<File> {
    open_below(dir, name)?.ok_or_else(|| Error::new(ErrorKind::NotFound, format!("there is no {name}")))
}

fn setup(f: &Folders) {
    readied(f);
    if let Err(why) = open_door() {
        die(&why);
    }
}

/// All of it but sshd's part.
fn readied(f: &Folders) {
    let gid = group(CLIENTS);
    if let Err(e) = open_to_clients(f, gid) {
        die(&format!("what every client reads was not set: {e}; try again"));
    }
    if let Err(e) = door(f, gid) {
        die(&format!("the door for new computers was not made: {e}; try again"));
    }
    println!("{STEP}every client may read the settings of its gate, the lists, the catalogue and the proxies");
}

/// The account for a computer that is being let in, and its mailbox: it writes one folder and
/// reads the other, and is in no group.
fn door(f: &Folders, clients: u32) -> Result<()> {
    if uid_of(JOIN).is_none() {
        let of = ["--system", "--user-group", "--no-create-home", "--home-dir", "/", "--shell", PROGRAM];
        change("useradd", &[&of[..], &["--password", "*", "--comment", "Magvault", JOIN]].concat());
        println!("{STEP}the account {JOIN} made");
    }
    let (Some(uid), gid) = (uid_of(JOIN), group(JOIN)) else {
        return Err(Error::other(format!("there is no account {JOIN}")));
    };
    let (inbox, answers) = (there(&f.events.0, "inbox")?, there(&f.events.0, "answers")?);
    old_letters(&inbox, (uid, caller_group()))?;
    old_letters(&answers, (caller(), gid))?;
    own(&inbox, JOIN_FOLDER, (uid, caller_group()), OWN)?;
    not_for_clients(&own(&answers, JOIN_FOLDER, (caller(), gid), ANSWERS)?, clients)
}

/// A mailbox that comes from another computer has other owners, and letters of codes that are
/// over: they go, so that it can be taken.
fn old_letters(dir: &File, (uid, gid): (u32, u32)) -> Result<()> {
    let Some(old) = open_below(dir, JOIN_FOLDER)? else { return Ok(()) };
    let m = old.metadata()?;
    if m.is_dir() && (m.uid(), m.gid()) != (uid, gid) {
        for name in names(&old)? {
            std::fs::remove_file(sys::path_of(&old).join(name))?;
        }
    }
    Ok(())
}

/// What is one computer's, in a folder whose lists every client reads.
fn not_for_clients(dir: &File, clients: u32) -> Result<()> {
    set_group(dir, Which::Access, clients, 0)?;
    set_group(dir, Which::Default, clients, 0).map(drop)
}

fn open_to_clients(f: &Folders, gid: u32) -> Result<()> {
    // Through the folder, without its list of names.
    set_group(&f.config.0, Which::Access, gid, 1)?;
    for name in SETTINGS {
        if let Some(file) = open_below(&f.config.0, name)? {
            set_group(&file, Which::Access, gid, 4)?;
        }
    }
    // To the uploads through the folder of everything that comes in.
    if let Some(above) = f.uploads.1.parent().and_then(Path::to_str) {
        set_group(&own_folder(above).0, Which::Access, gid, 1)?;
    }
    // Sticky: a client of before makes its own folder here, and takes away no other's.
    set_group(&f.uploads.0, Which::Access, gid, 1)?;
    sticky(&f.uploads.0)?;
    let serve = caller();
    let ours = |uid: u32| uid == serve;
    let answers = there(&f.events.0, "answers")?;
    let mut walk = Walk::new(gid, &ours);
    walk.folder(&answers, Path::new("answers"))?;
    for name in names(&answers)? {
        // The lists; the folders in it are each one client's.
        match open_below(&answers, &name)? {
            Some(file) if file.metadata()?.is_file() => drop(set_group(&file, Which::Access, gid, 4)?),
            _ => {}
        }
    }
    let proxies = there(&f.proxies.0, "db")?;
    walk.tree(&proxies, &f.proxies.1.join("db"))?;
    let claims = there(&f.events.0, "claims")?;
    claim_box(&claims, gid)?;
    // Its lock and its folder of old claims, which clients of before may have made.
    for name in names(&claims)? {
        match open_below(&claims, &name)? {
            Some(f) if f.metadata()?.is_dir() => claim_box(&f, gid)?,
            Some(f) => drop(set_group(&f, Which::Access, gid, 6)?),
            None => {}
        }
    }
    Ok(())
}

/// Every client takes, gives back and clears claims in it.
fn claim_box(dir: &File, gid: u32) -> Result<()> {
    set_group(dir, Which::Access, gid, 7)?;
    set_group(dir, Which::Default, gid, 6).map(drop)
}

fn sticky(dir: &File) -> Result<()> {
    let mode = dir.metadata()?.mode() & 0o7777;
    if mode & 0o1000 == 0 {
        dir.set_permissions(std::fs::Permissions::from_mode(mode | 0o1000))?;
    }
    Ok(())
}

/// One of the accounts of this kind that is here; its number.
fn known(account: &str) -> u32 {
    if !valid_account(account) {
        die(&format!("{account:?} is not an account of a person or a computer with access"));
    }
    match uid_of(account) {
        Some(n) if valid_number(n) => n,
        Some(n) => die(&format!("{account} has the number {n}, which is not one of these accounts'")),
        None => die(&format!("there is no account {account} here")),
    }
}

fn add(args: &[String]) {
    let [account, number] = args else { die("usage: access-add <account> <number>") };
    let number = number.parse().ok().filter(|n| valid_number(*n));
    let (true, Some(number)) = (valid_account(account), number) else {
        die("not the name and the number of an account of this kind; nothing was changed")
    };
    if let Err(why) = open_door().and_then(|()| make(account, number)) {
        die(&format!("{why}; nothing was changed"));
    }
    println!("{account} {number}");
}

/// The account with this number, made or there already; or whose the name or the number is.
fn make(account: &str, number: u32) -> std::result::Result<(), String> {
    let n = number.to_string();
    match uid_of(account) {
        Some(there) if there == number => {}
        Some(there) => return Err(format!("{account} is there with the number {there}")),
        None => {
            if ["passwd", "group"].iter().any(|kind| ask("getent", &[kind, &n]).is_some()) {
                return Err(format!("the number {n} is somebody's already"));
            }
            change("groupadd", &["--gid", &n, account]);
            let of = ["--uid", &n, "--gid", &n, "--no-create-home", "--home-dir", "/", "--shell", PROGRAM];
            // `*`: no password fits, and sshd does not call the account locked.
            change("useradd", &[&of[..], &["--password", "*", "--comment", "Magvault", account]].concat());
            println!("{STEP}the account {account} made");
        }
    }
    group(CLIENTS);
    change("usermod", &["--shell", PROGRAM, "-a", "-G", CLIENTS, account]);
    Ok(())
}

/// Those with access on a pool that comes from another server, each with their account here
/// and its old number: what is theirs on the pool stays theirs. One whose number is taken
/// here is said and left out.
pub(super) fn bring(config: &Path) -> Vec<User> {
    let mut all = recorded(config).unwrap_or_else(|why| die(&format!("{why}; nothing was changed")));
    // Somebody who is gone gets no account here.
    all.retain(|u| !u.gone);
    all.retain(|u| match make(&u.account, u.number) {
        Ok(()) => true,
        Err(why) => {
            println!("{STEP}{} has no access here: {why}", u.name);
            false
        }
    });
    all
}

/// `users.txt` of a pool; nobody when it has none.
fn recorded(config: &Path) -> std::result::Result<Vec<User>, String> {
    let mut text = String::new();
    match sys::open_no_link(&config.join(FILE)) {
        Ok(f) => f.take(USERS_MAX).read_to_string(&mut text).map_err(|e| format!("{FILE} cannot be read: {e}"))?,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{FILE} cannot be read: {e}")),
    };
    parse(&text)
}

/// After a move, once the settings are in their place: everybody may do again what they did,
/// and their computers find what they read.
pub(super) fn again() {
    let config = config_dir();
    let all = bring(Path::new(&config));
    if all.is_empty() {
        println!("nobody had an account of their own");
        return;
    }
    let at = ["mags/.incoming/.clients", "event_folder", "proxies"].map(|d| format!("{HOME}/{d}"));
    readied(&folders(&[&[config][..], &at[..]].concat()));
    // An administrator's password is not on the pool, so nobody is the last one with one here.
    for u in &all {
        may(&u.account, [(PRODUCERS, u.producer), (ADMINS, u.admin)]);
    }
    // What is in the way is kept for the screens; it holds up nothing else.
    if let Err(why) = open_door() {
        println!("{STEP}{why}");
    }
    println!("{} with access", all.len());
}

/// A computer's label: the gate's rule for one.
fn valid_label(l: &str) -> bool {
    let first = l.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest = l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    first && rest && l.len() <= 32 && !super::reader_access::ROLES.contains(&l)
}

fn computer(args: &[String]) {
    let [account, label, at @ ..] = args else { die("usage: access-computer <account> <label> <folders>") };
    let number = known(account);
    if !valid_label(label) {
        die(&format!("{label:?} is not a computer's label"));
    }
    let f = folders(at);
    let made = (|| {
        let (inbox, answers) = (there(&f.events.0, "inbox")?, there(&f.events.0, "answers")?);
        own(&f.uploads.0, label, (number, caller_group()), OWN)?;
        own(&inbox, label, (number, caller_group()), OWN)?;
        let mine = own(&answers, label, (caller(), number), ANSWERS)?;
        not_for_clients(&mine, group(CLIENTS))
    })();
    match made {
        Ok(()) => println!("{STEP}{label} has its folders, for {account}"),
        Err(e) => die(&format!("the folders of {label} were not made: {e}; try again")),
    }
}

/// `dir/name`, a folder of this owner, group and mode. One that is somebody else's is taken
/// only empty: nothing of one client's is handed to another.
fn own(dir: &File, name: &str, (uid, gid): (u32, u32), mode: u32) -> Result<File> {
    match std::fs::create_dir(sys::path_of(dir).join(name)) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let f = there(dir, name)?;
    let m = f.metadata()?;
    if !m.is_dir() || ((m.uid(), m.gid()) != (uid, gid) && !names(&f)?.is_empty()) {
        return Err(Error::other(format!("{name} is another's already")));
    }
    fchown(&f, Some(uid), Some(gid))?;
    f.set_permissions(std::fs::Permissions::from_mode(mode))?;
    Ok(f)
}

fn flags(args: &[String]) {
    let [account, producer, admin] = args else { die("usage: access-flags <account> producer|- admin|-") };
    known(account);
    let on = |word: &str, is: &str| match word {
        "-" => false,
        w if w == is => true,
        _ => die("usage: access-flags <account> producer|- admin|-"),
    };
    let (producer, admin) = (on(producer, "producer"), on(admin, "admin"));
    if !admin {
        keep_one_admin(account);
    }
    if !admin && is_member(account, ADMINS) {
        no_password(account);
    }
    may(account, [(PRODUCERS, producer), (ADMINS, admin)]);
}

/// In each group, or out of it.
fn may(account: &str, groups: [(&str, bool); 2]) {
    for (name, wanted) in groups {
        if wanted {
            join(account, name);
        } else {
            leave(account, name);
        }
    }
}

fn join(account: &str, name: &str) {
    if !is_member(account, name) {
        group(name);
        change("gpasswd", &["-a", account, name]);
        println!("{STEP}{account} is in {name}");
    }
}

fn leave(account: &str, name: &str) {
    if is_member(account, name) {
        change("gpasswd", &["-d", account, name]);
        println!("{STEP}{account} is not in {name}");
    }
}

/// Only somebody who runs this server needs one. It is never in an argument, where every
/// program here could read it.
fn password(args: &[String]) {
    let [account] = args else { die("usage: access-password <account> (the password on stdin)") };
    known(account);
    if !is_member(account, ADMINS) {
        die(&format!("{account} is no administrator, and needs no password"));
    }
    if let Err(why) = keys_only(account) {
        die(&format!("{why}; no password was set"));
    }
    let mut given = String::new();
    if let Err(e) = std::io::stdin().lock().take(PASSWORD_LINES).read_to_string(&mut given) {
        die(&format!("the new password was not read: {e}"));
    }
    let new = new_password(&given).unwrap_or_else(|| die("no new password was given; nothing was changed"));
    if let Some(why) = password_refusal(new) {
        die(&format!("{why}; nothing was changed"));
    }
    let before = kept(account);
    let set = Cmd::new(tool("chpasswd")).clear_env().env("PATH", TOOL_PATH).c_locale().timeout(cmd::QUICK);
    match set.stdin_bytes(format!("{account}:{new}\n")).output() {
        // Seen, not taken from chpasswd's word: another one is kept now.
        Ok(o) if o.status.success() && kept(account) != before => {}
        _ => die(&format!("the password of {account} was not set")),
    }
    println!("{STEP}{account} has a password for this server");
}

/// What this computer keeps of an account's password, to see that it is another one.
fn kept(account: &str) -> String {
    ask("getent", &["shadow", account])
        .unwrap_or_else(|| die(&format!("the password of {account} cannot be looked at")))
}

/// No password fits any more.
fn no_password(account: &str) {
    change("usermod", &["--password", "*", account]);
}

fn keep_one_admin(account: &str) {
    let line = ask("getent", &["group", ADMINS]).unwrap_or_default();
    if only_member(&line, account) {
        die(&format!("{account} is the only administrator; make another one first"));
    }
}

/// Is `account` the one member of the group's line of `getent`?
fn only_member(line: &str, account: &str) -> bool {
    line.split(':').nth(3).is_some_and(|m| m.split(',').filter(|a| !a.is_empty()).eq([account]))
}

fn gone(args: &[String]) {
    let [account] = args else { die("usage: access-gone <account>") };
    let number = known(account);
    keep_one_admin(account);
    // No new login first, then what runs.
    change("usermod", &["--shell", SHUT, "--password", "*", account]);
    [PRODUCERS, ADMINS, CLIENTS].iter().for_each(|g| leave(account, g));
    let ended = end(number, None).unwrap_or_else(|why| {
        die(&format!("{account} cannot log in any more, but what still runs was not all ended: {why}; try again"))
    });
    println!("{STEP}{account} has no access any more; {ended} programs of theirs were ended");
}

fn logins(args: &[String]) {
    let [account] = args else { die("usage: access-logins <account>") };
    let number = known(account);
    // An administrator who takes one of their own computers away stays at this one.
    let own = match session(Path::new("/proc/self")) {
        Ok(NO_LOGIN) => None,
        Ok(own) => Some(own),
        Err(e) => die(&format!("this login is not known, so nothing was ended: {e}")),
    };
    let ended =
        end(number, own).unwrap_or_else(|why| die(&format!("what {account} runs was not all ended: {why}; try again")));
    println!("{STEP}{ended} programs of {account} were ended");
}

/// The number of a login, for what no login began.
const NO_LOGIN: u32 = u32::MAX;

/// The login a program began with; the kernel keeps it through sudo.
fn session(process: &Path) -> Result<u32> {
    let text = std::fs::read_to_string(process.join("sessionid"))?;
    text.trim().parse().map_err(|_| Error::other("a login could not be read"))
}

/// End every program that began with a login of this account, whatever account it runs as now:
/// the kernel keeps the number through sudo. serve has none. The login `but` stays.
fn end(number: u32, but: Option<u32>) -> Result<usize> {
    let mut ended = std::collections::BTreeSet::new();
    // One that is just starting another is met on the next pass.
    for _ in 0..20 {
        let running = of_login(Path::new("/proc"), number, but)?;
        if running.is_empty() {
            return Ok(ended.len());
        }
        for pid in running {
            sys::signal_process(pid, sys::SIGKILL);
            ended.insert(pid);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(Error::other("a program of theirs is still there"))
}

/// The programs whose login was this account's, and those that run as it; not those of the
/// login `but`.
fn of_login(proc: &Path, number: u32, but: Option<u32>) -> Result<Vec<u32>> {
    let stays = |process: &Path| but.map_or(Ok(false), |but| session(process).map(|s| s == but));
    let mut out = Vec::new();
    for e in std::fs::read_dir(proc)? {
        let e = e?;
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        match login_and_owner(&e.path()).and_then(|of| Ok(of.contains(&number) && !stays(&e.path())?)) {
            Ok(true) => out.push(pid),
            Ok(false) => {}
            // It ended while we looked: ESRCH from the read, or no folder any more.
            Err(e) if e.kind() == ErrorKind::NotFound || e.raw_os_error() == Some(3) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

fn login_and_owner(process: &Path) -> Result<[u32; 2]> {
    let login = std::fs::read_to_string(process.join("loginuid"))?;
    let login = login.trim().parse().map_err(|_| Error::other("a login's number could not be read"))?;
    Ok([login, std::fs::metadata(process)?.uid()])
}

/// An access verb; `false` when `verb` is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    match verb {
        "access-setup" => setup(&folders(args)),
        "access-add" => add(args),
        "access-computer" => computer(args),
        "access-flags" => flags(args),
        "access-password" => password(args),
        "access-logins" => logins(args),
        "access-gone" => gone(args),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_administrator_is_known_from_the_groups_line() {
        assert!(only_member("magvault-admins:x:987:mg_anna", "mg_anna"));
        assert!(!only_member("magvault-admins:x:987:anna,mg_anna", "mg_anna"));
        assert!(!only_member("magvault-admins:x:987:", "mg_anna") && !only_member("", "mg_anna"));
    }

    #[test]
    fn a_computers_label_is_a_folders_name_and_no_role() {
        assert!(valid_label("ws-logging-2") && valid_label("9a"));
        for bad in ["", "-a", "A", "a_b", "../a", "a/b", ".reader-keys", "admin", "producer", &"a".repeat(33)] {
            assert!(!valid_label(bad), "{bad}");
        }
    }

    #[test]
    fn what_a_person_runs_is_found_by_the_login_it_began_with() {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/access-login-{}", std::process::id()));
        for (pid, login) in
            [("10", "40001"), ("13", "40001"), ("11", "4294967295"), ("12", "40002\n"), ("self", "40001")]
        {
            std::fs::create_dir_all(top.join(pid)).unwrap();
            std::fs::write(top.join(pid).join("loginuid"), login).unwrap();
            std::fs::write(top.join(pid).join("sessionid"), pid).unwrap();
        }
        let found = |number, but| {
            let mut all = of_login(&top, number, but).unwrap();
            all.sort_unstable();
            all
        };
        assert_eq!(found(40001, None), [10, 13]);
        assert_eq!(found(40001, Some(13)), [10], "the login that asks stays");
        assert_eq!(found(40002, Some(13)), [12]);
        assert!(of_login(&top.join("none"), 40001, None).is_err(), "never taken for nothing running");
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_folder_that_is_anothers_is_not_taken_over_with_things_in_it() {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/access-own-{}", std::process::id()));
        std::fs::create_dir_all(top.join("full")).unwrap();
        std::fs::write(top.join("full/mag"), b"x").unwrap();
        let dir = sys::open_no_link(&top).unwrap();
        let (uid, gid) = sys::own_ids();
        assert!(own(&dir, "full", (uid + 1, gid), OWN).is_err());
        let f = own(&dir, "new", (uid, gid), OWN).unwrap();
        assert_eq!(f.metadata().unwrap().mode() & 0o7777, OWN);
        assert!(own(&dir, "new", (uid, gid), OWN).is_ok(), "once more");
        std::fs::create_dir(top.join(JOIN_FOLDER)).unwrap();
        std::fs::write(top.join(JOIN_FOLDER).join("a"), b"x").unwrap();
        old_letters(&dir, (uid, gid)).unwrap();
        assert!(top.join(JOIN_FOLDER).join("a").exists(), "of this computer: a code may be waiting");
        old_letters(&dir, (uid + 1, gid)).unwrap();
        assert!(!top.join(JOIN_FOLDER).join("a").exists() && top.join("full/mag").exists());
        std::os::unix::fs::symlink(top.join("full"), top.join("link")).unwrap();
        assert!(own(&dir, "link", (uid, gid), OWN).is_err());
        let _ = std::fs::remove_dir_all(&top);
    }
}
