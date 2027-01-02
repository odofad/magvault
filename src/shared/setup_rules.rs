//! What a server's setup makes (PLAN.md D17, D68), shared by the main program and the root
//! helper: which side a computer is, the pool's mark and name, and the datasets with their
//! properties (MagStudio's server layout). The helper includes this one file, so the setup
//! screen never asks for something the helper refuses.
//!
//! The only place that names `/srv/magvault`: everything else asks the settings.
//!
//! Standard library only, no `crate::` paths: it compiles inside both binaries.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Which side this computer is (D52): the packages install it, root owns it.
pub const ROLE_FILE: &str = "/etc/magvault/role";

/// The account that owns the archive and runs `magvault serve`.
pub const ACCOUNT: &str = "magvault";
/// The people who may open the server's screens as that account (D68).
pub const ADMINS: &str = "magvault-admins";

/// Who may change projects, among the accounts of people (PLAN.md D72).
pub const PRODUCERS: &str = "magvault-producers";

/// The program both packages install: sudo's rule names it.
pub const PROGRAM: &str = "/usr/bin/magvault";

/// The mark on a server's pool, in the property that marks a zmag (`magvault:type`).
pub const SERVER_VALUE: &str = "server";
/// Where a new server's data is mounted, and its exports.
pub const HOME: &str = "/srv/magvault";
pub const EXPORTS: &str = "/srv/exports/magvault";
/// The file that names the config folder for every account.
pub const POINTER: &str = "/etc/magvault/config-dir";

/// Why no computer can be let in: one line, written by the root helper when sshd would turn
/// Magvault's accounts away, and gone when it lets them in.
pub const DOOR_SHUT: &str = "/etc/magvault/door-shut";

/// The service of a server that was set up by hand: it stands before the package's own.
pub const HAND_UNIT: &str = "/etc/systemd/system/magvault-serve.service";

/// The value of a `key=` line of a unit file.
fn unit_line<'a>(unit: &'a str, key: &str) -> Option<&'a str> {
    unit.lines().rev().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')).map(str::trim)
}

/// The config folder a unit runs serve with.
pub fn settings_of(unit: &str) -> Option<&str> {
    let mut words = unit_line(unit, "ExecStart")?.split_whitespace();
    words.find(|w| *w == "--config")?;
    words.next()
}

pub fn user_of(unit: &str) -> Option<&str> {
    unit_line(unit, "User")
}

/// A new server's config folder.
pub fn config_dir() -> String {
    format!("{HOME}/config")
}

/// Who can administer this computer, in Ubuntu's own way: the people in its groups for that.
/// An ordinary login, never the archive's account nor one that Magvault made.
pub fn computer_admins(groups: &str, accounts: &str) -> Vec<String> {
    let person = |who: &&str| {
        let f: Vec<&str> = accounts.lines().map(|l| l.split(':').collect()).find(|f: &Vec<&str>| f[0] == *who)?;
        let [_, _, uid, _, _, _, shell] = f.as_slice() else { return None };
        let ordinary = uid.parse().is_ok_and(|n: u32| (1000..60_000).contains(&n)) && *who != ACCOUNT;
        let logs_in = !(shell.ends_with("/nologin") || shell.ends_with("/false") || *shell == PROGRAM);
        (ordinary && logs_in).then(|| who.to_string())
    };
    let mut all: Vec<String> =
        ["sudo", "admin"].iter().flat_map(|g| members(groups, g)).filter_map(|w| person(&w)).collect();
    all.sort();
    all.dedup();
    all
}

/// The accounts in a group, from the text of `/etc/group`.
fn members<'a>(groups: &'a str, name: &str) -> Vec<&'a str> {
    let line = groups.lines().find(|l| l.split(':').next() == Some(name));
    line.and_then(|l| l.split(':').nth(3)).map(|m| m.split(',').filter(|w| !w.is_empty()).collect()).unwrap_or_default()
}

/// Magvault's administrators on this computer: those in its group whose account is there.
pub fn administrators(groups: &str, accounts: &str) -> Vec<String> {
    let there = |who: &&str| accounts.lines().any(|l| l.split(':').next() == Some(*who));
    members(groups, ADMINS).into_iter().filter(there).map(str::to_string).collect()
}

/// The first folder above `path` that other accounts may not pass through.
pub fn shut_above(path: &Path) -> Option<PathBuf> {
    let above: Vec<&Path> = path.ancestors().skip(1).collect();
    above.into_iter().rev().find(|p| std::fs::metadata(p).is_ok_and(|m| m.mode() & 0o001 == 0)).map(Path::to_path_buf)
}

/// Can the settings of an older server move out of `config`? Only a folder in one of the
/// archive account's own (`owner`), which can put a link in its place, and no drive of its own
/// (`mounted`). Elsewhere they stay.
pub fn can_move(config: &Path, mounted: impl Fn(&Path) -> bool, owner: impl Fn(u32) -> bool) -> bool {
    let Some(above) = config.parent() else { return false };
    match std::fs::metadata(above) {
        Ok(m) => !mounted(config) && owner(m.uid()),
        // One that cannot be looked at is left alone.
        Err(_) => false,
    }
}

/// How the account's look says to the root helper that the server has no event folder yet: this
/// name, with no path after it.
pub const NO_EVENTS: &str = "event_folder";

/// And a folder that letting people in needs an ACL on, one a line.
pub const NEEDS_LIST: &str = "list";

/// In the folder the settings move to, while they are being copied there.
pub const MOVING: &str = ".magvault-moving";

/// A dataset of a new server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dataset {
    /// Its name below the pool.
    pub name: &'static str,
    /// Where it is mounted; `None` takes its place below its parent.
    pub mount: Option<&'static str>,
    pub props: &'static [(&'static str, &'static str)],
    /// The mode of its folder, which is the archive account's; `None` stays root's.
    pub mode: Option<u32>,
}

const MEDIA: &[(&str, &str)] =
    &[("recordsize", "1M"), ("compression", "lz4"), ("acltype", "posixacl"), ("xattr", "sa")];
/// ACLs everywhere: where no reader may enter, an entry says so (`shared/reader_access.rs`).
const PLAIN: &[(&str, &str)] = &[("compression", "lz4"), ("acltype", "posixacl"), ("xattr", "sa")];
const DATABASE: &[(&str, &str)] =
    &[("recordsize", "16K"), ("compression", "lz4"), ("acltype", "posixacl"), ("xattr", "sa")];

const fn data(name: &'static str, props: &'static [(&'static str, &'static str)], mode: u32) -> Dataset {
    Dataset { name, mount: None, props, mode: Some(mode) }
}

/// Parents before their children. The two tops also get what keeps footage only footage
/// (`zmag_rules::SAFE_PROPS`), and everything below has it from them.
pub const DATASETS: &[Dataset] = &[
    Dataset { name: "magvault", mount: Some(HOME), props: &[("atime", "off")], mode: None },
    data("magvault/config", PLAIN, 0o750),
    data("magvault/db", DATABASE, 0o750),
    data("magvault/logs", PLAIN, 0o750),
    data("magvault/event_folder", PLAIN, 0o755),
    data("magvault/mags", MEDIA, 0o755),
    data("magvault/proxies", MEDIA, 0o755),
    data("magvault/custom_encode", MEDIA, 0o755),
    data("magvault/cameras", PLAIN, 0o755),
    data("magvault/encoders", PLAIN, 0o755),
    // The one folder of exports that the family's programs share.
    Dataset { name: "exports", mount: Some("/srv/exports"), props: MEDIA, mode: None },
    data("exports/magvault", MEDIA, 0o755),
];

/// A server's pool: `vault`, `vault2`, …, the first that no pool here or on the drives has.
pub fn pool_name<'a>(taken: impl IntoIterator<Item = &'a str>) -> String {
    let taken: Vec<&str> = taken.into_iter().collect();
    let name = |n: u32| if n == 1 { "vault".to_string() } else { format!("vault{n}") };
    (1..).map(name).find(|n| !taken.contains(&n.as_str())).unwrap_or_default()
}

/// May a pool from another server mount this dataset (`name<TAB>type<TAB>mountpoint<TAB>
/// canmount`)? Only below Magvault's own two places: a pool brings its mount points with it,
/// and one of somebody else's could lie over the system. Why not, if not.
pub fn mount_refusal(pool: &str, line: &str) -> Option<String> {
    let f: Vec<&str> = line.split('\t').collect();
    let [name, kind, at, canmount] = f.as_slice() else { return Some("its datasets cannot be read".into()) };
    if *kind != "filesystem" {
        return Some(format!("{name} is a {kind}"));
    }
    let below = |top: &str| at.strip_prefix(top).is_some_and(|r| r.is_empty() || r.starts_with('/'));
    let known = DATASETS.iter().find(|d| name.strip_prefix(pool).and_then(|n| n.strip_prefix('/')) == Some(d.name));
    let own = known.and_then(|d| d.mount).is_none_or(|m| m == *at);
    let inside = !at.contains("..") && DATASETS.iter().filter_map(|d| d.mount).any(below);
    let shut = *at == "none" || *canmount == "off";
    (!(shut || own && inside)).then(|| format!("{name} would be mounted at {at}"))
}

/// Could a pool with this name be a Magvault server's? [`pool_name`] gives no other.
pub fn is_pool_name(name: &str) -> bool {
    let number = name.strip_prefix("vault");
    number.is_some_and(|n| n.is_empty() || (n.len() < 5 && n.bytes().all(|b| b.is_ascii_digit())))
}

/// Said by the helper when a drive is not the one that was shown; nothing was erased then.
pub const DRIVES_CHANGED: &str = "the drives changed since they were shown";

/// A drive as it was shown: its name, its size and its serial (none: some have none). Names
/// change when a drive is plugged in or out, so the helper looks whether it is the same one.
pub fn shown_drive(name: &str, size: u64, serial: &str) -> String {
    format!("{name}:{size}:{serial}")
}

/// The name, the size and the serial of [`shown_drive`].
pub fn read_shown(word: &str) -> Option<(&str, u64, &str)> {
    let (name, rest) = word.split_once(':')?;
    let (size, serial) = rest.split_once(':')?;
    Some((name, size.parse().ok()?, serial))
}

/// The words a person types before drives are erased: `erase 6 drives`.
pub fn erase_words(drives: usize) -> String {
    format!("erase {drives} drives")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dataset_comes_after_its_parent_and_only_the_two_tops_are_roots() {
        for (i, d) in DATASETS.iter().enumerate() {
            match d.name.rsplit_once('/') {
                Some((parent, _)) => {
                    assert!(DATASETS[..i].iter().any(|p| p.name == parent), "{}", d.name);
                    assert!(d.mount.is_none() && d.mode.is_some(), "{}", d.name);
                }
                None => assert!(d.mount.is_some() && d.mode.is_none(), "{}", d.name),
            }
            assert!(
                d.mode.is_none() || d.props.contains(&("acltype", "posixacl")),
                "{}: readers are kept out by ACLs",
                d.name
            );
        }
    }

    #[test]
    fn a_unit_made_by_hand_says_where_the_settings_are_and_who_runs_it() {
        let unit = "[Service]\nUser=magvault\nExecStart=/usr/local/bin/magvault --config /home/magvault/config serve\n";
        assert_eq!((settings_of(unit), user_of(unit)), (Some("/home/magvault/config"), Some("magvault")));
        assert_eq!((settings_of("ExecStart=/usr/bin/magvault serve"), user_of("")), (None, None));
    }

    #[test]
    fn a_pool_takes_the_first_free_name() {
        assert_eq!(pool_name([]), "vault");
        assert_eq!(pool_name(["zmag-01", "vault", "vault3"]), "vault2");
        assert_eq!(erase_words(6), "erase 6 drives");
        assert_eq!(read_shown(&shown_drive("sdb", 16, "WD:A 1")), Some(("sdb", 16, "WD:A 1")));
        assert_eq!((read_shown("sdb"), read_shown("sdb:x:1")), (None, None));
        assert!(is_pool_name("vault") && is_pool_name("vault12"));
        assert!(!is_pool_name("tank") && !is_pool_name("vaults") && !is_pool_name("zmag-01"));
    }

    #[test]
    fn a_pool_from_elsewhere_mounts_nothing_outside_magvaults_places() {
        let of = |line: &str| mount_refusal("vault", &line.replace(' ', "\t"));
        assert_eq!(of("vault filesystem none off"), None);
        for d in DATASETS {
            let at = d.mount.map_or_else(|| format!("/srv/{}", d.name), str::to_string);
            assert_eq!(of(&format!("vault/{} filesystem {at} on", d.name)), None, "{}", d.name);
        }
        assert_eq!(of("vault/magvault/homes filesystem /srv/magvault/homes on"), None);
        assert!(of("vault/magvault filesystem /etc on").unwrap().ends_with("mounted at /etc"));
        assert!(of("vault/magvault filesystem /srv/exports on").is_some(), "another's place");
        for bad in [
            "vault/x filesystem /etc/ssh on",
            "vault/x filesystem /srv/magvault2 on",
            "vault/x filesystem /srv/magvault/../../etc on",
            "vault/x filesystem legacy on",
            "vault/x volume - -",
            "vault/x",
        ] {
            assert!(of(bad).is_some(), "{bad}");
        }
    }
}
