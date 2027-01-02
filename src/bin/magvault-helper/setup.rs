//! The helper's verbs that set a new server up (PLAN.md D17, D68). The setup screen and
//! `magvault install` run them in this order; each looks first whether it is done already,
//! so all of them may run again, and only the first ever erases anything.
//!
//!   setup-look          what is where the archive goes, seen as root; nothing is changed
//!   setup-pool mirror|raidz1|raidz2|raidz3 <2 to 12 disks, each <name>:<bytes>:<serial>>
//!       one parity group of raw, healthy disks, marked as a server's (`magvault:type`).
//!       Every disk is looked at as for a zmag, and has to be the one that was shown. What can
//!       stop a later step is looked at first (`in_the_way.rs`). Done already when such a pool is there:
//!       then no disk is touched, whatever the arguments say.
//!   setup-folders       the datasets of the server layout, the archive account's; and what
//!                       a pool brings from another server is handed to this one's accounts
//!   setup-settings      `magvault init` as that account, and what an older version's settings
//!                       and database need, as for an older server (`upgrade.rs`)
//!   setup-snapshots     the nightly and the hourly snapshots
//!   setup-door          what the clients' account may read, and sshd asking Magvault for keys
//!   setup-admin [<person>]
//!                       the person who called sudo into the group of the admins; for a call by
//!                       the archive's account, one who administers this computer
//!   setup-people        after a move: the accounts of those with access, with what they may do
//!   setup-start         the file that names the config, and the service, now and at every
//!                       start of the computer
//!
//! A server whose settings are somewhere else is refused by every one: it was set up by hand
//! or by an older version, and its folders stay as they are.

use super::in_the_way::{counted, kept, line_of, missing_accounts, places, AND, CLIENTS, IN_THE_WAY, NOT_ERASED};
use super::readers::{ask, change};
use super::setup_rules::{
    administrators, computer_admins, config_dir, pool_name, read_shown, Dataset, ACCOUNT, ADMINS, DATASETS,
    DRIVES_CHANGED, HAND_UNIT, HOME, POINTER, PROGRAM, SERVER_VALUE,
};
use super::snapshots::{keep, write};
use super::sshd::{asks_magvault, open_door, settings_hold};
use super::upgrade::text;
use super::zmag::{capture, checked_drives, importable, sizes_differ, still_the_one};
use super::zmag_rules::{ZLayout, SAFE_PROPS, STEP, TYPE_PROP};
use super::{die, empty_or_absent, mounts, run, sys};
use std::path::Path;

pub(super) const SERVICE: &str = "magvault-serve.service";
const SSHD_FILE: &str = "/etc/ssh/sshd_config.d/60-magvault-keys.conf";
const SSHD_TEXT: &str = "# Written by Magvault's setup: a client's key is asked of Magvault, and of nothing else.\n\
Match User magvaultclient\n    AuthorizedKeysFile none\n    \
AuthorizedKeysCommand /usr/bin/magvault authorized-keys %u\n    AuthorizedKeysCommandUser magvault\n";

/// The pools here that carry a server's mark.
pub(super) fn server_pools() -> Vec<String> {
    let (_, out) = capture("zpool", &["list", "-H", "-o", "name"]);
    let ours = |p: &&str| capture("zfs", &["get", "-H", "-o", "value", TYPE_PROP, p]).1.trim() == SERVER_VALUE;
    out.lines().filter(ours).map(str::to_string).collect()
}

/// The server's pool that is open here, if there is one. With more nobody can say which.
pub(super) fn open_pool() -> Option<String> {
    let mut all = server_pools();
    if all.len() > 1 {
        die(&format!("{} pools say they are a Magvault server's: {}; nothing was changed", all.len(), all.join(", ")));
    }
    all.pop()
}

/// The one pool to set up.
fn pool() -> String {
    open_pool().unwrap_or_else(|| die("there is no pool for Magvault yet; nothing was changed"))
}

/// What is in the archive's places, a line for each. Nothing is changed.
fn look() {
    let own = server_pools();
    let all = kept(places(), &mounts(), &text("/etc/fstab").unwrap_or_default(), own.first().map(String::as_str));
    // A person asked for it: longer than the first screen may take.
    for (k, s) in counted(all, std::time::Duration::from_secs(20)) {
        println!("{}", line_of(&k, &s));
    }
}

fn create_pool(args: &[String]) {
    const USAGE: &str = "usage: setup-pool mirror|raidz1|raidz2|raidz3 <2 to 12 disks, each <name>:<bytes>:<serial>>";
    let [layout, disks @ ..] = args else { die(USAGE) };
    let Some(layout) = ZLayout::parse(layout) else { die(USAGE) };
    if let Some(there) = open_pool() {
        println!("the pool {there} is there already; no drive was touched");
        return;
    }
    nothing_in_the_way();
    let shown: Vec<_> = disks.iter().map(|d| read_shown(d).unwrap_or_else(|| die(USAGE))).collect();
    let disks: &[String] = &shown.iter().map(|(name, ..)| name.to_string()).collect::<Vec<_>>();
    let devs = checked_drives(layout, disks);
    for ((name, size, serial), dev) in shown.iter().zip(&devs) {
        if let Err(why) = still_the_one(name, dev, *size, serial) {
            die(&format!("{DRIVES_CHANGED}: {why}{NOT_ERASED}"));
        }
    }
    let (_, here) = capture("zpool", &["list", "-H", "-o", "name"]);
    // Also a pool on drives that are plugged in and not opened: its name comes back with it.
    let (_, closed) = capture("zpool", &["import"]);
    let closed: Vec<String> = importable(&closed).into_iter().map(|p| p.0).collect();
    let name = pool_name(here.lines().chain(closed.iter().map(String::as_str)));
    let a = pool_args(&name, layout, &devs, sizes_differ(disks).then_some("-f"));
    run("zpool", &a.iter().map(String::as_str).collect::<Vec<_>>());
    println!("{STEP}the pool {name} made: {} of {}", layout.word(), devs.join(" "));
}

/// All that would stop a later step, before the first one changes anything.
fn nothing_in_the_way() {
    let mut all: Vec<String> = in_places(None);
    all.extend(missing_accounts(&text("/etc/passwd").unwrap_or_default()));
    // Magvault's own lines are tried when they are written: a fault that is there now is not
    // theirs, and no computer could be let in with it.
    if !settings_hold() {
        all.push("The settings for logging in to this computer over the network have a fault: `sshd -t`, as root, says where.".into());
    }
    refuse(&all);
}

/// What is in the way in the two places, but for what `own`, the setup's pool, has there.
pub(super) fn in_places(own: Option<&str>) -> Vec<String> {
    kept(places(), &mounts(), &text("/etc/fstab").unwrap_or_default(), own).iter().map(|k| k.line("")).collect()
}

pub(super) fn refuse(lines: &[String]) {
    if !lines.is_empty() {
        die(&format!("{IN_THE_WAY}{}{NOT_ERASED}", lines.join(AND)));
    }
}

/// `zpool create` for a server: nothing is mounted at its top, and it grows when every drive
/// has been replaced by a larger one. `-f` only for drives of different sizes.
fn pool_args(name: &str, layout: ZLayout, devs: &[String], force: Option<&str>) -> Vec<String> {
    let fixed = "create -o ashift=12 -o autoexpand=on -O canmount=off -O atime=off -O compression=lz4 -m none";
    let mut a: Vec<String> = fixed.split(' ').chain(force).map(String::from).collect();
    a.extend(["-O".into(), format!("{TYPE_PROP}={SERVER_VALUE}"), name.into(), layout.word().into()]);
    a.extend(devs.iter().cloned());
    a
}

fn folders() {
    let pool = pool();
    let there = in_places(Some(&pool));
    if !there.is_empty() {
        die(&format!("{} Nothing was put there.", there.join(" ")));
    }
    let made = DATASETS.iter().filter(|d| dataset(&pool, d)).count();
    // Before anything here is this computer's: the numbers on a moved pool are the other's.
    super::owners::hand_over(&pool);
    DATASETS.iter().for_each(|d| own(&pool, d));
    println!("{STEP}{made} datasets made on {pool}, {} were there", DATASETS.len() - made);
}

/// Make sure of one dataset: there, and mounted in its place. Whether it was made now.
fn dataset(pool: &str, d: &Dataset) -> bool {
    let name = format!("{pool}/{}", d.name);
    let there = capture("zfs", &["list", "-H", "-o", "name", &name]).0 == Some(0);
    if !there {
        if let Some(at) = d.mount.filter(|m| !empty_or_absent(Path::new(m))) {
            die(&format!("{at} holds something already; nothing was put there"));
        }
        let safe = SAFE_PROPS.iter().filter(|_| d.mount.is_some());
        let props = d.props.iter().chain(safe).map(|(k, v)| format!("{k}={v}"));
        let set: Vec<String> = props.chain(d.mount.map(|m| format!("mountpoint={m}"))).collect();
        let mut a: Vec<&str> = "create -o canmount=on".split(' ').collect();
        a.extend(set.iter().flat_map(|s| ["-o", s.as_str()]));
        a.push(&name);
        run("zfs", &a);
    }
    let at = mounted_at(&name);
    if !mounts().iter().any(|(source, mount)| *source == name && *mount == at) {
        run("zfs", &["mount", &name]);
    }
    !there
}

fn mounted_at(name: &str) -> String {
    capture("zfs", &["get", "-H", "-o", "value", "mountpoint", name]).1.trim().to_string()
}

/// A dataset's folder is the account's.
fn own(pool: &str, d: &Dataset) {
    // Its folder is a mount point in a folder of root's: nobody can put a link in its place.
    if let Some(mode) = d.mode {
        let at = mounted_at(&format!("{pool}/{}", d.name));
        run("chown", &[&format!("{ACCOUNT}:{ACCOUNT}"), &at]);
        run("chmod", &[&format!("{mode:o}"), &at]);
    }
}

/// Run a tool as the archive's account: what is in its folders is never touched as root.
pub(super) fn as_account(args: &[&str]) {
    let mut a = vec!["-u", ACCOUNT, "--"];
    a.extend(args);
    run("runuser", &a);
}

fn settings() {
    let config = config_dir();
    if !mounts().iter().any(|(_, at)| *at == config) {
        die(&format!("{config} is not mounted; nothing was written"));
    }
    as_account(&[PROGRAM, "init", "--config", &config, "--root", HOME, "--server-layout"]);
    // Those of a pool that comes from another server may be an older version's.
    for step in ["settings", "database"] {
        as_account(&[PROGRAM, "--config", &config, "upgrade", step]);
    }
}

fn snapshots() {
    let of = |name: &str| format!("{}/magvault/{name}", pool());
    keep(&[of("mags"), of("proxies")], Some(&of("db")));
}

/// Let the clients' account read what the gate reads (docs/sop/client-gate.md), and have sshd
/// ask Magvault for its keys.
fn door() {
    let config = config_dir();
    let may = |what: &str| format!("u:{CLIENTS}:{what}");
    as_account(&["setfacl", "-m", &may("x"), &config]);
    for file in [format!("{config}/path.conf"), format!("{config}/magvault.conf")] {
        as_account(&["setfacl", "-m", &may("r"), &file]);
    }
    if !sshd_knows() {
        keys_of_before();
    }
    if let Err(why) = open_door() {
        println!("{STEP}{why}");
    }
}

/// sshd's lines for the one account that all the clients of before have.
fn keys_of_before() {
    write(SSHD_FILE, SSHD_TEXT);
    if !settings_hold() {
        let gone = std::fs::remove_file(SSHD_FILE);
        die(&format!(
            "sshd does not take {SSHD_FILE}{}; other computers cannot be let in yet",
            if gone.is_ok() { ", which was taken out again" } else { "" }
        ));
    }
    run("systemctl", &["try-reload-or-restart", "ssh.service"]);
}

/// sshd asks Magvault for the keys of the clients' account, or an admin has rules of their own
/// for it: those stay as they are.
fn sshd_knows() -> bool {
    if asks_magvault(CLIENTS) {
        return true;
    }
    let of = |p: &Path| match std::fs::read_to_string(p) {
        Ok(text) => text,
        Err(e) => die(&format!("cannot read {}: {e}; other computers cannot be let in yet", p.display())),
    };
    let more = std::fs::read_dir("/etc/ssh/sshd_config.d").into_iter().flatten().flatten().map(|e| e.path());
    let mut files = more.chain([Path::new("/etc/ssh/sshd_config").to_path_buf()]);
    files.any(|p| rules_for_clients(&of(&p)))
}

/// A `Match` that names the account. A list of who may log in, such as `AllowUsers`, says
/// nothing about its keys.
fn rules_for_clients(text: &str) -> bool {
    text.lines().any(|l| {
        let mut words = l.split(|c: char| c.is_whitespace() || "=,\"".contains(c)).filter(|w| !w.is_empty());
        words.next().is_some_and(|w| w.eq_ignore_ascii_case("match")) && words.any(|w| w == CLIENTS)
    })
}

/// The first administrator: the person who called, or `chosen`, for a call by the archive's
/// account or by root. Nobody gets more than they have: a chosen one administers this computer
/// already, and only where Magvault has no administrator.
fn admin(chosen: Option<&str>) {
    let caller = std::env::var("SUDO_USER").unwrap_or_default();
    let who = match chosen {
        Some(name) => name.to_string(),
        None if caller.is_empty() || caller == "root" || caller == ACCOUNT => {
            println!("nobody was added to {ADMINS}: this was not run by a person's own account");
            return;
        }
        None => caller,
    };
    let (groups, accounts) = (text("/etc/group").unwrap_or_default(), text("/etc/passwd").unwrap_or_default());
    if chosen.is_some() {
        if let [there, ..] = administrators(&groups, &accounts).as_slice() {
            println!("{there}");
            return;
        }
        if !computer_admins(&groups, &accounts).contains(&who) {
            die(&format!("{who:?} does not administer this computer; nothing was changed"));
        }
    }
    if ask("getent", &["passwd", &who]).is_none() {
        die(&format!("there is no account {who:?} here"));
    }
    change("groupadd", &["-f", "--system", ADMINS]);
    change("gpasswd", &["-a", &who, ADMINS]);
    println!("{who}");
}

/// The file that names the config comes last but the start: until it is there, Magvault opens
/// on its setup.
fn start() {
    write(POINTER, &format!("{}\n", config_dir()));
    run("systemctl", &["enable", "--quiet", SERVICE]);
    // Not again when it runs: it may be at work.
    run("systemctl", &["start", SERVICE]);
}

/// A server set up by hand or by an older version: its settings are elsewhere.
pub(super) fn refuse_another() {
    if Path::new(HAND_UNIT).exists() {
        die("this computer has a Magvault that was set up by hand; nothing was changed");
    }
    match std::fs::read_to_string(POINTER) {
        Ok(text) if text.trim() == config_dir() => {}
        Ok(text) => die(&format!("this server's Magvault has its settings in {}; nothing was changed", text.trim())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => die(&format!("cannot read {POINTER}: {e}")),
    }
}

/// Run a setup verb. Returns false when it is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    let step: fn() = match verb {
        "setup-pool" => || (),
        "setup-look" => look,
        "setup-folders" => folders,
        "setup-settings" => settings,
        "setup-snapshots" => snapshots,
        "setup-door" => door,
        "setup-admin" => || (),
        "setup-people" => super::access::again,
        "setup-start" => start,
        _ => return false,
    };
    // A step is not left half done because its window was closed.
    for signal in [sys::SIGHUP, sys::SIGINT] {
        sys::set_signal_ignore(signal);
    }
    // An older server gets its first admin too.
    if verb != "setup-admin" {
        refuse_another();
    }
    match (verb, args) {
        ("setup-pool", drives) => create_pool(drives),
        ("setup-admin", []) => admin(None),
        ("setup-admin", [who]) => admin(Some(who)),
        ("setup-admin", _) => die("usage: setup-admin [<person>]"),
        (_, []) => step(),
        _ => die(&format!("{verb} takes no arguments")),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_servers_pool_is_one_group_with_the_mark_and_is_not_mounted() {
        let devs: Vec<String> = ["a", "b", "c", "d"].map(|d| format!("/dev/disk/by-id/{d}")).into();
        let a = pool_args("vault", ZLayout::Raidz2, &devs, None).join(" ");
        assert!(a.starts_with("create -o ashift=12 "), "{a}");
        assert!(a.contains("-m none -O magvault:type=server vault raidz2 /dev/disk/by-id/a "), "{a}");
        assert!(!a.contains("-f"), "drives of one size need no force");
        assert!(pool_args("vault", ZLayout::Mirror, &devs[..2], Some("-f")).join(" ").contains(" -f "));
    }

    #[test]
    fn a_line_of_sshds_for_the_clients_is_left_alone() {
        assert!(rules_for_clients(SSHD_TEXT));
        assert!(rules_for_clients("  match user=\"anna,magvaultclient\"\n"));
        assert!(!rules_for_clients("# Match User magvaultclient\nPort 22\n"));
        assert!(!rules_for_clients("AllowUsers anna magvaultclient\nMatch User anna\n"));
    }
}
