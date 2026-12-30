//! The settings of an older server move to the place a new one keeps them (issue 86): a
//! person's account may not enter the archive account's home, where they were, so nobody who
//! was let in could log. Copied, compared and read once more before the old place becomes a
//! link, which the keys of the clients of before name. Nothing of the archive moves. The root
//! helper made the new folder, and the service is stopped meanwhile.

use super::Did;
use crate::cmd::{self, Cmd};
use crate::config::{self, roots, Config};
use crate::error::{Context, Error, Result};
use crate::shared::acl::{let_pass, Which};
use crate::shared::setup_rules::{shut_above, MOVING};
use std::fs::{File, Permissions};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Component, Path, PathBuf};

const NOTE: &str = "magvault-settings-have-moved.txt";

/// Move the settings to `to`, an empty folder of this account, or one that a try before this
/// left half full.
///
/// # Errors
/// A file cannot be read or written, the copy is not the same, or `to` holds something else:
/// then the old place is as it was.
pub fn move_to(cfg: &Config, to: &Path) -> Result<Did> {
    let from = std::fs::canonicalize(&cfg.dir).ctx(format!("cannot open {}", cfg.dir.display()))?;
    let real = std::fs::canonicalize(to).ctx(format!("cannot open {}", to.display()))?;
    if real == from {
        return Ok(Did::nothing("they are there already"));
    }
    copy(&from, to)?;
    rewrite(&from, to)?;
    let now = config::load(to).ctx("the copied settings do not read as they should; the old ones are used")?;
    same_places(cfg, &now, &from, to)?;
    let aside = swap(&from, to)?;
    let marker = to.join(MOVING);
    std::fs::remove_file(&marker).ctx(format!("cannot remove {}", marker.display()))?;
    let steps = vec![
        format!("the settings are in {} now, and {} leads there", to.display(), from.display()),
        format!("the old ones are kept in {}", aside.display()),
    ];
    Ok(Did { steps, said: "a note stays at the old place".into() })
}

/// Everything of `from`, compared file by file. What is in it keeps its rights, but for those
/// of others; the folder itself has those of a new server ([`shut`]).
fn copy(from: &Path, to: &Path) -> Result<()> {
    let marker = to.join(MOVING);
    let begun = marker.exists();
    if !begun && std::fs::read_dir(to).ctx(format!("cannot read {}", to.display()))?.next().is_some() {
        crate::bail!("{} holds something already; nothing was changed", to.display());
    }
    shut(from, to)?;
    // What a try before this left is not trusted.
    for e in std::fs::read_dir(to)? {
        let path = e?.path();
        if path == marker {
            continue;
        }
        let gone = if path.is_dir() && !path.is_symlink() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        gone.ctx(format!("cannot remove {}", path.display()))?;
    }
    std::fs::write(&marker, "").ctx(format!("cannot write in {}", to.display()))?;
    // Each by itself: with the folder itself, its rights would come too.
    let all = std::fs::read_dir(from).ctx(format!("cannot read {}", from.display()))?;
    let all = all.map(|e| e.map(|e| e.path())).collect::<std::io::Result<Vec<_>>>()?;
    let cp = Cmd::new("cp").args(["-a", "-t"]).arg(to).arg("--").args(all).timeout(cmd::QUICK);
    cp.run().ctx("the settings were not copied")?;
    compare(from, to)?;
    not_for_others(to, &GATES)
}

/// The files of the settings that the gate of a client reads: these keep their rights.
const GATES: [&str; 2] = ["path.conf", "magvault.conf"];

/// The old folder was behind the closed home of the archive's account, whatever its own rights
/// said. The new one has nothing closed above it: it is the account's and its group's, and
/// the accounts that the old one named, those of the clients, may pass through and no more.
fn shut(from: &Path, to: &Path) -> Result<()> {
    let why = || format!("the rights of {} cannot be set", to.display());
    std::fs::set_permissions(to, Permissions::from_mode(0o750)).ctx(why())?;
    let (old, new) = (File::open(from).ctx(why())?, File::open(to).ctx(why())?);
    for which in [Which::Access, Which::Default] {
        let_pass(&old, &new, which).ctx(why())?;
    }
    Ok(())
}

/// Who may pass through the folder could open what is in it by name: others get nothing.
fn not_for_others(dir: &Path, but: &[&str]) -> Result<()> {
    for e in std::fs::read_dir(dir).ctx(format!("cannot read {}", dir.display()))? {
        let e = e?;
        let (path, m) = (e.path(), e.metadata()?);
        if m.is_symlink() || but.iter().any(|n| e.file_name() == *n) {
            continue;
        }
        let mode = m.permissions().mode() & 0o7770;
        std::fs::set_permissions(&path, Permissions::from_mode(mode))
            .ctx(format!("the rights of {} cannot be set", path.display()))?;
        if m.is_dir() {
            not_for_others(&path, &[])?;
        }
    }
    Ok(())
}

fn compare(from: &Path, to: &Path) -> Result<()> {
    for e in std::fs::read_dir(from).ctx(format!("cannot read {}", from.display()))? {
        let (e, kind) = e.and_then(|e| e.file_type().map(|k| (e, k)))?;
        let (a, b) = (e.path(), to.join(e.file_name()));
        let same = if kind.is_dir() {
            compare(&a, &b)?;
            true
        } else if kind.is_symlink() {
            std::fs::read_link(&a)? == std::fs::read_link(&b)?
        } else if kind.is_file() {
            std::fs::read(&a)? == std::fs::read(&b).ctx(format!("cannot read {}", b.display()))?
        } else {
            true
        };
        if !same {
            crate::bail!("{} was not copied as it is; the settings are where they were", a.display());
        }
    }
    Ok(())
}

/// The folders that `path.conf` names, as they are seen from the new place.
fn rewrite(from: &Path, to: &Path) -> Result<()> {
    let file = to.join("path.conf");
    let text = std::fs::read_to_string(&file).ctx(format!("cannot read {}", file.display()))?;
    let values = crate::textfile::parse_config(&text);
    let named = values.into_iter().filter(|(k, v)| names_folder(k) && !v.is_empty());
    let changes: Vec<(String, String)> = named.filter_map(|(k, v)| Some((k, seen_from(&v, from, to)?))).collect();
    if changes.is_empty() {
        return Ok(());
    }
    // In place: what the clients' gate may read of it is in the file's own rights.
    std::fs::write(&file, crate::textfile::set_keys(&text, &changes)).ctx(format!("cannot write {}", file.display()))
}

/// The keys of `path.conf` whose value is a folder.
fn names_folder(key: &str) -> bool {
    roots::ROOTS.contains(&key) || ["incoming", "events"].contains(&key)
}

/// What a folder's `value` has to be in the new place; `None` when it may stay as it is: one
/// inside the settings that is named from there, or one elsewhere with its full path.
fn seen_from(value: &str, from: &Path, to: &Path) -> Option<String> {
    let full = Path::new(value).is_absolute() || value.starts_with("~/");
    let at = plain(&roots::resolved(from, value));
    match at.strip_prefix(from) {
        Ok(rest) => full.then(|| to.join(rest).display().to_string()),
        Err(_) => (!full).then(|| at.display().to_string()),
    }
}

/// Without `.` and `..`.
fn plain(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut p, c| {
        match c {
            Component::ParentDir => drop(p.pop()),
            Component::CurDir => {}
            c => p.push(c),
        }
        p
    })
}

/// Every folder of the archive is the one it was.
fn same_places(before: &Config, now: &Config, from: &Path, to: &Path) -> Result<()> {
    let of = |c: &Config| {
        let p = &c.paths;
        let all =
            [&p.mags, &p.incoming, &p.proxies, &p.db_dir, &p.logs, &p.cameras, &p.encoders, &p.bins, &p.custom_encode];
        all.into_iter().cloned().chain(p.event_folder.clone()).chain(p.events.clone()).collect::<Vec<_>>()
    };
    let moved = |p: &PathBuf| {
        let p = plain(p);
        let rest = p.strip_prefix(from).or_else(|_| p.strip_prefix(&before.dir));
        rest.map_or_else(|_| p.clone(), |r| to.join(r))
    };
    if of(before).iter().map(moved).eq(of(now).iter().map(|p| plain(p))) {
        return Ok(());
    }
    Err(Error::new("the copied settings name other folders than the old ones; the old ones are used".into()))
}

/// The old folder steps aside and a link takes its place, with a note beside it. Where the old
/// one is now.
fn swap(from: &Path, to: &Path) -> Result<PathBuf> {
    let above = from.parent().ok_or_else(|| Error::new(format!("{} has no folder above it", from.display())))?;
    let name = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let free = |n: &usize| !above.join(aside(&name, *n)).exists();
    let old = above.join(aside(&name, (0..).find(free).unwrap_or_default()));
    let link = above.join(format!(".{name}.new"));
    if link.is_symlink() {
        std::fs::remove_file(&link)?;
    }
    symlink(to, &link).ctx(format!("cannot write in {}", above.display()))?;
    std::fs::rename(from, &old).ctx(format!("{} cannot be renamed", from.display()))?;
    if let Err(e) = std::fs::rename(&link, from) {
        let back = std::fs::rename(&old, from);
        let where_now = if back.is_ok() { from } else { &old };
        crate::bail!("no link could be made: {e}; the old settings are in {}", where_now.display());
    }
    let note = format!(
        "Magvault's settings moved to {}, where a new server keeps them.\n{} leads there: change nothing in it.\nThe folder {} is how they were before, and is not used any more.\n",
        to.display(),
        from.display(),
        old.display()
    );
    std::fs::write(above.join(NOTE), note).ctx(format!("the note in {} was not written", above.display()))?;
    Ok(old)
}

fn aside(name: &str, n: usize) -> String {
    if n == 0 {
        format!("{name}.before-update")
    } else {
        format!("{name}.before-update.{n}")
    }
}

/// What else somebody who is let in needs and cannot reach, as a folder above it is closed.
pub(super) fn closed(cfg: &Config) -> Option<String> {
    let p = &cfg.paths;
    let needs = [Some(&p.incoming), p.event_folder.as_ref(), Some(&p.proxies)];
    let shut: Vec<String> = needs
        .into_iter()
        .flatten()
        .filter_map(|at| {
            shut_above(at)
                .map(|by| format!("{} is closed, so who is let in cannot reach {}", by.display(), at.display()))
        })
        .collect();
    (!shut.is_empty()).then(|| shut.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An older server: its settings in the account's home, its profiles among them, and one
    /// folder named from there.
    fn older(name: &str) -> (PathBuf, Config, PathBuf) {
        let root = crate::testkit::scratch(name);
        let (old, new) = (root.join("home/config"), root.join("srv/config"));
        for d in ["home/config/cameras", "home/config/encoders", "srv/config", "data"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let d = |n: &str| root.join("data").join(n).display().to_string();
        let conf = format!(
            "# this server\nmags: {}\nproxies: {}\ndb: ../../data/db\nlogs: {}\nbins: {}\ncustom_encode: {}\n\
             cameras: {}/cameras\nencoders: encoders\nevent_folder: {}\n",
            d("mags"),
            d("proxies"),
            d("logs"),
            d("bins"),
            d("custom_encode"),
            old.display(),
            d("event_folder")
        );
        std::fs::write(old.join("path.conf"), conf).unwrap();
        std::fs::write(old.join("magvault.conf"), "debug: yes\n").unwrap();
        std::fs::write(old.join("cameras/fx6.cam"), "id: fx6\n").unwrap();
        let cfg = config::load(&old).unwrap();
        (root, cfg, new)
    }

    #[test]
    fn the_settings_move_the_archive_stays_and_the_old_place_leads_there() {
        let (root, cfg, new) = older("settings-move");
        let did = move_to(&cfg, &new).unwrap();
        assert_eq!(did.steps.len(), 2);
        let now = config::load(&new).unwrap();
        assert_eq!((&now.paths.mags, plain(&cfg.paths.db_dir)), (&cfg.paths.mags, now.paths.db_dir.clone()));
        assert_eq!(
            (now.paths.cameras.clone(), now.paths.encoders.clone()),
            (new.join("cameras"), new.join("encoders"))
        );
        let text = std::fs::read_to_string(new.join("path.conf")).unwrap();
        assert!(text.starts_with("# this server\n") && text.contains("\nencoders: encoders\n"), "{text}");
        assert!(!new.join(MOVING).exists());
        let old = root.join("home/config");
        assert_eq!(std::fs::read_link(&old).unwrap(), new);
        assert_eq!(std::fs::read_to_string(old.join("magvault.conf")).unwrap(), "debug: yes\n");
        assert!(root.join("home/config.before-update/cameras/fx6.cam").exists());
        let note = std::fs::read_to_string(root.join("home").join(NOTE)).unwrap();
        assert!(note.contains(&new.display().to_string()), "{note}");
        // Once more, from the old name: nothing is left to do.
        let again = move_to(&config::load(&old).unwrap(), &new).unwrap();
        assert!(again.steps.is_empty());
        assert!(!root.join("home/config.before-update.1").exists());
    }

    #[test]
    fn an_open_folder_is_closed_in_its_new_place_and_the_clients_still_pass() {
        use crate::shared::acl::{group_gives, set_group};
        let (root, cfg, new) = older("settings-rights");
        let old = root.join("home/config");
        let chmod = |p: &Path, mode| std::fs::set_permissions(p, Permissions::from_mode(mode)).unwrap();
        let mode = |p: PathBuf| std::fs::metadata(p).unwrap().permissions().mode() & 0o7777;
        std::fs::write(old.join("people.txt"), "somebody\n").unwrap();
        for (at, m) in [("cameras", 0o2775), ("people.txt", 0o644), ("path.conf", 0o644), ("cameras/fx6.cam", 0o664)] {
            chmod(&old.join(at), m);
        }
        symlink("/etc/hostname", old.join("a-link")).unwrap();
        chmod(&old, 0o775);
        let (clients, readers, staff) = (4242, 4243, 4244);
        let f = File::open(&old).unwrap();
        let named = [(clients, 1), (readers, 0), (staff, 7)];
        let acls = named.iter().all(|(id, perm)| set_group(&f, Which::Access, *id, *perm).is_ok());
        if acls {
            set_group(&f, Which::Default, staff, 7).unwrap();
        }
        // A try before this one left the folder open.
        chmod(&new, 0o777);
        move_to(&cfg, &new).unwrap();
        assert_eq!(mode(new.clone()), 0o750);
        assert_eq!((mode(new.join("cameras")), mode(new.join("cameras/fx6.cam"))), (0o2770, 0o660));
        assert_eq!((mode(new.join("people.txt")), mode(new.join("path.conf"))), (0o640, 0o644));
        if acls {
            let f = File::open(&new).unwrap();
            let gives = |id| group_gives(&f, Which::Access, id).unwrap();
            assert_eq!([gives(clients), gives(readers), gives(staff)], [Some(1), Some(0), Some(1)]);
            assert_eq!(group_gives(&f, Which::Default, staff).unwrap(), Some(1));
        }
    }

    #[test]
    fn one_that_was_broken_off_begins_again_and_another_folder_is_never_written_over() {
        let (root, cfg, new) = older("settings-again");
        std::fs::write(new.join("somebody"), "else").unwrap();
        assert!(move_to(&cfg, &new).unwrap_err().msg().contains("holds something already"));
        assert!(root.join("home/config").is_dir() && !root.join("home/config").is_symlink());
        std::fs::write(new.join(MOVING), "").unwrap();
        move_to(&cfg, &new).unwrap();
        assert!(!new.join("somebody").exists() && new.join("path.conf").exists());
    }

    #[test]
    fn settings_that_cannot_be_read_in_the_new_place_leave_the_old_ones_in_use() {
        let (root, cfg, new) = older("settings-bad");
        std::fs::write(root.join("home/config/path.conf"), "mode: neither\n").unwrap();
        assert!(move_to(&cfg, &new).is_err());
        assert!(!root.join("home/config").is_symlink());
        assert_eq!(std::fs::read_to_string(root.join("home/config/path.conf")).unwrap(), "mode: neither\n");
    }

    #[test]
    fn a_folder_that_nobody_let_in_can_reach_is_named() {
        let (root, cfg, _) = older("settings-closed");
        let shut = root.join("data");
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o750)).unwrap();
        let said = closed(&cfg).unwrap_or_default();
        assert!(said.contains(&format!("cannot reach {}", cfg.paths.proxies.display())), "{said}");
    }
}
