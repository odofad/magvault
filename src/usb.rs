//! `magvault usb …` — field backup set status, Prepare (master, then slave) and Clean
//! (PLAN.md "USB drive diagnostics and prepare", "Prepare popup", "Clean"). Terminal
//! version of the popups: each step is shown, Enter / empty input cancels, and nothing is
//! written or deleted until the sudo password for the helper is accepted.

use crate::config::ClientConfig;
use crate::error::{Error, ErrorKind, Result};
use crate::fieldset::{self, BackupFile, Disk, FieldSet, Role, SetStatus};
use crate::ingest::is_mag_folder;
use crate::log::Log;
use crate::time;
use crate::util::{self, esc, human};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

pub const SMALLER_FIRST: &str = "Mount the smaller drive first and prepare it as master.";

pub fn status(scan_roots: &[PathBuf]) -> Result<()> {
    let drives = fieldset::drives(scan_roots);
    let sets = fieldset::sets(&drives);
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
        let slave_seen =
            unmounted.iter().any(|e| e.contains(&format!("is the slave of field set {}: set not mounted", s.label)));
        if s.status == SetStatus::Incomplete(fieldset::SLAVE_NOT_PREPARED.into()) && slave_seen {
            s.status = SetStatus::Incomplete("slave not mounted".into());
        }
    }
    for s in &sets {
        let actions = match (&s.status, s.pending().len(), s.mags.len()) {
            (SetStatus::Valid, 0, 0) => "empty, ready for new mags".to_string(),
            (SetStatus::Valid, 0, _) => "all synced · [usb clean] available".to_string(),
            (SetStatus::Valid, p, _) => {
                format!("{p} pending · selectable · Prepare blocked until synced (`magvault sync`)")
            }
            (SetStatus::Incomplete(r), ..) if r == fieldset::SLAVE_NOT_PREPARED => {
                "prepare the slave (`magvault usb prepare-slave --device <dev> --set <SET>`, or o in the TUI), or connect and mount it".to_string()
            }
            _ => "mount both drives of the set".to_string(),
        };
        crate::out!("{}", s.line());
        crate::out!("    set id {}  ·  {actions}", s.set_id);
        for (role, root) in [("master", &s.master), ("slave", &s.slave)] {
            if let Some(r) = root {
                let free = util::free_bytes(r).map(human).unwrap_or_else(|_| "?".into());
                crate::out!("    {role:<6} {}  ({free} free)", esc(&r.display().to_string()));
            }
        }
    }
    // Drives that are not members of a set: removable disks (real), or scan-root folders
    // (fixtures). Only these can be prepared.
    if scan_roots.is_empty() {
        for c in fieldset::candidates().unwrap_or_default() {
            match &c.disk {
                // d.line() already ends with the state ("not valid"): said once (Wave 1 retest).
                Ok(d) if d.backup.is_none() => crate::out!("USB drive {}  ·  [usb prepare]", d.line()),
                Ok(_) => {}
                Err(why) => crate::out!("USB drive {why}"),
            }
        }
    } else {
        let in_roots = |m: &Path| scan_roots.iter().any(|r| m.starts_with(r));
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
pub fn prepare_master(cc: &ClientConfig, disk: &Disk, label: &str, yes: bool) -> Result<PathBuf> {
    let log = Log::new(&cc.logs);
    if !fieldset::valid_label(label) {
        crate::bail!("set label {label:?}: use A-Z, 0-9 and '-', at most 12 characters (e.g. FIELD-A)");
    }
    checked(&log, &format!("Prepare of {}", disk.path), fieldset::prepare_allowed(disk.backup.as_ref()))?;
    let blocks = fieldset::master_blocks(disk.size)?;
    let set_size = blocks * fieldset::BLOCK;
    crate::say!();
    crate::say!("  {SMALLER_FIRST}");
    crate::say!("  Master  {} · {}", disk.path, human(disk.size));
    crate::say!("  Set size {}", human(set_size));
    crate::say!("  ALL DATA ON {} WILL BE DESTROYED. Then: format ext4, write {} (master).", disk.path, fieldset::FILE);
    crate::say!("  Nothing is written until the sudo password is accepted.");
    if !yes && !util::confirm("  Confirm size and prepare the master?")? {
        crate::bail!("cancelled; nothing was written");
    }
    let fs_label = format!("{label}{}", Role::Master.suffix());
    let mount = sudo_checked(
        &log,
        &format!("Prepare of {}", disk.path),
        fieldset::run_helper(&cc.usb_helper, &["usb-format", &disk.path, &fs_label, &blocks.to_string()]),
    )?;
    let root = PathBuf::from(mount.lines().last().unwrap_or(""));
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
            "Prepared master of field set {label} on {} ({}), set size {}",
            disk.path,
            root.display(),
            human(set_size)
        ),
    );
    crate::say!("  master ready: {label} at {} (set size {})", root.display(), human(set_size));
    Ok(root)
}

/// Slave: same size or larger than the master; a larger slave is limited to the set size.
pub fn prepare_slave(cc: &ClientConfig, disk: &Disk, master: &FieldSet, yes: bool) -> Result<PathBuf> {
    let log = Log::new(&cc.logs);
    let Some(mroot) = &master.master else {
        crate::bail!("a slave cannot be prepared before its master exists (mount the master)")
    };
    if master.slave.is_some() {
        crate::bail!("field set {} already has a slave mounted", master.label);
    }
    if !master.mags.is_empty() {
        crate::bail!("the master of {} already holds mags; a slave can only be added to an empty master", master.label);
    }
    if disk.mounts.iter().any(|m| m == mroot) {
        crate::bail!("{} is the master of this set", disk.path);
    }
    checked(&log, &format!("Prepare of {}", disk.path), fieldset::prepare_allowed(disk.backup.as_ref()))?;
    let (blocks, unused) = fieldset::slave_plan(master.set_size, disk.size)?;
    crate::say!();
    crate::say!("  The slave must be the same size or larger than the master ({}).", human(master.set_size));
    crate::say!("  Slave  {} · {}", disk.path, human(disk.size));
    if unused > 0 {
        crate::say!("  Will use {} to match master. Rest unused.", human(master.set_size));
    }
    crate::say!(
        "  ALL DATA ON {} WILL BE DESTROYED. Then: format ext4 limited to {}, write {} (slave).",
        disk.path,
        human(master.set_size),
        fieldset::FILE
    );
    crate::say!("  Nothing is written until the sudo password is accepted.");
    if !yes && !util::confirm("  Confirm and prepare the slave?")? {
        crate::bail!("cancelled; nothing was written to the slave");
    }
    let fs_label = format!("{}{}", master.label, Role::Slave.suffix());
    let mount = sudo_checked(
        &log,
        &format!("Prepare of {}", disk.path),
        fieldset::run_helper(&cc.usb_helper, &["usb-format", &disk.path, &fs_label, &blocks.to_string()]),
    )?;
    let root = PathBuf::from(mount.lines().last().unwrap_or(""));
    let mb = BackupFile::load(mroot)?.ok_or_else(|| Error::new("the master lost its magvault-backup.txt".into()))?;
    let b = BackupFile { role: Role::Slave, created: time::iso_utc(time::now_secs()), host: util::hostname(), ..mb };
    b.save(&root)?;
    log.info(
        "fieldset",
        &format!(
            "Prepared slave of field set {} on {} ({}), limited to {}",
            master.label,
            disk.path,
            root.display(),
            human(master.set_size)
        ),
    );
    crate::say!("  slave ready: set {} is complete (master + slave, {})", master.label, human(master.set_size));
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
        [] => Err(Error::new("no master without a slave is mounted; prepare the master first (smaller drive)".into())),
        _ => Err(Error::new("several masters are waiting for a slave; pick one with --set <label>".into())),
    }
}

pub fn prepare_master_cmd(cc: &ClientConfig, device: &str, label: &str, yes: bool) -> Result<()> {
    prepare_master(cc, &disk_by_path(device)?, label, yes).map(|_| ())
}

pub fn prepare_slave_cmd(
    cc: &ClientConfig,
    device: &str,
    set: Option<&str>,
    yes: bool,
    scan_roots: &[PathBuf],
) -> Result<()> {
    let master = waiting_master(scan_roots, set)?;
    prepare_slave(cc, &disk_by_path(device)?, &master, yes).map(|_| ())
}

/// The whole popup: warning, pick master, confirm, sudo; then pick slave (smaller refused),
/// confirm, sudo. Enter at a prompt cancels.
pub fn prepare_interactive(cc: &ClientConfig, scan_roots: &[PathBuf]) -> Result<()> {
    crate::say!("Prepare a field backup set · step 1 of 2 · master");
    crate::say!("  {SMALLER_FIRST}");
    crate::say!("  Pick the master first. Its size becomes the set size.");
    let disks = fieldset::candidate_disks()?;
    let Some(master_disk) = pick_disk(&disks, None, "master")? else {
        crate::say!("cancelled; nothing was written");
        return Ok(());
    };
    let Some(label) = ask("  Set label [FIELD-A; Esc cancels]: ")? else {
        crate::say!("cancelled; nothing was written");
        return Ok(());
    };
    let label = if label.is_empty() { "FIELD-A".to_string() } else { label.to_uppercase() };
    prepare_master(cc, &master_disk, &label, false)?;
    loop {
        crate::say!();
        crate::say!("Prepare a field backup set · step 2 of 2 · slave");
        let disks = fieldset::candidate_disks()?;
        let Some(slave_disk) = pick_disk(&disks, Some(&master_disk.path), "slave")? else {
            crate::say!("cancelled; the master is ready, the set has no slave yet (`magvault usb prepare-slave`)");
            return Ok(());
        };
        let master = waiting_master(scan_roots, Some(&label))?;
        match prepare_slave(cc, &slave_disk, &master, false) {
            Ok(_) => return Ok(()),
            Err(e) if e.msg().contains("smaller slave is refused") => crate::say!("  REFUSED: {}", e.msg()),
            Err(e) => return Err(e),
        }
    }
}

/// Mag folders on a drive that are not in the set's list (could be unsynced data).
fn unlisted(root: &Path, set: &FieldSet) -> Vec<String> {
    std::fs::read_dir(root)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| is_mag_folder(n) && !set.mags.iter().any(|m| &m.folder == n))
                .collect()
        })
        .unwrap_or_default()
}

pub fn clean(cc: &ClientConfig, label: Option<&str>, yes: bool, scan_roots: &[PathBuf]) -> Result<()> {
    let log = Log::new(&cc.logs);
    let set = fieldset::choose_set(fieldset::sets(&fieldset::drives(scan_roots)), label)?;
    let what = format!("Clean of {}", set.label);
    checked(&log, &what, fieldset::clean_allowed(&set))?;
    let (m, s) = set.roots()?;
    let stray: Vec<String> = [m, s].iter().flat_map(|r| unlisted(r, &set)).collect();
    if !stray.is_empty() {
        return checked(
            &log,
            &what,
            Err(Error::new(format!(
                "{} holds mag folder(s) that are not in its list ({}); they may not be on the server. Not cleaning.",
                set.label,
                stray.join(", ")
            ))),
        );
    }
    crate::say!("Clean field backup set · {}", set.label);
    crate::say!("  All mags on {} are on the server. Wipe master and slave?", set.label);
    crate::say!("  Deletes the {} mag folder(s) on both drives.", set.mags.len());
    crate::say!("  Keeps the set: {}, set id, size limit and the master / slave roles. No re-prepare.", fieldset::FILE);
    crate::say!("  After clean the set is empty, still valid, ready for new mags. This action is logged.");
    crate::say!("  Nothing is deleted until the sudo password is accepted.");
    if !yes && !util::confirm("  Wipe master and slave?")? {
        crate::bail!("cancelled; nothing was deleted");
    }
    let out = sudo_checked(
        &log,
        &what,
        fieldset::run_helper(&cc.usb_helper, &["usb-clean", &m.display().to_string(), &s.display().to_string()]),
    )?;
    fieldset::save_list(&set, &[])?;
    // An empty incoming/ folder left by earlier ingests goes too (Wave 1 retest).
    for r in [m, s] {
        util::remove_if_empty(&r.join(".incoming"));
    }
    crate::staging::record_set_cleaned(cc, &set.label);
    let n = set.mags.len();
    log.info(
        "fieldset",
        &format!("Field set {} cleaned: {n} mag(s) removed from master and slave ({})", set.label, out),
    );
    crate::out!("cleaned   {}  ({n} mag(s) removed; set still valid and empty)", set.label);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_sudo_password_is_logged_as_a_refused_clean_or_prepare() {
        // Wave 2 hardware retest: a wrong sudo password in the TUI's Clean left no client log line.
        let dir = std::env::temp_dir().join(format!("magvault-sudo-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = Log::new(&dir);
        let refused =
            Err::<(), _>(Error::with(ErrorKind::Refused, "sudo did not accept the password; nothing was written"));
        assert!(sudo_checked(&log, "Clean of RETEST1", refused).is_err());
        let other = Err::<(), _>(Error::new("magvault-helper usb-clean did not run (…)".into()));
        assert!(sudo_checked(&log, "Clean of RETEST1", other).is_err());
        let text: String =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
        assert_eq!(text.lines().count(), 1, "only the password refusal: {text}");
        assert!(
            text.contains(
                "  WARN   fieldset  Clean of RETEST1 refused: sudo did not accept the password; nothing was written"
            ),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
