//! Field backup sets (PLAN.md "Client ingest and field backups", "Field backup sets",
//! "Prepare popup", "Clean", "Prepare"). Field USB only: unrelated to zmag roles.
//!
//! - A set is exactly one master and one slave, prepared master first. Set size = the
//!   master's usable size; the slave must be the same size or larger and is limited to the
//!   set size (the ext4 filesystem is created with exactly the same number of 4 KiB blocks).
//! - Both drives hold the same mags, always. Each has `magvault-backup.txt` at its root
//!   with role, set id, set size, label, created, host and the mag list (pending / synced).
//! - Prepare (format ext4) and Clean (delete mag folders) run through the root-owned
//!   helper (`magvault-helper`) via sudo; nothing is written or deleted until the sudo
//!   password is accepted. Prepare is refused on a drive that holds pending mags; Clean is
//!   only offered when every mag is synced.
//!
//! Files: `set` (the backup file, sets, mag lists, the Prepare / Clean rules), `disks` (drives
//! that can be prepared, from lsblk), `helper_call` (running the root helper, sudo),
//! `usb` (Prepare and Clean as the CLI and TUI run them).

pub(crate) mod disks;
mod helper_call;
mod set;
pub mod usb;

pub use disks::{candidate_disks, candidates, classify_disks, set_member_label, Candidate, Disk, ALLOW_LOOP};
pub use helper_call::{as_account, forget, is_root, run_helper, run_helper_lines, vouch, Secret, Sudo, MAY_NOT};
pub use set::{
    add_pending, choose_set, clean_allowed, drives, mark_synced, master_blocks, prepare_allowed, prepare_allowed_set,
    save_list, sets, slave_plan, unread_member, valid_label, Access, BackupFile, Drive, FieldSet, MagEntry, MagState,
    Role, SetStatus, BLOCK, FILE, FORMAT, LIST_CLOSED, SLAVE_NOT_PREPARED,
};
