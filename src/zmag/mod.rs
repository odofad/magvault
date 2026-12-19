//! Zmags (PLAN.md "Zmag manager", D33): sets of 2 to 12 drives in one ZFS parity group for server-side cold
//! storage, each with a role chosen at creation (primary or backup). Only pools with the
//! property `magvault:type=zmag` are ever read or touched.
//!
//! What runs unprivileged lives here: reading pools, their state and snapshots (`zfs`),
//! SMART output and raw drives (`drives`), the database rows (`store`), the whole-mag
//! copies and auto-backup inside serve (`copy`), and serve's requests (`apply`). What needs
//! root (create, scrub, replace, SMART, snapshot hold / release / destroy) goes through the
//! root helper with the sudo password every time (`helper`).

pub mod apply;
pub mod copy;
pub mod drives;
pub mod helper;
pub mod onzmag;
pub mod paths;
pub mod pull;
pub mod smart;
pub mod store;
pub mod view;
pub mod zfs;

pub use crate::shared::zmag_rules::{
    layout_allowed, layouts_for, next_name, valid_name, valid_serial, ZLayout, FAILING, HOLD_TAG, MAX_DRIVES,
    MIN_DRIVES, MOUNT_BASE, ROLE_PROP, TYPE_PROP, TYPE_VALUE,
};

crate::text_enum! {
    /// A zmag's role (`zmags.role`, pool property `magvault:role`).
    pub enum Role {
        Primary = "primary",
        Backup = "backup",
    }
}

impl Role {
    /// The other role (the create screen's toggle).
    pub fn other(self) -> Role {
        match self {
            Role::Primary => Role::Backup,
            Role::Backup => Role::Primary,
        }
    }
}

/// Auto-backup (PLAN.md: "Auto-backup fills the chosen role"): `zmag_auto_backup` in
/// magvault.conf, `on` or `off` (default). serve reads it again on every pass, so the `a`
/// key takes effect without a restart.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Auto {
    #[default]
    Off,
    On,
}

pub const AUTO_KEY: &str = "zmag_auto_backup";

impl Auto {
    /// `on` / `off` (and `yes` / `no`, as other magvault.conf switches are written).
    pub fn parse_word(w: &str) -> Option<Auto> {
        match w.trim() {
            "on" | "yes" => Some(Auto::On),
            "off" | "no" => Some(Auto::Off),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Auto::On => "on",
            Auto::Off => "off",
        }
    }
}

/// Auto-backup as magvault.conf in `config_dir` has it now (off when unset or no file).
///
/// # Errors
/// magvault.conf is there but cannot be read: not "off", which would stop auto-backup
/// without a word (maintainability audit 2026-12-19, D1).
pub fn auto_backup(config_dir: &std::path::Path) -> crate::error::Result<Auto> {
    let text = read_conf(&config_dir.join("magvault.conf"))?;
    Ok(crate::textfile::parse_config(&text)
        .into_iter()
        .filter(|(k, _)| k == AUTO_KEY)
        .filter_map(|(_, v)| Auto::parse_word(&v))
        .next_back()
        .unwrap_or_default())
}

/// The text of `path`: empty when there is no file; an error for any other failure.
fn read_conf(path: &std::path::Path) -> crate::error::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(crate::error::Error::new(format!("cannot read {}: {e}", path.display()))),
    }
}

/// Turn auto-backup on or off in magvault.conf (serve, on a `zmag-auto` request).
///
/// # Errors
/// magvault.conf cannot be read or written. A file that cannot be read is never written
/// over: that would leave it holding this one setting (audit 2026-12-19, D1).
pub fn set_auto_backup(config_dir: &std::path::Path, a: Auto) -> crate::error::Result<()> {
    let path = config_dir.join("magvault.conf");
    let text = read_conf(&path)?;
    let changed = crate::textfile::set_keys(&text, &[(AUTO_KEY.to_string(), a.word().to_string())]);
    crate::textfile::atomic_write(&path, changed.as_bytes())
}

/// The file on each zmag that says what it is (PLAN.md "On-zmag manifest"): id, role,
/// created, and the UUIDs of the mags it holds. Written by serve.
pub const MANIFEST: &str = "magvault-zmag.txt";
pub const MANIFEST_FORMAT: &str = "magvault-zmag/1";
/// Mags live in `<mountpoint>/mags/<folder>/` (flat, as on the server).
pub const MAGS_DIR: &str = "mags";

/// The manifest's text.
pub fn manifest_text(id: &str, role: Role, created: &str, mags: &[String]) -> String {
    let mut s = format!("format: {MANIFEST_FORMAT}\nid: {id}\nrole: {role}\ncreated: {created}\n# mags\n");
    for m in mags {
        s.push_str(&format!("mag: {m}\n"));
    }
    s
}

/// Where a zmag program is for the main program's read-only queries (`zmag/zfs.rs`): on
/// PATH first, as ffprobe and ffmpeg are found, so the contract's stand-ins answer on a
/// machine with ZFS too (maintainability audit 2026-12-19, D12); then `/usr/sbin` and the
/// other system folders (Ubuntu's, not always on a user's PATH). The root helper, which
/// changes pools, looks only in its fixed folders.
pub fn tool(name: &str) -> std::path::PathBuf {
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).map(|d| d.join(name)).collect::<Vec<_>>())
        .unwrap_or_default();
    let system = ["/usr/sbin", "/sbin", "/usr/bin", "/bin"].iter().map(|d| std::path::Path::new(d).join(name));
    on_path.into_iter().chain(system).find(|p| p.is_file()).unwrap_or_else(|| name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_names_the_zmag_its_role_and_its_mags() {
        let t = manifest_text("zmag-02", Role::Backup, "2026-12-09T10:00:00Z", &["m1".into(), "m2".into()]);
        assert_eq!(
            t,
            "format: magvault-zmag/1\nid: zmag-02\nrole: backup\ncreated: 2026-12-09T10:00:00Z\n# mags\nmag: m1\nmag: m2\n"
        );
        assert_eq!(Role::Primary.other(), Role::Backup);
        assert_eq!(next_name(["zmag-01"]), "zmag-02");
    }

    #[test]
    fn auto_backup_is_read_from_and_written_to_magvault_conf() {
        let dir = crate::testkit::scratch("zmag-auto");
        assert_eq!(auto_backup(&dir).unwrap(), Auto::Off, "no file: off");
        std::fs::write(dir.join("magvault.conf"), "format: magvault/1\ndebug: no\n").unwrap();
        set_auto_backup(&dir, Auto::On).unwrap();
        assert_eq!(auto_backup(&dir).unwrap(), Auto::On);
        let text = std::fs::read_to_string(dir.join("magvault.conf")).unwrap();
        assert!(text.contains("debug: no\n") && text.ends_with("zmag_auto_backup: on\n"), "{text}");
        set_auto_backup(&dir, Auto::Off).unwrap();
        assert_eq!(auto_backup(&dir).unwrap(), Auto::Off);
        // A conf that is there but cannot be read (a folder in its place stands in for a
        // missing permission) is an error, and is not written over.
        let other = crate::testkit::scratch("zmag-auto-unreadable");
        std::fs::create_dir(other.join("magvault.conf")).unwrap();
        assert!(auto_backup(&other).unwrap_err().to_string().starts_with("cannot read "));
        assert!(set_auto_backup(&other, Auto::On).is_err());
        assert!(other.join("magvault.conf").is_dir(), "not replaced by a one-line file");
        let _ = std::fs::remove_dir_all(&other);
        assert_eq!((Auto::parse_word("yes"), Auto::parse_word("maybe")), (Some(Auto::On), None));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
