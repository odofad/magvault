//! A field backup set: the backup file at each drive's root (`magvault-backup.txt`), the
//! mounted drives grouped into sets, their mag lists, and the rules for Prepare and Clean.

use crate::discover;
use crate::error::{Error, ErrorKind, Result};
use crate::textfile::atomic_write_mode;
use crate::time;
use crate::util::{self, esc, human};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "magvault-backup.txt";
pub const FORMAT: &str = "magvault-backup/1";
pub const BLOCK: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Master,
    Slave,
}

impl Role {
    /// As the set's file has it.
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Master => "master",
            Role::Slave => "slave",
        }
    }

    /// As a person reads it.
    pub fn said(self) -> &'static str {
        match self {
            Role::Master => "first drive",
            Role::Slave => "second drive",
        }
    }

    /// Filesystem label suffix, so both drives can be mounted side by side.
    pub fn suffix(self) -> &'static str {
        match self {
            Role::Master => "_M",
            Role::Slave => "_S",
        }
    }
}

crate::text_enum! {
    /// A mag's state in a set's `magvault-backup.txt` (the root helper checks the same two
    /// words, in `shared/rules.rs`).
    pub enum MagState {
        Pending = "pending",
        Synced = "synced",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MagEntry {
    pub folder: String,
    pub state: MagState,
    pub updated: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BackupFile {
    pub role: Role,
    pub set_id: String,
    pub set_size: u64,
    pub label: String,
    pub created: String,
    pub host: String,
    pub mags: Vec<MagEntry>,
}

/// Set label: upper-case letters, digits and `-`, at most 12 characters (the ext4 label
/// adds `_M` / `_S` and must stay within 16).
pub fn valid_label(l: &str) -> bool {
    crate::shared::rules::valid_set_label(l)
}

impl BackupFile {
    pub fn pending(&self) -> usize {
        self.mags.iter().filter(|m| m.state == MagState::Pending).count()
    }

    pub fn render(&self) -> String {
        let mut s = format!(
            "format: {FORMAT}\nrole: {}\nset_id: {}\nset_size: {}\nlabel: {}\ncreated: {}\nhost: {}\n\n# mags\n# mag_folder | state | updated\n",
            self.role.as_str(),
            self.set_id,
            self.set_size,
            self.label,
            self.created,
            self.host
        );
        for m in &self.mags {
            s.push_str(&format!("{} | {} | {}\n", m.folder, m.state.as_str(), m.updated));
        }
        s
    }

    pub fn parse(text: &str) -> std::result::Result<BackupFile, String> {
        let lines = crate::shared::rules::parse_backup_lines(text).map_err(|(_, why)| why)?;
        let header = lines.header;
        let mut mags = Vec::new();
        for (folder, state, updated) in lines.mags {
            // The line was checked (shared::rules): pending or synced.
            let state = state.parse().unwrap_or(MagState::Pending);
            mags.push(MagEntry { folder, state, updated });
        }
        let get = |k: &str| header.get(k).cloned().unwrap_or_default();
        if get("format") != FORMAT {
            return Err(format!("format must be {FORMAT}"));
        }
        let role = match get("role").as_str() {
            "master" => Role::Master,
            "slave" => Role::Slave,
            other => return Err(format!("role {:?} must be master or slave", esc(other))),
        };
        let set_id = get("set_id");
        if !util::uuid_ok(&set_id) {
            return Err("set_id is not a UUID".into());
        }
        let set_size: u64 = get("set_size").parse().map_err(|_| "set_size is not a number".to_string())?;
        if set_size == 0 || !set_size.is_multiple_of(BLOCK) {
            return Err("set_size must be a positive multiple of 4096".into());
        }
        let label = get("label");
        if !valid_label(&label) {
            return Err(format!("label {:?} is not a valid set label", esc(&label)));
        }
        Ok(BackupFile { role, set_id, set_size, label, created: get("created"), host: get("host"), mags })
    }

    /// `Ok(None)` = no `magvault-backup.txt` (a not-valid drive).
    pub fn load(root: &Path) -> Result<Option<BackupFile>> {
        match std::fs::read_to_string(root.join(FILE)) {
            Ok(t) => {
                BackupFile::parse(&t).map(Some).map_err(|e| Error::new(format!("{}: {e}", root.join(FILE).display())))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::new(format!("cannot read {}: {e}", root.join(FILE).display()))),
        }
    }

    /// Every login may read it (PLAN.md D86).
    pub fn save(&self, root: &Path) -> Result<()> {
        atomic_write_mode(&root.join(FILE), self.render().as_bytes(), 0o644)
    }
}

/// A mounted volume and what its `magvault-backup.txt` says.
#[derive(Debug, Clone)]
pub struct Drive {
    pub mount: PathBuf,
    pub backup: std::result::Result<Option<BackupFile>, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SetStatus {
    Valid,
    Incomplete(String),
    Inconsistent(String),
}

#[derive(Debug, Clone)]
pub struct FieldSet {
    pub set_id: String,
    pub label: String,
    pub set_size: u64,
    pub master: Option<PathBuf>,
    pub slave: Option<PathBuf>,
    pub mags: Vec<MagEntry>,
    pub status: SetStatus,
    pub access: Access,
}

/// What this login may do with a mounted set, and what it knows that the drives do not show
/// (PLAN.md D86). [`sets`] leaves it empty; `client::field_sets` fills it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Access {
    /// Another login prepared the set: it is read and sent from here, not added to.
    pub other_login: bool,
    /// Something on it cannot be read from here yet (filled before D86).
    pub closed: bool,
    /// Mags sent from here whose mark is only on this computer.
    pub sent_here: Vec<String>,
}

/// Why a set whose list is closed to this login is not used.
pub const LIST_CLOSED: &str = "its list cannot be read from here yet";

/// Why an empty master has no slave with it (see `sets`).
pub const SLAVE_NOT_PREPARED: &str = "second drive not prepared (or not connected)";

impl FieldSet {
    /// Which drives of the set are mounted: `master + slave`, `master only`, `slave only`.
    pub fn roles(&self) -> &'static str {
        match (self.master.is_some(), self.slave.is_some()) {
            (true, true) => "both drives",
            (true, false) => "first drive only",
            (false, true) => "second drive only",
            (false, false) => "no drive",
        }
    }

    /// Why no mag is added to this set from here.
    pub fn not_added_to(&self) -> Option<String> {
        self.access.other_login.then(|| {
            format!(
                "Field set {} was prepared under another login. It can be read and sent from here, not added to.",
                self.label
            )
        })
    }

    /// Why nothing on this set is read from here.
    pub fn not_read(&self) -> Option<String> {
        (self.access.other_login && self.access.closed).then(|| {
            format!("Field set {} was filled under another login and cannot be read from here yet.", self.label)
        })
    }

    /// Why a set whose mags were all sent is not emptied from here: its drives do not show it.
    fn marked_here_only(&self) -> Option<String> {
        (!self.access.sent_here.is_empty()).then(|| {
            format!(
                "Field set {} was sent from here, and its drives do not show that yet. Connect it once under the login that filled it, with the server in reach; then it can be emptied.",
                self.label
            )
        })
    }

    pub fn pending(&self) -> Vec<&MagEntry> {
        self.mags.iter().filter(|m| m.state == MagState::Pending).collect()
    }
    pub fn synced(&self) -> usize {
        self.mags.iter().filter(|m| m.state == MagState::Synced).count()
    }
    pub fn line(&self) -> String {
        let status = match &self.status {
            SetStatus::Valid => "valid".to_string(),
            SetStatus::Incomplete(r) | SetStatus::Inconsistent(r) => format!("NOT USABLE: {r}"),
        };
        let p = self.pending().len();
        format!(
            "USB set {}  ·  {}  ·  {}  ·  {status}  ·  {mags}: {} pending, {} synced",
            self.label,
            self.roles(),
            human(self.set_size),
            p,
            self.synced(),
            mags = crate::util::count(self.mags.len(), "mag")
        )
    }
    /// Both drive roots of a valid set.
    pub fn roots(&self) -> Result<(&Path, &Path)> {
        match (&self.status, &self.master, &self.slave) {
            (SetStatus::Valid, Some(m), Some(s)) => Ok((m, s)),
            (SetStatus::Incomplete(r), ..) | (SetStatus::Inconsistent(r), ..) => {
                Err(Error::new(format!("field set {} is not usable: {r}", self.label)))
            }
            _ => Err(Error::new(format!("field set {} is not usable", self.label))),
        }
    }
}

/// Mounted volumes with their backup files: real mounts under `/media`, `/run/media`,
/// `/mnt`, plus the folders inside any `--scan-root` (tests and fixtures).
pub fn drives(scan_roots: &[PathBuf]) -> Vec<Drive> {
    let mut vols = discover::volumes(&[]);
    if !scan_roots.is_empty() {
        vols.extend(discover::volumes(scan_roots));
    }
    let mut seen = std::collections::BTreeSet::new();
    vols.into_iter()
        .filter(|v| seen.insert(v.mount.clone()))
        .map(|v| Drive { backup: BackupFile::load(&v.mount).map_err(|e| e.into_msg()), mount: v.mount })
        .collect()
}

/// The set and the role of a mounted drive whose list is there and closed to this login: by the
/// name it is mounted under, which is the one Prepare gave it (PLAN.md D86).
pub fn unread_member(mount: &Path) -> Option<(String, Role)> {
    let closed = std::fs::File::open(mount.join(FILE)).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    if !closed {
        return None;
    }
    super::set_member_label(&mount.file_name()?.to_string_lossy())
}

fn same_list(a: &[MagEntry], b: &[MagEntry]) -> bool {
    let key = |l: &[MagEntry]| -> Vec<(String, MagState)> {
        let mut v: Vec<_> = l.iter().map(|m| (m.folder.clone(), m.state)).collect();
        v.sort_by(|x, y| x.0.cmp(&y.0));
        v
    };
    key(a) == key(b)
}

/// Group drives into sets by `set_id`.
pub fn sets(drives: &[Drive]) -> Vec<FieldSet> {
    let mut groups: BTreeMap<String, Vec<(&Drive, &BackupFile)>> = BTreeMap::new();
    for d in drives {
        if let Ok(Some(b)) = &d.backup {
            groups.entry(b.set_id.clone()).or_default().push((d, b));
        }
    }
    let mut out = Vec::new();
    for (set_id, members) in groups {
        let masters: Vec<_> = members.iter().filter(|(_, b)| b.role == Role::Master).collect();
        let slaves: Vec<_> = members.iter().filter(|(_, b)| b.role == Role::Slave).collect();
        let first = members[0].1;
        let mut set = FieldSet {
            set_id,
            label: first.label.clone(),
            set_size: first.set_size,
            master: masters.first().map(|(d, _)| d.mount.clone()),
            slave: slaves.first().map(|(d, _)| d.mount.clone()),
            mags: masters.first().map(|(_, b)| b.mags.clone()).unwrap_or_else(|| first.mags.clone()),
            status: SetStatus::Valid,
            access: Access::default(),
        };
        set.status = if masters.len() > 1 || slaves.len() > 1 {
            SetStatus::Inconsistent("more than one drive with the same role is mounted".into())
        } else if masters.is_empty() {
            SetStatus::Incomplete("first drive not mounted".into())
        } else if slaves.is_empty() {
            // Mags are only written to a complete set, so a master with mags has a slave
            // somewhere; an empty master may not have one yet (the slave step was
            // cancelled). `usb status` says "slave not mounted" when it sees the slave drive.
            SetStatus::Incomplete(
                if masters[0].1.mags.is_empty() { SLAVE_NOT_PREPARED } else { "second drive not mounted" }.into(),
            )
        } else {
            let (m, s) = (masters[0].1, slaves[0].1);
            if m.set_size != s.set_size || m.label != s.label {
                SetStatus::Inconsistent("the two drives disagree on size or label".into())
            } else if !same_list(&m.mags, &s.mags) {
                SetStatus::Inconsistent("the two drives' mag lists differ".into())
            } else {
                SetStatus::Valid
            }
        };
        out.push(set);
    }
    out
}

/// Pick the set to use: by label, or the only valid set mounted.
pub fn choose_set(all: Vec<FieldSet>, label: Option<&str>) -> Result<FieldSet> {
    let describe = |v: &[FieldSet]| v.iter().map(|s| s.line()).collect::<Vec<_>>().join("\n  ");
    if let Some(l) = label {
        return all
            .iter()
            .find(|s| s.label == l)
            .cloned()
            .ok_or_else(|| Error::new(format!("no field set labelled {l} is mounted\n  {}", describe(&all))));
    }
    let valid: Vec<_> = all.iter().filter(|s| s.status == SetStatus::Valid).collect();
    match valid.as_slice() {
        [one] => Ok((*one).clone()),
        [] if all.is_empty() => Err(Error::new("no field backup set is mounted".into())),
        [] => Err(Error::new(format!("no usable field backup set is mounted\n  {}", describe(&all)))),
        _ => Err(Error::new(format!(
            "several field sets are mounted; pick one with --set <label>\n  {}",
            describe(&all)
        ))),
    }
}

/// Write the same mag list to both drives (master first).
pub fn save_list(set: &FieldSet, mags: &[MagEntry]) -> Result<()> {
    let (m, s) = set.roots()?;
    for root in [m, s] {
        let mut b = BackupFile::load(root)?.ok_or_else(|| Error::new(format!("{} lost its {FILE}", root.display())))?;
        b.mags = mags.to_vec();
        b.save(root)?;
    }
    Ok(())
}

pub fn add_pending(set: &mut FieldSet, folder: &str) -> Result<()> {
    let mut mags = set.mags.clone();
    mags.retain(|m| m.folder != folder);
    mags.push(MagEntry { folder: folder.into(), state: MagState::Pending, updated: time::iso_utc(time::now_secs()) });
    save_list(set, &mags)?;
    set.mags = mags;
    Ok(())
}

pub fn mark_synced(set: &mut FieldSet, folder: &str) -> Result<()> {
    let mut mags = set.mags.clone();
    for m in mags.iter_mut().filter(|m| m.folder == folder) {
        m.state = MagState::Synced;
        m.updated = time::iso_utc(time::now_secs());
    }
    save_list(set, &mags)?;
    set.mags = mags;
    Ok(())
}

// ---- rules (pure, unit-tested) -------------------------------------------------------------

/// Master: the whole drive, in 4 KiB blocks. Set size = blocks × 4096.
pub fn master_blocks(drive_bytes: u64) -> Result<u64> {
    let blocks = drive_bytes / BLOCK;
    if blocks < 4096 {
        crate::bail!("drive is too small ({})", human(drive_bytes));
    }
    Ok(blocks)
}

/// Slave: same size or larger than the set; a larger slave is limited to the set size.
/// Returns (blocks to format, bytes left unused).
pub fn slave_plan(set_size: u64, slave_bytes: u64) -> Result<(u64, u64)> {
    if slave_bytes < set_size {
        return Err(Error::with(
            ErrorKind::Refused,
            format!(
                "the second drive ({}) is smaller than the first drive ({}). A smaller second drive is refused: start a new set with the smaller drive first",
                human(slave_bytes),
                human(set_size)
            ),
        ));
    }
    Ok((set_size / BLOCK, slave_bytes - set_size))
}

/// Prepare is blocked on a drive that holds mags pending server sync.
pub fn prepare_allowed(existing: Option<&BackupFile>) -> Result<()> {
    if let Some(b) = existing {
        let p = b.pending();
        if p > 0 {
            crate::bail!(
                "{} ({}) holds {mags} pending server sync; Prepare waits until every mag is on the server (they are sent by themselves)", b.label, b.role.said(), mags = crate::util::count(p, "mag"));
        }
    }
    Ok(())
}

/// The same rule for a set as a whole (the TUI's set row): blocked while any mag is pending.
pub fn prepare_allowed_set(set: &FieldSet) -> Result<()> {
    if let Some(why) = set.not_read().or_else(|| set.marked_here_only()) {
        return Err(Error::new(why));
    }
    let p = set.pending().len();
    if p > 0 {
        crate::bail!(
            "{} holds {mags} pending server sync; Prepare waits until every mag is on the server (they are sent by themselves)", set.label, mags = crate::util::count(p, "mag"));
    }
    Ok(())
}

/// Clean only on a valid set whose every mag is synced, and only when there is something to
/// clean.
pub fn clean_allowed(set: &FieldSet) -> Result<()> {
    set.roots()?;
    if let Some(why) = set.marked_here_only() {
        return Err(Error::new(why));
    }
    let p = set.pending().len();
    if p > 0 {
        crate::bail!(
            "{} still holds {mags} pending server sync; Clean is only offered when every mag is synced",
            set.label,
            mags = crate::util::count(p, "mag")
        );
    }
    if set.mags.is_empty() {
        crate::bail!("{} holds no mags; nothing to clean", set.label);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bf(role: Role, mags: &[(&str, MagState)]) -> BackupFile {
        BackupFile {
            role,
            set_id: "11111111-2222-4333-8444-555555555555".into(),
            set_size: 64 * 1024 * 1024,
            label: "FIELD-A".into(),
            created: "2026-11-26T20:00:00Z".into(),
            host: "laptop".into(),
            mags: mags
                .iter()
                .map(|(f, s)| MagEntry { folder: f.to_string(), state: *s, updated: "2026-11-26T20:00:00Z".into() })
                .collect(),
        }
    }
    const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const F2: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-ffffffffffff";

    #[test]
    fn backup_file_roundtrip_and_validation() {
        let b = bf(Role::Master, &[(F1, MagState::Pending), (F2, MagState::Synced)]);
        let back = BackupFile::parse(&b.render()).unwrap();
        assert_eq!(back, b);
        assert_eq!(back.pending(), 1);
        assert!(BackupFile::parse(&b.render().replace("role: master", "role: primary")).is_err());
        assert!(BackupFile::parse(&b.render().replace("| pending |", "| maybe |")).is_err());
        assert!(BackupFile::parse(&b.render().replace(F1, "../../etc")).is_err());
        assert!(BackupFile::parse(&b.render().replace("format: magvault-backup/1", "format: x")).is_err());
    }

    #[test]
    fn slave_smaller_refused_larger_limited() {
        let set = master_blocks(64 * 1024 * 1024).unwrap() * BLOCK;
        assert_eq!(set, 64 * 1024 * 1024);
        let err = slave_plan(set, 48 * 1024 * 1024).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Refused);
        assert!(err.msg().contains("smaller second drive is refused"), "{}", err.msg());
        assert_eq!(slave_plan(set, set).unwrap(), (set / BLOCK, 0));
        assert_eq!(slave_plan(set, 96 * 1024 * 1024).unwrap(), (set / BLOCK, 32 * 1024 * 1024));
    }

    #[test]
    fn prepare_blocked_while_pending() {
        assert!(prepare_allowed(None).is_ok());
        assert!(prepare_allowed(Some(&bf(Role::Master, &[(F1, MagState::Synced)]))).is_ok());
        let e = prepare_allowed(Some(&bf(Role::Slave, &[(F1, MagState::Pending)]))).unwrap_err();
        assert!(e.msg().contains("Prepare waits until"));
    }

    fn drive(name: &str, b: BackupFile) -> Drive {
        Drive { mount: PathBuf::from(format!("/media/op/{name}")), backup: Ok(Some(b)) }
    }

    #[test]
    fn sets_and_clean_rules() {
        let m = bf(Role::Master, &[(F1, MagState::Pending)]);
        let s = bf(Role::Slave, &[(F1, MagState::Pending)]);
        let all = sets(&[drive("FIELD-A_M", m.clone()), drive("FIELD-A_S", s.clone())]);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].status, SetStatus::Valid);
        assert!(clean_allowed(&all[0]).unwrap_err().msg().contains("pending"));

        let synced = |r| bf(r, &[(F1, MagState::Synced)]);
        let all = sets(&[drive("A", synced(Role::Master)), drive("B", synced(Role::Slave))]);
        assert!(clean_allowed(&all[0]).is_ok());

        let empty = sets(&[drive("A", bf(Role::Master, &[])), drive("B", bf(Role::Slave, &[]))]);
        assert!(clean_allowed(&empty[0]).unwrap_err().msg().contains("nothing to clean"));

        let only_master = sets(&[drive("A", m.clone())]);
        assert_eq!(
            only_master[0].status,
            SetStatus::Incomplete("second drive not mounted".into()),
            "a first drive with mags had a complete set"
        );
        assert!(
            only_master[0].line().starts_with("USB set FIELD-A  ·  first drive only  ·  "),
            "{}",
            only_master[0].line()
        );
        assert!(clean_allowed(&only_master[0]).is_err());
        // An empty master alone: the slave step may never have happened (hardware test
        // 2026-12-02: Esc on the slave confirmation left RETEST1 as master only).
        let new_master = sets(&[drive("A", bf(Role::Master, &[]))]);
        assert_eq!(new_master[0].status, SetStatus::Incomplete(SLAVE_NOT_PREPARED.into()));
        assert!(
            new_master[0].line().contains("  ·  first drive only  ·  ")
                && new_master[0].line().contains("NOT USABLE: second drive not prepared (or not connected)")
        );
        let only_slave = sets(&[drive("B", bf(Role::Slave, &[]))]);
        assert!(
            only_slave[0].line().contains("  ·  second drive only  ·  ")
                && only_slave[0].line().contains("NOT USABLE: first drive not mounted")
        );

        let differ = sets(&[drive("A", m), drive("B", bf(Role::Slave, &[]))]);
        assert!(matches!(differ[0].status, SetStatus::Inconsistent(_)));
    }

    #[test]
    fn labels() {
        assert!(valid_label("FIELD-A"));
        assert!(!valid_label("field-a"));
        assert!(!valid_label("FIELD-A-TOO-LONG"));
        assert!(!valid_label("A/B"));
    }
}
