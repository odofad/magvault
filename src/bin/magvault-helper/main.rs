//! magvault-helper — the root-owned helper for privileged field-USB operations (PLAN.md
//! "Sudo helper"). Installed as root:root 0755 (e.g. /usr/lib/magvault/magvault-helper) and
//! allowed in sudoers for the Magvault user, with `timestamp_timeout=0`:
//!
//!   Defaults:magvaultclient timestamp_timeout=0
//!   magvaultclient ALL=(root) /usr/lib/magvault/magvault-helper
//!
//! Verbs (nothing else is accepted):
//!
//!   usb-format <device> <fs-label> <blocks>
//!       Format a removable USB disk as ext4 with exactly <blocks> 4 KiB blocks (a larger
//!       slave is limited to the master's size), owned by the calling user, and mount it at
//!       /media/<user>/<fs-label>. Prints the mount point.
//!   usb-clean <master-mount> <slave-mount>
//!       Delete the mag folders listed on a field backup set. Both drives must carry the
//!       same set id, roles master/slave, identical mag lists, and every mag must be synced.
//!
//!   zmag-… (see zmag.rs beside this file)
//!       Create, scrub, replace, SMART and snapshot verbs for zmags (pools with
//!       magvault:type=zmag) only, for the `magvault` user on the server.
//!
//!   readers-… (see readers.rs beside this file)
//!       Which accounts read the archive as other programs do, and the ACL entries that let
//!       them (PLAN.md D36), for the `magvault` user on the server.
//!
//!   access-… (see access.rs beside this file)
//!       The accounts of the people and the shared computers that have access, their
//!       computers' folders, and taking it all away (PLAN.md D72).
//!
//!   snapshots-… (see snapshots.rs beside this file)
//!       The daily snapshots of mags and proxies: set up, taken by a systemd timer, and
//!       destroyed to free their space; and the hourly ones of the database.
//!
//!   setup-… (see setup.rs beside this file)
//!       What makes a new computer Magvault's server: the pool, the datasets, the settings,
//!       the snapshots, the clients' way in, the first admin and the service.
//!
//!   serve-start (see service.rs beside this file)
//!       Magvault's service started again, its pool and folders first.
//!
//!   upgrade-… (see upgrade.rs beside this file)
//!       What brings a server that was set up by hand up to date, where it is.
//!
//! `/etc/magvault/role` (server or client) refuses the other side's verbs (role.rs, D52).
//!
//! Every argument is validated here; the caller is not trusted. Loop devices are accepted
//! only when /etc/magvault/allow-loop-devices exists (test machines).

#[path = "../../shared/rules.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod rules;

// The way Magvault runs a tool (no shell, a clean environment here), its errors and its
// libc wrappers: the same files as the main program, compiled in (the helper links nothing
// of Magvault).
#[path = "../../shared/access_rules.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod access_rules;
#[path = "../../shared/acl.rs"]
#[allow(dead_code, reason = "shared with the main program; not every function is used here")]
mod acl;
#[path = "../../cmd.rs"]
#[allow(dead_code, reason = "shared with the main program; not every way to run a tool is used here")]
mod cmd;
#[path = "../../error.rs"]
#[allow(dead_code, unused_macros, reason = "shared with the main program; used by cmd.rs")]
mod error;
#[path = "../../shared/in_the_way.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod in_the_way;
#[path = "../../shared/open_reading.rs"]
#[allow(dead_code, reason = "shared with the main program; not every function is used here")]
mod open_reading;
#[path = "../../shared/reader_access.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod reader_access;
#[path = "../../shared/server_record.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod server_record;
#[path = "../../shared/setup_rules.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod setup_rules;
#[path = "../../shared/snapshot_rules.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod snapshot_rules;
#[path = "../../sys.rs"]
#[allow(dead_code, reason = "shared with the main program; not every wrapper is used here")]
mod sys;
#[path = "../../time.rs"]
#[allow(dead_code, reason = "shared with the main program; only a snapshot's name is made here")]
mod time;
#[path = "../../shared/zmag_rules.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod zmag_rules;
// The zmag verbs (Phase 4), the readers' and the snapshots' (D36), beside this file.
mod access;
mod docked;
mod lists;
mod moved;
mod open_set;
mod owners;
mod pull_rights;
mod readers;
mod role;
mod service;
mod setup;
mod snapshots;
mod sshd;
mod upgrade;
mod zmag;

use cmd::Cmd;

use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::exit;

const ALLOW_LOOP: &str = "/etc/magvault/allow-loop-devices";
const MOUNT_PARENTS: &[&str] = &["/media/", "/run/media/", "/mnt/"];
const BACKUP_FILE: &str = "magvault-backup.txt";

fn die(msg: &str) -> ! {
    eprintln!("magvault-helper: {msg}");
    exit(1)
}

fn tool(name: &str) -> PathBuf {
    for dir in ["/usr/sbin", "/sbin", "/usr/bin", "/bin"] {
        let p = Path::new(dir).join(name);
        if p.exists() {
            return p;
        }
    }
    die(&format!("{name} not found"))
}

/// The tools' only environment: a fixed PATH (and `LC_ALL=C` where the output is read).
const TOOL_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";

/// Run a tool with the helper's terminal (its messages show as they come), in the helper's
/// process group, without a timeout (formatting a large drive takes long).
fn run(name: &str, args: &[&str]) {
    let st = Cmd::new(tool(name)).args(args).clear_env().env("PATH", TOOL_PATH).same_group().status();
    match st {
        Ok(s) if s.success() => {}
        Ok(s) => die(&format!("{name} {} failed ({s})", args.join(" "))),
        Err(e) => die(&format!("cannot run {name}: {e}")),
    }
}

/// The loop-device test switch is on (security review 2026-12-12, S13). A switch anyone else
/// could make or edit counts as off.
fn loop_allowed() -> bool {
    only_roots(ALLOW_LOOP)
}

/// `path` is a plain file owned by root that no group or other account may write.
fn only_roots(path: &str) -> bool {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    std::fs::symlink_metadata(path)
        .is_ok_and(|m| m.file_type().is_file() && m.uid() == 0 && m.permissions().mode() & 0o022 == 0)
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

/// Entries of /proc/self/mounts: (source, mount point), octal escapes decoded.
/// Unreadable is refused: it would say that nothing is mounted.
fn mounts() -> Vec<(String, String)> {
    let text = std::fs::read_to_string("/proc/self/mounts");
    rules::mounts(&text.unwrap_or_else(|e| die(&format!("cannot read what is mounted: {e}"))))
}

/// Nothing is in `dir`, or it is not there. One that cannot be read counts as in use.
fn empty_or_absent(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(mut d) => d.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

fn under_mount_parents(mp: &str) -> bool {
    MOUNT_PARENTS.iter().any(|p| mp.starts_with(p))
}

struct Backup {
    role: String,
    set_id: String,
    mags: Vec<(String, String)>,
}

fn parse_backup(root: &Path) -> Backup {
    let text = std::fs::read_to_string(root.join(BACKUP_FILE))
        .unwrap_or_else(|_| die(&format!("{} has no {BACKUP_FILE}", root.display())));
    let lines = rules::parse_backup_lines(&text).unwrap_or_else(|(fault, _)| match fault {
        rules::BackupFault::MagLine => die(&format!("{}: malformed mag line", root.display())),
        rules::BackupFault::Header => die(&format!("{}: not a valid {BACKUP_FILE}", root.display())),
    });
    let get = |k: &str| lines.header.get(k).cloned().unwrap_or_default();
    let b = Backup {
        role: get("role"),
        set_id: get("set_id"),
        mags: lines.mags.into_iter().map(|(folder, state, _)| (folder, state)).collect(),
    };
    if get("format") != "magvault-backup/1" || b.set_id.is_empty() {
        die(&format!("{}: not a valid {BACKUP_FILE}", root.display()));
    }
    b
}

/// Why an unmounted drive must not be formatted, if it must not: each of the disk and its
/// partitions (listed by lsblk, from the kernel) is probed with `blkid -p`, which reads the
/// device itself. udev's records are not consulted: they can lag or be absent, and showed
/// both a missing and a stale label in the Wave 1 retests. The verdict per device is
/// [`rules::unmounted_drive_refusal`]; anything unclear refuses.
fn unmounted_refusal(dev: &Path) -> Option<String> {
    let out = |name: &str, args: &[&str], on: &Path| -> (Option<i32>, String) {
        match Cmd::new(tool(name))
            .args(args)
            .arg(on)
            .clear_env()
            .env("PATH", TOOL_PATH)
            .c_locale()
            .same_group()
            .timeout(cmd::QUICK)
            .output()
        {
            Ok(o) => (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned()),
            Err(_) => (None, String::new()),
        }
    };
    let (code, listed) = out("lsblk", &["-n", "-r", "-o", "PATH"], dev);
    if code != Some(0) {
        return Some("cannot list the drive's partitions (lsblk failed); Prepare refused".into());
    }
    let mut devices = vec![dev.to_path_buf()];
    devices.extend(listed.lines().map(PathBuf::from).filter(|p| p != dev));
    devices.iter().find_map(|d| {
        let (code, export) = out("blkid", &["-p", "-o", "export"], d);
        rules::unmounted_drive_refusal(code, &export)
    })
}

/// A whole disk that may be formatted: /dev/sdX (USB or removable) or, on test machines, a
/// loop device. Returns (canonical device path, kernel name, size in bytes).
fn check_device(arg: &str) -> (PathBuf, String, u64) {
    if !arg.starts_with("/dev/") {
        die("device must be under /dev");
    }
    let dev = std::fs::canonicalize(arg).unwrap_or_else(|_| die("device not found"));
    let name = dev.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if name.is_empty() || name.contains('/') || !dev.starts_with("/dev") {
        die("not a block device");
    }
    let sys = PathBuf::from("/sys/class/block").join(&name);
    if !sys.exists() {
        die("not a block device");
    }
    if sys.join("partition").exists() {
        die("give the whole disk, not a partition");
    }
    if name.starts_with("mmcblk") {
        die("SD/MMC card slots hold camera cards; they are never prepared as field drives");
    }
    let is_loop = name.starts_with("loop");
    if is_loop {
        if !loop_allowed() {
            die("loop devices are not allowed (no root-owned /etc/magvault/allow-loop-devices)");
        }
    } else {
        let removable = read(&sys.join("removable")) == "1";
        let usb = std::fs::canonicalize(&sys).map(|p| p.to_string_lossy().contains("/usb")).unwrap_or(false);
        if !(removable || usb) {
            die("only removable USB disks can be prepared");
        }
    }
    if held(&sys) {
        die("disk is in use by device-mapper, LVM or RAID (or its holders cannot be read)");
    }
    let sectors: u64 = read(&sys.join("size")).parse().unwrap_or(0);
    if sectors == 0 {
        die("disk has no size");
    }
    (dev, name, sectors * 512)
}

fn usb_format(args: &[String]) {
    let [device, label, blocks] = args else { die("usage: usb-format <device> <fs-label> <blocks>") };
    let (dev, name, size) = check_device(device);
    if !rules::valid_fs_label(label) {
        die("invalid filesystem label");
    }
    let blocks: u64 = blocks.parse().unwrap_or_else(|_| die("blocks must be a number"));
    if blocks < 4096 || blocks.saturating_mul(4096) > size {
        die("block count does not fit the disk");
    }
    // Mounts of this disk or its partitions: all must be under /media, /run/media or /mnt,
    // and none may hold mags pending server sync.
    let is_ours = |src: &str| {
        let c = match std::fs::canonicalize(src) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return false,
            Err(e) => die(&format!("cannot look at {src}, which is mounted: {e}")),
        };
        let n = c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        n == name
            || (n.starts_with(&name)
                && n[name.len()..].trim_start_matches('p').chars().all(|c| c.is_ascii_digit())
                && n.len() > name.len())
    };
    let ours: Vec<String> =
        mounts().into_iter().filter(|(s, _)| s.starts_with("/dev/") && is_ours(s)).map(|(_, m)| m).collect();
    for mp in &ours {
        if !under_mount_parents(mp) {
            die(&format!("disk is mounted at {mp}, outside /media, /run/media, /mnt"));
        }
        let p = Path::new(mp);
        let listed = p.join(BACKUP_FILE).try_exists().unwrap_or_else(|e| {
            die(&format!("cannot see whether {mp} holds mags pending server sync; Prepare is blocked: {e}"))
        });
        // The backup file's state word; the standalone helper cannot use the crate's enums.
        // §14 allowed: the word of fieldset::MagState::Pending.
        if listed && parse_backup(p).mags.iter().any(|(_, s)| s == "pending") {
            die("drive holds mags pending server sync; Prepare is blocked until every mag is synced");
        }
    }
    // A drive of a prepared field set (ext4 labelled <SET>_M / <SET>_S) is only re-prepared
    // while mounted, so its list was checked above. Unmounted, refuse: it is a set that is
    // simply not mounted, not a blank drive.
    if ours.is_empty() {
        if let Some(why) = unmounted_refusal(&dev) {
            die(&why);
        }
    }
    for mp in &ours {
        run("umount", &[mp]);
    }
    let uid: u32 = std::env::var("SUDO_UID").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let gid: u32 = std::env::var("SUDO_GID").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let user =
        std::env::var("SUDO_USER").ok().filter(|u| reader_access::valid_account(u)).unwrap_or_else(|| "root".into());
    let devs = dev.to_string_lossy().into_owned();
    run("wipefs", &["-a", "-q", &devs]);
    run(
        "mkfs.ext4",
        &[
            "-F",
            "-q",
            "-b",
            "4096",
            "-m",
            "0",
            "-L",
            label,
            "-E",
            &format!("root_owner={uid}:{gid}"),
            &devs,
            &blocks.to_string(),
        ],
    );
    let base = PathBuf::from("/media").join(&user);
    let mp = base.join(label);
    if !base.exists() {
        std::fs::create_dir_all(&base).unwrap_or_else(|e| die(&format!("cannot create {}: {e}", base.display())));
    }
    if mp.exists() {
        let busy = mounts().iter().any(|(_, m)| Path::new(m) == mp);
        if busy || !empty_or_absent(&mp) {
            die(&format!("{} is in use", mp.display()));
        }
    } else {
        std::fs::create_dir(&mp).unwrap_or_else(|e| die(&format!("cannot create {}: {e}", mp.display())));
    }
    let mps = mp.to_string_lossy().into_owned();
    run("mount", &["-t", "ext4", "-o", "nosuid,nodev,noexec", &devs, &mps]);
    println!("{mps}");
}

/// A field drive as an argument names it: a mount point where drives are mounted.
fn mounted_drive(arg: &str) -> PathBuf {
    let p = std::fs::canonicalize(arg).unwrap_or_else(|_| die("mount point not found"));
    let s = p.to_string_lossy().into_owned();
    if !under_mount_parents(&s) || !mounts().iter().any(|(_, m)| *m == s) {
        die(&format!("{s} is not a mounted drive under /media, /run/media or /mnt"));
    }
    p
}

fn usb_clean(args: &[String]) {
    let [master, slave] = args else { die("usage: usb-clean <master-mount> <slave-mount>") };
    let (m, s) = (mounted_drive(master), mounted_drive(slave));
    if std::fs::metadata(&m).map(|x| x.dev()).ok() == std::fs::metadata(&s).map(|x| x.dev()).ok() {
        die("master and slave are the same drive");
    }
    let (bm, bs) = (parse_backup(&m), parse_backup(&s));
    if bm.role != "master" || bs.role != "slave" || bm.set_id != bs.set_id {
        die("the two drives are not the master and slave of one set");
    }
    let lm: BTreeSet<_> = bm.mags.iter().cloned().collect();
    let ls: BTreeSet<_> = bs.mags.iter().cloned().collect();
    if lm != ls {
        die("master and slave mag lists differ");
    }
    if lm.iter().any(|(_, st)| st != "synced") {
        die("mags pending server sync; Clean is only allowed when every mag is synced");
    }
    let mut removed = 0;
    for root in [&m, &s] {
        for (folder, _) in &lm {
            let p = root.join(folder);
            match std::fs::symlink_metadata(&p) {
                Ok(md) if md.is_dir() => {
                    std::fs::remove_dir_all(&p).unwrap_or_else(|e| die(&format!("cannot remove {}: {e}", p.display())));
                    removed += 1;
                }
                Ok(_) => die(&format!("{} is not a folder", p.display())),
                Err(_) => {}
            }
        }
    }
    println!("removed {removed}");
}

/// Does something hold this disk (device-mapper, LVM, RAID)? A holders folder that cannot
/// be read counts as held: a root check fails closed, never open (maintainability audit
/// 2026-12-19, D6; the zmag check already did).
fn held(sys: &std::path::Path) -> bool {
    std::fs::read_dir(sys.join("holders")).map(|d| d.count() > 0).unwrap_or(true)
}

fn main() {
    if !sys::is_root() {
        die("must run as root (through sudo)");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(verb) = args.first() {
        role::check(verb);
    }
    match args.first().map(String::as_str) {
        Some("usb-format") => usb_format(&args[1..]),
        Some("usb-clean") => usb_clean(&args[1..]),
        Some("usb-open") => open_set::usb_open(&args[1..]),
        Some(verb)
            if zmag::dispatch(verb, &args[1..])
                || readers::dispatch(verb, &args[1..])
                || access::dispatch(verb, &args[1..])
                || snapshots::dispatch(verb, &args[1..])
                || setup::dispatch(verb, &args[1..])
                || moved::dispatch(verb, &args[1..])
                || service::dispatch(verb, &args[1..])
                || upgrade::dispatch(verb, &args[1..]) => {}
        _ => die(
            "usage: magvault-helper usb-format <device> <fs-label> <blocks> | usb-clean <master-mount> <slave-mount> | usb-open <mount> [<mount>] \
             | zmag-create|zmag-export|zmag-import|zmag-clear|zmag-scrub|zmag-replace|zmag-smart|zmag-selftest|zmag-hold|zmag-release|zmag-destroy … \
             | readers-add|readers-remove|readers-pulls|readers-setup … | access-setup|access-add|access-computer|access-flags|access-logins|access-gone … | snapshots-setup|snapshots-take|snapshots-take-db|snapshots-clear … \
             | setup-look | setup-pool … | setup-folders|setup-settings|setup-snapshots|setup-door|setup-admin|setup-start | moved-look | moved-open <pool id> \
             | upgrade-look|upgrade-database|upgrade-settings|upgrade-move|upgrade-snapshots|upgrade-start|upgrade-proxies",
        ),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_mount_folder_that_cannot_be_read_counts_as_in_use() {
        let d = std::env::temp_dir().join(format!("mv-helper-empty-{}", std::process::id()));
        assert!(super::empty_or_absent(&d), "not there");
        std::fs::create_dir_all(&d).unwrap();
        assert!(super::empty_or_absent(&d));
        std::fs::write(d.join("x"), b"").unwrap();
        assert!(!super::empty_or_absent(&d));
        assert!(!super::empty_or_absent(&d.join("x")), "not a folder: a read that fails");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_disk_is_held_when_its_holders_list_is_not_empty_or_cannot_be_read() {
        let d = std::env::temp_dir().join(format!("mv-helper-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("holders")).unwrap();
        assert!(!super::held(&d), "an empty holders folder");
        std::fs::write(d.join("holders").join("dm-0"), b"").unwrap();
        assert!(super::held(&d), "a holder");
        std::fs::remove_dir_all(d.join("holders")).unwrap();
        assert!(super::held(&d), "no holders folder to read: refused");
        let _ = std::fs::remove_dir_all(&d);
    }
}
