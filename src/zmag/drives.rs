//! Raw drives for a new zmag or a replacement (PLAN.md "Create flow": "List available raw
//! drives"): whole disks with no partitions, no filesystem or pool signature and nothing
//! mounted. Read from `lsblk`; the helper checks each drive again as root before it writes.

use crate::shared::zmag_rules::valid_disk_name;
use std::collections::BTreeSet;

/// A drive that can go into a zmag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDrive {
    /// `sdi` (the helper takes the name, never a path).
    pub name: String,
    pub size: u64,
    pub model: String,
}

/// Loop devices are listed only where the test switch exists (as for USB Prepare).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loops {
    Hidden,
    Listed,
}

/// The raw drives in `lsblk -b -P` output (the columns of `fieldset::disks`).
pub fn raw(text: &str, loops: Loops) -> Vec<RawDrive> {
    let rows: Vec<_> = text.lines().map(crate::fieldset::disks::lsblk_pairs).collect();
    let get = |r: &std::collections::BTreeMap<String, String>, k: &str| r.get(k).cloned().unwrap_or_default();
    // A disk with any child (partition, holder) is in use.
    let parents: BTreeSet<String> = rows.iter().map(|r| get(r, "PKNAME")).filter(|p| !p.is_empty()).collect();
    rows.iter()
        .filter(|r| {
            let name = get(r, "NAME");
            let kind = get(r, "TYPE");
            let is_loop = kind == "loop";
            (kind == "disk" || (is_loop && loops == Loops::Listed))
                && valid_disk_name(&name)
                && !parents.contains(&name)
                && get(r, "FSTYPE").is_empty()
                && get(r, "MOUNTPOINT").is_empty()
                && get(r, "SIZE").parse::<u64>().unwrap_or(0) > 0
        })
        .map(|r| RawDrive {
            name: get(r, "NAME"),
            size: get(r, "SIZE").parse().unwrap_or(0),
            model: if get(r, "TYPE") == "loop" { "loop device".into() } else { get(r, "MODEL").trim().to_string() },
        })
        .collect()
}

/// The raw drives on this machine.
///
/// # Errors
/// `lsblk` missing or failing.
pub fn list() -> crate::error::Result<Vec<RawDrive>> {
    let loops =
        if std::path::Path::new(crate::fieldset::disks::ALLOW_LOOP).exists() { Loops::Listed } else { Loops::Hidden };
    Ok(raw(&crate::fieldset::disks::lsblk_text()?, loops))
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
    fn only_whole_unused_disks_are_raw() {
        let names = |l: Loops| raw(LSBLK, l).into_iter().map(|d| d.name).collect::<Vec<_>>();
        assert_eq!(names(Loops::Hidden), ["sdi", "sdn"]);
        assert_eq!(names(Loops::Listed), ["sdi", "sdn", "loop3"], "an empty loop device is not");
        let d = &raw(LSBLK, Loops::Hidden)[0];
        assert_eq!((d.size, d.model.as_str()), (4000787030016, "ST4000VN006"));
    }
}
