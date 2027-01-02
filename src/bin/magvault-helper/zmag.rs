//! The root helper's zmag verbs (PLAN.md "Zmag manager", "Sudo helper"). Each acts on zmags
//! only, but for the four that keep a pool's drives well, which the server's own pool needs too: a pool must carry `magvault:type=zmag`, a drive must be raw (for create and
//! replace) or a member of a zmag (for SMART), a snapshot must belong to a zmag. Every
//! argument is checked here; the caller is not trusted.
//!
//!   zmag-create <name> <role> <layout> <disk>…
//!       one parity group (mirror, raidz1, raidz2, raidz3) of 2 to 12 raw disks, the layout
//!       one allowed for that count (PLAN.md D33) (by their /dev/disk/by-id paths; a multipath map by
//!       its dm-uuid-mpath path; never two paths to one disk; drives of different sizes are
//!       used at the smallest, as ZFS does with -f) with the fixed properties, mounted at
//!       /mnt/zmags/<name> and owned by the calling user. Prints the mount point. A drive
//!       SMART says is failing is refused (as for replace's new drive).
//!   zmag-export <pool>                      eject: zpool export, the drives can then be removed
//!   zmag-import                             import every zmag-NN pool on the attached drives
//!                                           (by-id paths); one without magvault:type=zmag is
//!                                           exported again at once. Other pools are never touched.
//!   zmag-clear <mags folder>                delete the cleared mags waiting there: only
//!                                           directories named .clearing-YYYYMMDD_<uuid>
//!                                           directly in it (serve renamed them after its
//!                                           checks); nothing else, no symlink followed
//!   zmag-docked                             the same by itself, a moment after drives are
//!                                           plugged in (docked.rs): whole zmags only
//!   zmag-scrub <pool>                       start a scrub
//!   zmag-replace <pool> <old> <new-disk>    replace a drive (resilver runs by itself); a new
//!                                           drive SMART says is failing is refused
//!   zmag-smart <disk>                       print smartctl -i -H -A -l selftest (a multipath
//!                                           drive is read through its first path)
//!   zmag-selftest <disk>                    start a short SMART self-test
//!                                           (these four also for the server's own pool)
//!   zmag-hold | zmag-release <snapshot>     hold tag `magvault`
//!   zmag-destroy <snapshot>                 only a snapshot, never held

use super::readers::{caller, caller_group};
use super::setup_rules::is_pool_name;
use super::zmag_rules::{
    dataset_refusal, layout_allowed, layouts_for, snapshot_pool, valid_disk_name, valid_mag_folder, valid_name,
    valid_role, valid_snapshot, ZLayout, CHECK_PROP, CLEARING, FAILING, FIXED_PROPS, HOLD_TAG, MAX_DRIVES, MIN_DRIVES,
    MOUNT_BASE, ROLE_PROP, SAFE_PROPS, STEP, TYPE_PROP, TYPE_VALUE,
};
use super::{cmd, die, empty_or_absent, loop_allowed, mounts, read, run, tool, Cmd, TOOL_PATH};
use std::path::{Path, PathBuf};

/// A tool's exit code and stdout (stderr goes to the helper's own).
pub(super) fn capture(name: &str, args: &[&str]) -> (Option<i32>, String) {
    match Cmd::new(tool(name)).args(args).clear_env().env("PATH", TOOL_PATH).c_locale().timeout(cmd::QUICK).output() {
        Ok(o) => (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned()),
        Err(e) => die(&format!("cannot run {name}: {}", e.msg())),
    }
}

/// A tool's exit code, with no time limit (an import of a large or slow pool must not be
/// killed half way: security review 2026-12-12, S6).
pub(super) fn status_untimed(name: &str, args: &[&str]) -> Option<i32> {
    match Cmd::new(tool(name)).args(args).clear_env().env("PATH", TOOL_PATH).c_locale().same_group().status() {
        Ok(s) => s.code(),
        Err(e) => die(&format!("cannot run {name}: {e}")),
    }
}

/// The pool exists and is a zmag.
fn check_zmag(pool: &str) {
    if !valid_name(pool) {
        die(&format!("{pool:?} is not a zmag name (zmag-NN)"));
    }
    let (code, out) = capture("zfs", &["get", "-H", "-o", "value", TYPE_PROP, pool]);
    if code != Some(0) || out.trim() != TYPE_VALUE {
        die(&format!("{pool} is not a zmag pool on this server; only zmags are touched"));
    }
}

/// The pool is a zmag, or the server's own: its drives fail too.
fn check_kept(pool: &str) {
    if !super::setup::server_pools().iter().any(|p| p == pool) {
        check_zmag(pool);
    }
}

/// A raw disk: a whole disk with no partitions, holders, signature or mount.
fn check_raw(disk: &str) -> String {
    if !valid_disk_name(disk) {
        die(&format!("{disk:?} is not a disk name (sdX, vdX, nvmeNnN)"));
    }
    if disk.starts_with("loop") && !loop_allowed() {
        die("loop devices are not allowed (no root-owned /etc/magvault/allow-loop-devices)");
    }
    let sys = PathBuf::from("/sys/class/block").join(disk);
    if !sys.exists() || sys.join("partition").exists() {
        die(&format!("{disk} is not a whole disk"));
    }
    // Of the device-mapper devices only a multipath map is a drive (never LVM, crypt, …).
    if disk.starts_with("dm-") && !read(&sys.join("dm/uuid")).starts_with("mpath-") {
        die(&format!("{disk} is not a multipath device"));
    }
    let children = std::fs::read_dir(&sys)
        .map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with(disk)))
        .unwrap_or(true);
    if children || super::held(&sys) {
        die(&format!("{disk} has partitions or is in use; only raw drives are used"));
    }
    if read(&sys.join("size")).parse::<u64>().unwrap_or(0) == 0 {
        die(&format!("{disk} has no size"));
    }
    let dev = format!("/dev/{disk}");
    if mounts().iter().any(|(src, _)| src.starts_with(&dev)) {
        die(&format!("{dev} is mounted"));
    }
    // blkid -p exits 2 when it finds no signature on the device itself.
    let (code, _) = capture("blkid", &["-p", &dev]);
    if code != Some(2) {
        die(&format!("{dev} has a filesystem or pool signature; only raw drives are used"));
    }
    by_id(disk).unwrap_or(dev)
}

/// The stable path of a whole disk, `/dev/disk/by-id/<name>`, so that a pool does not
/// depend on `sdX` names, which can change between boots. `None` when the disk has none
/// (a loop device).
fn by_id(disk: &str) -> Option<String> {
    let dir = Path::new("/dev/disk/by-id");
    let names: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            std::fs::canonicalize(e.path()).is_ok_and(|t| t.file_name().is_some_and(|n| n.to_string_lossy() == disk))
        })
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    pick_by_id(&names).map(|n| dir.join(n).to_string_lossy().into_owned())
}

/// Of a disk's by-id names: a multipath map's `dm-uuid-mpath-` first, then a `wwn-` one
/// (the drive's own world-wide name), then a bus one (`ata-`, `scsi-`, `nvme-`), then any
/// other; never a partition's.
fn pick_by_id(names: &[String]) -> Option<&String> {
    let whole: Vec<&String> = names.iter().filter(|n| !n.contains("-part")).collect();
    let first = |p: &[&str]| whole.iter().copied().filter(|n| p.iter().any(|x| n.starts_with(x))).min();
    first(&["dm-uuid-mpath-"])
        .or_else(|| first(&["wwn-"]))
        .or_else(|| first(&["ata-", "scsi-", "nvme-"]))
        .or_else(|| whole.iter().copied().min())
}

/// What names the disk itself, whatever the path to it: its multipath map's uuid, else the
/// SCSI / ATA wwid the kernel reads from the drive (empty when there is none).
fn identity(disk: &str) -> String {
    let sys = PathBuf::from("/sys/class/block").join(disk);
    let dm = read(&sys.join("dm/uuid"));
    if dm.is_empty() {
        read(&sys.join("device/wwid"))
    } else {
        dm
    }
}

/// Two of the drives are paths to one disk (a dual-ported disk with no multipath map).
fn same_disk_twice(ids: &[(String, String)]) -> Option<(&str, &str)> {
    ids.iter().enumerate().find_map(|(i, (a, ia))| {
        ids[..i].iter().find(|(_, ib)| !ia.is_empty() && ib == ia).map(|(b, _)| (b.as_str(), a.as_str()))
    })
}

/// The drives' sizes differ: ZFS then uses each at the smallest size, but only with `-f`.
pub(super) fn sizes_differ(disks: &[String]) -> bool {
    let sizes: Vec<String> =
        disks.iter().map(|d| read(&PathBuf::from("/sys/class/block").join(d).join("size"))).collect();
    sizes.windows(2).any(|w| w[0] != w[1])
}

/// `part` is `disk` or one of its partitions (`sdk`, `sdk1`, `nvme0n1p1`).
fn same_disk(part: &str, disk: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    part.strip_prefix(disk).is_some_and(|r| r.is_empty() || digits(r) || r.strip_prefix('p').is_some_and(digits))
}

/// The old drive as the pool knows it: the path in `zpool status -P` that leads to this
/// disk (a by-id path for a pool made by Magvault), else the name as given.
fn pool_path(pool: &str, old: &str) -> String {
    let (_, status) = capture("zpool", &["status", "-P", pool]);
    status
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|p| p.starts_with("/dev/"))
        .find(|p| {
            std::fs::canonicalize(p).is_ok_and(|t| t.file_name().is_some_and(|n| same_disk(&n.to_string_lossy(), old)))
        })
        .map_or_else(|| old.to_string(), str::to_string)
}

/// A disk that belongs to a zmag or to the server's pool (its ZFS partition is labelled with the pool's name).
fn check_member(disk: &str) -> String {
    if !valid_disk_name(disk) {
        die(&format!("{disk:?} is not a disk name"));
    }
    let dev = format!("/dev/{disk}");
    let (_, out) = capture("lsblk", &["-n", "-r", "-o", "FSTYPE,LABEL", &dev]);
    let pool = out
        .lines()
        .filter_map(|l| l.split_once(' '))
        .find(|(fs, label)| *fs == "zfs_member" && (valid_name(label) || is_pool_name(label)))
        .map(|(_, label)| label.to_string());
    let Some(pool) = pool else { die(&format!("{dev} is not a drive of a zmag or of this server")) };
    check_kept(&pool);
    dev
}

/// Drives that may be erased for a pool of this layout, by their stable paths: a number the
/// layout is for (PLAN.md D33: one parity group that survives the loss of any one drive),
/// each a different disk, raw and healthy. Nothing is written here.
pub(super) fn checked_drives(layout: ZLayout, disks: &[String]) -> Vec<String> {
    if !(MIN_DRIVES..=MAX_DRIVES).contains(&disks.len()) || (1..disks.len()).any(|i| disks[..i].contains(&disks[i])) {
        die(&format!("{MIN_DRIVES} to {MAX_DRIVES} different drives are needed"));
    }
    if !layout_allowed(layout, disks.len()) {
        let ok: Vec<&str> = layouts_for(disks.len()).iter().map(|l| l.word()).collect();
        die(&format!("{} drives make a {}, not a {}", disks.len(), ok.join(" or a "), layout.word()));
    }
    let devs: Vec<String> = disks.iter().map(|d| check_raw(d)).collect();
    disks.iter().for_each(|d| check_healthy(d));
    let ids: Vec<(String, String)> = disks.iter().map(|d| (d.clone(), identity(d))).collect();
    if let Some((a, b)) = same_disk_twice(&ids) {
        die(&format!("{a} and {b} are two paths to the same disk; the drives must be different disks"));
    }
    devs
}

/// The drive that a path of [`checked_drives`] leads to is still the one that was shown, by its
/// size and, where it has one, its serial. Asked of the path that the pool is made with.
///
/// # Errors
/// What is there now.
pub(super) fn still_the_one(disk: &str, dev: &str, size: u64, serial: &str) -> Result<(), String> {
    let of = if disk.starts_with("dm-") { multipath_path(disk) } else { dev.to_string() };
    // `-P` as the list of the drives has it: some letters of a serial are written otherwise there.
    let ask = |dev: &str, what: &str| {
        let said = capture("lsblk", &["-d", "-b", "-P", "-o", what, dev]).1;
        said.split('"').nth(1).unwrap_or_default().trim().to_string()
    };
    match (ask(dev, "SIZE"), ask(&of, "SERIAL")) {
        (s, now) if s.parse() == Ok(size) && now == serial.trim() => Ok(()),
        (_, now) if now.is_empty() => Err(format!("{disk} is another one now")),
        (_, now) => Err(format!("{disk} is another one now, with the serial {now}")),
    }
}

fn create(args: &[String]) {
    const USAGE: &str = "usage: zmag-create zmag-NN primary|backup mirror|raidz1|raidz2|raidz3 <2 to 12 disks>";
    let [name, role, layout, disks @ ..] = args else { die(USAGE) };
    let Some(layout) = ZLayout::parse(layout) else { die(USAGE) };
    if !valid_name(name) || !valid_role(role) {
        die(USAGE);
    }
    let (_, pools) = capture("zpool", &["list", "-H", "-o", "name"]);
    if pools.lines().any(|p| p == name) {
        die(&format!("a pool named {name} exists already"));
    }
    let devs = checked_drives(layout, disks);
    let mp = Path::new(MOUNT_BASE).join(name);
    if !empty_or_absent(&mp) {
        die(&format!("{} is not empty", mp.display()));
    }
    let mps = mp.to_string_lossy().into_owned();
    let mut a = create_args(name, role, &mps, layout, &devs);
    // Every check `-f` would skip (in use, mounted, a signature) is made above; the size
    // mix is the one it is for (PLAN.md "Zmag manager": used at the smallest size, as ZFS).
    if sizes_differ(disks) {
        a.insert(1, "-f".into());
    }
    run("zpool", &a.iter().map(String::as_str).collect::<Vec<_>>());
    let (uid, gid) = (caller(), caller_group());
    let mags = mp.join("mags");
    std::fs::create_dir_all(&mags).unwrap_or_else(|e| die(&format!("cannot create {}: {e}", mags.display())));
    // mags/ before the mount point (security review 2026-12-12, S5): while the mount point
    // is still root's, the caller cannot swap mags/ for a link, and lchown never follows one.
    for p in [&mags, &mp] {
        std::os::unix::fs::lchown(p, Some(uid), Some(gid))
            .unwrap_or_else(|e| die(&format!("cannot hand {} to the caller: {e}", p.display())));
    }
    println!("{mps}");
}

/// `zpool create` for a zmag: 4K sectors, the fixed properties, the role, the mount point,
/// one parity group of the drives (PLAN.md D33).
fn create_args(name: &str, role: &str, mount: &str, layout: ZLayout, devs: &[String]) -> Vec<String> {
    let mut a: Vec<String> = "create -o ashift=12".split(' ').map(String::from).collect();
    for (k, v) in FIXED_PROPS {
        a.extend(["-O".into(), format!("{k}={v}")]);
    }
    a.extend(["-O".into(), format!("{ROLE_PROP}={role}"), "-m".into(), mount.into(), name.into()]);
    a.push(layout.word().into());
    a.extend(devs.iter().cloned());
    a
}

/// smartctl could read the drive (exit bits 0 and 1 clear).
fn smart_read(code: Option<i32>) -> bool {
    code.is_some_and(|c| c & 0b11 == 0)
}

fn replace(args: &[String]) {
    let [pool, old, new] = args else { die("usage: zmag-replace <pool> <old> <new-disk>") };
    check_kept(pool);
    // The old drive as `zpool status` names it: a disk, or the GUID of one that is gone.
    if !(valid_disk_name(old) || (!old.is_empty() && old.bytes().all(|c| c.is_ascii_digit()))) {
        die(&format!("{old:?} is not a drive name"));
    }
    let (_, status) = capture("zpool", &["status", "-L", pool]);
    if !status.lines().any(|l| l.split_whitespace().next() == Some(old.as_str())) {
        die(&format!("{old} is not a drive of {pool}"));
    }
    let dev = check_raw(new);
    check_healthy(new);
    let old = if valid_disk_name(old) { pool_path(pool, old) } else { old.clone() };
    run("zpool", &["replace", pool, &old, &dev]);
}

/// Refuse a drive SMART says is failing (`smartctl -H`): a zmag is never built or rebuilt
/// onto it. A drive smartctl cannot read (a loop device, some USB bridges) is not refused.
fn check_healthy(disk: &str) {
    if disk.starts_with("loop") {
        return;
    }
    let dev = if disk.starts_with("dm-") { multipath_path(disk) } else { format!("/dev/{disk}") };
    let (code, out) = capture("smartctl", &["-i", "-H", &dev]);
    if failing(code, &out) {
        let serial = serial(&out);
        die(&format!("{disk}{serial}: {FAILING}; it is not used"));
    }
}

/// smartctl -H says the drive is failing: exit bit 3 ("disk failing"), or its words for it
/// (ATA `FAILED!`, SAS `FAILURE PREDICTION THRESHOLD EXCEEDED`, an "impending failure").
fn failing(code: Option<i32>, out: &str) -> bool {
    let said = out.lines().any(|l| {
        let l = l.to_ascii_lowercase();
        (l.contains("overall-health") || l.contains("health status")) && (l.contains("fail") || l.contains("impending"))
    });
    code.is_some_and(|c| c & 0b1000 != 0) || said || out.contains("FAILURE PREDICTION")
}

/// ` (serial Z1Z91EMK)` from smartctl -i, or nothing.
fn serial(out: &str) -> String {
    out.lines()
        .find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("serial number")))
        .map(|(_, v)| format!(" (serial {})", v.trim()))
        .unwrap_or_default()
}

/// smartctl's exit status is a bit mask: bits 0 and 1 mean it could not read the drive;
/// the others report what it found (a failing drive is still read).
fn smart(disk: &str, args: &[&str]) {
    let member = check_member(disk);
    // smartctl cannot read a multipath map; it reads the disk through one of its paths.
    let dev = if disk.starts_with("dm-") { multipath_path(disk) } else { member };
    let mut a = args.to_vec();
    a.push(&dev);
    let (code, out) = capture("smartctl", &a);
    print!("{out}");
    if !smart_read(code) {
        die(&format!("smartctl could not read {dev}"));
    }
}

/// A path of the multipath map `disk` (its first slave by name, `/dev/sdm`).
fn multipath_path(disk: &str) -> String {
    let sys = PathBuf::from("/sys/class/block").join(disk);
    if !read(&sys.join("dm/uuid")).starts_with("mpath-") {
        die(&format!("{disk} is not a multipath device"));
    }
    let slaves: Vec<String> = std::fs::read_dir(sys.join("slaves"))
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    let Some(path) = first_path(slaves) else { die(&format!("{disk} has no path smartctl can read")) };
    format!("/dev/{path}")
}

/// Of a multipath map's slaves: the first plain disk by name (never another dm device).
fn first_path(mut slaves: Vec<String>) -> Option<String> {
    slaves.sort();
    slaves.into_iter().find(|s| valid_disk_name(s) && !s.starts_with("dm-") && !s.starts_with("loop"))
}

fn snapshot(verb: &str, args: &[String]) {
    let [snap] = args else { die(&format!("usage: {verb} <snapshot>")) };
    if !valid_snapshot(snap) {
        die(&format!("{snap:?} is not a zmag snapshot"));
    }
    check_zmag(snapshot_pool(snap));
    match verb {
        "zmag-hold" => run("zfs", &["hold", HOLD_TAG, snap]),
        "zmag-release" => run("zfs", &["release", HOLD_TAG, snap]),
        _ => {
            let (_, refs) = capture("zfs", &["get", "-H", "-p", "-o", "value", "userrefs", snap]);
            if refs.trim() != "0" {
                die(&format!("{snap} is held; release it before destroying"));
            }
            run("zfs", &["destroy", snap]);
        }
    }
}

/// The pools `zpool import` (no arguments) offers: (name, id, state) per `pool:` block.
pub(super) fn importable(text: &str) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(n) = line.strip_prefix("pool:") {
            out.push((n.trim().to_string(), String::new(), String::new()));
        } else if let (Some(v), Some(last)) = (line.strip_prefix("id:"), out.last_mut()) {
            last.1 = v.trim().to_string();
        } else if let (Some(v), Some(last)) = (line.strip_prefix("state:"), out.last_mut()) {
            last.2 = v.trim().to_string();
        }
    }
    out
}

/// Where `zpool import` looks for drives: their stable names. Loop devices have none, so with
/// the test switch on, /dev is searched too.
pub(super) fn search_in() -> Vec<&'static str> {
    let mut dirs = vec!["-d", "/dev/disk/by-id"];
    if loop_allowed() {
        dirs.extend(["-d", "/dev"]);
    }
    dirs
}

/// Which zmags an import takes: all, or those with every drive here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Which {
    All,
    Whole,
}

/// The state of a closed pool with all its drives plugged in.
pub(super) const WHOLE: &str = "ONLINE";

/// The closed zmags on the attached drives: name, id and state.
pub(super) fn closed_zmags() -> Vec<(String, String, String)> {
    let (_, offered) = capture("zpool", &["import"]);
    importable(&offered).into_iter().filter(|(n, id, _)| valid_name(n) && !id.is_empty()).collect()
}

/// Import every zmag the attached drives offer, each by its pool id (two exported pools can
/// share a name), searching /dev/disk/by-id so the pool keeps its stable paths.
pub(super) fn import(which: Which) {
    let (_, here) = capture("zpool", &["list", "-H", "-o", "name"]);
    let candidates: Vec<(String, String, String)> =
        closed_zmags().into_iter().filter(|(.., state)| which == Which::All || state == WHOLE).collect();
    if candidates.is_empty() {
        println!("no zmag to import on the attached drives");
        return;
    }
    // What happened to each pool, printed as it goes and repeated in the refusal when none
    // was imported, so the screen and the log name each pool and why.
    let mut said: Vec<String> = Vec::new();
    let mut say = |line: String| {
        println!("{line}");
        said.push(line);
    };
    // Each safe-import step on a line of its own, marked `· `, for the log; the screen shows the unmarked answer lines.
    let step = |line: String| println!("{STEP}{line}");
    let dirs = search_in();
    let mut imported = 0;
    for (name, id, state) in candidates {
        if here.lines().any(|p| p == name) {
            say(format!("{name}: a pool of that name is already imported; not imported"));
            continue;
        }
        step(format!("{name}: found on the attached drives (pool id {id}, {state})"));
        // Nothing mounted and not in the boot list until the pool checks out (S1): a pool
        // carries its own mount points, and a hostile one could mount over the system.
        let mut args = vec!["import", "-N", "-o", "cachefile=none"];
        args.extend(&dirs);
        args.push(&id);
        if status_untimed("zpool", &args) != Some(0) {
            say(format!("{name}: not imported ({state})"));
            continue;
        }
        step(format!("{name}: imported unmounted and off the boot list (-N, cachefile=none, {})", dirs.join(" ")));
        if let Err(why) = check_and_mount(&name) {
            say(export_again(&name, &why));
            continue;
        }
        // Checked: back on the boot list like a zmag made here (failure only means it is
        // imported again with `i` after a restart).
        if status_untimed("zpool", &["set", "cachefile=/etc/zfs/zpool.cache", &name]) != Some(0) {
            say(format!("{name}: imported, but not added to the boot list"));
        } else {
            step(format!("{name}: on the boot list (/etc/zfs/zpool.cache)"));
        }
        say(format!("{name}: imported"));
        imported += 1;
    }
    if imported == 0 {
        die(&format!("no zmag was imported: {}", said.join("; ")));
    }
}

/// An imported, unmounted pool: check it is a zmag, then make it safe and mount it, saying
/// each step for the log. `Err`: why it may not be used.
fn check_and_mount(name: &str) -> Result<(), String> {
    if let Some(why) = import_refusal(name) {
        return Err(why);
    }
    println!("{STEP}{name}: checked: {TYPE_PROP}={TYPE_VALUE}, every dataset a filesystem under {MOUNT_BASE}/{name}");
    if let Some(why) = make_safe_and_mount(name) {
        return Err(why);
    }
    super::docked::hand_over(name);
    let off: Vec<&str> = SAFE_PROPS.iter().map(|p| p.0).collect();
    println!(
        "{STEP}{name}: {} off on every dataset; mounted at {MOUNT_BASE}/{name} (nosuid, nodev, noexec)",
        off.join(", ")
    );
    Ok(())
}

/// Why an imported, unmounted pool may not be mounted as a zmag: not marked as one, or a
/// dataset that is a volume or would mount outside `/mnt/zmags/<name>`.
fn import_refusal(name: &str) -> Option<String> {
    let (_, kind) = capture("zfs", &["get", "-H", "-o", "value", TYPE_PROP, name]);
    if kind.trim() != TYPE_VALUE {
        return Some(format!("not a zmag (no {TYPE_PROP}={TYPE_VALUE})"));
    }
    let (code, listed) =
        capture("zfs", &["list", "-H", "-o", "name,type,mountpoint", "-t", "filesystem,volume", "-r", name]);
    if code != Some(0) {
        return Some("its datasets cannot be listed".into());
    }
    dataset_refusal(name, &listed)
}

/// Set the safe properties on every dataset, then mount each one, parents first, with the
/// same options again on the mount itself.
fn make_safe_and_mount(name: &str) -> Option<String> {
    let (_, listed) = capture("zfs", &["list", "-H", "-o", "name", "-r", name]);
    let mut datasets: Vec<&str> = listed.lines().filter(|l| !l.is_empty()).collect();
    datasets.sort_by_key(|d| d.matches('/').count());
    for ds in &datasets {
        for (k, v) in SAFE_PROPS.iter().chain([&CHECK_PROP]) {
            if status_untimed("zfs", &["set", &format!("{k}={v}"), ds]) != Some(0) {
                return Some(format!("cannot set {k}={v} on {ds}"));
            }
        }
    }
    for ds in &datasets {
        let (_, canmount) = capture("zfs", &["get", "-H", "-o", "value", "canmount", ds]);
        let (_, mount) = capture("zfs", &["get", "-H", "-o", "value", "mountpoint", ds]);
        if canmount.trim() != "on" || mount.trim() == "none" {
            continue;
        }
        if status_untimed("zfs", &["mount", "-o", "nosuid,nodev,noexec", ds]) != Some(0) {
            return Some(format!("{ds} could not be mounted"));
        }
    }
    None
}

/// Eject. A check that was stopped a moment ago may still have its last file open: a busy
/// pool is tried again for a few seconds, then the tool's own refusal stands.
fn export(pool: &str) {
    for _ in 0..5 {
        if capture("zpool", &["export", pool]).0 == Some(0) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    run("zpool", &["export", pool]);
}

/// Unmount and export a pool that is not let in; what to say about it. An export that fails
/// is said loudly, not fatal, so the rest of the import still runs (S6).
fn export_again(name: &str, why: &str) -> String {
    // `zpool export` unmounts this pool's datasets itself (and only this pool's).
    if status_untimed("zpool", &["export", "-f", name]) == Some(0) {
        format!("{name} refused: {why}; exported again")
    } else {
        format!("{name} refused: {why}; COULD NOT BE EXPORTED: run `sudo zpool export {name}` now")
    }
}

/// The entries of `dir` that are cleared mags waiting to be deleted.
fn waiting(names: &[String]) -> Vec<&String> {
    names.iter().filter(|n| n.strip_prefix(CLEARING).is_some_and(valid_mag_folder)).collect()
}

/// Delete the cleared mags waiting in the mags folder `dir`.
fn clear(dir: &str) {
    let root = Path::new(dir);
    if !root.is_absolute() || !root.is_dir() || dir.contains("..") {
        die(&format!("{dir:?} is not a mags folder"));
    }
    // Only the caller's own mags folder, a real folder (security review 2026-12-12, S7):
    // root never deletes cleared mags in a folder its caller does not own.
    let caller = std::env::var_os("SUDO_UID").map(|_| caller());
    match std::fs::symlink_metadata(root) {
        Ok(m) if m.file_type().is_dir() && Some(std::os::unix::fs::MetadataExt::uid(&m)) == caller => {}
        _ => die(&format!("{dir} is not the caller's own mags folder; nothing deleted")),
    }
    let names: Vec<String> = std::fs::read_dir(root)
        .unwrap_or_else(|e| die(&format!("cannot read {dir}: {e}")))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let todo = waiting(&names);
    if todo.is_empty() {
        println!("nothing waiting to be deleted");
        return;
    }
    for name in todo {
        let path = root.join(name);
        // Only a real directory: a symlink with that name is left alone.
        if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
            println!("{name}: not a directory; left alone");
            continue;
        }
        match std::fs::remove_dir_all(&path) {
            Ok(()) => println!("{} deleted", &name[CLEARING.len()..]),
            Err(e) => die(&format!("{} not fully deleted: {e}", path.display())),
        }
    }
}

/// A zmag verb; `false` when `verb` is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    match verb {
        "zmag-create" => create(args),
        "zmag-scrub" => {
            let [pool] = args else { die("usage: zmag-scrub <pool>") };
            check_kept(pool);
            run("zpool", &["scrub", pool]);
        }
        "zmag-export" => {
            let [pool] = args else { die("usage: zmag-export <pool>") };
            check_zmag(pool);
            export(pool);
        }
        "zmag-clear" => {
            let [dir] = args else { die("usage: zmag-clear <mags folder>") };
            clear(dir);
        }
        "zmag-import" => {
            if !args.is_empty() {
                die("usage: zmag-import");
            }
            import(Which::All);
        }
        "zmag-docked" => super::docked::take_in(),
        "zmag-replace" => replace(args),
        "zmag-smart" | "zmag-selftest" => {
            let [disk] = args else { die(&format!("usage: {verb} <disk>")) };
            if verb == "zmag-smart" {
                smart(disk, &["-i", "-H", "-A", "-l", "selftest"]);
            } else {
                smart(disk, &["-t", "short"]);
            }
        }
        "zmag-hold" | "zmag-release" | "zmag-destroy" => snapshot(verb, args),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zmag_is_created_as_one_parity_group_with_the_fixed_properties() {
        let devs: Vec<String> = ["sdi", "sdj", "sdk", "sdl"].iter().map(|d| format!("/dev/{d}")).collect();
        let two = create_args("zmag-05", "primary", "/mnt/zmags/zmag-05", ZLayout::Mirror, &devs[..2]).join(" ");
        assert!(two.ends_with("-m /mnt/zmags/zmag-05 zmag-05 mirror /dev/sdi /dev/sdj"), "{two}");
        let a = create_args("zmag-04", "backup", "/mnt/zmags/zmag-04", ZLayout::Raidz1, &devs).join(" ");
        assert_eq!(
            a,
            "create -o ashift=12 -O recordsize=1M -O compression=lz4 -O atime=off \
             -O primarycache=metadata -O magvault:type=zmag \
             -O setuid=off -O devices=off -O exec=off -O sharenfs=off -O sharesmb=off \
             -O magvault:role=backup -m /mnt/zmags/zmag-04 zmag-04 raidz1 /dev/sdi /dev/sdj /dev/sdk /dev/sdl"
        );
    }

    #[test]
    fn a_disk_is_named_by_its_wwn_then_its_bus_id_never_a_partition() {
        let v = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let names = v(&["ata-ST2000NM0033_Z1X5EYHG", "wwn-0x5000c50086c4f6bf-part1", "wwn-0x5000c50086c4f6bf"]);
        assert_eq!(pick_by_id(&names).unwrap(), "wwn-0x5000c50086c4f6bf");
        let names = v(&["usb-Foo-0:0", "ata-ST2000NM0033_Z1X5EYHG-part9", "ata-ST2000NM0033_Z1X5EYHG"]);
        assert_eq!(pick_by_id(&names).unwrap(), "ata-ST2000NM0033_Z1X5EYHG");
        assert_eq!(pick_by_id(&v(&["usb-Foo-0:0"])).unwrap(), "usb-Foo-0:0");
        assert!(pick_by_id(&v(&["wwn-0x1-part1"])).is_none());
        let mp = v(&["dm-name-mpatha", "dm-uuid-mpath-35000cca05859fccc", "wwn-0x5000cca05859fccc"]);
        assert_eq!(pick_by_id(&mp).unwrap(), "dm-uuid-mpath-35000cca05859fccc");
        let ids = |l: &[(&str, &str)]| l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let two =
            ids(&[("sdk", "naa.5000c50090a46e0d"), ("sdm", "naa.5000cca05859fccc"), ("sdo", "naa.5000cca05859fccc")]);
        assert_eq!(same_disk_twice(&two), Some(("sdm", "sdo")));
        assert_eq!(same_disk_twice(&ids(&[("sdk", ""), ("sdl", ""), ("sdm", "x")])), None, "no wwid: not compared");
        assert!(same_disk("sdk1", "sdk") && same_disk("sdk", "sdk") && same_disk("nvme0n1p9", "nvme0n1"));
        assert!(!same_disk("sdka1", "sdk") && !same_disk("sdl1", "sdk") && !same_disk("sdk1x", "sdk"));
    }

    #[test]
    fn smart_of_a_multipath_drive_is_read_through_its_first_path() {
        let v = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(first_path(v(&["sdo", "sdm"])).as_deref(), Some("sdm"));
        assert_eq!(first_path(v(&["dm-2", "sdo"])).as_deref(), Some("sdo"));
        assert_eq!(first_path(v(&[])), None);
    }

    #[test]
    fn only_cleared_mag_folders_are_deleted() {
        let v = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let names = v(&[
            ".clearing-20261127_fbbc7e00-0000-4000-8000-000000000000",
            "20261127_fbbc7e00-0000-4000-8000-000000000001",
            ".clearing-etc",
            ".clearing-../x",
            ".incoming",
        ]);
        assert_eq!(waiting(&names), [&names[0]]);
    }

    #[test]
    fn the_pools_zpool_import_offers() {
        let text = "   pool: zmag-02\n     id: 1234567890123\n  state: ONLINE\n action: The pool can be imported.\n config:\n\n\
\tzmag-02  ONLINE\n\n   pool: tank\n     id: 99\n  state: DEGRADED\n";
        assert_eq!(
            importable(text),
            vec![
                ("zmag-02".to_string(), "1234567890123".to_string(), "ONLINE".to_string()),
                ("tank".into(), "99".into(), "DEGRADED".into())
            ]
        );
        assert!(importable("no pools available to import\n").is_empty());
    }

    #[test]
    fn smartctl_findings_are_not_failures_but_a_drive_it_cannot_read_is() {
        assert!(smart_read(Some(0)) && smart_read(Some(8)) && smart_read(Some(64 + 4)));
        assert!(!smart_read(Some(1)) && !smart_read(Some(2)) && !smart_read(None));
    }

    #[test]
    fn a_drive_smart_calls_failing_is_never_used() {
        let ata = "Serial Number:    Z1Z91EMK\nSMART overall-health self-assessment test result: FAILED!\n";
        assert!(failing(Some(8), ata) && failing(Some(0), ata));
        assert_eq!(serial(ata), " (serial Z1Z91EMK)");
        let sas =
            "Serial number:        Z1Z91EMK\nSMART Health Status: FAILURE PREDICTION THRESHOLD EXCEEDED [asc=5d]\n";
        assert!(failing(Some(0), sas) && serial(sas) == " (serial Z1Z91EMK)");
        assert!(failing(Some(8), "SMART Health Status: HARDWARE IMPENDING FAILURE GENERAL HARD DRIVE FAILURE\n"));
        let ok = "Serial Number: ZC20L2LA\nSMART overall-health self-assessment test result: PASSED\nSMART Health Status: OK\n";
        assert!(!failing(Some(0), ok) && !failing(Some(64), ok), "past errors in the log are not a failing drive");
        assert!(!failing(Some(2), "") && serial("").is_empty(), "cannot be read: not refused here");
    }
}
