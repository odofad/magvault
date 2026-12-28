//! The helper's verbs for a pool that comes from another server (PLAN.md D19, D69; issue 34,
//! journey 2): drives that were moved here, or a computer whose system was made again.
//!
//!   moved-look              what the drives hold, as `key: value` lines: the pool is opened
//!                           read only, its record is read, and it is closed again. Nothing
//!                           is written to a drive.
//!   moved-open <pool id>    the pool opened here for good, once nothing in it would be mounted
//!                           outside Magvault's own places. Done already when a server's pool
//!                           is open.
//!
//! What follows is the setup's own verbs, which find their pool, their folders and their
//! settings there (`setup-folders` hands the files over, see `owners.rs`).

use super::server_record::{Record, FILE};
use super::setup::server_pools;
use super::setup_rules::{is_pool_name, mount_refusal, DATASETS, SERVER_VALUE};
use super::zmag::{capture, importable, search_in, status_untimed};
use super::zmag_rules::{valid_name, SAFE_PROPS, STEP, TYPE_PROP};
use super::{die, empty_or_absent, read, run, sys};
use std::io::Read;
use std::path::Path;

/// Where a pool is mounted while it is looked at.
const LOOK: &str = "/run/magvault-look";
/// A record is a few hundred bytes.
const RECORD_MAX: u64 = 64 * 1024;

/// The closed pools on the drives here, but for the zmags: name, id and state.
fn closed() -> Vec<(String, String, String)> {
    let args: Vec<&str> = std::iter::once("import").chain(search_in()).collect();
    let (_, offered) = capture("zpool", &args);
    importable(&offered).into_iter().filter(|(n, id, _)| !valid_name(n) && !id.is_empty()).collect()
}

/// `zpool import` by id, nothing mounted. A moved pool needs `-f`: the server it ran on is
/// often gone without having closed it, and ZFS then takes the pool for one still in use.
fn import(id: &str, how: &[&str]) -> bool {
    let mut args = vec!["import", "-N"];
    args.extend(how);
    args.extend(search_in());
    args.push(id);
    status_untimed("zpool", &args) == Some(0)
}

fn value(property: &str, of: &str) -> String {
    capture("zfs", &["get", "-H", "-o", "value", property, of]).1.trim().to_string()
}

fn close(pool: &str) {
    if capture("zpool", &["export", pool]).0 != Some(0) {
        die(&format!("the pool {pool} was opened to look at it and cannot be closed again; restart this computer"));
    }
}

fn look() {
    let mut found = Vec::new();
    for (name, id, state) in closed() {
        if !import(&id, &["-f", "-o", "readonly=on", "-o", "cachefile=none", "-R", LOOK]) {
            println!("{STEP}{name}: cannot be opened ({state})");
            continue;
        }
        if value(TYPE_PROP, &name) == SERVER_VALUE {
            found.push(seen(&name, &id));
        }
        close(&name);
    }
    match found.as_slice() {
        [Ok(one)] => print!("{one}"),
        [Err(why)] => die(why),
        [] => die(
            "the pool on these drives is no Magvault server's, or it cannot be opened with the drives that are here",
        ),
        more => die(&format!("{} Magvault servers are on the drives here; leave the drives of one in", more.len())),
    }
}

/// What is said of an open pool.
fn seen(pool: &str, id: &str) -> Result<String, String> {
    let config = format!("{pool}/magvault/config");
    let refused = |what: &str| Err(format!("the pool {pool} holds a Magvault, but {what}; nothing was changed"));
    // Below LOOK: nothing it says can lie over the system.
    if let Some(why) = refusal(pool, LOOK) {
        return refused(&why);
    }
    if capture("zfs", &["mount", "-o", "ro,nosuid,nodev,noexec", &config]).0 != Some(0) {
        return refused("its settings cannot be opened");
    }
    let record = read_record(Path::new(&value("mountpoint", &config)));
    let unmounted = capture("zfs", &["unmount", &config]).0 == Some(0);
    if !unmounted {
        return refused("its settings cannot be closed again");
    }
    let record = match record {
        Ok(Some(r)) => r,
        Ok(None) => return refused("its server was never finished, or ran an older version"),
        Err(why) => return refused(&why),
    };
    let (_, status) = capture("zpool", &["list", "-v", "-H", "-P", pool]);
    let drives = status.lines().filter(|l| l.trim_start().starts_with("/dev/")).count();
    let (_, health) = capture("zpool", &["list", "-H", "-o", "health", pool]);
    let (_, room) = capture("zfs", &["list", "-H", "-p", "-o", "used,avail", pool]);
    let (used, free) = room.trim().split_once('\t').unwrap_or_default();
    let health = health.trim();
    Ok(format!(
        "{}pool: {pool}\nid: {id}\ndrives: {drives}\nhealth: {health}\nused: {used}\nfree: {free}\n",
        record.render()
    ))
}

/// The record in an open config folder; `None` when there is none.
pub(super) fn read_record(config: &Path) -> Result<Option<Record>, String> {
    let f = match sys::open_no_link(&config.join(FILE)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{FILE} cannot be read: {e}")),
    };
    let mut text = String::new();
    f.take(RECORD_MAX).read_to_string(&mut text).map_err(|e| format!("{FILE} cannot be read: {e}"))?;
    Record::parse(&text).map(Some)
}

/// Why this open pool may not be mounted; `root`: where it was opened, "" for the system's own.
fn refusal(pool: &str, root: &str) -> Option<String> {
    let of = ["list", "-H", "-o", "name,type,mountpoint,canmount", "-t", "filesystem,volume", "-r", pool];
    let (code, listed) = capture("zfs", &of);
    if code != Some(0) || listed.is_empty() {
        return Some("its datasets cannot be listed".into());
    }
    listed.lines().find_map(|l| mount_refusal(pool, &l.replace(&format!("\t{root}/"), "\t/")))
}

fn open(id: &str) {
    if let [there] = server_pools().as_slice() {
        println!("{STEP}the pool {there} is open already");
        // In use perhaps, so it stays open whatever happens.
        if !safe(there) {
            die(&format!("the sharing settings of the pool {there} could not be made this server's; try again"));
        }
        return;
    }
    let Some((name, ..)) = closed().into_iter().find(|p| p.1 == id) else {
        die("the pool is not on the drives here any more; nothing was changed")
    };
    if capture("zpool", &["list", "-H", "-o", "name", &name]).0 == Some(0) {
        die(&format!("another pool with the name {name} is open on this computer; nothing was changed"));
    }
    if let Some(at) = DATASETS.iter().filter_map(|d| d.mount).find(|m| !empty_or_absent(Path::new(m))) {
        die(&format!("{at} holds something already; nothing was put over it"));
    }
    if !import(id, &["-f"]) {
        die(&format!("the pool {name} cannot be opened"));
    }
    let not_ours = (value(TYPE_PROP, &name) != SERVER_VALUE).then(|| "it is no Magvault server's".to_string());
    if let Some(why) = not_ours.or_else(|| refusal(&name, "")) {
        close(&name);
        die(&format!("the pool {name} was closed again: {why}"));
    }
    if !safe(&name) {
        close(&name);
        die(&format!("the pool {name} was closed again: its settings could not be made this server's"));
    }
    // What the top of a new server has; an older one may lack it.
    for d in DATASETS.iter().filter(|d| d.mount.is_some()) {
        let ds = format!("{name}/{}", d.name);
        if capture("zfs", &["list", "-H", "-o", "name", &ds]).0 == Some(0) {
            for (k, v) in d.props {
                run("zfs", &["set", &format!("{k}={v}"), &ds]);
            }
        }
    }
    println!("{STEP}the pool {name} is open on this computer");
}

/// What a pool may never bring with it from another computer ([`SAFE_PROPS`]) is switched off
/// on every dataset of it, as a child keeps its own setting whatever its parent has. Before
/// anything is mounted; once more does no harm.
fn safe(pool: &str) -> bool {
    let (code, all) = capture("zfs", &["list", "-H", "-o", "name", "-t", "filesystem", "-r", pool]);
    let shared = ["get", "-H", "-r", "-t", "filesystem", "-s", "local,received", "-o", "name,value"];
    let (_, shares) = capture("zfs", &[&shared[..], &["sharenfs,sharesmb", pool]].concat());
    let off: Vec<String> = SAFE_PROPS.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let set = |ds: &str| {
        let args: Vec<&str> = std::iter::once("set").chain(off.iter().map(String::as_str)).chain([ds]).collect();
        capture("zfs", &args).0 == Some(0)
    };
    if code != Some(0) || all.is_empty() || !all.lines().all(set) {
        return false;
    }
    // The list on the screen shows this line beside its tick: somebody may rely on it.
    let at: Vec<String> = sharing(&shares).into_iter().map(|ds| value("mountpoint", ds)).collect();
    if !at.is_empty() {
        println!("the old server shared {} on the network; that is switched off", at.join(", "));
    }
    true
}

/// The datasets that `zfs get -o name,value sharenfs,sharesmb` says are shared.
fn sharing(listed: &str) -> std::collections::BTreeSet<&str> {
    listed.lines().filter_map(|l| l.split_once('\t')).filter(|(_, v)| *v != "off").map(|(name, _)| name).collect()
}

/// This server's own pool, closed for some reason, opened again: the one whose record names
/// this computer. Without `-f`: ZFS itself refuses one that another computer has open.
pub(super) fn open_own() {
    let closed: Vec<_> = closed().into_iter().filter(|p| is_pool_name(&p.0)).collect();
    if closed.is_empty() {
        die("the drives Magvault keeps everything on are not connected; connect them, then try again");
    }
    let host = read(Path::new("/proc/sys/kernel/hostname"));
    let mut why = Vec::new();
    for (name, id, state) in &closed {
        if !import(id, &[]) {
            why.push(format!("the pool {name} cannot be opened ({state}): too many of its drives are missing, or another computer had it open"));
            continue;
        }
        match own(name, &host) {
            Ok(()) => {
                println!("{STEP}the pool {name} is open again");
                return;
            }
            Err(no) => {
                close(name);
                why.push(no);
            }
        }
    }
    die(&why.join("; "));
}

/// Is this open pool, with nothing of it mounted, the one of this computer? If so its
/// settings are left mounted.
fn own(pool: &str, host: &str) -> Result<(), String> {
    if value(TYPE_PROP, pool) != SERVER_VALUE {
        return Err(format!("the pool {pool} is no Magvault server's"));
    }
    if let Some(why) = refusal(pool, "") {
        return Err(format!("the pool {pool} was closed again: {why}"));
    }
    let config = format!("{pool}/magvault/config");
    // The folder around the settings first: mounted later it would lie over them.
    for name in [&format!("{pool}/magvault"), &config] {
        if capture("zfs", &["mount", name]).0 != Some(0) {
            return Err(format!("the settings on the pool {pool} cannot be opened"));
        }
    }
    match read_record(Path::new(&value("mountpoint", &config)))? {
        Some(r) if r.host == host => Ok(()),
        Some(r) => Err(format!("the pool {pool} on the drives here is of another server, {}", r.host)),
        None => Err(format!("the pool {pool} does not say whose it is")),
    }
}

/// Run a verb for a moved pool. Returns false when it is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    if !verb.starts_with("moved-") {
        return false;
    }
    // A pool is not left open because the window was closed.
    for signal in [sys::SIGHUP, sys::SIGINT] {
        sys::set_signal_ignore(signal);
    }
    super::setup::refuse_another();
    match (verb, args) {
        ("moved-look", []) => look(),
        ("moved-open", [id]) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => open(id),
        _ => die("usage: moved-look | moved-open <pool id>"),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_the_old_server_shared_is_said_once() {
        let said = "vault/exports\trw=@10.0.0.0/8\nvault/exports\ton\nvault/magvault\toff\n";
        assert_eq!(sharing(said).into_iter().collect::<Vec<_>>(), ["vault/exports"]);
        assert!(sharing("").is_empty());
    }

    #[test]
    fn a_record_is_read_from_its_own_file_and_never_through_a_link() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/moved-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read_record(&dir), Ok(None));
        let r = Record { host: "vault2".into(), ..Record::default() };
        std::fs::write(dir.join("other"), r.render()).unwrap();
        std::os::unix::fs::symlink(dir.join("other"), dir.join(FILE)).unwrap();
        assert!(read_record(&dir).unwrap_err().contains("cannot be read"));
        std::fs::remove_file(dir.join(FILE)).unwrap();
        std::fs::rename(dir.join("other"), dir.join(FILE)).unwrap();
        assert_eq!(read_record(&dir), Ok(Some(r)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
