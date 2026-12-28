//! A key generated on the server and handed to its client (PLAN.md "Key module", "Generate
//! on server"): `ssh-keygen` makes the pair in a private folder in memory where there is
//! one (`/dev/shm`), both files are read back and removed at once, and the private key
//! lives only in a [`PrivateKey`] until the admin writes it to a chosen file or a mounted
//! USB drive. It is never stored on the server; dropping it wipes it.

use crate::error::Context;
use crate::error::{Error, Result};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// The private key file's name on a USB drive, and the default in a chosen folder.
pub const KEY_FILE: &str = "magvault-client.key";

/// A private key in memory. Not printed by `{:?}`; wiped when dropped.
pub struct PrivateKey(Vec<u8>);

impl PrivateKey {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0).into_owned()
    }

    pub(crate) fn of(text: String) -> PrivateKey {
        PrivateKey(text.into_bytes())
    }

    /// The key's bytes, to write without a copy.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// A key with this text, for tests of what shows it.
    #[cfg(test)]
    pub fn for_tests(text: &str) -> PrivateKey {
        PrivateKey::of(text.into())
    }
}

impl Drop for PrivateKey {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

impl std::fmt::Debug for PrivateKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PrivateKey(***)")
    }
}

/// A new key pair: the public key line and the private key.
#[derive(Debug)]
pub struct Generated {
    pub public: String,
    pub private: PrivateKey,
}

/// The ssh-keygen that makes keys. Unit tests on a machine without OpenSSH use the test
/// double `tests/fake-bin/ssh-keygen`.
fn ssh_keygen() -> PathBuf {
    #[cfg(test)]
    {
        let on_path =
            std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("ssh-keygen").is_file()));
        if !on_path {
            return PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-bin/ssh-keygen"));
        }
    }
    PathBuf::from("ssh-keygen")
}

/// Generate an ed25519 key pair for client `label` (comment `magvault:<label>`).
///
/// # Errors
/// No private folder can be made, or ssh-keygen fails.
pub fn generate(label: &str) -> Result<Generated> {
    // Only a folder in memory: ssh-keygen's files must never reach a disk.
    let base = PathBuf::from("/dev/shm");
    if !base.is_dir() {
        crate::bail!("no folder in memory (/dev/shm) to make the key in");
    }
    generate_in(&base, label)
}

/// The public key of a private one, `ssh-ed25519 <base64>`.
///
/// # Errors
/// No private folder can be made, or ssh-keygen does not take the key.
pub fn public_of(key: &PrivateKey) -> Result<String> {
    let base = PathBuf::from("/dev/shm");
    if !base.is_dir() {
        crate::bail!("no folder in memory (/dev/shm) to read the key in");
    }
    let dir = private_folder(&base)?;
    let file = dir.join("key");
    let out = write_private(key, &file).and_then(|_| {
        crate::cmd::Cmd::new(ssh_keygen()).args(["-y", "-f"]).arg(&file).timeout(crate::cmd::QUICK).run()
    });
    // ignore: the folder is in memory, readable by this account only
    let _ = std::fs::remove_dir_all(&dir);
    let (kind, blob) = super::parse_public(&out?)?;
    Ok(format!("{kind} {blob}"))
}

/// A new folder that no other account can look into.
pub(crate) fn private_folder(base: &Path) -> Result<PathBuf> {
    let dir = base.join(format!("magvault-key-{}", crate::util::uuid_v4()?));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .ctx(format!("cannot create a private folder in {}", base.display()))?;
    Ok(dir)
}

/// [`generate`], its private folder in `base`.
fn generate_in(base: &Path, label: &str) -> Result<Generated> {
    let dir = private_folder(base)?;
    let file = dir.join("key");
    let out = crate::cmd::Cmd::new(ssh_keygen())
        .args(["-q", "-t", "ed25519", "-N", "", "-C"])
        .arg(format!("magvault:{label}"))
        .arg("-f")
        .arg(&file)
        .timeout(crate::cmd::QUICK)
        .output();
    let private = std::fs::read(&file);
    let public = std::fs::read_to_string(dir.join("key.pub"));
    // Gone at once: the private key is kept in memory only.
    let _ = std::fs::remove_dir_all(&dir);
    let out = out?;
    if !out.status.success() {
        crate::bail!("ssh-keygen failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    let private = PrivateKey(private.ctx("ssh-keygen wrote no private key")?);
    let public = public.ctx("ssh-keygen wrote no public key")?.trim().to_string();
    super::parse_public(&public)?;
    Ok(Generated { public, private })
}

/// Write the private key to `path`, a new file (never over another), readable by its owner
/// only, synced to the disk (a USB drive is pulled out next). Returns the permission bits
/// the file really has: a filesystem without Unix permissions (FAT) does not keep 0600.
///
/// # Errors
/// The file exists, or cannot be written.
pub fn write_private(key: &PrivateKey, path: &Path) -> Result<u32> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|e| match e
        .kind()
    {
        std::io::ErrorKind::AlreadyExists => {
            Error::new(format!("{} exists already: choose another name", path.display()))
        }
        _ => Error::new(format!("cannot write {}: {e}", path.display())),
    })?;
    let res = f.write_all(&key.0).and_then(|()| f.sync_all());
    if let Err(e) = res {
        // A half-written key is no key.
        let _ = std::fs::remove_file(path);
        crate::bail!("cannot write {}: {e}", path.display());
    }
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o777);
    Ok(mode)
}

/// Only the owner may read or write a file with these permission bits.
pub fn kept_private(mode: u32) -> bool {
    mode & 0o077 == 0
}

/// Said after the key is written where it cannot be kept private.
pub const NOT_PRIVATE: &str =
    "this drive cannot keep the key private (FAT): move it to its machine and delete it from the stick";

/// What is said and logged once the key is written, and whether the file is readable by
/// its owner only (a FAT stick does not keep 0600: then the note says so).
pub fn written_note(label: &str, path: &Path, mode: u32) -> (bool, String) {
    let line = format!("private key for {label} written to {}; not kept on the server", path.display());
    if kept_private(mode) {
        (true, line)
    } else {
        (false, format!("{line}; {NOT_PRIVATE}"))
    }
}

/// Said when a generated key is dropped unwritten: its public key is revoked too.
pub fn discarded_note(label: &str) -> String {
    format!("private key for {label} discarded, not written; its public key is revoked")
}

/// A mounted USB or removable drive the key can be written to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    pub label: String,
    pub device: String,
    pub mount: PathBuf,
}

/// The mounted removable or USB filesystems in `lsblk -P` output, mounted where drives are
/// (`/media`, `/run/media`, `/mnt`): a partition counts when its disk is removable.
pub fn drives(lsblk: &str) -> Vec<Drive> {
    let rows: Vec<_> = lsblk.lines().map(crate::fieldset::disks::lsblk_pairs).collect();
    let get = |r: &std::collections::BTreeMap<String, String>, k: &str| r.get(k).cloned().unwrap_or_default();
    let removable = |r: &std::collections::BTreeMap<String, String>| {
        get(r, "RM") == "1" || get(r, "HOTPLUG") == "1" || get(r, "TRAN") == "usb"
    };
    rows.iter()
        .filter(|r| {
            let parent = rows.iter().find(|p| get(p, "NAME") == get(r, "PKNAME") && !get(r, "PKNAME").is_empty());
            let mount = get(r, "MOUNTPOINT");
            (removable(r) || parent.is_some_and(removable))
                && ["/media/", "/run/media/", "/mnt/"].iter().any(|m| mount.starts_with(m))
        })
        .map(|r| Drive {
            label: if get(r, "LABEL").is_empty() { "-".into() } else { get(r, "LABEL") },
            device: get(r, "PATH"),
            mount: PathBuf::from(get(r, "MOUNTPOINT")),
        })
        .collect()
}

/// The mounted USB drives now (none when lsblk cannot be run).
pub fn mounted_drives() -> Vec<Drive> {
    crate::fieldset::disks::lsblk_text().map(|t| drives(&t)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generated_pair_is_kept_in_memory_only() {
        let base = crate::testkit::scratch("keys-generate");
        let g = generate_in(&base, "wrangler-tablet").unwrap();
        let (kind, _) = crate::keys::parse_public(&g.public).unwrap();
        assert_eq!(kind, "ssh-ed25519");
        assert!(g.public.ends_with(" magvault:wrangler-tablet"), "{}", g.public);
        assert!(g.private.text().starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"));
        assert_eq!(format!("{:?}", g.private), "PrivateKey(***)");
        let left: Vec<_> = std::fs::read_dir(&base).unwrap().flatten().collect();
        assert!(left.is_empty(), "no key files left behind: {left:?}");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_private_key_goes_to_a_new_file_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::testkit::scratch("keys-write");
        let g = generate("dit-cart-a").unwrap();
        let p = dir.join(KEY_FILE);
        let mode = write_private(&g.private, &p).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), g.private.text());
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(mode == 0o600 && kept_private(mode), "the real bits are reported");
        assert!(!kept_private(0o755) && !kept_private(0o640) && kept_private(0o400), "FAT shows 0755");
        assert!(write_private(&g.private, &p).unwrap_err().msg().contains("exists already"), "never over a file");
        assert!(write_private(&g.private, &dir.join("no/such/dir/k")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_mounted_removable_drives_are_offered() {
        let lsblk = r#"NAME="sda" PATH="/dev/sda" TYPE="disk" RM="0" HOTPLUG="0" TRAN="sata" LABEL="" MOUNTPOINT="" PKNAME=""
NAME="sda1" PATH="/dev/sda1" TYPE="part" RM="0" HOTPLUG="0" TRAN="" LABEL="" MOUNTPOINT="/" PKNAME="sda"
NAME="sdh" PATH="/dev/sdh" TYPE="disk" RM="1" HOTPLUG="1" TRAN="usb" LABEL="" MOUNTPOINT="" PKNAME=""
NAME="sdh1" PATH="/dev/sdh1" TYPE="part" RM="1" HOTPLUG="1" TRAN="" LABEL="KEYSTICK" MOUNTPOINT="/media/magvault/KEYSTICK" PKNAME="sdh"
NAME="sdi" PATH="/dev/sdi" TYPE="disk" RM="0" HOTPLUG="0" TRAN="usb" LABEL="" MOUNTPOINT="" PKNAME=""
NAME="sdi1" PATH="/dev/sdi1" TYPE="part" RM="0" HOTPLUG="0" TRAN="" LABEL="" MOUNTPOINT="/run/media/magvault/1234-ABCD" PKNAME="sdi"
NAME="sdj" PATH="/dev/sdj" TYPE="disk" RM="1" HOTPLUG="1" TRAN="usb" LABEL="NOTMOUNTED" MOUNTPOINT="" PKNAME=""
NAME="sdk1" PATH="/dev/sdk1" TYPE="part" RM="1" HOTPLUG="1" TRAN="usb" LABEL="ODD" MOUNTPOINT="/srv/odd" PKNAME="sdk""#;
        let d = drives(lsblk);
        assert_eq!(
            d,
            [
                Drive {
                    label: "KEYSTICK".into(),
                    device: "/dev/sdh1".into(),
                    mount: "/media/magvault/KEYSTICK".into()
                },
                Drive { label: "-".into(), device: "/dev/sdi1".into(), mount: "/run/media/magvault/1234-ABCD".into() },
            ]
        );
    }
}
