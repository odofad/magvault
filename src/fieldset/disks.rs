//! Drives that can be prepared (`lsblk`): removable or hot-plugged whole disks, never a
//! camera card, a card reader, the system disk or a drive of a set that is not mounted; loop
//! devices only where `ALLOW_LOOP` exists (tests).

use super::set::{BackupFile, Role, FILE};
use crate::cmd::{self, Cmd};
use crate::discover;
use crate::error::Result;
use crate::util::{esc, human};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Root-controlled switch that lets the helper (and the drive list) use loop devices, for
/// tests on machines without spare USB drives. Never present in production.
pub const ALLOW_LOOP: &str = "/etc/magvault/allow-loop-devices";

#[derive(Debug, Clone)]
pub struct Disk {
    pub path: String,
    pub size: u64,
    pub label: String,
    /// lsblk MODEL (for the operator: "ST320LM010" instead of /dev/sda).
    pub model: String,
    pub mounts: Vec<PathBuf>,
    pub backup: Option<BackupFile>,
}

impl Disk {
    pub fn line(&self) -> String {
        let state = match &self.backup {
            Some(b) => format!("set {} {} · {} pending", b.label, b.role.said(), b.pending()),
            None => "not valid".into(),
        };
        let mounts: Vec<String> = self.mounts.iter().map(|m| esc(&m.display().to_string())).collect();
        format!(
            "{}  {}  {}  {}  {}",
            self.path,
            human(self.size),
            if self.label.is_empty() { "-".into() } else { esc(&self.label) },
            if mounts.is_empty() { "not mounted".into() } else { mounts.join(", ") },
            state
        )
    }
}

pub(crate) fn lsblk_pairs(line: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut rest = line.trim();
    while let Some(eq) = rest.find("=\"") {
        let key = rest[..eq].trim().to_string();
        let after = &rest[eq + 2..];
        let Some(end) = after.find('"') else { break };
        out.insert(key, after[..end].to_string());
        rest = &after[end + 1..];
    }
    out
}

/// A whole disk lsblk reports as removable / USB (or a loop device on test machines),
/// either offered for Prepare or refused with the reason the operator sees.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: String,
    pub disk: std::result::Result<Disk, String>,
    /// Shown as a field set that waits to be opened, not as a drive.
    pub unread_set: bool,
}

const LSBLK_COLUMNS: &str = "NAME,PATH,SIZE,TYPE,RM,HOTPLUG,TRAN,FSTYPE,LABEL,MOUNTPOINT,PKNAME,MODEL";

pub(crate) fn lsblk_text() -> Result<String> {
    let out = Cmd::new("lsblk").args(["-b", "-P", "-o", LSBLK_COLUMNS]).c_locale().timeout(cmd::QUICK).output()?;
    if !out.status.success() {
        crate::bail!("lsblk failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(out.stdout_text())
}

/// Card readers by model name (USB readers show up as ordinary `sdX` disks).
fn is_card_reader_model(model: &str) -> bool {
    let m = model.to_lowercase();
    ["card reader", "cardreader", "card-reader", "sd/mmc", "sdxc", "sdhc", "microsd", "multi-card", "multi card"]
        .iter()
        .any(|k| m.contains(k))
}

/// Classify the whole disks in `lsblk -P` output. Offered: removable or USB disks
/// (`RM=1`, `HOTPLUG=1` or `TRAN=usb`; USB hard drives report `RM=0`), loop devices when
/// `allow_loop`. Not listed at all: camera cards (SD/MMC slots `mmcblk*`, card readers by
/// model, or a mounted camera layout per `is_camera`). Refused with a reason: disks with a
/// ZFS / LVM / RAID / LUKS signature, disks mounted outside /media, /run/media, /mnt.
pub fn classify_disks(text: &str, allow_loop: bool, is_camera: &dyn Fn(&Path) -> bool) -> Vec<Candidate> {
    let rows: Vec<BTreeMap<String, String>> = text.lines().map(lsblk_pairs).collect();
    let mut out = Vec::new();
    for r in &rows {
        let g = |k: &str| r.get(k).cloned().unwrap_or_default();
        let kind = g("TYPE");
        let name = g("NAME");
        let removable = g("RM") == "1" || g("HOTPLUG") == "1" || g("TRAN") == "usb";
        let ok_kind = (kind == "disk" && removable) || (kind == "loop" && allow_loop);
        let size: u64 = g("SIZE").parse().unwrap_or(0);
        if !ok_kind || size == 0 {
            continue;
        }
        let family: Vec<&BTreeMap<String, String>> =
            rows.iter().filter(|c| c.get("NAME") == Some(&name) || c.get("PKNAME") == Some(&name)).collect();
        let mounts: Vec<PathBuf> =
            family.iter().filter_map(|c| c.get("MOUNTPOINT")).filter(|m| !m.is_empty()).map(PathBuf::from).collect();
        if name.starts_with("mmcblk") || is_card_reader_model(&g("MODEL")) || mounts.iter().any(|m| is_camera(m)) {
            continue;
        }
        let path = g("PATH");
        let mut sigs: Vec<&str> = Vec::new();
        for c in &family {
            let sig = match c.get("FSTYPE").map(String::as_str) {
                Some("zfs_member") => "ZFS",
                Some("LVM2_member") => "LVM",
                Some("linux_raid_member") => "RAID",
                Some("crypto_LUKS") => "LUKS",
                _ => continue,
            };
            if !sigs.contains(&sig) {
                sigs.push(sig);
            }
        }
        if !sigs.is_empty() {
            out.push(Candidate {
                disk: Err(format!(
                    "{path} already holds {} data. Magvault will not erase it. Use another drive.",
                    sigs.join("/")
                )),
                path,
                unread_set: false,
            });
            continue;
        }
        if let Some(m) = mounts.iter().find(|m| !discover::MOUNT_PARENTS.iter().any(|p| m.starts_with(p))) {
            out.push(Candidate {
                disk: Err(format!(
                    "{path} is mounted at {} (outside /media, /run/media, /mnt); unmount it first, then Prepare",
                    esc(&m.display().to_string())
                )),
                path,
                unread_set: false,
            });
            continue;
        }
        let backup = mounts.iter().find_map(|m| BackupFile::load(m).ok().flatten());
        let label = family.iter().filter_map(|c| c.get("LABEL")).find(|l| !l.is_empty()).cloned().unwrap_or_default();
        if backup.is_none() {
            if let Some(why) = set_drive(&path, &family, &mounts) {
                let unread_set = mounts.iter().any(|m| super::unread_member(m).is_some());
                out.push(Candidate { disk: Err(why), path, unread_set });
                continue;
            }
        }
        out.push(Candidate {
            disk: Ok(Disk { path: path.clone(), size, label, model: g("MODEL").trim().to_string(), mounts, backup }),
            path,
            unread_set: false,
        });
    }
    out
}

/// Why a drive with no list that was read is a field set's all the same, and never offered for
/// Prepare: Prepare gave it an ext4 label (`<SET>_M`, `<SET>_S`), or there is a list on it.
/// Unmounted, it is simply a set that is not mounted; mounted, it needs a look first.
fn set_drive(path: &str, family: &[&BTreeMap<String, String>], mounts: &[PathBuf]) -> Option<String> {
    let member = family
        .iter()
        .filter(|c| c.get("FSTYPE").map(String::as_str) == Some("ext4"))
        .filter_map(|c| c.get("LABEL"))
        .find_map(|l| set_member_label(l));
    let list = mounts.iter().map(|m| std::fs::File::open(m.join(FILE))).find(|f| !gone(f));
    match (member, list) {
        (Some((set, role)), None) if mounts.is_empty() => Some(format!(
            "{path} is the {} of field set {set}: set not mounted. Mount it (both drives for sync and Clean); a set drive is never offered for Prepare",
            role.said()
        )),
        (Some((set, role)), None) => Some(format!(
            "{path} is labelled as the {} of field set {set} but its list is missing. Magvault will not erase it. Ask an administrator.",
            role.said()
        )),
        // Its top folder is closed, so whether there is a list on it is not known.
        (None, Some(Err(e))) if closed(&e) && mounts.iter().any(|m| m.join(FILE).metadata().is_err_and(|e| closed(&e))) => {
            Some(format!("{path} cannot be looked into from this login. Magvault will not erase it. Use another drive."))
        }
        (member, Some(Err(e))) if closed(&e) => {
            let set = member.map_or("a field set".to_string(), |(set, _)| format!("field set {set}"));
            Some(format!(
                "{path} belongs to {set}, which was filled under another login and cannot be read from here yet. Magvault will not erase it."
            ))
        }
        (_, Some(_)) => Some(format!(
            "{path} has a field set's list that is damaged. Magvault will not erase it. Ask an administrator."
        )),
        (None, None) => None,
    }
}

fn closed(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::PermissionDenied
}

fn gone(list: &std::io::Result<std::fs::File>) -> bool {
    list.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

/// `FIELD-A_M` → (`FIELD-A`, master): the filesystem label Prepare gives a set drive.
pub fn set_member_label(l: &str) -> Option<(String, Role)> {
    let (set, suffix) = crate::shared::rules::set_member_label(l)?;
    Some((set.to_string(), if suffix == "M" { Role::Master } else { Role::Slave }))
}

/// Whole disks lsblk reports (offered and refused), camera cards left out.
pub fn candidates() -> Result<Vec<Candidate>> {
    let is_camera = |m: &Path| discover::layout_of(m, &[]).is_some();
    Ok(classify_disks(&lsblk_text()?, Path::new(ALLOW_LOOP).exists(), &is_camera))
}

/// Disks that can be offered for Prepare (see `classify_disks`).
pub fn candidate_disks() -> Result<Vec<Disk>> {
    Ok(candidates()?.into_iter().filter_map(|c| c.disk.ok()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsblk_line() {
        let r = lsblk_pairs(
            r#"NAME="sdb" PATH="/dev/sdb" SIZE="64023257088" TYPE="disk" RM="1" LABEL="NEW 64" MOUNTPOINT="""#,
        );
        assert_eq!(r["SIZE"], "64023257088");
        assert_eq!(r["LABEL"], "NEW 64");
        assert_eq!(r["MOUNTPOINT"], "");
    }

    #[test]
    fn prepare_candidates_from_lsblk() {
        // Modelled on a real computer: OS NVMe, SD slot with a camera card, a USB hard drive (RM=0,
        // TRAN=usb) with an old ZFS pool, one with ext4 + LVM, a clean USB drive, a USB card
        // reader, a USB drive mounted as a system path, and a loop device.
        let t = r#"NAME="nvme0n1" PATH="/dev/nvme0n1" SIZE="512110190592" TYPE="disk" RM="0" HOTPLUG="0" TRAN="nvme" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="Samsung SSD"
NAME="nvme0n1p2" PATH="/dev/nvme0n1p2" SIZE="511000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="ext4" LABEL="" MOUNTPOINT="/" PKNAME="nvme0n1" MODEL=""
NAME="mmcblk0" PATH="/dev/mmcblk0" SIZE="127865454592" TYPE="disk" RM="0" HOTPLUG="1" TRAN="" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL=""
NAME="mmcblk0p1" PATH="/dev/mmcblk0p1" SIZE="127861260288" TYPE="part" RM="0" HOTPLUG="1" TRAN="" FSTYPE="exfat" LABEL="" MOUNTPOINT="/run/media/field1/disk" PKNAME="mmcblk0" MODEL=""
NAME="sda" PATH="/dev/sda" SIZE="320072933376" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="ST320LM010"
NAME="sda1" PATH="/dev/sda1" SIZE="320000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="zfs_member" LABEL="wildraid" MOUNTPOINT="" PKNAME="sda" MODEL=""
NAME="sdb" PATH="/dev/sdb" SIZE="500107862016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="ST500LM021"
NAME="sdb1" PATH="/dev/sdb1" SIZE="1000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="ext4" LABEL="boot" MOUNTPOINT="" PKNAME="sdb" MODEL=""
NAME="sdb2" PATH="/dev/sdb2" SIZE="499000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="LVM2_member" LABEL="" MOUNTPOINT="" PKNAME="sdb" MODEL=""
NAME="sdc" PATH="/dev/sdc" SIZE="1000204886016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="ext4" LABEL="SPARE" MOUNTPOINT="/media/field1/SPARE" PKNAME="" MODEL="Elements 25A2"
NAME="sdd" PATH="/dev/sdd" SIZE="63864569856" TYPE="disk" RM="1" HOTPLUG="1" TRAN="usb" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="SD/MMC Reader"
NAME="sdd1" PATH="/dev/sdd1" SIZE="63860375552" TYPE="part" RM="1" HOTPLUG="1" TRAN="" FSTYPE="exfat" LABEL="EOS" MOUNTPOINT="/media/field1/EOS" PKNAME="sdd" MODEL=""
NAME="sde" PATH="/dev/sde" SIZE="2000398934016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="ext4" LABEL="" MOUNTPOINT="/srv/backup" PKNAME="" MODEL="My Passport"
NAME="sdf" PATH="/dev/sdf" SIZE="31914983424" TYPE="disk" RM="1" HOTPLUG="1" TRAN="usb" FSTYPE="exfat" LABEL="A7S" MOUNTPOINT="/media/field1/A7S" PKNAME="" MODEL="Flash Drive"
NAME="loop0" PATH="/dev/loop0" SIZE="67108864" TYPE="loop" RM="0" HOTPLUG="0" TRAN="" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL=""
"#;
        let camera = |m: &Path| m == Path::new("/media/field1/A7S");
        let c = classify_disks(t, false, &camera);
        let paths: Vec<&str> = c.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(
            paths,
            vec!["/dev/sda", "/dev/sdb", "/dev/sdc", "/dev/sde"],
            "no NVMe, SD slot, card reader, camera card, loop"
        );
        assert_eq!(
            c[0].disk.as_ref().unwrap_err(),
            "/dev/sda already holds ZFS data. Magvault will not erase it. Use another drive."
        );
        assert_eq!(
            c[1].disk.as_ref().unwrap_err(),
            "/dev/sdb already holds LVM data. Magvault will not erase it. Use another drive."
        );
        let ok = c[2].disk.as_ref().unwrap();
        assert_eq!((ok.size, ok.label.as_str()), (1000204886016, "SPARE"), "USB drive with RM=0 accepted via TRAN=usb");
        assert!(c[3].disk.as_ref().unwrap_err().contains("mounted at /srv/backup (outside /media"));
        let with_loop = classify_disks(t, true, &camera);
        assert_eq!(with_loop.last().unwrap().path, "/dev/loop0");
    }

    #[test]
    fn unmounted_set_drive_is_never_offered_for_prepare() {
        let t = r#"NAME="sdg" PATH="/dev/sdg" SIZE="320072933376" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="ext4" LABEL="TESTSET1_M" MOUNTPOINT="" PKNAME="" MODEL="ST320LM010"
NAME="sdh" PATH="/dev/sdh" SIZE="500107862016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="" LABEL="" MOUNTPOINT="" PKNAME="" MODEL="ST500LM021"
NAME="sdh1" PATH="/dev/sdh1" SIZE="320000000000" TYPE="part" RM="0" HOTPLUG="0" TRAN="" FSTYPE="ext4" LABEL="TESTSET1_S" MOUNTPOINT="" PKNAME="sdh" MODEL=""
NAME="sdi" PATH="/dev/sdi" SIZE="1000204886016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="ext4" LABEL="OLD_M" MOUNTPOINT="/media/op/OLD_M" PKNAME="" MODEL="Elements"
NAME="sdj" PATH="/dev/sdj" SIZE="1000204886016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="ext4" LABEL="MY_MOVIES" MOUNTPOINT="" PKNAME="" MODEL="Elements"
NAME="sdk" PATH="/dev/sdk" SIZE="1000204886016" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" FSTYPE="exfat" LABEL="CARD_M" MOUNTPOINT="" PKNAME="" MODEL="Elements"
"#;
        let c = classify_disks(t, false, &|_: &Path| false);
        let e = |i: usize| c[i].disk.as_ref().unwrap_err().clone();
        assert_eq!(e(0), "/dev/sdg is the first drive of field set TESTSET1: set not mounted. Mount it (both drives for sync and Clean); a set drive is never offered for Prepare");
        assert!(
            e(1).starts_with("/dev/sdh is the second drive of field set TESTSET1: set not mounted."),
            "partition label counts"
        );
        assert!(
            e(2).ends_with("is labelled as the first drive of field set OLD but its list is missing. Magvault will not erase it. Ask an administrator."),
            "mounted without its list"
        );
        assert!(c[3].disk.is_ok(), "an ordinary ext4 label stays preparable");
        assert!(c[4].disk.is_ok(), "only ext4 set labels count");
        assert_eq!(set_member_label("FIELD-A_S").map(|(s, r)| (s, r.as_str())), Some(("FIELD-A".into(), "slave")));
        assert_eq!(set_member_label("lower_M"), None);
    }

    #[test]
    fn a_drive_whose_top_folder_is_closed_is_refused_and_not_called_a_field_sets() {
        use std::os::unix::fs::PermissionsExt;
        if crate::sys::is_root() {
            return; // nothing is closed to root
        }
        let mount = crate::testkit::scratch("disks-closed").join("MOVIES");
        std::fs::create_dir_all(&mount).unwrap();
        let mode = |m| std::fs::set_permissions(&mount, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o000);
        let why = set_drive("/dev/sdx", &[], std::slice::from_ref(&mount));
        mode(0o755);
        assert_eq!(
            why.unwrap(),
            "/dev/sdx cannot be looked into from this login. Magvault will not erase it. Use another drive."
        );
        assert_eq!(set_drive("/dev/sdx", &[], std::slice::from_ref(&mount)), None, "open and empty, it is offered");
    }

    #[test]
    fn a_drive_with_a_list_that_cannot_be_read_is_refused_by_prepare_whatever_its_label() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::testkit::scratch("disks-unread");
        for (label, mode, shown_as_set, says) in [
            ("OLD_M", 0o000, true, "belongs to field set OLD, which was filled under another login"),
            ("MOVIES", 0o000, false, "belongs to a field set, which was filled under another login"),
            ("OLD_S", 0o600, false, "a field set's list that is damaged"),
        ] {
            if crate::sys::is_root() && mode == 0 {
                continue; // nothing is closed to root
            }
            let mount = dir.join(label);
            std::fs::create_dir_all(&mount).unwrap();
            std::fs::write(mount.join(FILE), "not a list").unwrap();
            std::fs::set_permissions(mount.join(FILE), std::fs::Permissions::from_mode(mode)).unwrap();
            let list = BTreeMap::from([("FSTYPE".into(), "ext4".into()), ("LABEL".into(), label.to_string())]);
            let why = set_drive("/dev/sdx", &[&list], std::slice::from_ref(&mount)).unwrap();
            assert!(why.contains(says) && why.contains("Magvault will not erase it."), "{why}");
            assert_eq!(super::super::unread_member(&mount).is_some(), shown_as_set, "{label}");
        }
    }
}
