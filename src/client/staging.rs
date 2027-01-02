//! Client staging cache and card dump status (PLAN.md "Client staging cache", "Card dump
//! status").
//!
//! Staging holds mags between the card and confirmed backups. A staged mag is *pending*
//! until the server confirms it; then it is *on the server* and listed in
//! `<staging>/.magvault/synced`. It is removed (autoclean) only once two backups exist
//! besides staging: the server and a field backup set. With one backup (server only) it
//! stays. If staging is the only copy (pending, no set) it is never cleaned.
//! `magvault staging clean` clears mags by hand, with the same rule unless one mag is named.
//!
//! Dump status: every mag ingested on this client is recorded in `<config>/dumps.txt` with
//! a fingerprint of the card it came from (relative path, size and mtime of every file)
//! and the identity of that volume (`discover::volume_identity`). A detected card is
//! "dumped" only when both match a recorded mag: this client ingested this card. It is
//! "safe to format" (green) when that mag is on the server or on both field drives. Files that
//! match a mag ingested from another volume (a card image and its card, a copied folder)
//! are shown yellow with a note, never green.

use crate::config::ClientConfig;
use crate::error::{Context, Result};
use crate::fieldset::FieldSet;
use crate::ingest::is_mag_folder;
use crate::log::Log;
use crate::textfile::atomic_write;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The version line (rulebook §17) of `dumps.txt`, its first line. The reader also accepts
/// the file without it (written by an older build).
pub const DUMPS_FORMAT: &str = "magvault-dumps/1";

// ---- staged mags ---------------------------------------------------------------------------

/// Every mag folder in staging, sorted.
pub fn mags(staging: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(staging)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| is_mag_folder(n))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// When staging last changed: its folder (a mag added or removed) and its synced list (a
/// mag on the server). A screen that shows staging reads it again when this changes, so a
/// pull or sync in another session shows too.
pub fn stamp(staging: &Path) -> (Option<std::time::SystemTime>, Option<std::time::SystemTime>) {
    // A file that is not there has no time. One that cannot be read counts as the epoch:
    // the screen keeps what it shows until the next change it can see.
    let when = |p: &Path| match std::fs::metadata(p).and_then(|m| m.modified()) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some(std::time::UNIX_EPOCH),
    };
    (when(staging), when(&synced_path(staging)))
}

/// The mags the server has now (their UUIDs, from the gate's `assignments`), when it
/// answers; `None` offline or when it cannot be read: then this client's own record stands.
pub fn server_mags(t: Option<&crate::client::Transport>) -> Option<BTreeSet<String>> {
    match t?.assignments() {
        Ok(text) => Some(crate::published::parse_assignments(&text).into_keys().collect()),
        Err(_) => None,
    }
}

/// A staged mag this client marked synced that the server does not have now (cleared there).
pub fn gone_from_server(folder: &str, synced: &BTreeSet<String>, on_server: Option<&BTreeSet<String>>) -> bool {
    let uuid = crate::shared::rules::mag_folder_uuid(folder).unwrap_or(folder);
    synced.contains(folder) && on_server.is_some_and(|s| !s.contains(uuid))
}

/// Said when a staged mag is [`gone_from_server`].
pub const GONE_FROM_SERVER: &str =
    "marked synced, but the server does not have it now (cleared there?): staging is the only copy besides the card; never removed";

fn synced_path(staging: &Path) -> PathBuf {
    super::state::synced(staging)
}

/// The version line (rulebook §17) of `<staging>/.magvault/synced`, its first line. The
/// reader also accepts the file without it (written by an older build).
pub const SYNCED_FORMAT: &str = "magvault-synced/1";

/// Staged mags the server has confirmed (only those still in staging). A list in another
/// format version names none: every staged mag counts as pending.
pub fn synced(staging: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(synced_path(staging)).unwrap_or_default();
    let Ok(text) = crate::textfile::versioned(&text, SYNCED_FORMAT) else { return BTreeSet::new() };
    let listed: BTreeSet<String> = text
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|f| is_mag_folder(f))
        .map(String::from)
        .collect();
    mags(staging).into_iter().filter(|m| listed.contains(m)).collect()
}

/// Staged mags waiting for the server.
pub fn pending(staging: &Path) -> Vec<String> {
    let s = synced(staging);
    mags(staging).into_iter().filter(|m| !s.contains(m)).collect()
}

fn write_synced(staging: &Path, set: &BTreeSet<String>) -> Result<()> {
    let dir = staging.join(super::state::STAGING_DIR);
    std::fs::create_dir_all(&dir).ctx(format!("cannot create {}", dir.display()))?;
    let text: String = std::iter::once(crate::textfile::version_line(SYNCED_FORMAT))
        .chain(set.iter().map(|f| format!("{f}\n")))
        .collect();
    atomic_write(&synced_path(staging), text.as_bytes())
}

/// Change the `synced` list, locked, and only when it can be read in this version. The
/// list is changed as written, so a staging folder that cannot be listed loses nothing.
fn change_synced(staging: &Path, f: impl FnOnce(&mut BTreeSet<String>)) -> Result<()> {
    crate::textfile::rewrite(&synced_path(staging), SYNCED_FORMAT, |text| {
        let text = crate::textfile::versioned(text.unwrap_or_default(), SYNCED_FORMAT).unwrap_or_default();
        let mut s: BTreeSet<String> = text
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .filter(|f| is_mag_folder(f))
            .map(String::from)
            .collect();
        f(&mut s);
        // Forget mags no longer in staging, only when staging can be listed.
        if std::fs::read_dir(staging).is_ok() {
            s.retain(|m| staging.join(m).is_dir());
        }
        write_synced(staging, &s)
    })
}

/// The server confirmed this staged mag.
pub fn mark_synced(staging: &Path, folder: &str) -> Result<()> {
    change_synced(staging, |s| {
        s.insert(folder.to_string());
    })
}

/// Remove a staged mag and forget its state.
pub fn remove(staging: &Path, folder: &str) -> Result<()> {
    std::fs::remove_dir_all(staging.join(folder)).ctx(format!("cannot remove {folder} from local staging"))?;
    change_synced(staging, |s| {
        s.remove(folder);
    })
}

/// Bytes used by staging (every file below it) and free on its filesystem.
pub fn usage(staging: &Path) -> (u64, u64) {
    fn size(dir: &Path, depth: usize) -> u64 {
        let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
        let mut n = 0;
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() && depth < 32 {
                n += size(&e.path(), depth + 1);
            } else if m.is_file() {
                n += m.len();
            }
        }
        n
    }
    (size(staging, 0), crate::util::free_bytes(staging).unwrap_or(0))
}

/// The backups of a staged mag besides staging itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Backups {
    /// The server confirmed the mag.
    pub server: bool,
    /// A field backup set (master + slave) holds the mag.
    pub field_set: Option<String>,
}

impl Backups {
    pub fn count(&self) -> usize {
        self.server as usize + self.field_set.is_some() as usize
    }
}

/// What autoclean did with a staged mag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clean {
    Removed,
    /// Kept: the reason, for the operator.
    Kept(String),
}

/// The rule (PLAN.md "Client staging cache"): remove only when two backups exist.
pub fn clean_rule(b: &Backups) -> std::result::Result<(), String> {
    match (b.server, &b.field_set) {
        (true, Some(_)) => Ok(()),
        (true, None) => Err("on the server; kept in staging until a second backup exists (field set)".into()),
        (false, Some(s)) => Err(format!("on field set {s}, not yet on the server; kept in staging")),
        (false, None) => Err("staging is the only copy (besides the card); never cleaned".into()),
    }
}

/// Autoclean one staged mag (once two backups exist).
pub fn autoclean(cc: &ClientConfig, folder: &str, b: &Backups, log: &Log) -> Result<Clean> {
    if let Err(why) = clean_rule(b) {
        return Ok(Clean::Kept(why));
    }
    remove(&cc.staging, folder)?;
    log.info(
        "staging",
        &format!(
            "Mag {folder} removed from local staging: two backups exist (server and field set {})",
            b.field_set.as_deref().unwrap_or("")
        ),
    );
    super::lately::note(cc, super::lately::What::Left, folder, "");
    Ok(Clean::Removed)
}

/// The field set (mounted, valid) whose list holds `folder`, if any.
pub fn set_holding<'a>(sets: &'a [FieldSet], folder: &str) -> Option<&'a FieldSet> {
    sets.iter().find(|s| s.status == crate::fieldset::SetStatus::Valid && s.mags.iter().any(|m| m.folder == folder))
}

// ---- dump ledger ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dump {
    pub fingerprint: String,
    pub folder: String,
    pub server: bool,
    /// Field set label, or None.
    pub set: Option<String>,
    /// Volume the mag was ingested from (None: recorded before identities were kept).
    pub identity: Option<String>,
}

fn dumps_path(cc: &ClientConfig) -> PathBuf {
    super::state::DUMPS.at(cc)
}

pub fn dumps(cc: &ClientConfig) -> Vec<Dump> {
    parse_dumps(&std::fs::read_to_string(dumps_path(cc)).unwrap_or_default())
}

/// `dumps.txt` lines: `fingerprint | folder | server | set | identity`. A ledger in another
/// format version reads as empty.
fn parse_dumps(text: &str) -> Vec<Dump> {
    let Ok(text) = crate::textfile::versioned(text, DUMPS_FORMAT) else { return Vec::new() };
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split(" | ").collect();
            let (fp, folder, server, set, identity) = match p.as_slice() {
                [fp, folder, server, set] => (fp, folder, server, set, None),
                [fp, folder, server, set, id] => (fp, folder, server, set, Some(id.to_string()).filter(|i| i != "-")),
                _ => return None,
            };
            if !is_mag_folder(folder) || fp.len() != 64 {
                return None;
            }
            Some(Dump {
                fingerprint: fp.to_string(),
                folder: folder.to_string(),
                server: *server == "server",
                set: (*set != "-").then(|| set.to_string()),
                identity,
            })
        })
        .collect()
}

fn render_dumps(v: &[Dump]) -> String {
    std::iter::once(crate::textfile::version_line(DUMPS_FORMAT))
        .chain(v.iter().map(|d| {
            format!(
                "{} | {} | {} | {} | {}\n",
                d.fingerprint,
                d.folder,
                if d.server { "server" } else { "-" },
                d.set.as_deref().unwrap_or("-"),
                d.identity.as_deref().map(|i| i.replace('|', "/")).unwrap_or_else(|| "-".into())
            )
        }))
        .collect()
}

fn save_dumps(cc: &ClientConfig, v: &[Dump]) -> Result<()> {
    atomic_write(&dumps_path(cc), render_dumps(v).as_bytes())
}

/// Change the ledger, locked, and only when it can be read in this version: a ledger that
/// cannot be read is left as it is, never rebuilt from nothing.
fn change_dumps(cc: &ClientConfig, f: impl FnOnce(&mut Vec<Dump>)) -> Result<()> {
    crate::textfile::rewrite(&dumps_path(cc), DUMPS_FORMAT, |text| {
        let mut v = parse_dumps(text.unwrap_or_default());
        f(&mut v);
        save_dumps(cc, &v)
    })
}

/// A new mag from a card (best effort: the ledger drives the status colour and the
/// "already dumped" check).
pub fn record_dump(cc: &ClientConfig, fingerprint: &str, identity: &str, folder: &str, set: Option<&str>) {
    // Best effort: the dump record only drives the already-dumped check and labels.
    let _ = change_dumps(cc, |v| {
        v.retain(|d| d.folder != folder);
        v.push(Dump {
            fingerprint: fingerprint.into(),
            folder: folder.into(),
            server: false,
            set: set.map(String::from),
            identity: Some(identity.replace('|', "/")),
        });
    });
}

/// The server confirmed `folder`; `set` (when Some) holds it too.
pub fn record_server(cc: &ClientConfig, folder: &str, set: Option<&str>) {
    // Best effort: the dump record only drives the already-dumped check and labels.
    let _ = change_dumps(cc, |v| {
        for d in v.iter_mut().filter(|d| d.folder == folder) {
            d.server = true;
            if let Some(s) = set {
                d.set = Some(s.to_string());
            }
        }
    });
}

/// A field set was cleaned: its mags are no longer copies.
pub fn record_set_cleaned(cc: &ClientConfig, label: &str) {
    // Best effort: the dump record only drives the already-dumped check and labels.
    let _ = change_dumps(cc, |v| {
        for d in v.iter_mut().filter(|d| d.set.as_deref() == Some(label)) {
            d.set = None;
        }
    });
}

/// Card dump status (PLAN.md "Card dump status").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DumpStatus {
    /// Red: no Magvault copy of this card.
    NotDumped,
    /// Yellow: dumped, but neither on the server nor on both drives of a field set.
    Dumped,
    /// Green: the card may be formatted. The mag is on the server, or on both field drives.
    Safe { server: bool },
    /// Yellow at most: the files match a mag this client ingested from another volume
    /// (e.g. an image of this card); this card itself was not ingested here.
    Matches { folder: String },
}

const SAFE: &str = "safe to format";

impl DumpStatus {
    /// For a narrow list: without where the mag is.
    pub fn short(&self) -> String {
        match self {
            DumpStatus::Safe { .. } => SAFE.into(),
            other => other.text(),
        }
    }

    pub fn text(&self) -> String {
        match self {
            DumpStatus::NotDumped => "not dumped".into(),
            DumpStatus::Dumped => "dumped · keep the card".into(),
            DumpStatus::Safe { server: true } => format!("{SAFE} · on the server"),
            DumpStatus::Safe { server: false } => format!("{SAFE} · on both field drives"),
            DumpStatus::Matches { .. } => "files match an ingested mag".into(),
        }
    }
}

/// Whether the card of a recorded mag may be formatted now (PLAN.md D64): the mag is on the
/// server or on both drives of a field set. A mounted set is checked; one that is not
/// connected is trusted from the ledger.
pub fn status_of(d: &Dump, sets: &[FieldSet]) -> DumpStatus {
    use crate::fieldset::SetStatus;
    let on_both = match &d.set {
        Some(label) => match sets.iter().find(|s| &s.label == label) {
            Some(s) => !matches!(s.status, SetStatus::Inconsistent(_)) && s.mags.iter().any(|m| m.folder == d.folder),
            None => true,
        },
        None => set_holding(sets, &d.folder).is_some(),
    };
    match (d.server, on_both) {
        (true, _) => DumpStatus::Safe { server: true },
        (false, true) => DumpStatus::Safe { server: false },
        (false, false) => DumpStatus::Dumped,
    }
}

/// Status of a detected card: its fingerprint and its volume identity must both match a
/// recorded mag for "dumped"; a fingerprint match alone is `Matches` (yellow, with a note).
pub fn card_status(
    ledger: &[Dump],
    fingerprint: Option<&str>,
    identity: Option<&str>,
    sets: &[FieldSet],
) -> DumpStatus {
    let Some(fp) = fingerprint else { return DumpStatus::NotDumped };
    let same = ledger.iter().rev().filter(|d| d.fingerprint == fp);
    if let Some(d) = same.clone().find(|d| identity.is_some() && d.identity.as_deref() == identity) {
        return status_of(d, sets);
    }
    match same.into_iter().next() {
        Some(d) => DumpStatus::Matches { folder: d.folder.clone() },
        None => DumpStatus::NotDumped,
    }
}

/// The mag a status refers to (None: not dumped).
pub fn matched_folder(ledger: &[Dump], fingerprint: &str, identity: &str) -> Option<String> {
    let same: Vec<&Dump> = ledger.iter().rev().filter(|d| d.fingerprint == fingerprint).collect();
    same.iter().find(|d| d.identity.as_deref() == Some(identity)).or(same.first()).map(|d| d.folder.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_synced_list_from_a_newer_build_is_not_written_over_and_unlisted_staging_loses_nothing() {
        let st = crate::testkit::scratch("staging-synced");
        let (a, b) = ("20261201_3687d233-62b8-49d2-8180-e01d11ba6647", "20261201_3687d233-62b8-49d2-8180-e01d11ba6648");
        std::fs::create_dir(st.join(a)).unwrap();
        std::fs::create_dir(st.join(b)).unwrap();
        mark_synced(&st, a).unwrap();
        mark_synced(&st, b).unwrap();
        assert_eq!(synced(&st).len(), 2);
        let newer = "format: magvault-synced/2\nkept\n";
        std::fs::write(synced_path(&st), newer).unwrap();
        assert!(mark_synced(&st, a).unwrap_err().into_msg().contains("not changed: unknown format"));
        assert_eq!(std::fs::read_to_string(synced_path(&st)).unwrap(), newer);
        let _ = std::fs::remove_dir_all(&st);
    }

    const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const F2: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-ffffffffffff";

    #[test]
    fn dumps_ledger_roundtrip_with_and_without_a_version_line() {
        let v = vec![
            Dump {
                fingerprint: "a".repeat(64),
                folder: F1.into(),
                server: true,
                set: Some("FIELD-A".into()),
                identity: None,
            },
            Dump {
                fingerprint: "b".repeat(64),
                folder: F2.into(),
                server: false,
                set: None,
                identity: Some("usb-Sony_SDXC 0123".into()),
            },
        ];
        let with = render_dumps(&v);
        let now = with.strip_prefix(&crate::textfile::version_line(DUMPS_FORMAT)).unwrap();
        assert_eq!(parse_dumps(&with), v);
        assert_eq!(parse_dumps(now), v);
        assert!(parse_dumps(&format!("format: magvault-dumps/2\n{now}")).is_empty());
    }

    #[test]
    fn two_backups_rule() {
        let b = |server, set: Option<&str>| Backups { server, field_set: set.map(String::from) };
        assert!(clean_rule(&b(true, Some("FIELD-A"))).is_ok());
        assert!(clean_rule(&b(true, None)).unwrap_err().contains("until a second backup"));
        assert!(clean_rule(&b(false, Some("FIELD-A"))).unwrap_err().contains("not yet on the server"));
        assert!(clean_rule(&b(false, None)).unwrap_err().contains("only copy"));
    }

    #[test]
    fn synced_list_and_pending() {
        let d = std::env::temp_dir().join(format!("mv-staging-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(F1)).unwrap();
        std::fs::create_dir_all(d.join(F2)).unwrap();
        std::fs::create_dir_all(d.join(".incoming")).unwrap();
        assert_eq!(pending(&d), vec![F1.to_string(), F2.to_string()]);
        // Synced here, but a server that does not have it now: not a backup.
        let mut on_server = BTreeSet::new();
        assert!(!gone_from_server(F1, &BTreeSet::new(), Some(&on_server)), "not synced: pending, not gone");
        let synced_f1: BTreeSet<String> = [F1.to_string()].into();
        assert!(gone_from_server(F1, &synced_f1, Some(&on_server)));
        assert!(!gone_from_server(F1, &synced_f1, None), "offline: this client's record stands");
        on_server.insert(crate::shared::rules::mag_folder_uuid(F1).unwrap().to_string());
        assert!(!gone_from_server(F1, &synced_f1, Some(&on_server)));
        // A mag marked synced changes the stamp a screen watches.
        let before = stamp(&d);
        assert!(before.1.is_none(), "no synced list yet");
        mark_synced(&d, F1).unwrap();
        assert!(stamp(&d).1.is_some() && stamp(&d) != before);
        mark_synced(&d, F1).unwrap();
        assert_eq!(pending(&d), vec![F2.to_string()]);
        assert!(synced(&d).contains(F1));
        // Written with its version line first; read the same without it (from an older build).
        let with = std::fs::read_to_string(synced_path(&d)).unwrap();
        assert_eq!(with, format!("format: {SYNCED_FORMAT}\n{F1}\n"));
        std::fs::write(synced_path(&d), format!("{F1}\n")).unwrap();
        assert!(synced(&d).contains(F1));
        std::fs::write(synced_path(&d), format!("format: magvault-synced/2\n{F1}\n")).unwrap();
        assert!(synced(&d).is_empty(), "another version names none");
        std::fs::write(synced_path(&d), &with).unwrap();
        remove(&d, F1).unwrap();
        assert!(synced(&d).is_empty());
        assert_eq!(mags(&d), vec![F2.to_string()]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_card_is_safe_to_format_with_its_mag_on_the_server_or_on_both_field_drives() {
        let d = |server, set: Option<&str>, folder: &str| Dump {
            fingerprint: "f".repeat(64),
            folder: folder.into(),
            server,
            set: set.map(String::from),
            identity: Some("disk:AAAA-1111:64000".into()),
        };
        assert_eq!(status_of(&d(false, None, F1), &[]), DumpStatus::Dumped, "only on this computer");
        assert_eq!(status_of(&d(true, None, F1), &[]), DumpStatus::Safe { server: true });
        // On a set that is not connected: trusted from the ledger.
        assert_eq!(status_of(&d(false, Some("FIELD-A"), F1), &[]), DumpStatus::Safe { server: false });
        // A connected set is asked: it holds the mag, it does not, its drives do not agree.
        let set = |mag: &str, status| FieldSet {
            set_id: String::new(),
            label: "FIELD-A".into(),
            set_size: 0,
            master: None,
            slave: None,
            mags: vec![crate::fieldset::MagEntry {
                folder: mag.into(),
                state: crate::fieldset::MagState::Pending,
                updated: String::new(),
            }],
            status,
            access: crate::fieldset::Access::default(),
        };
        use crate::fieldset::SetStatus::{Inconsistent, Valid};
        let on_a = d(false, Some("FIELD-A"), F1);
        assert_eq!(status_of(&on_a, &[set(F1, Valid)]), DumpStatus::Safe { server: false });
        assert_eq!(status_of(&on_a, &[set(F2, Valid)]), DumpStatus::Dumped);
        assert_eq!(status_of(&on_a, &[set(F1, Inconsistent("x".into()))]), DumpStatus::Dumped);
        assert_eq!(card_status(&[], Some("x"), Some("disk:AAAA-1111:64000"), &[]), DumpStatus::NotDumped);
        // Same files, same volume: this card was ingested here → its real status.
        let ledger = vec![d(true, None, F1)];
        let fp = "f".repeat(64);
        assert_eq!(
            card_status(&ledger, Some(&fp), Some("disk:AAAA-1111:64000"), &[]),
            DumpStatus::Safe { server: true }
        );
        // Same files from another volume (an image of the card, a copy): yellow at most.
        assert_eq!(
            card_status(&ledger, Some(&fp), Some("image:AAAA-1111:64000"), &[]),
            DumpStatus::Matches { folder: F1.into() }
        );
        assert_eq!(card_status(&ledger, Some(&fp), None, &[]), DumpStatus::Matches { folder: F1.into() });
        // An old ledger line without an identity never gives green.
        let mut old = d(true, None, F1);
        old.identity = None;
        assert_eq!(
            card_status(&[old], Some(&fp), Some("disk:AAAA-1111:64000"), &[]),
            DumpStatus::Matches { folder: F1.into() }
        );
        assert_eq!(matched_folder(&ledger, &fp, "image:x"), Some(F1.to_string()));
    }

    fn client(name: &str) -> ClientConfig {
        let cc = ClientConfig::for_tests(&crate::testkit::scratch(name));
        std::fs::create_dir_all(&cc.staging).unwrap();
        cc
    }

    #[test]
    fn autoclean_removes_a_staged_mag_only_with_two_backups() {
        let cc = client("staging-autoclean");
        std::fs::create_dir_all(cc.staging.join(F1)).unwrap();
        mark_synced(&cc.staging, F1).unwrap();
        let log = Log::new(&cc.logs);
        let server_only = Backups { server: true, field_set: None };
        assert!(matches!(autoclean(&cc, F1, &server_only, &log).unwrap(), Clean::Kept(_)));
        let two = Backups { server: true, field_set: Some("FIELD-A".into()) };
        assert!(cc.staging.join(F1).is_dir());
        assert_eq!(crate::testkit::log_text(&cc.logs), "", "keeping is not logged");
        assert_eq!(autoclean(&cc, F1, &two, &log).unwrap(), Clean::Removed);
        assert!(!cc.staging.join(F1).exists());
        assert!(synced(&cc.staging).is_empty(), "its synced entry goes with it");
        assert_eq!(crate::testkit::log_text(&cc.logs).lines().filter(|l| l.contains("  INFO   staging ")).count(), 1);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn staged_mags_are_mag_folders_only_and_usage_counts_every_byte_below_staging() {
        let cc = client("staging-mags");
        std::fs::create_dir_all(cc.staging.join(F2).join("A")).unwrap();
        std::fs::create_dir_all(cc.staging.join(F1)).unwrap();
        std::fs::create_dir_all(cc.staging.join("not-a-mag")).unwrap();
        std::fs::write(cc.staging.join("20261126_file-not-folder"), b"x").unwrap();
        std::fs::write(cc.staging.join(F2).join("A/C1.MP4"), vec![0u8; 1000]).unwrap();
        assert_eq!(mags(&cc.staging), [F1, F2], "sorted");
        assert_eq!(usage(&cc.staging).0, 1001);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn the_dump_ledger_records_a_dump_then_the_server_then_a_cleaned_set() {
        let cc = client("staging-ledger");
        let fp = "a".repeat(64);
        record_dump(&cc, &fp, "disk:AAAA|1111:64000", F1, Some("FIELD-A"));
        record_dump(&cc, &"b".repeat(64), "disk:BBBB:64000", F2, None);
        let d = dumps(&cc);
        assert_eq!(d.len(), 2);
        assert_eq!((d[0].folder.as_str(), d[0].server, d[0].set.as_deref()), (F1, false, Some("FIELD-A")));
        assert_eq!(d[0].identity.as_deref(), Some("disk:AAAA/1111:64000"), "the separator is replaced");
        record_dump(&cc, &fp, "disk:CCCC:64000", F1, None);
        assert_eq!(dumps(&cc).len(), 2, "the same folder again replaces its line");
        record_server(&cc, F2, Some("FIELD-B"));
        let d2 = dumps(&cc).into_iter().find(|d| d.folder == F2).unwrap();
        assert_eq!((d2.server, d2.set.as_deref()), (true, Some("FIELD-B")));
        record_set_cleaned(&cc, "FIELD-B");
        assert_eq!(dumps(&cc).into_iter().find(|d| d.folder == F2).unwrap().set, None);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn ledger_lines_from_before_identities_are_read_and_malformed_ones_skipped() {
        let cc = client("staging-old-ledger");
        let fp = "c".repeat(64);
        let text = format!("{fp} | {F1} | server | -\nnot a line\n{fp} | not-a-mag | - | -\nshort | {F2} | - | -\n");
        std::fs::write(crate::client::state::DUMPS.at(&cc), text).unwrap();
        let d = dumps(&cc);
        assert_eq!(d.len(), 1);
        assert_eq!((d[0].folder.as_str(), d[0].server, d[0].identity.as_deref()), (F1, true, None));
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
