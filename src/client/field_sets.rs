//! The mounted field sets as this login has them (PLAN.md D86). A set is read and sent from
//! every login, and added to only from the one that prepared it.
//!
//! A set of this login that others cannot read is opened for them here, once. What this login
//! sent from a drive it cannot write is kept in `<config>/sent.txt` and laid over the drive's
//! own list, which is still the only word of when a set may be emptied.

use super::state::SENT;
use crate::config::ClientConfig;
use crate::error::{Context, Result};
use crate::fieldset::{self, Access, FieldSet, MagState, Role, SetStatus};
use crate::log::Log;
use crate::shared::open_reading;
use crate::sys;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The version line (rulebook §17) of [`SENT`]; then `set id | mag folder | when` a line.
const SENT_FORMAT: &str = "magvault-sent/1";

/// The mounted sets, with what this login may do with each.
pub fn field_sets(cc: &ClientConfig, scan_roots: &[PathBuf]) -> Vec<FieldSet> {
    sets_on(cc, &fieldset::drives(scan_roots))
}

/// [`field_sets`] of drives that were read already.
pub fn sets_on(cc: &ClientConfig, drives: &[fieldset::Drive]) -> Vec<FieldSet> {
    let log = Log::new(&cc.logs);
    let mut sets = fieldset::sets(drives);
    let sent = sent(cc, &log);
    for set in &mut sets {
        without_cleaned(set);
        let other_login = roots(set).any(of_another_login);
        set.access.other_login = other_login;
        if is_closed(set, &log) {
            set.access.closed = set.access.other_login || !opened(set, &log);
        }
        if set.access.other_login {
            lay_over(set, &sent);
        }
    }
    for d in drives {
        if let Some((label, role)) = fieldset::unread_member(&d.mount) {
            add_unread(&mut sets, label, (role, &d.mount));
        }
    }
    sets
}

/// A drive whose list is closed to this login: its set is there and cannot be read yet, with
/// the other drive when that one is known already.
fn add_unread(sets: &mut Vec<FieldSet>, label: String, (role, mount): (Role, &Path)) {
    let slot = |s: &FieldSet| if role == Role::Master { s.master.is_none() } else { s.slave.is_none() };
    let at = sets.iter().position(|s| s.label == label && slot(s)).unwrap_or_else(|| {
        sets.push(FieldSet {
            set_id: String::new(),
            label,
            set_size: 0,
            master: None,
            slave: None,
            mags: Vec::new(),
            status: SetStatus::Valid,
            access: Access::default(),
        });
        sets.len() - 1
    });
    let set = &mut sets[at];
    let drive = if role == Role::Master { &mut set.master } else { &mut set.slave };
    *drive = Some(mount.to_path_buf());
    set.status = SetStatus::Incomplete(fieldset::LIST_CLOSED.into());
    (set.access.other_login, set.access.closed) = (true, true);
}

fn roots(set: &FieldSet) -> impl Iterator<Item = &Path> {
    set.master.as_deref().into_iter().chain(set.slave.as_deref())
}

/// A drive this login may not write, because it is another one's (a drive mounted read-only
/// is not writable either, and is its own).
fn of_another_login(root: &Path) -> bool {
    let theirs = std::fs::metadata(root).is_ok_and(|m| m.uid() != sys::own_ids().0);
    theirs && !sys::writable(root)
}

/// A mag the drives call sent whose folder is on neither of them was emptied by a login that
/// could not write the list: it is no copy, and it is not shown.
fn without_cleaned(set: &mut FieldSet) {
    let (Some(m), Some(s)) = (set.master.clone(), set.slave.clone()) else { return };
    let gone = |folder: &str| [&m, &s].iter().all(|r| matches!(r.join(folder).try_exists(), Ok(false)));
    set.mags.retain(|e| !(e.state == MagState::Synced && gone(&e.folder)));
}

/// Is something on the set closed to other logins?
fn is_closed(set: &FieldSet, log: &Log) -> bool {
    let said = |at: PathBuf, r: std::io::Result<bool>| {
        r.unwrap_or_else(|e| {
            log.warn_daily("fieldset", &format!("{} cannot be looked at: {e}", at.display()));
            false
        })
    };
    roots(set).any(|root| {
        let mut own = [root.join(fieldset::FILE), root.to_path_buf()].into_iter();
        let mut mags = set.mags.iter().map(|m| root.join(&m.folder));
        own.any(|p| said(p.clone(), open_reading::closed_itself(&p)))
            || mags.any(|p| said(p.clone(), open_reading::closed(&p)))
    })
}

/// Open this login's own set for reading by the others.
fn opened(set: &FieldSet, log: &Log) -> bool {
    let all = || -> std::io::Result<()> {
        for root in roots(set) {
            for m in &set.mags {
                match sys::open_no_link(&root.join(&m.folder)) {
                    Ok(dir) => open_reading::open(&dir)?,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                };
            }
            // The drive's list and its top folder themselves, as the root step does.
            for at in [root.join(fieldset::FILE), root.to_path_buf()] {
                let f = sys::open_no_link(&at)?;
                open_reading::one(&f, f.metadata()?.dev())?;
            }
        }
        Ok(())
    };
    match all() {
        Ok(()) => {
            log.info("fieldset", &format!("Field set {}: every login can read it from now on", set.label));
            true
        }
        Err(e) => {
            log.warn_daily("fieldset", &format!("Field set {} was not opened for other logins: {e}", set.label));
            false
        }
    }
}

/// Every login may read the mags in these folders, whatever this one's umask is.
///
/// # Errors
/// Something in them is not this login's to open.
pub fn open_for_all(mags: &[&Path]) -> Result<()> {
    mags.iter().try_for_each(|mag| {
        let opened = sys::open_no_link(mag).and_then(|d| open_reading::open(&d));
        opened.map(|_| ()).ctx(format!("cannot open {} for reading by every login", mag.display()))
    })
}

/// One mag this login sent from a set it cannot write.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent {
    set_id: String,
    folder: String,
    at: String,
}

fn parse(text: &str) -> Vec<Sent> {
    let Ok(text) = crate::textfile::versioned(text, SENT_FORMAT) else { return Vec::new() };
    let line = |l: &str| match l.split(" | ").collect::<Vec<_>>().as_slice() {
        [set_id, folder, at] if crate::ingest::is_mag_folder(folder) => {
            Some(Sent { set_id: set_id.to_string(), folder: folder.to_string(), at: at.to_string() })
        }
        _ => None,
    };
    text.lines().filter_map(line).collect()
}

/// What this login sent. A record that cannot be read holds nothing: the server is asked again.
fn sent(cc: &ClientConfig, log: &Log) -> Vec<Sent> {
    match std::fs::read_to_string(SENT.at(cc)) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            log.warn_daily("fieldset", &format!("what was sent from here is not known: {e}"));
            Vec::new()
        }
    }
}

/// The mags sent from here show as sent, though the drives do not say so.
fn lay_over(set: &mut FieldSet, sent: &[Sent]) {
    for m in set.mags.iter_mut().filter(|m| m.state == MagState::Pending) {
        if let Some(s) = sent.iter().find(|s| s.set_id == set.set_id && s.folder == m.folder) {
            m.state = MagState::Synced;
            m.updated.clone_from(&s.at);
            set.access.sent_here.push(m.folder.clone());
        }
    }
}

/// The server has `folder`: the drives of `set` say so from now on, or this computer does
/// when they cannot be written. Sending goes on either way: at worst the server is asked again.
pub fn mark_sent(cc: &ClientConfig, set: &mut FieldSet, folder: &str, log: &Log) {
    if !set.access.other_login {
        match fieldset::mark_synced(set, folder) {
            Ok(()) => return,
            Err(e) => log.warn(
                "fieldset",
                &format!("Mag {folder} is on the server, but field set {} does not show it: {}", set.label, e.msg()),
            ),
        }
    }
    let new =
        Sent { set_id: set.set_id.clone(), folder: folder.into(), at: crate::time::iso_utc(crate::time::now_secs()) };
    if let Err(e) = record(cc, set, &new) {
        log.warn("fieldset", &format!("Mag {folder} is on the server, but that was not kept here: {}", e.msg()));
    }
    lay_over(set, &[new]);
}

fn record(cc: &ClientConfig, set: &FieldSet, new: &Sent) -> Result<()> {
    let path = SENT.at(cc);
    crate::textfile::rewrite(&path, SENT_FORMAT, |text| {
        let mut all = parse(text.unwrap_or_default());
        // What is no longer on this set (it was emptied) needs no line.
        all.retain(|s| {
            s.set_id != set.set_id || s.folder != new.folder && set.mags.iter().any(|m| m.folder == s.folder)
        });
        all.push(new.clone());
        let lines = all.iter().map(|s| format!("{} | {} | {}\n", s.set_id, s.folder, s.at));
        let text: String = std::iter::once(crate::textfile::version_line(SENT_FORMAT)).chain(lines).collect();
        crate::textfile::atomic_write(&path, text.as_bytes()).ctx("the mags sent from here were not recorded")
    })
}

/// The mounted sets a new mag may go to: another login's are left out while there is one of
/// this login's.
///
/// # Errors
/// The set that was named, or the only one there is, belongs to another login.
pub fn set_to_fill(cc: &ClientConfig, scan_roots: &[PathBuf], label: Option<&str>) -> Result<FieldSet> {
    let mut all = field_sets(cc, scan_roots);
    let may = |s: &FieldSet| s.status == SetStatus::Valid && !s.access.other_login;
    if label.is_none() && all.iter().any(may) {
        all.retain(|s| !s.access.other_login);
    }
    let set = fieldset::choose_set(all, label)?;
    match set.not_read().or_else(|| set.not_added_to()) {
        Some(why) => Err(crate::error::Error::with(crate::error::ErrorKind::Refused, format!("{why} Nothing copied."))),
        None => Ok(set),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fieldset::{BackupFile, MagEntry};
    use crate::testkit;
    use std::os::unix::fs::PermissionsExt;

    const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const F2: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-ffffffffffff";

    /// Two drives as folders, with one file in each mag.
    fn drives(name: &str, mags: &[(&str, MagState)]) -> (ClientConfig, PathBuf) {
        let dir = testkit::scratch(name);
        let roots = dir.join("drives");
        for (role, suffix) in [(Role::Master, "M"), (Role::Slave, "S")] {
            let root = roots.join(format!("FIELD-A_{suffix}"));
            let entry = |(f, s): &(&str, MagState)| MagEntry { folder: f.to_string(), state: *s, updated: "t".into() };
            for (f, _) in mags {
                std::fs::create_dir_all(root.join(f).join("CLIP")).unwrap();
                std::fs::write(root.join(f).join("CLIP/a.mp4"), b"x").unwrap();
            }
            std::fs::create_dir_all(&root).unwrap();
            let list = BackupFile {
                role,
                set_id: "11111111-2222-4333-8444-555555555555".into(),
                set_size: 1 << 30,
                label: "FIELD-A".into(),
                created: "t".into(),
                host: "field1".into(),
                mags: mags.iter().map(entry).collect(),
            };
            list.save(&root).unwrap();
        }
        (ClientConfig::for_tests(&dir), roots)
    }

    fn only(cc: &ClientConfig, roots: &Path) -> FieldSet {
        let mut all = field_sets(cc, &[roots.to_path_buf()]);
        all.retain(|s| s.label == "FIELD-A");
        all.remove(0)
    }

    #[test]
    fn an_own_set_that_others_cannot_read_is_opened_once_with_one_line() {
        let (cc, roots) = drives("sets-open", &[(F1, MagState::Pending)]);
        let clip = roots.join("FIELD-A_S").join(F1).join("CLIP");
        std::fs::set_permissions(&clip, std::fs::Permissions::from_mode(0o750)).unwrap();
        assert_eq!(only(&cc, &roots).access, fieldset::Access::default());
        assert_eq!(clip.metadata().unwrap().mode() & 0o777, 0o755);
        only(&cc, &roots);
        assert_eq!(testkit::log_text(&cc.logs).lines().count(), 1, "{}", testkit::log_text(&cc.logs));
    }

    #[test]
    fn a_drives_list_and_top_folder_are_opened_too() {
        let (cc, roots) = drives("sets-list", &[]);
        let root = roots.join("FIELD-A_M");
        let list = root.join(fieldset::FILE);
        std::fs::set_permissions(&list, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(!only(&cc, &roots).access.closed);
        let mode = |p: &Path| p.metadata().unwrap().mode() & 0o777;
        assert_eq!((mode(&list), mode(&root)), (0o604, 0o705), "reading only");
    }

    #[test]
    fn a_drive_whose_list_is_closed_is_a_set_that_waits_to_be_opened() {
        if sys::is_root() {
            return; // nothing is closed to root
        }
        let (cc, roots) = drives("sets-unread", &[(F1, MagState::Pending)]);
        let close = |d: &str| {
            let list = roots.join(d).join(fieldset::FILE);
            std::fs::set_permissions(list, std::fs::Permissions::from_mode(0o000)).unwrap();
        };
        close("FIELD-A_S");
        for both in [false, true] {
            if both {
                close("FIELD-A_M");
            }
            let all = field_sets(&cc, std::slice::from_ref(&roots));
            let [set] = all.as_slice() else { panic!("one set: {all:?}") };
            assert!(set.not_read().unwrap().starts_with("Field set FIELD-A was filled under another login"));
            assert_eq!(set.roles(), "both drives");
            assert!(set.roots().is_err() && fieldset::prepare_allowed_set(set).is_err());
            assert!(fieldset::clean_allowed(set).is_err());
        }
    }

    #[test]
    fn a_mag_sent_from_another_login_shows_as_sent_and_the_drives_keep_their_word() {
        let (cc, roots) = drives("sets-sent", &[(F1, MagState::Pending), (F2, MagState::Pending)]);
        let mut set = only(&cc, &roots);
        set.access.other_login = true;
        mark_sent(&cc, &mut set, F1, &Log::new(&cc.logs));
        assert_eq!((set.pending().len(), set.synced()), (1, 1), "not sent again");
        let on_drive = BackupFile::load(&roots.join("FIELD-A_M")).unwrap().unwrap();
        assert_eq!(on_drive.pending(), 2, "the drive is not written");
        // Read again: the record is laid over the list, and the set may not be emptied.
        let mut again = only(&cc, &roots);
        assert_eq!(again.pending().len(), 2, "the login that filled it goes by its drives and the server");
        lay_over(&mut again, &sent(&cc, &Log::new(&cc.logs)));
        assert_eq!(again.access.sent_here, [F1]);
        mark_sent(&cc, &mut set, F2, &Log::new(&cc.logs));
        let why = fieldset::clean_allowed(&set).unwrap_err();
        assert!(why.msg().contains("Connect it once under the login that filled it"), "{}", why.msg());
    }

    #[test]
    fn a_mark_the_drive_does_not_take_is_kept_here_and_stops_nothing() {
        let (cc, roots) = drives("sets-gone", &[(F1, MagState::Pending)]);
        let mut set = only(&cc, &roots);
        std::fs::remove_dir_all(&roots).unwrap();
        mark_sent(&cc, &mut set, F1, &Log::new(&cc.logs));
        assert!(set.pending().is_empty());
        assert_eq!(sent(&cc, &Log::new(&cc.logs)).len(), 1);
    }

    #[test]
    fn a_mag_emptied_under_another_login_is_no_copy_any_more() {
        let (cc, roots) = drives("sets-emptied", &[(F1, MagState::Synced), (F2, MagState::Pending)]);
        for d in ["FIELD-A_M", "FIELD-A_S"] {
            for f in [F1, F2] {
                std::fs::remove_dir_all(roots.join(d).join(f)).unwrap();
            }
        }
        let left: Vec<_> = only(&cc, &roots).mags.into_iter().map(|m| m.folder).collect();
        assert_eq!(left, [F2], "a mag that waits is never dropped from sight");
    }

    #[test]
    fn a_set_of_another_login_is_refused_before_anything_is_copied() {
        let (cc, roots) = drives("sets-fill", &[]);
        assert!(set_to_fill(&cc, std::slice::from_ref(&roots), Some("FIELD-A")).is_ok());
        let mut set = only(&cc, &roots);
        assert_eq!((set.not_added_to(), set.not_read()), (None, None));
        set.access = fieldset::Access { other_login: true, closed: true, ..Default::default() };
        assert_eq!(
            set.not_added_to().unwrap(),
            "Field set FIELD-A was prepared under another login. It can be read and sent from here, not added to."
        );
        assert_eq!(
            set.not_read().unwrap(),
            "Field set FIELD-A was filled under another login and cannot be read from here yet."
        );
    }
}
