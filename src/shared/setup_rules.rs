//! What a server's setup makes (PLAN.md D17, D68), shared by the main program and the root
//! helper: which side a computer is, the pool's mark and name, and the datasets with their
//! properties (MagStudio's server layout). The helper includes this one file, so the setup
//! screen never asks for something the helper refuses.
//!
//! The only place that names `/srv/magvault`: everything else asks the settings.
//!
//! Standard library only, no `crate::` paths: it compiles inside both binaries.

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
