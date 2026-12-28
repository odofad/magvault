//! Raw drives for a new zmag or a replacement (PLAN.md "Create flow": "List available raw
//! drives"): whole disks with no partitions, no filesystem or pool signature and nothing
//! mounted. Read from `lsblk`; the helper checks each drive again as root before it writes.

use crate::shared::zmag_rules::valid_disk_name;
use std::collections::BTreeSet;

/// A drive that can go into a zmag: one disk, however many paths lead to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDrive {
    /// The kernel name the helper takes (`sdi`, or `dm-3` for a multipath device).
    pub name: String,
    pub size: u64,
    pub model: String,
    /// Tells two drives of one model apart (empty when lsblk has none, as for a loop).
    pub serial: String,
    /// Every path to this disk when there is more than one (`sdm`, `sdo`): a dual-ported
    /// disk is one drive, never two.
    pub paths: Vec<String>,
    pub multipath: Multipath,
    /// The root helper refused it once because SMART calls it failing (remembered by serial
    /// in the database; [`mark_failing`]). Shown red, never marked or chosen.
    pub failing: bool,
}

/// Mark the drives whose serial is among those SMART called failing.
pub fn mark_failing(drives: &mut [RawDrive], failing: &BTreeSet<String>) {
    for d in drives {
        d.failing = !d.serial.is_empty() && failing.contains(&d.serial);
    }
}

/// Whether the drive is a multipath device (preferred over its paths when it exists).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Multipath {
    #[default]
    No,
    Device,
}

impl RawDrive {
    /// What the drive list says after `raw, unused`.
    pub fn note(&self) -> String {
        match (self.multipath, self.paths.len()) {
            (Multipath::Device, _) => format!("multipath ({})", self.paths.join(" ")),
            (Multipath::No, 0 | 1) => String::new(),
            (Multipath::No, _) => format!("{} paths: {}", self.paths.len(), self.paths.join(" ")),
        }
    }
}

/// Loop devices are listed only where the test switch exists (as for USB Prepare).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loops {
    Hidden,
    Listed,
}

/// The `lsblk -P -b` columns the drive list reads (the WWN groups a disk's paths).
pub const COLUMNS: &str = "NAME,KNAME,SIZE,TYPE,FSTYPE,LABEL,PTTYPE,MOUNTPOINT,PKNAME,MODEL,SERIAL,WWN";

type Row = std::collections::BTreeMap<String, String>;

fn get(r: &Row, k: &str) -> String {
    r.get(k).map(|v| v.trim().to_string()).unwrap_or_default()
}

/// The kernel name (`KNAME`; `NAME` when the column is missing).
fn kname(r: &Row) -> String {
    let k = get(r, "KNAME");
    if k.is_empty() {
        get(r, "NAME")
    } else {
        k
    }
}

/// The raw drives in `lsblk -P -b -o <COLUMNS>` output: whole disks and multipath devices
/// with nothing on or under them. A multipath device is listed, its paths are not (they
/// hold it); paths that share a WWN without one are listed once, with every path named.
pub fn raw(text: &str, loops: Loops) -> Vec<RawDrive> {
    let rows: Vec<Row> = text.lines().map(crate::fieldset::disks::lsblk_pairs).collect();
    // A device with any child (partition, holder, multipath map) is in use.
    let parents: BTreeSet<String> = rows.iter().map(|r| get(r, "PKNAME")).filter(|p| !p.is_empty()).collect();
    let mut out: Vec<RawDrive> = Vec::new();
    let mut wwns: Vec<(String, usize)> = Vec::new();
    for r in &rows {
        let (name, kind) = (kname(r), get(r, "TYPE"));
        let size = get(r, "SIZE").parse::<u64>().unwrap_or(0);
        let fits = match kind.as_str() {
            "disk" => !name.starts_with("dm-"),
            "mpath" => name.starts_with("dm-"),
            "loop" => loops == Loops::Listed,
            _ => false,
        };
        // A partition table, even with no partition in it, is a signature the helper refuses.
        let unused =
            get(r, "FSTYPE").is_empty() && get(r, "PTTYPE").is_empty() && get(r, "MOUNTPOINT").is_empty() && size > 0;
        if !fits || !unused || !valid_disk_name(&name) || parents.contains(&name) {
            continue;
        }
        // A multipath device shows once per path, each line naming that path as parent.
        if let Some(d) = out.iter_mut().find(|d| d.name == name) {
            d.paths.push(get(r, "PKNAME"));
            continue;
        }
        // A multipath map has its disk's model and serial on its paths.
        let from = |k: &str| match kind.as_str() {
            "mpath" => rows.iter().find(|p| kname(p) == get(r, "PKNAME")).map(|p| get(p, k)).unwrap_or_default(),
            _ => get(r, k),
        };
        let model = if kind == "loop" { "loop device".to_string() } else { from("MODEL") };
        let serial = from("SERIAL");
        let wwn = get(r, "WWN");
        if let Some((_, at)) = wwns.iter().find(|(w, _)| !w.is_empty() && *w == wwn) {
            out[*at].paths.push(name);
            continue;
        }
        let (paths, multipath) = if kind == "mpath" {
            (vec![get(r, "PKNAME")], Multipath::Device)
        } else {
            (vec![name.clone()], Multipath::No)
        };
        wwns.push((wwn, out.len()));
        out.push(RawDrive { name, size, model, serial, paths, multipath, failing: false });
    }
    out
}

/// A disk that looks blank but is not listed, and why (shown under the drive lists, so a
/// drive is never missing without a word).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    /// `dm-3 (mpathc)` or `sdq`.
    pub drive: String,
    pub why: String,
}

/// Disks and multipath maps with a partition table and nothing else: no partitions, or
/// only empty ones (a stale partition map). Nothing on them, but not raw either. Disks holding a
/// filesystem, a pool member, LVM or a multipath map are in use and not named here.
pub fn left_out(text: &str) -> Vec<LeftOut> {
    let rows: Vec<Row> = text.lines().map(crate::fieldset::disks::lsblk_pairs).collect();
    let empty = |r: &Row| get(r, "FSTYPE").is_empty() && get(r, "MOUNTPOINT").is_empty();
    let mut out: Vec<LeftOut> = Vec::new();
    for r in &rows {
        let (name, kind) = (kname(r), get(r, "TYPE"));
        let fits = (kind == "disk" && !name.starts_with("dm-")) || (kind == "mpath" && name.starts_with("dm-"));
        if !fits
            || !empty(r)
            || !valid_disk_name(&name)
            || out.iter().any(|o| o.drive.split(' ').next() == Some(name.as_str()))
        {
            continue;
        }
        let kids: Vec<&Row> = rows.iter().filter(|c| get(c, "PKNAME") == name).collect();
        let grandkids = |c: &Row| rows.iter().any(|g| get(g, "PKNAME") == kname(c));
        let table = !get(r, "PTTYPE").is_empty();
        if (kids.is_empty() && !table) || !kids.iter().all(|c| get(c, "TYPE") == "part" && empty(c) && !grandkids(c)) {
            continue;
        }
        let shown = get(r, "NAME");
        let drive = if shown.is_empty() || shown == name { name } else { format!("{name} ({shown})") };
        out.push(LeftOut { drive, why: "has a partition table with nothing on it; wipe it to use it".into() });
    }
    out
}

/// The paths of a multipath drive (`dm-1` → `sdm`, `sdo`), by name, under `sys`
/// (`/sys/class/block`; a scratch folder in tests); empty for any other drive.
pub fn paths_in(sys: &std::path::Path, name: &str) -> Vec<String> {
    if !name.starts_with("dm-") {
        return Vec::new();
    }
    let mut v: Vec<String> = std::fs::read_dir(sys.join(name).join("slaves"))
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// The drives a zmag can use, and the blank-looking ones it cannot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub raw: Vec<RawDrive>,
    pub left_out: Vec<LeftOut>,
    /// Every block device's serial and WWN, by name, so a pool's drives can be told apart
    /// by more than `sdX` ([`ids`]).
    pub ids: std::collections::BTreeMap<String, DriveId>,
    /// The names of the ZFS pools that drives here are of, open or not.
    pub pools: Vec<String>,
}

/// The pools in `lsblk`'s output, by name, each once.
fn pools(text: &str) -> Vec<String> {
    let rows = text.lines().map(crate::fieldset::disks::lsblk_pairs);
    let mut all: Vec<String> =
        rows.filter(|r| get(r, "FSTYPE") == "zfs_member").map(|r| get(&r, "LABEL")).filter(|l| !l.is_empty()).collect();
    all.sort();
    all.dedup();
    all
}

/// What tells a disk apart beyond its kernel name, which can change at the next boot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriveId {
    pub serial: String,
    pub wwn: String,
}

impl DriveId {
    /// `ZA1B2C3D · 0x5000c500a1b2c3d4`, the parts known; empty when none is.
    pub fn label(&self) -> String {
        [self.serial.as_str(), self.wwn.as_str()]
            .iter()
            .filter(|p| !p.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Each device's [`DriveId`] by `NAME` and `KNAME`: a partition or a multipath device with
/// none of its own takes its parent's (`PKNAME`), so `sdb1` and `dm-3` name their disk.
pub fn ids(text: &str) -> std::collections::BTreeMap<String, DriveId> {
    let rows: Vec<Row> = text.lines().map(crate::fieldset::disks::lsblk_pairs).collect();
    let own = |r: &Row| DriveId { serial: get(r, "SERIAL"), wwn: get(r, "WWN") };
    let mut by: std::collections::BTreeMap<String, DriveId> = std::collections::BTreeMap::new();
    for r in rows.iter().filter(|r| !own(r).label().is_empty()) {
        for n in [get(r, "NAME"), kname(r)] {
            by.entry(n).or_insert_with(|| own(r));
        }
    }
    for r in &rows {
        let parent = by.get(&get(r, "PKNAME")).cloned();
        if let (true, Some(p)) = (own(r).label().is_empty(), parent) {
            for n in [get(r, "NAME"), kname(r)] {
                by.entry(n).or_insert_with(|| p.clone());
            }
        }
    }
    by.remove("");
    by
}

/// The raw drives on this machine, and those left out.
///
/// # Errors
/// `lsblk` missing or failing.
pub fn list() -> crate::error::Result<Found> {
    let loops =
        if std::path::Path::new(crate::fieldset::disks::ALLOW_LOOP).exists() { Loops::Listed } else { Loops::Hidden };
    let text =
        crate::cmd::Cmd::new("lsblk").args(["-P", "-b", "-o", COLUMNS]).c_locale().timeout(crate::cmd::QUICK).run()?;
    Ok(Found { raw: raw(&text, loops), left_out: left_out(&text), ids: ids(&text), pools: pools(&text) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LSBLK: &str = r#"NAME="sda" PATH="/dev/sda" SIZE="500107862016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="sata" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="Samsung SSD"
NAME="sda1" PATH="/dev/sda1" SIZE="500000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="ext4" LABEL="" MOUNTPOINT="/" PKNAME="sda" MODEL=""
NAME="sde" PATH="/dev/sde" SIZE="4000787030016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="sata" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="ST4000VN006"
NAME="sde1" PATH="/dev/sde1" SIZE="4000000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="zfs_member" LABEL="zmag-02" MOUNTPOINT="" PKNAME="sde" MODEL=""
NAME="sdi" PATH="/dev/sdi" SIZE="4000787030016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="sata" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="ST4000VN006     "
NAME="sdj" PATH="/dev/sdj" SIZE="4000787030016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="sata" FSTYPE="zfs_member" LABEL="old" MOUNTPOINT="" PKNAME="" MODEL="WD40EFAX"
NAME="sdn" PATH="/dev/sdn" SIZE="64000000000" TYPE="disk" RM="1" HOTPLUG="1" TRAN="usb" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="USB flash"
NAME="sr0" PATH="/dev/sr0" SIZE="1073741312" TYPE="rom" RM="1" HOTPLUG="0" TRAN="sata" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="DVD"
NAME="loop3" PATH="/dev/loop3" SIZE="1073741824" TYPE="loop" RM="0" HOTPLUG="0" TRAN="" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL=""
NAME="loop4" PATH="/dev/loop4" SIZE="0" TYPE="loop" RM="0" HOTPLUG="0" TRAN="" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL=""
"#;

    #[test]
    fn a_multipath_drives_paths_are_its_slaves() {
        let sys = crate::testkit::scratch("zmag-slaves");
        std::fs::create_dir_all(sys.join("dm-1/slaves/sdo")).unwrap();
        std::fs::create_dir_all(sys.join("dm-1/slaves/sdm")).unwrap();
        std::fs::create_dir_all(sys.join("sdk/slaves")).unwrap();
        assert_eq!(paths_in(&sys, "dm-1"), ["sdm", "sdo"]);
        assert!(paths_in(&sys, "sdk").is_empty() && paths_in(&sys, "dm-9").is_empty());
        let _ = std::fs::remove_dir_all(&sys);
    }

    #[test]
    fn a_disk_with_two_paths_is_one_drive_and_a_multipath_device_replaces_its_paths() {
        let line = |n: &str, t: &str, pk: &str, m: &str, w: &str| {
            let serial = if m.is_empty() { "" } else { "PCKBJ6UX" };
            format!("NAME=\"{n}\" KNAME=\"{n}\" SIZE=\"3000592982016\" TYPE=\"{t}\" FSTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"{pk}\" MODEL=\"{m}\" SERIAL=\"{serial}\" WWN=\"{w}\"\n")
        };
        // Blacklisted from multipath: both paths are plain disks with the same WWN.
        let two = line("sdm", "disk", "", "HGST HUS724030ALS640", "0x5000cca05859fccc")
            + &line("sdn", "disk", "", "MG04ACA2", "0x5000039aabb80159")
            + &line("sdo", "disk", "", "HGST HUS724030ALS640", "0x5000cca05859fccc");
        let d = raw(&two, Loops::Hidden);
        assert_eq!(d.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["sdm", "sdn"]);
        assert_eq!(
            (d[0].paths.clone(), d[0].note()),
            (vec!["sdm".to_string(), "sdo".into()], "2 paths: sdm sdo".into())
        );
        assert_eq!(d[1].note(), "");
        // multipathd holds both paths: the device is listed once (kernel name dm-0), not its paths.
        let mp = line("sdm", "disk", "", "HGST HUS724030ALS640", "0x5000cca05859fccc")
            + &line("sdo", "disk", "", "HGST HUS724030ALS640", "0x5000cca05859fccc")
            + &line("dm-0", "mpath", "sdm", "", "").replacen("NAME=\"dm-0\"", "NAME=\"mpatha\"", 1)
            + &line("dm-0", "mpath", "sdo", "", "").replacen("NAME=\"dm-0\"", "NAME=\"mpatha\"", 1);
        let d = raw(&mp, Loops::Hidden);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(
            (d[0].name.as_str(), d[0].model.as_str(), d[0].multipath),
            ("dm-0", "HGST HUS724030ALS640", Multipath::Device)
        );
        assert_eq!((d[0].note(), d[0].serial.as_str()), ("multipath (sdm sdo)".into(), "PCKBJ6UX"), "from its path");
        assert!(left_out(&mp).is_empty(), "the paths hold a map: in use, not left out");
        // Each name has its disk's serial and WWN; the multipath device its path's.
        let id = ids(&mp);
        assert_eq!(id["sdm"].label(), "PCKBJ6UX · 0x5000cca05859fccc");
        assert_eq!((id["dm-0"].clone(), id["mpatha"].clone()), (id["sdm"].clone(), id["sdm"].clone()));
        let part = line("sde1", "part", "sde", "", "");
        let id = ids(&(line("sde", "disk", "", "ST4000VN006", "") + &part));
        assert_eq!(
            (id["sde"].label(), id["sde1"].label()),
            ("PCKBJ6UX".into(), "PCKBJ6UX".into()),
            "a partition its disk's"
        );
        // A multipath device with an empty partition (a stale map) is not raw; it is named.
        let used = mp + &line("dm-1", "part", "dm-0", "", "").replacen("NAME=\"dm-1\"", "NAME=\"mpatha-part1\"", 1);
        assert!(raw(&used, Loops::Hidden).is_empty());
        let out = left_out(&used);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(out[0].drive, "dm-0 (mpatha)");
        assert!(out[0].why.starts_with("has a partition table"));
    }

    #[test]
    fn only_whole_unused_disks_are_raw() {
        let names = |l: Loops| raw(LSBLK, l).into_iter().map(|d| d.name).collect::<Vec<_>>();
        assert_eq!(names(Loops::Hidden), ["sdi", "sdn"]);
        assert_eq!(names(Loops::Listed), ["sdi", "sdn", "loop3"], "an empty loop device is not");
        let d = &raw(LSBLK, Loops::Hidden)[0];
        assert_eq!((d.size, d.model.as_str()), (4000787030016, "ST4000VN006"));
        // The OS disk (ext4) and the old pool member (zfs_member) are in use: not left out.
        assert!(left_out(LSBLK).is_empty());
        assert_eq!(pools(LSBLK), ["old", "zmag-02"]);
        let blank = "NAME=\"sdq\" SIZE=\"4000787030016\" TYPE=\"disk\" FSTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"\"\nNAME=\"sdq1\" SIZE=\"4000000000000\" TYPE=\"part\" FSTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"sdq\"\n";
        assert_eq!(left_out(blank).iter().map(|o| o.drive.as_str()).collect::<Vec<_>>(), ["sdq"]);
        // A partition table with no partition in it: not raw, named.
        let gpt = "NAME=\"sdr\" SIZE=\"4000787030016\" TYPE=\"disk\" FSTYPE=\"\" PTTYPE=\"gpt\" MOUNTPOINT=\"\" PKNAME=\"\"\n";
        assert!(raw(gpt, Loops::Hidden).is_empty());
        assert_eq!(left_out(gpt).iter().map(|o| o.drive.as_str()).collect::<Vec<_>>(), ["sdr"]);
    }
}
