//! `magvault usb …` — field backup set status, Prepare (master, then slave) and Clean
//! (PLAN.md "USB drive diagnostics and prepare", "Prepare popup", "Clean"). Terminal
//! version of the popups: each step is shown, Enter / empty input cancels, and nothing is
//! written or deleted until the sudo password for the helper is accepted.

use crate::config::ClientConfig;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::fieldset::{self, BackupFile, Disk, FieldSet, Role, SetStatus, Sudo};
use crate::ingest::is_mag_folder;
use crate::log::Log;
use crate::time;
use crate::util::{self, esc, human};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

pub const SMALLER_FIRST: &str = "Mount the smaller drive first and prepare it as the first drive.";

/// What can be done with a mounted set, in a few words.
fn actions(s: &FieldSet) -> String {
    let list_closed = s.status == SetStatus::Incomplete(fieldset::LIST_CLOSED.into());
    if s.not_read().is_some() && (list_closed || s.status == SetStatus::Valid) {
        return "open it for every login first".into();
    }
    match (&s.status, s.pending().len(), s.mags.len()) {
        (SetStatus::Valid, 0, 0) => "empty, ready for new mags".to_string(),
        (SetStatus::Valid, 0, n) if !s.access.sent_here.is_empty() => {
            format!("{} sent · emptied once its own login has connected it", util::count(n, "mag"))
        }
        (SetStatus::Valid, 0, _) => "all synced · [usb clean] available".to_string(),
        (SetStatus::Valid, p, _) => {
            format!("{p} pending · selectable · Prepare blocked until they are on the server")
        }
        (SetStatus::Incomplete(r), ..) if r == fieldset::SLAVE_NOT_PREPARED => {
            "prepare the second drive (`magvault usb prepare-slave --device <dev> --set <SET>`, or o in the TUI), or connect and mount it".to_string()
        }
        _ => "mount both drives of the set".to_string(),
    }
}

pub fn status(cc: &ClientConfig, scan_roots: &[PathBuf]) -> Result<()> {
    let drives = fieldset::drives(scan_roots);
    let sets = crate::client::sets_on(cc, &drives);
    if sets.is_empty() {
        crate::out!("no field backup set mounted");
    }
    // An empty master alone: if the slave drive of the set is plugged in but not mounted,
    // say so rather than "not prepared".
    let unmounted: Vec<String> = if scan_roots.is_empty() {
        fieldset::candidates().unwrap_or_default().into_iter().filter_map(|c| c.disk.err()).collect()
    } else {
        Vec::new()
    };
    let mut sets = sets;
    for s in &mut sets {
        let slave_seen = unmounted
            .iter()
            .any(|e| e.contains(&format!("is the second drive of field set {}: set not mounted", s.label)));
        if s.status == SetStatus::Incomplete(fieldset::SLAVE_NOT_PREPARED.into()) && slave_seen {
            s.status = SetStatus::Incomplete("second drive not mounted".into());
        }
    }
    for s in &sets {
        if s.set_id.is_empty() {
            crate::out!("USB set {}  ·  {}  ·  {}", s.label, s.roles(), fieldset::LIST_CLOSED);
        } else {
            crate::out!("{}", s.line());
            crate::out!("    set id {}  ·  {}", s.set_id, actions(s));
        }
        if let Some(why) = s.not_read() {
            crate::out!("    {why}");
            crate::out!("    Connect it once under that login, or run: magvault usb open --set {}", s.label);
        } else if let Some(why) = s.not_added_to() {
            crate::out!("    {why}");
        }
        for (role, root) in [(Role::Master.said(), &s.master), (Role::Slave.said(), &s.slave)] {
            if let Some(r) = root {
                let free = util::free_bytes(r).map(human).unwrap_or_else(|_| "?".into());
                crate::out!("    {role:<12} {}  ({free} free)", esc(&r.display().to_string()));
            }
        }
    }
    // Drives that are not members of a set: removable disks (real), or scan-root folders
    // (fixtures). Only these can be prepared.
    if scan_roots.is_empty() {
        for c in fieldset::candidates().unwrap_or_default() {
            match &c.disk {
                // d.line() already ends with the state ("not valid"): said once.
                Ok(d) if d.backup.is_none() => crate::out!("USB drive {}  ·  [usb prepare]", d.line()),
                Ok(_) => {}
                Err(_) if c.unread_set => {}
                Err(why) => crate::out!("USB drive {why}"),
            }
        }
    } else {
        let in_roots = |m: &Path| scan_roots.iter().any(|r| m.starts_with(r)) && fieldset::unread_member(m).is_none();
        for d in drives.iter().filter(|d| !matches!(d.backup, Ok(Some(_))) && in_roots(&d.mount)) {
            let why = match &d.backup {
                Err(e) => format!("not valid ({})", esc(e)),
                _ => "not valid".into(),
            };
            crate::out!("USB drive {}  ·  {why}  ·  [usb prepare]", esc(&d.mount.display().to_string()));
        }
    }
    Ok(())
}

/// One answer from the terminal; `None` when the operator pressed Esc (then Enter) or closed
/// the input (Ctrl-D): the popup is cancelled.
fn ask(prompt: &str) -> Result<Option<String>> {
    if !std::io::stdin().is_terminal() {
        crate::bail!(
            "this step needs a terminal; use `magvault usb prepare-master` / `prepare-slave` with --device and --yes"
        );
    }
    eprint!("{prompt}");
    std::io::stderr().flush().ok();
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line)? == 0 || line.contains('\u{1b}') {
        return Ok(None);
    }
    Ok(Some(line.trim().to_string()))
}

fn pick_disk(disks: &[Disk], exclude: Option<&str>, what: &str) -> Result<Option<Disk>> {
    let list: Vec<&Disk> = disks.iter().filter(|d| Some(d.path.as_str()) != exclude).collect();
    if list.is_empty() {
        crate::bail!("no removable drive found");
    }
    crate::say!("  Mounted drives");
    for (i, d) in list.iter().enumerate() {
        crate::say!("  {:>2}  {}", i + 1, d.line());
    }
    let a = ask(&format!("  Pick the {what} [number; Enter or Esc cancels]: "))?.unwrap_or_default();
    if a.is_empty() || a.eq_ignore_ascii_case("q") {
        return Ok(None);
    }
    let n: usize = a.parse().map_err(|_| Error::new("not a number".into()))?;
    list.get(n.wrapping_sub(1)).map(|d| Some((*d).clone())).ok_or_else(|| Error::new("no such drive".into()))
}

fn disk_by_path(path: &str) -> Result<Disk> {
    let want = std::fs::canonicalize(path).map_err(|_| Error::new(format!("{path} not found")))?;
    let found =
        fieldset::candidates()?.into_iter().find(|c| std::fs::canonicalize(&c.path).ok().as_ref() == Some(&want));
    match found {
        Some(c) => c.disk.map_err(Error::new),
        None => Err(Error::new(format!(
            "{path} is not a USB or removable whole disk that can be prepared (camera cards and SD slots are never prepared)"
        ))),
    }
}

/// The log line of a refused Prepare or Clean, the same from the CLI and the TUI.
pub fn refusal(what: &str, why: &str) -> String {
    format!("{what} refused: {why}")
}

/// A Prepare or Clean check: a refusal is logged as WARN before it is returned (Wave 1
/// retest: client-side refusals were printed but not written to the client log).
fn checked<T>(log: &Log, what: &str, r: Result<T>) -> Result<T> {
    r.inspect_err(|e| log.warn("fieldset", &refusal(what, e.msg())))
}

/// A helper call whose sudo password was refused is logged as a refused Prepare or Clean
/// (Wave 2 hardware retest: a wrong password left no line in the client log).
fn sudo_checked<T>(log: &Log, what: &str, r: Result<T>) -> Result<T> {
    r.inspect_err(|e| {
        if e.kind() == ErrorKind::Refused {
            log.warn("fieldset", &refusal(what, e.msg()));
        }
    })
}

/// Master: format the whole drive; its size becomes the set size.
pub fn prepare_master(cc: &ClientConfig, disk: &Disk, label: &str, yes: bool, sudo: Sudo) -> Result<PathBuf> {
    let log = Log::new(&cc.logs);
    if !fieldset::valid_label(label) {
        crate::bail!("set label {label:?}: use A-Z, 0-9 and '-', at most 12 characters (e.g. FIELD-A)");
    }
    checked(&log, &format!("Prepare of {}", disk.path), fieldset::prepare_allowed(disk.backup.as_ref()))?;
    let blocks = fieldset::master_blocks(disk.size)?;
    let set_size = blocks * fieldset::BLOCK;
    crate::say!();
    crate::say!("  {SMALLER_FIRST}");
    crate::say!("  First drive  {} · {}", disk.path, human(disk.size));
    crate::say!("  Set size {}", human(set_size));
    crate::say!(
        "  ALL DATA ON {} WILL BE DESTROYED. Then: format ext4, write {} (first drive).",
        disk.path,
        fieldset::FILE
    );
    crate::say!("  Nothing is written until the sudo password is accepted.");
    if !yes && !crate::out::confirm("  Confirm size and prepare the first drive?")? {
        crate::bail!("cancelled; nothing was written");
    }
    let fs_label = format!("{label}{}", Role::Master.suffix());
    let mount = sudo_checked(
        &log,
        &format!("Prepare of {}", disk.path),
        fieldset::run_helper(&cc.usb_helper, &["usb-format", &disk.path, &fs_label, &blocks.to_string()], sudo),
    )?;
    let root = mounted_at(&mount)?;
    let b = BackupFile {
        role: Role::Master,
        set_id: util::uuid_v4()?,
        set_size,
        label: label.into(),
        created: time::iso_utc(time::now_secs()),
        host: util::hostname(),
        mags: Vec::new(),
    };
    b.save(&root)?;
    log.info(
        "fieldset",
        &format!(
            "Prepared the first drive of field set {label} on {} ({}), set size {}",
            disk.path,
            root.display(),
            human(set_size)
        ),
    );
    crate::say!("  first drive ready: {label} at {} (set size {})", root.display(), human(set_size));
    Ok(root)
}

/// Slave: same size or larger than the master; a larger slave is limited to the set size.
pub fn prepare_slave(cc: &ClientConfig, disk: &Disk, master: &FieldSet, yes: bool, sudo: Sudo) -> Result<PathBuf> {
    let log = Log::new(&cc.logs);
    let Some(mroot) = &master.master else {
        crate::bail!("a second drive cannot be prepared before the first one is ready (mount it)")
    };
    if master.slave.is_some() {
        crate::bail!("field set {} already has its second drive mounted", master.label);
    }
    if !master.mags.is_empty() {
        crate::bail!(
            "the first drive of {} already holds mags; a second drive can only be added to an empty first one",
            master.label
        );
    }
    if disk.mounts.iter().any(|m| m == mroot) {
        crate::bail!("{} is the first drive of this set", disk.path);
    }
    checked(&log, &format!("Prepare of {}", disk.path), fieldset::prepare_allowed(disk.backup.as_ref()))?;
    let (blocks, unused) = fieldset::slave_plan(master.set_size, disk.size)?;
    crate::say!();
    crate::say!("  The second drive must be as big as the first one ({}) or bigger.", human(master.set_size));
    crate::say!("  Second drive  {} · {}", disk.path, human(disk.size));
    if unused > 0 {
        crate::say!("  Will use {} of it, as much as the first drive has. Rest unused.", human(master.set_size));
    }
    crate::say!(
        "  ALL DATA ON {} WILL BE DESTROYED. Then: format ext4 limited to {}, write {} (second drive).",
        disk.path,
        human(master.set_size),
        fieldset::FILE
    );
    crate::say!("  Nothing is written until the sudo password is accepted.");
    if !yes && !crate::out::confirm("  Confirm and prepare the second drive?")? {
        crate::bail!("cancelled; nothing was written to the second drive");
    }
    let fs_label = format!("{}{}", master.label, Role::Slave.suffix());
    let mount = sudo_checked(
        &log,
        &format!("Prepare of {}", disk.path),
        fieldset::run_helper(&cc.usb_helper, &["usb-format", &disk.path, &fs_label, &blocks.to_string()], sudo),
    )?;
    let root = mounted_at(&mount)?;
    let mb =
        BackupFile::load(mroot)?.ok_or_else(|| Error::new("the first drive lost its magvault-backup.txt".into()))?;
    let b = BackupFile { role: Role::Slave, created: time::iso_utc(time::now_secs()), host: util::hostname(), ..mb };
    b.save(&root)?;
    log.info(
        "fieldset",
        &format!(
            "Prepared the second drive of field set {} on {} ({}), limited to {}",
            master.label,
            disk.path,
            root.display(),
            human(master.set_size)
        ),
    );
    crate::say!("  second drive ready: set {} is complete (both drives, {})", master.label, human(master.set_size));
    Ok(root)
}

/// The master of an incomplete set (master mounted, no slave), by label or the only one.
pub fn waiting_master(scan_roots: &[PathBuf], label: Option<&str>) -> Result<FieldSet> {
    let sets: Vec<FieldSet> = fieldset::sets(&fieldset::drives(scan_roots))
        .into_iter()
        .filter(|s| s.master.is_some() && s.slave.is_none() && label.is_none_or(|l| l == s.label))
        .collect();
    match sets.as_slice() {
        [one] => Ok(one.clone()),
        [] => {
            Err(Error::new("no set waits for its second drive; prepare the first drive first (the smaller one)".into()))
        }
        _ => Err(Error::new("several sets wait for their second drive; pick one with --set <label>".into())),
    }
}

pub fn prepare_master_cmd(cc: &ClientConfig, device: &str, label: &str, yes: bool) -> Result<()> {
    prepare_master(cc, &disk_by_path(device)?, label, yes, Sudo::Prompt).map(|_| ())
}

pub fn prepare_slave_cmd(
    cc: &ClientConfig,
    device: &str,
    set: Option<&str>,
    yes: bool,
    scan_roots: &[PathBuf],
) -> Result<()> {
    let master = waiting_master(scan_roots, set)?;
    prepare_slave(cc, &disk_by_path(device)?, &master, yes, Sudo::Prompt).map(|_| ())
}

/// The whole popup: warning, pick master, confirm, sudo; then pick slave (smaller refused),
/// confirm, sudo. Enter at a prompt cancels.
pub fn prepare_interactive(cc: &ClientConfig, scan_roots: &[PathBuf]) -> Result<()> {
    crate::say!("Prepare a field backup set · step 1 of 2 · first drive");
    crate::say!("  {SMALLER_FIRST}");
    crate::say!("  Pick the first drive. Its size becomes the size of the set.");
    let disks = fieldset::candidate_disks()?;
    let Some(master_disk) = pick_disk(&disks, None, "first drive")? else {
        crate::say!("cancelled; nothing was written");
        return Ok(());
    };
    let Some(label) = ask("  Set label [FIELD-A; Esc cancels]: ")? else {
        crate::say!("cancelled; nothing was written");
        return Ok(());
    };
    let label = if label.is_empty() { "FIELD-A".to_string() } else { label.to_uppercase() };
    prepare_master(cc, &master_disk, &label, false, Sudo::Prompt)?;
    loop {
        crate::say!();
        crate::say!("Prepare a field backup set · step 2 of 2 · second drive");
        let disks = fieldset::candidate_disks()?;
        let Some(slave_disk) = pick_disk(&disks, Some(&master_disk.path), "second drive")? else {
            crate::say!(
                "cancelled; the first drive is ready, the set has no second drive yet (`magvault usb prepare-slave`)"
            );
            return Ok(());
        };
        let master = waiting_master(scan_roots, Some(&label))?;
        match prepare_slave(cc, &slave_disk, &master, false, Sudo::Prompt) {
            Ok(_) => return Ok(()),
            // The slave is smaller than the set: pick another drive (any other refusal, such
            // as sudo's, ends the step).
            Err(e) if e.kind() == ErrorKind::Refused && slave_disk.size < master.set_size => {
                crate::say!("  REFUSED: {}", e.msg())
            }
            Err(e) => return Err(e),
        }
    }
}

/// Mag folders on a drive that are not in the set's list (could be unsynced data).
///
/// # Errors
/// The drive cannot be read: it is not known what a wipe would take.
fn unlisted(root: &Path, set: &FieldSet) -> Result<Vec<String>> {
    let cannot = || format!("cannot list {}; not cleaning", root.display());
    let mut found = Vec::new();
    for e in std::fs::read_dir(root).ctx(cannot())? {
        let n = e.ctx(cannot())?.file_name().to_string_lossy().into_owned();
        if is_mag_folder(&n) && !set.mags.iter().any(|m| m.folder == n) {
            found.push(n);
        }
    }
    Ok(found)
}

pub fn clean(cc: &ClientConfig, label: Option<&str>, yes: bool, scan_roots: &[PathBuf], sudo: Sudo) -> Result<()> {
    let log = Log::new(&cc.logs);
    let set = fieldset::choose_set(crate::client::field_sets(cc, scan_roots), label)?;
    let what = format!("Clean of {}", set.label);
    checked(&log, &what, fieldset::clean_allowed(&set))?;
    let (m, s) = set.roots()?;
    let mut stray = Vec::new();
    for r in [m, s] {
        stray.extend(checked(&log, &what, unlisted(r, &set))?);
    }
    if !stray.is_empty() {
        return checked(
            &log,
            &what,
            Err(Error::new(format!(
                "{} holds {folders} not in its list ({}), perhaps not on the server. Not cleaning.",
                set.label,
                stray.join(", "),
                folders = crate::util::count(stray.len(), "mag folder")
            ))),
        );
    }
    crate::say!("Clean field backup set · {}", set.label);
    crate::say!("  All mags on {} are on the server. Wipe both drives?", set.label);
    crate::say!("  Deletes {} on both drives.", crate::util::count(set.mags.len(), "mag folder"));
    crate::say!("  Keeps the set: {}, set id, size limit and which drive is the first. No re-prepare.", fieldset::FILE);
    crate::say!("  After clean the set is empty, still valid, ready for new mags. This action is logged.");
    crate::say!("  Nothing is deleted until the sudo password is accepted.");
    if !yes && !crate::out::confirm("  Wipe both drives?")? {
        crate::bail!("cancelled; nothing was deleted");
    }
    let out = sudo_checked(
        &log,
        &what,
        fieldset::run_helper(&cc.usb_helper, &["usb-clean", &m.display().to_string(), &s.display().to_string()], sudo),
    )?;
    // Another login's list is not ours to write: what is gone from both drives is not shown
    // any more, and its own login writes the list without it.
    if !set.access.other_login {
        fieldset::save_list(&set, &[])?;
    }
    // An empty incoming/ folder left by earlier ingests goes too.
    for r in [m, s] {
        util::remove_if_empty(&r.join(".incoming"));
    }
    crate::client::staging::record_set_cleaned(cc, &set.label);
    let n = set.mags.len();
    log.info(
        "fieldset",
        &format!(
            "Field set {} cleaned: {mags} removed from both drives ({})",
            set.label,
            out,
            mags = crate::util::count(n, "mag")
        ),
    );
    crate::out!("cleaned   {}  ({} removed; set still valid and empty)", set.label, crate::util::count(n, "mag"));
    Ok(())
}

/// The set that waits to be opened: the one named, or the only one.
fn unread_set(cc: &ClientConfig, label: Option<&str>, scan_roots: &[PathBuf]) -> Result<FieldSet> {
    let all = crate::client::field_sets(cc, scan_roots);
    let mut closed: Vec<_> = all.into_iter().filter(|s| s.not_read().is_some()).collect();
    closed.retain(|s| label.is_none_or(|l| l == s.label));
    match (closed.len(), label) {
        (1, _) => Ok(closed.remove(0)),
        (0, Some(l)) => Err(Error::new(format!("no connected field set {l} is closed to this login; nothing to open"))),
        (0, None) => Err(Error::new("every connected field set can be read from here; nothing to open".into())),
        _ => Err(Error::new("several field sets wait to be opened; pick one with --set <label>".into())),
    }
}

/// `magvault usb open`: a set that another login filled before D86 is opened for reading by
/// every login, through the root helper.
///
/// # Errors
/// No such set is connected, the password was refused, or the helper could not open it.
pub fn open(cc: &ClientConfig, label: Option<&str>, scan_roots: &[PathBuf], sudo: Sudo) -> Result<()> {
    let log = Log::new(&cc.logs);
    let set = unread_set(cc, label, scan_roots)?;
    let what = format!("Opening {} for every login", set.label);
    let roots: Vec<String> = [&set.master, &set.slave].into_iter().flatten().map(|r| r.display().to_string()).collect();
    let mut args = vec!["usb-open"];
    args.extend(roots.iter().map(String::as_str));
    sudo_checked(&log, &what, fieldset::run_helper(&cc.usb_helper, &args, sudo))?;
    log.info("fieldset", &format!("Field set {}: every login can read it from now on", set.label));
    crate::out!("opened    {}  (every login can read it; nobody can change more than before)", set.label);
    Ok(())
}

/// Where the helper mounted the new drive: the last line of its output, which must be an
/// absolute path to a folder that exists. Anything else is refused, so the backup file is
/// never written where the program happens to run (rulebook section 10: process output is
/// untrusted).
fn mounted_at(out: &str) -> Result<PathBuf> {
    let last = out.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    let p = PathBuf::from(last);
    if !p.is_absolute() || !p.is_dir() {
        crate::bail!("the helper did not say where it mounted the drive (it said {:?})", util::esc(last));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mount_point_must_be_an_existing_absolute_folder() {
        let dir = crate::testkit::scratch("usb-mounted-at");
        let said = format!("formatting …\n{}\n\n", dir.display());
        assert_eq!(mounted_at(&said).unwrap(), dir);
        for bad in ["", "relative/path", "/no/such/folder/here"] {
            assert!(mounted_at(bad).unwrap_err().msg().contains("did not say where it mounted"), "{bad:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_sudo_password_is_logged_as_a_refused_clean_or_prepare() {
        // Wave 2 hardware retest: a wrong sudo password in the TUI's Clean left no client log line.
        let dir = std::env::temp_dir().join(format!("magvault-sudo-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = Log::new(&dir);
        let refused = Err::<(), _>(Error::with(ErrorKind::Refused, "that password was not right; nothing was done"));
        assert!(sudo_checked(&log, "Clean of RETEST1", refused).is_err());
        let other = Err::<(), _>(Error::new("magvault-helper usb-clean did not run (…)".into()));
        assert!(sudo_checked(&log, "Clean of RETEST1", other).is_err());
        let text: String =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
        assert_eq!(text.lines().count(), 1, "only the password refusal: {text}");
        assert!(
            text.contains("  WARN   fieldset  Clean of RETEST1 refused: that password was not right; nothing was done"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    use crate::fieldset::{MagEntry, MagState};
    use crate::testkit;

    const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const F2: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-ffffffffffff";
    const GIB: u64 = 1 << 30;

    fn backup(role: Role, label: &str, mags: &[(&str, MagState)]) -> BackupFile {
        BackupFile {
            role,
            // One set per label.
            set_id: format!("cce28b9f-0000-4000-8000-{}", &crate::hash::sha256_hex(label.as_bytes())[..12]),
            set_size: 8 * GIB,
            label: label.into(),
            created: "2026-12-01T10:00:00Z".into(),
            host: "field1".into(),
            mags: mags
                .iter()
                .map(|(f, st)| MagEntry { folder: f.to_string(), state: *st, updated: "2026-12-01T10:00:00Z".into() })
                .collect(),
        }
    }

    fn disk(path: &str, size: u64, backup: Option<BackupFile>) -> Disk {
        Disk { path: path.into(), size, label: String::new(), model: "TEST".into(), mounts: Vec::new(), backup }
    }

    /// The WARN lines of the client log in `dir`.
    fn warnings(dir: &Path) -> Vec<String> {
        testkit::log_text(dir).lines().filter(|l| l.contains("  WARN ")).map(String::from).collect()
    }

    #[test]
    fn given_a_bad_label_or_a_drive_with_pending_mags_when_prepare_master_then_refused() {
        let dir = testkit::scratch("usb-master");
        let cc = ClientConfig::for_tests(&dir);
        for bad in ["field-a", "FIELD-A-TOO-LONG", "A/B", ""] {
            assert!(prepare_master(&cc, &disk("/dev/sdz", 8 * GIB, None), bad, true, Sudo::Prompt).is_err(), "{bad:?}");
        }
        let pending = backup(Role::Master, "FIELD-A", &[(F1, MagState::Pending)]);
        assert!(prepare_master(&cc, &disk("/dev/sdz", 8 * GIB, Some(pending)), "FIELD-B", true, Sudo::Prompt).is_err());
        let w = warnings(&cc.logs);
        assert_eq!(w.len(), 1, "the pending-mags refusal is logged (Wave 2 item E): {w:?}");
        assert!(w[0].contains("  fieldset  Prepare of /dev/sdz refused: "), "{}", w[0]);
        assert!(
            prepare_master(&cc, &disk("/dev/sdz", 1 << 20, None), "FIELD-B", true, Sudo::Prompt).is_err(),
            "a drive too small"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_slave_is_only_added_to_a_mounted_empty_master_with_no_slave_and_never_smaller() {
        let dir = testkit::scratch("usb-slave");
        let cc = ClientConfig::for_tests(&dir);
        let master = FieldSet {
            set_id: "s".into(),
            label: "FIELD-A".into(),
            set_size: 8 * GIB,
            master: Some(dir.join("FIELD-A_M")),
            slave: None,
            mags: Vec::new(),
            status: SetStatus::Incomplete(fieldset::SLAVE_NOT_PREPARED.into()),
            access: fieldset::Access::default(),
        };
        let slave_disk = || disk("/dev/sdy", 16 * GIB, None);
        let refused = [
            FieldSet { master: None, ..master.clone() },
            FieldSet { slave: Some(dir.join("FIELD-A_S")), ..master.clone() },
            FieldSet {
                mags: vec![MagEntry { folder: F1.into(), state: MagState::Synced, updated: String::new() }],
                ..master.clone()
            },
        ];
        for m in &refused {
            assert!(prepare_slave(&cc, &slave_disk(), m, true, Sudo::Prompt).is_err(), "{m:?}");
        }
        let the_master = Disk { mounts: vec![dir.join("FIELD-A_M")], ..slave_disk() };
        assert!(prepare_slave(&cc, &the_master, &master, true, Sudo::Prompt).is_err(), "the first drive itself");
        assert!(
            prepare_slave(&cc, &disk("/dev/sdy", 4 * GIB, None), &master, true, Sudo::Prompt).is_err(),
            "smaller than the set"
        );
        let pending = backup(Role::Master, "OTHER", &[(F2, MagState::Pending)]);
        assert!(prepare_slave(&cc, &disk("/dev/sdy", 16 * GIB, Some(pending)), &master, true, Sudo::Prompt).is_err());
        assert_eq!(warnings(&cc.logs).len(), 1, "only the pending-mags refusal is a logged Prepare refusal");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_waiting_master_is_the_one_mounted_without_its_slave() {
        let dir = testkit::scratch("usb-waiting");
        let roots = [dir.join("media")];
        assert!(waiting_master(&roots, None).is_err(), "none mounted");
        for label in ["FIELD-A", "FIELD-B"] {
            let root = dir.join("media").join(format!("{label}_M"));
            std::fs::create_dir_all(&root).unwrap();
            backup(Role::Master, label, &[]).save(&root).unwrap();
        }
        assert!(waiting_master(&roots, None).is_err(), "two waiting: the label picks");
        assert_eq!(waiting_master(&roots, Some("FIELD-B")).unwrap().label, "FIELD-B");
        assert!(waiting_master(&roots, Some("FIELD-C")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A field set as two folders under `<dir>/media`, both listing `mags`.
    fn mounted_set(dir: &Path, label: &str, mags: &[(&str, MagState)]) -> (PathBuf, PathBuf) {
        let (m, s) = (dir.join("media").join(format!("{label}_M")), dir.join("media").join(format!("{label}_S")));
        for (root, role) in [(&m, Role::Master), (&s, Role::Slave)] {
            std::fs::create_dir_all(root).unwrap();
            backup(role, label, mags).save(root).unwrap();
            for (f, _) in mags {
                std::fs::create_dir_all(root.join(f)).unwrap();
            }
        }
        (m, s)
    }

    #[test]
    fn given_pending_mags_or_unlisted_mag_folders_when_clean_then_refused_logged_and_nothing_deleted() {
        let dir = testkit::scratch("usb-clean");
        let cc = ClientConfig::for_tests(&dir);
        let roots = [dir.join("media")];
        let (m, _) = mounted_set(&dir, "UNIT-A", &[(F1, MagState::Pending)]);
        assert!(clean(&cc, Some("UNIT-A"), true, &roots, Sudo::Prompt).is_err(), "a pending mag");
        assert!(m.join(F1).is_dir());
        let (m, s) = mounted_set(&dir, "UNIT-B", &[(F1, MagState::Synced)]);
        std::fs::create_dir_all(s.join(F2)).unwrap();
        assert!(clean(&cc, Some("UNIT-B"), true, &roots, Sudo::Prompt).is_err(), "a mag folder the list does not hold");
        assert!(m.join(F1).is_dir() && s.join(F2).is_dir(), "nothing deleted");
        let w = warnings(&cc.logs);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w[0].contains("  fieldset  Clean of UNIT-A refused: ") && w[1].contains("Clean of UNIT-B refused: "));
        mounted_set(&dir, "UNIT-C", &[]);
        assert!(clean(&cc, Some("UNIT-C"), true, &roots, Sudo::Prompt).is_err(), "nothing to clean");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
