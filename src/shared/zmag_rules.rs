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
pub const FIXED_PROPS: [(&str, &str); 4] =
    [("recordsize", "1M"), ("compression", "lz4"), ("atime", "off"), (TYPE_PROP, TYPE_VALUE)];

/// A cleared mag's folder waits under `<mags>/.clearing-<folder>` until the root helper
/// deletes it (`zmag-clear`), which deletes nothing else.
pub const CLEARING: &str = ".clearing-";

/// A mag folder name: `YYYYMMDD_<uuid>` (36 characters of hex and dashes).
pub fn valid_mag_folder(name: &str) -> bool {
    let Some((date, id)) = name.split_once('_') else { return false };
    date.len() == 8
        && date.bytes().all(|c| c.is_ascii_digit())
        && id.len() == 36
        && id
            .bytes()
            .enumerate()
            .all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == b'-' } else { c.is_ascii_hexdigit() })
}

/// `zmag-01` … `zmag-999`: two or three digits.
pub fn valid_name(name: &str) -> bool {
    let Some(n) = name.strip_prefix("zmag-") else { return false };
    (2..=3).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit())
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

/// A drive serial as lsblk and smartctl print it: 1–40 letters, digits, `-`, `_`, `.`.
pub fn valid_serial(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(valid_serial("Z1Z91EMK") && valid_serial("WD-WCC4E1234567") && valid_serial("314AKTRKFWCC"));
        for bad in ["", "a b", "x;rm", "Z1Z9/1", &"9".repeat(41)] {
            assert!(!valid_serial(bad), "{bad}");
        }
    }

    #[test]
    fn mag_folder_names() {
        assert!(valid_mag_folder("20261127_fbbc7e00-0000-4000-8000-000000000000"));
        for bad in [
            "20261127_x",
            "2026112_fbbc7e00-0000-4000-8000-000000000000",
            "../etc",
            "20261127_fbbc7e00-0000-4000-8000-00000000000/",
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
