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
//! Every argument is validated here; the caller is not trusted. Loop devices are accepted
//! only when /etc/magvault/allow-loop-devices exists (test machines).

#[path = "../shared/rules.rs"]
#[allow(dead_code, reason = "shared with the main program; not every rule is used here")]
mod rules;

use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const ALLOW_LOOP: &str = "/etc/magvault/allow-loop-devices";
const MOUNT_PARENTS: &[&str] = &["/media/", "/run/media/", "/mnt/"];
const BACKUP_FILE: &str = "magvault-backup.txt";

extern "C" {
    fn geteuid() -> u32;
}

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

fn run(name: &str, args: &[&str]) {
    let st = Command::new(tool(name)).args(args).env_clear().env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin").status();
    match st {
        Ok(s) if s.success() => {}
        Ok(s) => die(&format!("{name} {} failed ({s})", args.join(" "))),
        Err(e) => die(&format!("cannot run {name}: {e}")),
    }
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

/// Entries of /proc/self/mounts: (source, mount point), octal escapes decoded.
fn mounts() -> Vec<(String, String)> {
    let unesc = rules::unescape_octal;
    read(Path::new("/proc/self/mounts"))
        .lines()
        .filter_map(|l| {
            let mut f = l.split(' ');
            Some((unesc(f.next()?), unesc(f.next()?)))
        })
        .collect()
}

fn under_mount_parents(mp: &str) -> bool {
    MOUNT_PARENTS.iter().any(|p| mp.starts_with(p))
}

fn valid_user(u: &str) -> bool {
    let b = u.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && (b[0].is_ascii_lowercase() || b[0] == b'_')
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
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

/// (file system, label) of a disk and its partitions, from two sources: lsblk (the udev
/// database) and `blkid -p`, which reads each device's own superblock. udev can lag just
/// after a format, or not run at all; the format guard must not depend on it (Wave 1
/// hardware retest: an ext4 drive labelled like a set drive was formatted when udev did
/// not report its label).
fn fs_labels(dev: &Path) -> Vec<(String, String)> {
    let out = |name: &str, args: &[&str], on: &Path| -> String {
        Command::new(tool(name))
            .args(args)
            .arg(on)
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .env("LC_ALL", "C")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let mut found: Vec<(String, String)> = out("lsblk", &["-n", "-r", "-o", "FSTYPE,LABEL"], dev)
        .lines()
        .map(|l| {
            let mut it = l.split(' ');
            (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
        })
        .collect();
    for d in out("lsblk", &["-n", "-r", "-o", "PATH"], dev).lines() {
        let probe = out("blkid", &["-p", "-o", "export"], Path::new(d));
        let get = |k: &str| probe.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_string();
        found.push((get("TYPE="), get("LABEL=")));
    }
    found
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
        if !Path::new(ALLOW_LOOP).exists() {
            die("loop devices are not allowed (no /etc/magvault/allow-loop-devices)");
        }
    } else {
        let removable = read(&sys.join("removable")) == "1";
        let usb = std::fs::canonicalize(&sys).map(|p| p.to_string_lossy().contains("/usb")).unwrap_or(false);
        if !(removable || usb) {
            die("only removable USB disks can be prepared");
        }
    }
    let holders = std::fs::read_dir(sys.join("holders")).map(|d| d.count()).unwrap_or(0);
    if holders > 0 {
        die("disk is in use by device-mapper, LVM or RAID");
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
        let Ok(c) = std::fs::canonicalize(src) else {
            return false;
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
        if p.join(BACKUP_FILE).exists() && parse_backup(p).mags.iter().any(|(_, s)| s == "pending") {
            die("drive holds mags pending server sync; Prepare is blocked until every mag is synced");
        }
    }
    // A drive of a prepared field set (ext4 labelled <SET>_M / <SET>_S) is only re-prepared
    // while mounted, so its list was checked above. Unmounted, refuse: it is a set that is
    // simply not mounted, not a blank drive.
    if ours.is_empty() {
        for (fs, lab) in fs_labels(&dev) {
            if fs == "ext4" && rules::looks_like_set_drive_label(&lab) {
                die(&format!(
                    "drive is a field set drive ({lab}) that is not mounted; mount it first (Prepare never formats an unmounted set drive)"
                ));
            }
        }
    }
    for mp in &ours {
        run("umount", &[mp]);
    }
    let uid: u32 = std::env::var("SUDO_UID").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let gid: u32 = std::env::var("SUDO_GID").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let user = std::env::var("SUDO_USER").ok().filter(|u| valid_user(u)).unwrap_or_else(|| "root".into());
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
        let nonempty = std::fs::read_dir(&mp).map(|mut d| d.next().is_some()).unwrap_or(true);
        if busy || nonempty {
            die(&format!("{} is in use", mp.display()));
        }
    } else {
        std::fs::create_dir(&mp).unwrap_or_else(|e| die(&format!("cannot create {}: {e}", mp.display())));
    }
    let mps = mp.to_string_lossy().into_owned();
    run("mount", &["-t", "ext4", "-o", "nosuid,nodev,noexec", &devs, &mps]);
    println!("{mps}");
}

fn usb_clean(args: &[String]) {
    let [master, slave] = args else { die("usage: usb-clean <master-mount> <slave-mount>") };
    let all = mounts();
    let check_mount = |arg: &str| -> PathBuf {
        let p = std::fs::canonicalize(arg).unwrap_or_else(|_| die("mount point not found"));
        let s = p.to_string_lossy().into_owned();
        if !under_mount_parents(&s) || !all.iter().any(|(_, m)| *m == s) {
            die(&format!("{s} is not a mounted drive under /media, /run/media or /mnt"));
        }
        p
    };
    let (m, s) = (check_mount(master), check_mount(slave));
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

fn main() {
    // SAFETY: plain libc call.
    if unsafe { geteuid() } != 0 {
        die("must run as root (through sudo)");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("usb-format") => usb_format(&args[1..]),
        Some("usb-clean") => usb_clean(&args[1..]),
        _ => die(
            "usage: magvault-helper usb-format <device> <fs-label> <blocks> | usb-clean <master-mount> <slave-mount>",
        ),
    }
}
