//! Rules the root helper shares with the main program for zmags (PLAN.md "Zmag manager"):
//! the pool name `zmag-NN`, the role, the fixed pool properties, where a zmag is mounted,
//! the drive and snapshot names the helper accepts. The helper includes this one file
//! (`#[path]`), so the Zmag manager never asks for something the helper refuses.
//!
//! Standard library only, no `crate::` paths: it compiles inside both binaries.

/// The pool property that marks a zmag. Only pools with it are ever touched.
pub const TYPE_PROP: &str = "magvault:type";
pub const TYPE_VALUE: &str = "zmag";
/// The pool property that keeps the role chosen at creation.
pub const ROLE_PROP: &str = "magvault:role";
/// The roles (PLAN.md: chosen at creation).
pub const ROLES: [&str; 2] = ["primary", "backup"];
/// A zmag is mounted at `<MOUNT_BASE>/<name>` (the helper sets it; nobody chooses it).
pub const MOUNT_BASE: &str = "/mnt/zmags";
/// The hold tag Magvault puts on snapshots (`zfs hold magvault <snap>`).
pub const HOLD_TAG: &str = "magvault";

/// The dataset properties every zmag is created with (PLAN.md "Creation").
pub const FIXED_PROPS: [(&str, &str); 10] = [
    ("recordsize", "1M"),
    ("compression", "lz4"),
    ("atime", "off"),
    CHECK_PROP,
    (TYPE_PROP, TYPE_VALUE),
    SAFE_PROPS[0],
    SAFE_PROPS[1],
    SAFE_PROPS[2],
    SAFE_PROPS[3],
    SAFE_PROPS[4],
];

/// ZFS keeps no footage of a zmag in memory. Otherwise the hash check after a copy is answered
/// from there, and the drives are never read. Also set on an older zmag when
/// it is imported.
pub const CHECK_PROP: (&str, &str) = ("primarycache", "metadata");

/// Nothing on a zmag runs, acts as a device, or is shared (security review 2026-12-12, S1):
/// set on every dataset of a zmag before it is mounted, and on every new zmag; the same for
/// a new server's folders and a pool that is moved here. They only hold footage and records.
pub const SAFE_PROPS: [(&str, &str); 5] =
    [("setuid", "off"), ("devices", "off"), ("exec", "off"), ("sharenfs", "off"), ("sharesmb", "off")];

/// Why a pool's datasets may not be mounted as zmag `pool`, from `zfs list -H -o
/// name,type,mountpoint -r <pool>`: every dataset must be a file system (no volumes) that
/// mounts at `/mnt/zmags/<pool>` or below it, or not at all (`none`).
pub fn dataset_refusal(pool: &str, listed: &str) -> Option<String> {
    let home = format!("{MOUNT_BASE}/{pool}");
    for line in listed.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, kind, mount] = f[..] else { return Some(format!("cannot read the datasets of {pool}")) };
        if name != pool && !name.starts_with(&format!("{pool}/")) {
            return Some(format!("{name} is not a dataset of {pool}"));
        }
        if kind != "filesystem" {
            return Some(format!("{name} is a {kind}; a zmag holds file systems only"));
        }
        let inside = mount == home || mount.starts_with(&format!("{home}/")) || mount == "none";
        if !inside || mount.contains("/../") || mount.ends_with("/..") {
            return Some(format!("{name} would mount at {mount}, outside {home}"));
        }
    }
    None
}

/// A cleared mag's folder waits under `<mags>/.clearing-<folder>` until the root helper
/// deletes it (`zmag-clear`), which deletes nothing else.
pub const CLEARING: &str = ".clearing-";

/// A mag folder name, in either form (`rules::mag_folder`, PLAN.md D37). The helper
/// compiles `rules` beside this file, as the main program does.
pub fn valid_mag_folder(name: &str) -> bool {
    super::rules::is_mag_folder(name)
}

/// `zmag-01` … `zmag-999`: two or three digits.
pub fn valid_name(name: &str) -> bool {
    let Some(n) = name.strip_prefix("zmag-") else { return false };
    (2..=3).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit())
}

/// A zmag's layout (PLAN.md D33): one parity group that survives the loss of any one drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZLayout {
    Mirror,
    Raidz1,
    Raidz2,
    Raidz3,
}

/// The fewest and the most drives in a zmag.
pub const MIN_DRIVES: usize = 2;
pub const MAX_DRIVES: usize = 12;

impl ZLayout {
    /// The word `zpool create` takes.
    pub fn word(self) -> &'static str {
        match self {
            ZLayout::Mirror => "mirror",
            ZLayout::Raidz1 => "raidz1",
            ZLayout::Raidz2 => "raidz2",
            ZLayout::Raidz3 => "raidz3",
        }
    }

    pub fn parse(word: &str) -> Option<ZLayout> {
        [ZLayout::Mirror, ZLayout::Raidz1, ZLayout::Raidz2, ZLayout::Raidz3].into_iter().find(|l| l.word() == word)
    }

    /// How many of its `drives` may fail with nothing lost.
    pub fn survives(self, drives: usize) -> usize {
        match self {
            ZLayout::Mirror => drives.saturating_sub(1),
            ZLayout::Raidz1 => 1,
            ZLayout::Raidz2 => 2,
            ZLayout::Raidz3 => 3,
        }
    }

    /// How many drives' worth of space holds data.
    pub fn data_drives(self, drives: usize) -> usize {
        match self {
            ZLayout::Mirror => 1,
            other => drives.saturating_sub(other.survives(drives)),
        }
    }
}

/// The layouts offered for `drives` (PLAN.md D33), the default first: a mirror of 2; raidz1
/// or a 3-way mirror of 3; raidz1 or raidz2 of 4–6; raidz2 or raidz3 of 7–12 (no wide
/// raidz1: its rebuild takes long enough for a second failure). None outside 2–12.
pub fn layouts_for(drives: usize) -> &'static [ZLayout] {
    match drives {
        2 => &[ZLayout::Mirror],
        3 => &[ZLayout::Raidz1, ZLayout::Mirror],
        4..=6 => &[ZLayout::Raidz1, ZLayout::Raidz2],
        7..=MAX_DRIVES => &[ZLayout::Raidz2, ZLayout::Raidz3],
        _ => &[],
    }
}

pub fn layout_allowed(layout: ZLayout, drives: usize) -> bool {
    layouts_for(drives).contains(&layout)
}

/// The room a pool of drives of these sizes has for footage: its data drives, each used at
/// the smallest size, less about 3% for ZFS.
pub fn room(layout: ZLayout, sizes: &[u64]) -> u64 {
    let data = layout.data_drives(sizes.len()) as u64;
    sizes.iter().min().map_or(0, |m| m * data / 100 * 97)
}

pub fn valid_role(role: &str) -> bool {
    ROLES.contains(&role)
}

/// The next free name: one above the highest `zmag-NN` taken (`zmag-01` when none).
pub fn next_name<'a>(taken: impl IntoIterator<Item = &'a str>) -> String {
    let top = taken.into_iter().filter(|n| valid_name(n)).filter_map(|n| n[5..].parse::<u32>().ok()).max();
    format!("zmag-{:02}", top.map_or(1, |t| t + 1))
}

/// A whole-disk name under /dev the helper accepts: `sdX`, `vdX`, `xvdX`, `nvmeNnN`, `dm-N`
/// (a multipath device only; the helper checks that) and `loopN` (test machines only; the
/// caller checks that).
pub fn valid_disk_name(name: &str) -> bool {
    let letters = |s: &str| (1..=3).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_lowercase());
    let digits = |s: &str| !s.is_empty() && s.len() <= 3 && s.bytes().all(|c| c.is_ascii_digit());
    if let Some(r) = name.strip_prefix("xvd") {
        return letters(r);
    }
    if let Some(r) = name.strip_prefix("sd").or_else(|| name.strip_prefix("vd")) {
        return letters(r);
    }
    if let Some(r) = name.strip_prefix("nvme") {
        return r.split_once('n').is_some_and(|(a, b)| digits(a) && digits(b));
    }
    name.strip_prefix("loop").or_else(|| name.strip_prefix("dm-")).is_some_and(digits)
}

/// A snapshot of a zmag: `<zmag>[/<child>…]@<name>`, plain characters only.
pub fn valid_snapshot(snap: &str) -> bool {
    let Some((ds, name)) = snap.split_once('@') else { return false };
    let plain = |s: &str| {
        !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b':'))
    };
    let mut parts = ds.split('/');
    parts.next().is_some_and(valid_name) && parts.all(|p| plain(p) && p != "." && p != "..") && plain(name)
}

/// The pool a snapshot belongs to (`zmag-02` of `zmag-02/x@y`).
pub fn snapshot_pool(snap: &str) -> &str {
    let ds = snap.split('@').next().unwrap_or("");
    ds.split('/').next().unwrap_or("")
}

/// The helper's words when it refuses a drive SMART calls failing; the screen finds the
/// drive's serial after them and has serve remember it.
pub const FAILING: &str = "SMART says this drive is failing";

/// The helper marks a line that is a step for the log, not an answer for the screen.
pub const STEP: &str = "· ";

/// A drive serial as lsblk and smartctl print it: 1–40 letters, digits, `-`, `_`, `.`.
pub fn valid_serial(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_by_drive_count_always_survive_one_lost_drive() {
        use ZLayout::*;
        assert!(layouts_for(1).is_empty() && layouts_for(13).is_empty() && layouts_for(0).is_empty());
        assert_eq!(layouts_for(2), [Mirror]);
        assert_eq!(layouts_for(3), [Raidz1, Mirror]);
        assert_eq!(layouts_for(6), [Raidz1, Raidz2]);
        assert_eq!(layouts_for(7), [Raidz2, Raidz3], "no wide raidz1");
        for n in MIN_DRIVES..=MAX_DRIVES {
            for &l in layouts_for(n) {
                assert!(l.survives(n) >= 1 && l.data_drives(n) >= 1, "{n} {l:?}");
                assert_eq!(ZLayout::parse(l.word()), Some(l));
            }
        }
        assert_eq!((Mirror.survives(3), Mirror.data_drives(3)), (2, 1));
        assert_eq!((Raidz2.survives(6), Raidz2.data_drives(6)), (2, 4));
        assert_eq!(Raidz1.data_drives(4), 3, "today's zmags");
        assert!(layout_allowed(Raidz1, 4) && !layout_allowed(Raidz1, 7) && !layout_allowed(Mirror, 4));
        assert_eq!(ZLayout::parse("stripe"), None);
    }

    #[test]
    fn names_roles_and_the_next_free_name() {
        assert!(valid_name("zmag-01") && valid_name("zmag-123"));
        for bad in ["zmag-1", "zmag-1234", "zmag-0a", "tank", "zmag-", "ZMAG-01"] {
            assert!(!valid_name(bad), "{bad}");
        }
        assert!(valid_role("primary") && valid_role("backup") && !valid_role("spare"));
        assert_eq!(next_name([]), "zmag-01");
        assert_eq!(next_name(["zmag-01", "tank", "zmag-03"]), "zmag-04");
        assert_eq!(next_name(["zmag-99"]), "zmag-100");
        // A pool's datasets: file systems at /mnt/zmags/<pool> or below, or not mounted.
        let ok = "zmag-07\tfilesystem\t/mnt/zmags/zmag-07\nzmag-07/a\tfilesystem\t/mnt/zmags/zmag-07/a\nzmag-07/b\tfilesystem\tnone\n";
        assert_eq!(dataset_refusal("zmag-07", ok), None);
        for (bad, why) in [
            (
                "zmag-07\tfilesystem\t/mnt/zmags/zmag-07\nzmag-07/x\tfilesystem\t/etc/cron.d\n",
                "would mount at /etc/cron.d",
            ),
            ("zmag-07\tfilesystem\t/mnt/zmags/zmag-077\n", "outside /mnt/zmags/zmag-07"),
            ("zmag-07\tfilesystem\t/mnt/zmags/zmag-07/../../usr/lib\n", "outside"),
            ("zmag-07\tfilesystem\tlegacy\n", "would mount at legacy"),
            ("zmag-07/v\tvolume\t-\n", "is a volume"),
            ("tank/x\tfilesystem\t/mnt/zmags/zmag-07\n", "not a dataset of zmag-07"),
            ("zmag-07 filesystem /mnt/zmags/zmag-07\n", "cannot read"),
        ] {
            let got = dataset_refusal("zmag-07", bad).unwrap_or_default();
            assert!(got.contains(why), "{bad:?}: {got}");
        }
        assert!(valid_serial("Z1Z91EMK") && valid_serial("WD-WCC4E1234567") && valid_serial("314AKTRKFWCC"));
        for bad in ["", "a b", "x;rm", "Z1Z9/1", &"9".repeat(41)] {
            assert!(!valid_serial(bad), "{bad}");
        }
    }

    #[test]
    fn mag_folder_names() {
        assert!(valid_mag_folder("20261127_fbbc7e00-0000-4000-8000-000000000000"));
        assert!(valid_mag_folder("20261127_Maasai-Mara_FX6_video_fbbc7e00-0000-4000-8000-000000000000"), "D37");
        for bad in [
            "20261127_x",
            "2026112_fbbc7e00-0000-4000-8000-000000000000",
            "../etc",
            "20261127_fbbc7e00-0000-4000-8000-00000000000/",
            "20261127_../x_FX6_video_fbbc7e00-0000-4000-8000-000000000000",
            "",
        ] {
            assert!(!valid_mag_folder(bad), "{bad}");
        }
    }

    #[test]
    fn disk_and_snapshot_names() {
        for ok in ["sda", "sdab", "vdb", "xvdf", "nvme0n1", "nvme12n3", "loop7", "dm-0"] {
            assert!(valid_disk_name(ok), "{ok}");
        }
        for bad in ["sda1", "/dev/sda", "nvme0n1p1", "sd", "loop", "md0", "sda;rm", "dm-", "dm-0x", "nvme0"] {
            assert!(!valid_disk_name(bad), "{bad}");
        }
        assert!(valid_snapshot("zmag-02@auto-20251122-0200"));
        assert!(valid_snapshot("zmag-02/mags@first-copy-complete"));
        for bad in ["zmag-02", "tank@x", "zmag-02@", "zmag-02@a b", "zmag-02/../x@y", "zmag-02@x@y", "zmag-02@-x;"] {
            assert!(!valid_snapshot(bad), "{bad}");
        }
        assert_eq!(snapshot_pool("zmag-02/mags@x"), "zmag-02");
    }
}
