//! What can stop the setup of a new server, seen without changing anything (Forgejo issue 95):
//! what is already where the archive and the exports go, and the accounts that have to be
//! there. The first screen asks it before any words are typed, and the root helper before a
//! drive is touched: one rule for both.
//!
//! Standard library only, no `crate::` paths: it compiles inside both binaries.

use super::setup_rules::{ACCOUNT, DATASETS, DRIVES_CHANGED};
use super::zmag_rules::valid_mag_folder;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

/// The account every client key of before logs in as.
pub const CLIENTS: &str = "magvaultclient";
/// How a line of something that is kept in one of the places begins.
pub const KEPT: &str = "Something is already kept at ";
/// In a line of what Magvault could not look into, or not into all of it: nobody is told then to
/// take it away.
pub const MAYBE_FOOTAGE: &str = "it may be footage";
/// The helper's refusal: `<IN_THE_WAY><line><AND><line>…<NOT_ERASED>`.
pub const IN_THE_WAY: &str = "in the way: ";
pub const AND: &str = " | ";
pub const NOT_ERASED: &str = "; no drive was erased";

/// Why the helper stopped before it touched a drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Early {
    /// A line for each thing.
    InTheWay(Vec<String>),
    /// A drive is not the one that was shown.
    OtherDrives,
}

/// The helper's refusal; `None` when it is another one.
pub fn early(refusal: &str) -> Option<Early> {
    let (said, _) = refusal.rsplit_once(NOT_ERASED)?;
    match said.split_once(IN_THE_WAY) {
        Some((_, lines)) => Some(Early::InTheWay(lines.split(AND).map(str::to_string).collect())),
        None => said.split_once(DRIVES_CHANGED).map(|_| Early::OtherDrives),
    }
}

/// Something in one of the places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub at: String,
    /// A phrase of its own, after the place.
    pub what: String,
    /// It is, or holds, footage that Magvault took in.
    pub archive: bool,
    /// There are files to count ([`seen`]).
    pub files: bool,
}

impl Kept {
    /// One line; `more` is what else is known of its files.
    pub fn line(&self, more: &str) -> String {
        format!("{KEPT}{}: {}{more}.", self.at, self.what)
    }
}

/// The places where a new server's data is mounted.
pub fn places() -> impl Iterator<Item = &'static str> {
    DATASETS.iter().filter_map(|d| d.mount)
}

/// What is in `places`: anything at all, also an empty drive that is mounted there, a link that
/// leads nowhere, and a drive that `fstab` mounts there the next time. `mounts` are (source,
/// place); what the pool `own` has mounted, a setup that was begun, is not in the way.
pub fn kept<'a>(
    places: impl IntoIterator<Item = &'a str>,
    mounts: &[(String, String)],
    fstab: &str,
    own: Option<&str>,
) -> Vec<Kept> {
    let mut all = Vec::new();
    for at in places {
        let ours = |source: &str| own.is_some_and(|p| source.strip_prefix(p).is_some_and(|r| r.starts_with('/')));
        let on_it = mounts.iter().rev().find(|(_, m)| m == at);
        if !on_it.is_some_and(|(source, _)| ours(source)) {
            all.extend(one(at, mounts));
        }
        if fstab.lines().any(|l| mounts_at(l, at)) {
            let what = "/etc/fstab mounts a drive there when this computer starts".to_string();
            all.push(Kept { at: at.into(), what, archive: false, files: false });
        }
    }
    all
}

pub fn unseen(what: &str) -> String {
    format!("{what}: {MAYBE_FOOTAGE}")
}

fn one(at: &str, mounts: &[(String, String)]) -> Option<Kept> {
    let path = Path::new(at);
    let mounted = mounts.iter().any(|(_, m)| Path::new(m).starts_with(at));
    let of = |what: &str, files: bool| {
        Some(Kept { at: at.into(), what: what.into(), archive: files && is_archive(path), files })
    };
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return None,
        Err(_) => return of(&unseen("Magvault cannot look at it"), false),
        Ok(m) if m.is_symlink() => return of("a link to another place", path.is_dir()),
        Ok(m) if !m.is_dir() => return of("a file with that name", false),
        Ok(_) => {}
    }
    match (std::fs::read_dir(path).map(|mut d| d.next().is_none()), mounted) {
        (Ok(true), false) => None,
        (Ok(true), true) => of("a drive is mounted there, and it is empty", false),
        (Ok(false), true) => of("a drive is mounted there, and it holds files", true),
        (Ok(false), false) => of("a folder that is not empty", true),
        (Err(_), true) => of(&unseen("a drive is mounted there, and Magvault cannot look into it"), false),
        (Err(_), false) => of(&unseen("a folder that Magvault cannot look into"), false),
    }
}

/// Does this line of fstab mount something at `at`, or below it?
fn mounts_at(line: &str, at: &str) -> bool {
    let mut words = line.split_whitespace();
    let source = words.next().unwrap_or("#");
    !source.starts_with('#') && words.next().is_some_and(|m| Path::new(m).starts_with(at))
}

/// Magvault's own folders, or folders of mags, at the top or one below it.
fn is_archive(path: &Path) -> bool {
    let has = |name: &str| path.join(name).is_dir();
    let mags = |dir: &Path| {
        let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
        all.into_iter().any(|e| valid_mag_folder(&e.file_name().to_string_lossy()) && e.path().is_dir())
    };
    let below = || std::fs::read_dir(path).into_iter().flatten().flatten().any(|e| mags(&e.path()));
    has("mags") && ["config", "db", "proxies"].iter().any(|n| has(n)) || mags(path) || below()
}

/// The files below a folder, as far as they could be read before `until`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    pub files: u64,
    pub bytes: u64,
    pub newest: Option<SystemTime>,
    /// Some were not looked at.
    pub more: bool,
    /// Of them, some are in a folder that may not be looked into.
    pub closed: bool,
}

/// Each with what is known of its files, for all of them together `within` this time.
pub fn counted(kept: Vec<Kept>, within: Duration) -> Vec<(Kept, Seen)> {
    let until = Instant::now() + within;
    let of = |k: &Kept| if k.files { seen(Path::new(&k.at), until) } else { Seen::default() };
    kept.into_iter().map(|k| (of(&k), k)).map(|(s, k)| (k, s)).collect()
}

/// A line of the root helper's look (`setup-look`), and [`read_line`] reads it.
pub fn line_of(k: &Kept, s: &Seen) -> String {
    let newest = s.newest.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs());
    let newest = newest.map_or("-".to_string(), |n| n.to_string());
    let (files, bytes) = (s.files, s.bytes);
    format!("{}\t{}\t{}\t{}\t{files}\t{bytes}\t{newest}\t{}\t{}", k.at, k.what, k.archive, k.files, s.more, s.closed)
}

pub fn read_line(line: &str) -> Option<(Kept, Seen)> {
    let words: Vec<&str> = line.split('\t').collect();
    let [at, what, archive, has, files, bytes, newest, more, closed] = words[..] else { return None };
    let yes = |w: &str| w.parse::<bool>().ok();
    let newest = match newest {
        "-" => None,
        n => Some(SystemTime::UNIX_EPOCH + Duration::from_secs(n.parse().ok()?)),
    };
    let kept = Kept { at: at.into(), what: what.into(), archive: yes(archive)?, files: yes(has)? };
    let (files, bytes) = (files.parse().ok()?, bytes.parse().ok()?);
    Some((kept, Seen { files, bytes, newest, more: yes(more)?, closed: yes(closed)? }))
}

pub fn seen(folder: &Path, until: Instant) -> Seen {
    let mut s = Seen::default();
    let mut left = vec![folder.to_path_buf()];
    while let Some(dir) = left.pop() {
        let Ok(all) = std::fs::read_dir(&dir) else {
            // A drive's own `lost+found` is root's, and holds nobody's files.
            s.closed |= !dir.ends_with("lost+found");
            s.more |= s.closed;
            continue;
        };
        for e in all.flatten() {
            if Instant::now() > until {
                return Seen { more: true, ..s };
            }
            // Of a link itself, never of what it leads to.
            match e.metadata() {
                Ok(m) if m.is_dir() => left.push(e.path()),
                Ok(m) if m.is_file() => {
                    (s.files, s.bytes) = (s.files + 1, s.bytes + m.len());
                    s.newest = s.newest.max(m.modified().ok());
                }
                Ok(_) => {}
                Err(_) => s.more = true,
            }
        }
    }
    s
}

/// The accounts that the package makes and the setup needs, from the text of `/etc/passwd`.
pub fn missing_accounts(accounts: &str) -> Vec<String> {
    let there = |who: &str| accounts.lines().any(|l| l.split(':').next() == Some(who));
    let says = |who: &&str| {
        format!("The account {who} is not on this computer. Installing the package magvault-server again makes it.")
    };
    [ACCOUNT, CLIENTS].iter().filter(|who| !there(who)).map(says).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Of the places of a new server under a folder of the test's.
    fn of(root: &Path, mounts: &[(&str, &str)], fstab: &str, own: Option<&str>) -> Vec<String> {
        let at = |p: &str| root.join(p).display().to_string();
        let places = [at("magvault"), at("exports")];
        let mounts: Vec<(String, String)> = mounts.iter().map(|(s, m)| (s.to_string(), at(m))).collect();
        let fstab = fstab.replace("ROOT", &root.display().to_string());
        let all = kept(places.iter().map(String::as_str), &mounts, &fstab, own);
        all.iter()
            .map(|k| format!("{}{}", k.line("").replace(&at(""), ""), if k.archive { " archive" } else { "" }))
            .collect()
    }

    #[test]
    fn whatever_is_where_the_archive_goes_is_seen_and_nothing_else_is() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/in-the-way-{}", std::process::id()));
        let dir = |p: &str| std::fs::create_dir_all(root.join(p)).unwrap();
        dir("exports");
        let none: [&str; 0] = [];
        assert_eq!(of(&root, &[("/dev/sda2", "")], "", None), none, "not there, and an empty folder");
        let empty = [("/dev/sdx1", "exports")];
        let want = ["Something is already kept at exports: a drive is mounted there, and it is empty."];
        assert_eq!(of(&root, &empty, "", None), want, "it would be covered");
        assert_eq!(of(&root, &[("vault/exports", "exports")], "", Some("vault")), none, "the setup's own");
        assert_eq!(of(&root, &[("vault2/exports", "exports")], "", Some("vault")).len(), 1);
        let line = "# x ROOT/exports ext4\nUUID=1 ROOT/exports/old ext4 defaults 0 2\nUUID=2 /srv/other ext4\n";
        let want = ["Something is already kept at exports: /etc/fstab mounts a drive there when this computer starts."];
        assert_eq!(of(&root, &[], line, None), want, "it is not mounted now");
        std::os::unix::fs::symlink("/nowhere/at/all", root.join("magvault")).unwrap();
        assert_eq!(of(&root, &[], "", None), ["Something is already kept at magvault: a link to another place."]);
        std::fs::remove_file(root.join("magvault")).unwrap();
        dir("magvault");
        std::fs::write(root.join("magvault/list.txt"), "12345").unwrap();
        assert_eq!(of(&root, &[], "", None), ["Something is already kept at magvault: a folder that is not empty."]);
        dir("magvault/old/20261127_fbbc7e00-0000-4000-8000-000000000000");
        let want = ["Something is already kept at magvault: a drive is mounted there, and it holds files. archive"];
        assert_eq!(of(&root, &[("tank", "magvault")], "", None), want);
        let s = seen(&root.join("magvault"), Instant::now() + std::time::Duration::from_secs(60));
        assert_eq!((s.files, s.bytes, s.newest.is_some(), s.more), (1, 5, true, false));
        assert!(seen(&root, Instant::now() - std::time::Duration::from_secs(1)).more, "it does not hold up the screen");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_root_sees_is_read_back() {
        let kept = Kept { at: "/srv/magvault".into(), what: "a folder".into(), archive: true, files: true };
        let newest = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_746_273_600));
        let seen = Seen { files: 3, bytes: 5, newest, more: true, closed: false };
        for s in [seen, Seen::default()] {
            assert_eq!(read_line(&line_of(&kept, &s)), Some((kept.clone(), s)));
        }
        assert_eq!(read_line("/srv/magvault\ta folder"), None);
    }

    #[test]
    fn the_helpers_refusal_is_read_back() {
        let said = format!("magvault-helper: {IN_THE_WAY}one: a; b{AND}two{NOT_ERASED}");
        assert_eq!(early(&said), Some(Early::InTheWay(vec!["one: a; b".into(), "two".into()])));
        let other = format!("magvault-helper: {DRIVES_CHANGED}: sdb is another one now{NOT_ERASED}");
        assert_eq!(early(&other), Some(Early::OtherDrives));
        assert_eq!(early("sdb is mounted"), None);
        assert!(places().eq(["/srv/magvault", "/srv/exports"]));
        assert_eq!(missing_accounts("root:x:0:0\nmagvault:x:9:9\n").len(), 1);
        assert!(missing_accounts("magvault:x:9:9\nmagvaultclient:x:8:8\n").is_empty());
    }
}
