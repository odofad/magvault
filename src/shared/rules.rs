//! Rules the root helper shares with the main program (rulebook §2): the root helper is a
//! separate, standalone binary that includes this one file (`#[path]`), so Clean (as root)
//! and the client always agree on mag folder names, set labels and the field backup file.
//!
//! Standard library only, no `crate::` paths: it compiles inside both binaries.

use std::collections::{BTreeMap, BTreeSet};

/// What a card holds, the last word of a folder name before its UUID (PLAN.md D40).
pub const MAG_KINDS: [&str; 3] = ["video", "photo", "mixed"];
/// The longest location in a folder name (D37).
pub const FOLDER_LOCATION_MAX: usize = 24;
/// The longest camera in a folder name (D37).
pub const FOLDER_CAMERA_MAX: usize = 12;

/// A mag folder name's parts (PLAN.md D37): `<YYYYMMDD>_<Location>_<Camera>_<Kind>_<uuid>`,
/// or `<YYYYMMDD>_<uuid>` as mags before Phase 7 have it. Read from the front (the date)
/// and the end (the UUID), never by position in the middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MagFolder<'a> {
    /// `YYYYMMDD`, the shoot day.
    pub date: &'a str,
    pub location: Option<&'a str>,
    pub camera: Option<&'a str>,
    pub kind: Option<&'a str>,
    /// The mag's UUID, lowercase.
    pub uuid: &'a str,
}

/// The parts of a mag folder name; `None` when it is not one.
pub fn mag_folder(name: &str) -> Option<MagFolder<'_>> {
    if !name.is_ascii() || name.len() < 45 {
        return None;
    }
    let (date, rest) = name.split_at(8);
    let (head, uuid) = name.split_at(name.len() - 36);
    if !date.bytes().all(|c| c.is_ascii_digit()) || !rest.starts_with('_') || !head.ends_with('_') {
        return None;
    }
    let uuid_ok = uuid.bytes().enumerate().all(|(i, c)| match i {
        8 | 13 | 18 | 23 => c == b'-',
        _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
    });
    if !uuid_ok {
        return None;
    }
    let mut f = MagFolder { date, location: None, camera: None, kind: None, uuid };
    if name.len() == 45 {
        return Some(f);
    }
    let middle = &name[9..name.len() - 37];
    let parts: Vec<&str> = middle.split('_').collect();
    let &[location, camera, kind] = parts.as_slice() else { return None };
    if !folder_word(location, FOLDER_LOCATION_MAX) || !folder_word(camera, FOLDER_CAMERA_MAX) {
        return None;
    }
    if !MAG_KINDS.contains(&kind) {
        return None;
    }
    (f.location, f.camera, f.kind) = (Some(location), Some(camera), Some(kind));
    Some(f)
}

/// A word of a folder name: letters, digits and `-`, a letter or digit first, at most `max`.
fn folder_word(w: &str, max: usize) -> bool {
    w.len() <= max
        && w.bytes().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && w.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

/// A mag folder name, in either form ([`mag_folder`]).
pub fn is_mag_folder(name: &str) -> bool {
    mag_folder(name).is_some()
}

/// The mag's UUID, from the end of its folder name.
pub fn mag_folder_uuid(name: &str) -> Option<&str> {
    mag_folder(name).map(|f| f.uuid)
}

/// Set label: upper-case letters, digits and `-`, starting with a letter or digit, at most
/// 12 characters (the ext4 label adds `_M` / `_S` and must stay within 16).
pub fn valid_set_label(l: &str) -> bool {
    let b = l.as_bytes();
    !b.is_empty()
        && b.len() <= 12
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'-')
}

/// The ext4 label of a set drive, `<SET>_M` or `<SET>_S`: (set label, `"M"` or `"S"`).
pub fn set_member_label(l: &str) -> Option<(&str, &str)> {
    let (set, suffix) = l.rsplit_once('_')?;
    (matches!(suffix, "M" | "S") && valid_set_label(set)).then_some((set, suffix))
}

/// Could this file-system label belong to a field-set drive? Any `<SET>_M` / `<SET>_S` whose
/// set part is upper-case letters, digits and `-` (at most 12), *without* the stricter
/// rule that a set label starts with a letter or digit. This is the safety check before a
/// format: it refuses rather than risk a drive that looks like a set drive (Wave 1
/// hardware retest: `-W1TEST_M` must still be refused). Labels Magvault writes are checked
/// with [`set_member_label`] / [`valid_fs_label`].
pub fn looks_like_set_drive_label(l: &str) -> bool {
    match l.rsplit_once('_') {
        Some((set, "M" | "S")) => {
            !set.is_empty()
                && set.len() <= 12
                && set.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
        }
        _ => false,
    }
}

/// The format guard's verdict on one device (the disk or one of its partitions) of an
/// unmounted drive, from `blkid -p -o export`, which reads the device itself rather than
/// udev's records (those can be stale in either direction: Wave 1 retests of 1164b02 and
/// ade3657). `exit` is blkid's exit code, `None` when it could not run. Returns the reason
/// to refuse, or `None` to allow. A probe that did not give a clear answer refuses.
pub fn unmounted_drive_refusal(exit: Option<i32>, export: &str) -> Option<String> {
    match exit {
        Some(0) => {
            let get = |k: &str| export.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("");
            let (fs, lab) = (get("TYPE="), get("LABEL="));
            (fs == "ext4" && looks_like_set_drive_label(lab)).then(|| {
                format!(
                    "drive is a field set drive ({lab}) that is not mounted; mount it first (Prepare never formats an unmounted set drive)"
                )
            })
        }
        Some(2) => None,
        Some(8) => Some(
            "drive has conflicting file-system signatures; Prepare never formats a drive it cannot identify".into(),
        ),
        Some(n) => Some(format!(
            "cannot identify the drive (blkid -p exit {n}); Prepare never formats a drive it cannot identify"
        )),
        None => Some(
            "cannot identify the drive (blkid did not run); Prepare never formats a drive it cannot identify".into(),
        ),
    }
}

/// A file-system label the helper may write: upper-case letters, digits, `-` and `_`,
/// starting with a letter or digit, at most 16 characters (ext4).
pub fn valid_fs_label(l: &str) -> bool {
    let b = l.as_bytes();
    !b.is_empty()
        && b.len() <= 16
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'-' || *c == b'_')
}

/// Decode the `\ooo` octal escapes of `/proc/self/mounts` and `mountinfo` (space, tab,
/// newline and backslash).
pub fn unescape_octal(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
            out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// (source, mount point) of the text of `/proc/self/mounts`.
pub fn mounts(text: &str) -> Vec<(String, String)> {
    let both = |l: &str| {
        let mut f = l.split(' ');
        Some((unescape_octal(f.next()?), unescape_octal(f.next()?)))
    };
    text.lines().filter_map(both).collect()
}

/// The numbers, as `st_dev` has them, of the file systems that the pool `pool` has mounted, from
/// the text of `/proc/self/mountinfo`. Its snapshots are not among them.
pub fn devices_of(pool: &str, mountinfo: &str) -> BTreeSet<u64> {
    let ours = |source: &str| {
        let below = source.strip_prefix(pool);
        !source.contains('@') && below.is_some_and(|r| r.is_empty() || r.starts_with('/'))
    };
    let one = |l: &str| {
        let (mount, of) = l.split_once(" - ")?;
        let source = unescape_octal(of.split(' ').nth(1)?);
        let (major, minor) = mount.split(' ').nth(2)?.split_once(':')?;
        ours(&source).then_some(device(major.parse().ok()?, minor.parse().ok()?))
    };
    mountinfo.lines().filter_map(one).collect()
}

/// Linux' number of a device in user space.
fn device(major: u64, minor: u64) -> u64 {
    (minor & 0xff) | ((major & 0xfff) << 8) | ((minor & !0xff) << 12) | ((major & !0xfff) << 32)
}

/// The lines of a field backup file (`magvault-backup.txt`), before the header values are
/// checked: the `key: value` header and the mag lines after `# mags`.
#[derive(Debug, Clone, PartialEq)]
pub struct BackupLines {
    pub header: BTreeMap<String, String>,
    /// (mag folder, `pending` or `synced`, updated)
    pub mags: Vec<(String, String, String)>,
}

/// Which part of a field backup file is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupFault {
    /// A mag line after `# mags`.
    MagLine,
    /// A header line.
    Header,
}

/// Split a field backup file into its header and mag lines. The error names the fault
/// and says what is wrong with which line (control characters escaped).
pub fn parse_backup_lines(text: &str) -> Result<BackupLines, (BackupFault, String)> {
    let mut header = BTreeMap::new();
    let mut mags = Vec::new();
    let mut in_mags = false;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with('#') {
            in_mags |= line.trim() == "# mags";
            continue;
        }
        if in_mags {
            let f: Vec<&str> = line.split(" | ").collect();
            if f.len() != 3 || line.matches('|').count() != 2 {
                let why = format!("line {}: mag line needs 3 fields separated by ' | '", n + 1);
                return Err((BackupFault::MagLine, why));
            }
            if !is_mag_folder(f[0]) {
                let why = format!("line {}: {:?} is not a mag folder name", n + 1, escape(f[0]));
                return Err((BackupFault::MagLine, why));
            }
            // Shared with the standalone helper, which cannot use the crate's enums.
            // §14 allowed: the words of fieldset::MagState.
            if !matches!(f[1], "pending" | "synced") {
                let why = format!("line {}: state {:?} must be pending or synced", n + 1, escape(f[1]));
                return Err((BackupFault::MagLine, why));
            }
            mags.push((f[0].to_string(), f[1].to_string(), f[2].to_string()));
        } else if let Some((k, v)) = line.split_once(':') {
            header.insert(k.trim().to_string(), v.trim().to_string());
        } else {
            return Err((BackupFault::Header, format!("line {}: expected `key: value`", n + 1)));
        }
    }
    Ok(BackupLines { header, mags })
}

/// Control characters as Rust escapes (as `util::esc`, which the helper cannot reach).
fn escape(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { c.escape_default().to_string() } else { c.to_string() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAG: &str = "20261120_0595c94d-f028-442b-b315-bdcaeff561aa";

    #[test]
    fn mag_folder_names() {
        assert!(is_mag_folder(MAG));
        assert!(!is_mag_folder(&MAG.to_uppercase()), "upper-case hex is not ours");
        assert!(!is_mag_folder(&MAG.replace('_', "-")));
        assert!(!is_mag_folder(&MAG[..44]));
    }

    #[test]
    fn a_folder_name_is_read_from_the_front_and_the_end() {
        let uuid = &MAG[9..];
        let old = mag_folder(MAG).unwrap();
        assert_eq!((old.date, old.uuid, old.location, old.kind), ("20261120", uuid, None, None));
        let name = format!("20250520_Maasai-Mara_FX6_video_{uuid}");
        let new = mag_folder(&name).unwrap();
        assert_eq!(
            new,
            MagFolder {
                date: "20250520",
                location: Some("Maasai-Mara"),
                camera: Some("FX6"),
                kind: Some("video"),
                uuid
            }
        );
        assert_eq!(mag_folder_uuid(&name), Some(uuid));
        for ok in ["20250520_Mara_Mixed_mixed_", "20250520_Ngorongoro-Crater-East_ABCDEFGHIJKL_photo_"] {
            assert!(is_mag_folder(&format!("{ok}{uuid}")), "{ok}");
        }
        for bad in [
            "20250520_Mara_FX6_audio_",
            "20250520_Mara_FX6_",
            "20250520_Mara_FX6_video_x_",
            "20250520_Mara__video_",
            "20250520_-Mara_FX6_video_",
            "20250520_Mara Plains_FX6_video_",
            "20250520_Mara_ABCDEFGHIJKLM_video_",
            "20250520_Ngorongoro-Crater-Eastern_FX6_video_",
            "20250520_Märа_FX6_video_",
            "2025052_Mara_FX6_video_",
        ] {
            assert!(!is_mag_folder(&format!("{bad}{uuid}")), "{bad}");
        }
    }

    #[test]
    fn set_labels_and_their_drive_labels() {
        assert!(valid_set_label("FIELD-A") && !valid_set_label("-FIELD") && !valid_set_label("field"));
        assert!(!valid_set_label("ABCDEFGHIJKLM"), "13 characters");
        assert_eq!(set_member_label("FIELD-A_M"), Some(("FIELD-A", "M")));
        assert_eq!(set_member_label("FIELD-A_X"), None);
        assert_eq!(set_member_label("-A_S"), None);
        // Every drive label of a valid set label is a valid file-system label.
        for l in ["A", "FIELD-A", "ABCDEFGHIJKL"] {
            assert!(valid_fs_label(&format!("{l}_M")) && valid_fs_label(&format!("{l}_S")), "{l}");
        }
    }

    #[test]
    fn the_format_guard_treats_any_set_like_label_as_a_set_drive() {
        // Regression (Wave 1 hardware retest of 1164b02): the guard must stay as broad as
        // before Wave 1, although Magvault never writes such a label.
        for l in ["W1TEST_M", "-W1TEST_M", "FIELD-A_S", "--_S"] {
            assert!(looks_like_set_drive_label(l), "{l}");
        }
        for l in ["W1TEST", "W1TEST_X", "_M", "w1test_M", "ABCDEFGHIJKLM_M"] {
            assert!(!looks_like_set_drive_label(l), "{l}");
        }
        // Every label Magvault writes for a set drive is caught by the guard too.
        assert!(set_member_label("FIELD-A_M").is_some() && looks_like_set_drive_label("FIELD-A_M"));
    }

    #[test]
    fn the_format_guard_decides_on_the_device_probe_alone() {
        // blkid -p found a file system: refuse only an ext4 set-like label, named as read.
        for l in ["W1TEST_M", "-W1TEST_M", "FIELD-A_S"] {
            let why = unmounted_drive_refusal(
                Some(0),
                &format!("UUID=x\nVERSION=1.0\nLABEL={l}\nTYPE=ext4\nUSAGE=filesystem\n"),
            );
            assert!(why.unwrap().contains(&format!("field set drive ({l}) that is not mounted")), "{l}");
        }
        assert_eq!(unmounted_drive_refusal(Some(0), "LABEL=CAMERA\nTYPE=ext4\n"), None);
        assert_eq!(unmounted_drive_refusal(Some(0), "LABEL=FIELD-A_M\nTYPE=vfat\n"), None);
        assert_eq!(unmounted_drive_refusal(Some(0), "LABEL_FATBOOT=FIELD-A_M\nTYPE=vfat\n"), None);
        assert_eq!(unmounted_drive_refusal(Some(0), "PTUUID=1234\nPTTYPE=dos\n"), None);
        // Nothing on the device: blank, allowed.
        assert_eq!(unmounted_drive_refusal(Some(2), ""), None);
        // Conflicting signatures, any other failure, or no blkid: refused, never "blank".
        assert!(unmounted_drive_refusal(Some(8), "").unwrap().contains("conflicting file-system signatures"));
        for e in [Some(1), Some(4), Some(-1), None] {
            assert!(unmounted_drive_refusal(e, "").unwrap().contains("cannot identify the drive"), "{e:?}");
        }
    }

    #[test]
    fn octal_escapes_are_decoded() {
        assert_eq!(unescape_octal("/media/op/A7SIII\\040128"), "/media/op/A7SIII 128");
        assert_eq!(unescape_octal("tab\\011and\\134slash"), "tab\tand\\slash");
        assert_eq!(unescape_octal("not\\08"), "not\\08");
    }

    #[test]
    fn only_what_the_pool_itself_has_mounted_is_its_own() {
        let info = "1 0 0:300 / /srv/magvault/mags rw - zfs vault/magvault/mags rw\n\
                    2 0 0:41 / /srv/magvault/x rw - zfs vault2/x rw\n\
                    3 0 0:42 / /srv/old/.zfs/snapshot/a rw - zfs vault/old@a ro\n\
                    4 0 8:17 / /srv/magvault/y rw,relatime shared:1 - ext4 /dev/sdb1 rw\n";
        assert_eq!(devices_of("vault", info), BTreeSet::from([device(0, 300)]));
        assert_eq!((device(0, 300), device(8, 17)), (0x10002c, 0x811));
        // As the kernel says them of a mount of this computer.
        use std::os::unix::fs::MetadataExt;
        let real = std::fs::read_to_string("/proc/self/mountinfo").unwrap();
        assert!(devices_of("proc", &real).contains(&std::fs::metadata("/proc").unwrap().dev()));
    }

    #[test]
    fn backup_lines_and_their_faults() {
        let ok = format!(
            "format: magvault-backup/1\nrole: master\n\n# mags\n# mag_folder | state | updated\n{MAG} | pending | t\n"
        );
        let b = parse_backup_lines(&ok).expect("valid");
        assert_eq!(b.header.get("role").map(String::as_str), Some("master"));
        assert_eq!(b.mags, vec![(MAG.to_string(), "pending".to_string(), "t".to_string())]);
        let bad_state = ok.replace("| pending |", "| lost |");
        assert_eq!(parse_backup_lines(&bad_state).unwrap_err().0, BackupFault::MagLine);
        let extra_bar = ok.replace("| t\n", "| t | x\n");
        assert_eq!(parse_backup_lines(&extra_bar).unwrap_err().0, BackupFault::MagLine);
        let header = ok.replace("role: master", "role master");
        assert_eq!(
            parse_backup_lines(&header).unwrap_err(),
            (BackupFault::Header, "line 2: expected `key: value`".to_string())
        );
    }
}
