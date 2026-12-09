//! Zmags (PLAN.md "Zmag manager"): sets of four drives in ZFS RAIDZ1 for server-side cold
//! storage, each with a role chosen at creation (primary or backup). Only pools with the
//! property `magvault:type=zmag` are ever read or touched.
//!
//! What runs unprivileged lives here: reading pools, their state and snapshots (`zfs`),
//! SMART output and raw drives (`drives`), the database rows (`store`), the whole-mag
//! copies and auto-backup inside serve (`copy`), and serve's requests (`apply`). What needs
//! root (create, scrub, replace, SMART, snapshot hold / release / destroy) goes through the
//! root helper with the sudo password every time (`helper`).

pub mod drives;
pub mod smart;
pub mod store;
pub mod zfs;

pub use crate::shared::zmag_rules::{next_name, valid_name, HOLD_TAG, MOUNT_BASE, ROLE_PROP, TYPE_PROP, TYPE_VALUE};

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

/// Where a zmag program is (`/usr/sbin` on Ubuntu, not always on a user's PATH).
pub fn tool(name: &str) -> std::path::PathBuf {
    ["/usr/sbin", "/sbin", "/usr/bin", "/bin"]
        .iter()
        .map(|d| std::path::Path::new(d).join(name))
        .find(|p| p.exists())
        .unwrap_or_else(|| name.into())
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
}
