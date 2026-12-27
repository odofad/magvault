//! Zmags (PLAN.md "Zmag manager", D33): sets of 2 to 12 drives in one ZFS parity group for server-side cold
//! storage, each with a role chosen at creation (primary or backup). Only pools with the
//! property `magvault:type=zmag` are ever read or touched.
//!
//! What runs unprivileged lives here: reading pools, their state and snapshots (`zfs`),
//! SMART output and raw drives (`drives`), the database rows (`store`), the whole-mag
//! copies and auto-backup inside serve (`copy`), damaged mags (`mend`), the database's copies (`dbcopy`), and serve's requests (`apply`). What needs
//! root (create, scrub, replace, SMART, snapshot hold / release / destroy) goes through the
//! root helper with the sudo password every time (`helper`).

pub mod apply;
pub mod asks;
pub mod check;
pub mod copy;
pub mod dbcopy;
pub mod drives;
pub mod helper;
pub mod mend;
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

/// The mags in a manifest ([`manifest_text`]), by UUID.
///
/// # Errors
/// It is of a newer version, or of something else.
pub fn manifest_mags(text: &str) -> crate::error::Result<Vec<String>> {
    crate::textfile::versioned(text, MANIFEST_FORMAT).map_err(crate::error::Error::new)?;
    let kv = crate::textfile::parse_config(text);
    Ok(kv.into_iter().filter(|(k, v)| k == "mag" && crate::util::uuid_ok(v)).map(|(_, v)| v).collect())
}

/// Where a zmag program is for the main program's read-only queries (`zmag/zfs.rs`): on
/// PATH first, as ffprobe and ffmpeg are found, so the contract's stand-ins answer on a
/// machine with ZFS too; then `/usr/sbin` and the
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
}
