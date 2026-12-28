//! Reading ZFS without root: the pools (`zpool list`), their zmag properties (`zfs get`),
//! a pool's state and drives (`zpool status`) and its snapshots (`zfs list -t snapshot`).
//! Each reader has a parser for the tool's output, tested on samples of it.

use super::{tool, Role, ROLE_PROP, TYPE_PROP, TYPE_VALUE};
use crate::cmd::{self, Cmd};
use crate::error::{Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A pool open on this server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pool {
    pub name: String,
    pub guid: String,
    /// What it can hold: used + available of its top dataset (parity not counted), as
    /// `zfs list` says; the raw `zpool list` size when those are not known.
    pub size: u64,
    /// Used, as `zfs list` says.
    pub alloc: u64,
    /// `ONLINE`, `DEGRADED`, `FAULTED`, …
    pub health: String,
    /// From the pool property; `None` when it is missing or unknown.
    pub role: Option<Role>,
    /// Where it is mounted (`None`: not mounted).
    pub mountpoint: Option<PathBuf>,
}

impl Pool {
    /// `<mountpoint>/mags`, where copies go.
    pub fn mags_dir(&self) -> Option<PathBuf> {
        self.mountpoint.as_ref().map(|m| m.join(super::MAGS_DIR))
    }
}

/// The pools on this server: the zmags, and the others, of which one may be the server's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pools {
    pub zmags: Vec<Pool>,
    pub others: Vec<Pool>,
}

fn run(name: &str, args: &[&str]) -> Result<String> {
    Cmd::new(tool(name)).args(args).c_locale().timeout(cmd::QUICK).run()
}

/// Every pool and which are zmags.
///
/// # Errors
/// `zpool` or `zfs` missing or failing.
pub fn pools() -> Result<Pools> {
    pools_from(listed, props_of)
}

fn listed() -> Result<Vec<ListRow>> {
    Ok(parse_list(&run("zpool", &["list", "-H", "-p", "-o", "name,size,alloc,health,guid"])?))
}

/// A zmag ejected between the list and its properties is gone, not a fault: the list is read
/// again, and the pools still there are asked.
fn pools_from(list: impl Fn() -> Result<Vec<ListRow>>, props: impl Fn(&[ListRow]) -> Result<Props>) -> Result<Pools> {
    let mut rows = list()?;
    while !rows.is_empty() {
        match props(&rows) {
            Ok(p) => return Ok(classify(rows, &p)),
            Err(e) => {
                let mut left = list()?;
                left.retain(|l| rows.iter().any(|r| r.name == l.name));
                if left.len() == rows.len() {
                    return Err(e);
                }
                rows = left;
            }
        }
    }
    Ok(Pools::default())
}

/// Dataset → property → value.
type Props = BTreeMap<String, BTreeMap<String, String>>;

fn props_of(rows: &[ListRow]) -> Result<Props> {
    let mut args = vec!["get", "-H", "-p", "-d", "0", "-o", "name,property,value"];
    let props = format!("{TYPE_PROP},{ROLE_PROP},mountpoint,mounted,used,available");
    args.push(&props);
    args.extend(rows.iter().map(|r| r.name.as_str()));
    Ok(parse_props(&run("zfs", &args)?))
}

/// One `zpool list -H -p` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    pub name: String,
    pub size: u64,
    pub alloc: u64,
    pub health: String,
    pub guid: String,
}

/// `zpool list -H -p -o name,size,alloc,health,guid`: tab-separated, bytes.
pub fn parse_list(text: &str) -> Vec<ListRow> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [name, size, alloc, health, guid] = f.as_slice() else { return None };
            Some(ListRow {
                name: name.to_string(),
                size: size.parse().unwrap_or(0),
                alloc: alloc.parse().unwrap_or(0),
                health: health.to_string(),
                guid: guid.to_string(),
            })
        })
        .collect()
}

/// `zfs get -H -p -o name,property,value …`: dataset → property → value (`-` = unset).
pub fn parse_props(text: &str) -> Props {
    let mut out = Props::new();
    for l in text.lines() {
        let mut f = l.splitn(3, '\t');
        if let (Some(n), Some(p), Some(v)) = (f.next(), f.next(), f.next()) {
            out.entry(n.to_string()).or_default().insert(p.to_string(), v.to_string());
        }
    }
    out
}

/// The zmags (property `magvault:type=zmag`) and the other pools.
pub fn classify(rows: Vec<ListRow>, props: &Props) -> Pools {
    let mut p = Pools::default();
    for r in rows {
        let empty = BTreeMap::new();
        let pr = props.get(&r.name).unwrap_or(&empty);
        let get = |k: &str| pr.get(k).map(String::as_str).filter(|v| *v != "-").unwrap_or("");
        let mounted = get("mounted") == "yes" && get("mountpoint").starts_with('/');
        let (size, alloc) = match (get("used").parse::<u64>(), get("available").parse::<u64>()) {
            (Ok(u), Ok(a)) => (u + a, u),
            _ => (r.size, r.alloc),
        };
        let list = if get(TYPE_PROP) == TYPE_VALUE { &mut p.zmags } else { &mut p.others };
        list.push(Pool {
            role: get(ROLE_PROP).parse().ok(),
            mountpoint: mounted.then(|| PathBuf::from(get("mountpoint"))),
            name: r.name,
            guid: r.guid,
            size,
            alloc,
            health: r.health,
        });
    }
    p
}

/// A drive in a pool's `zpool status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    pub name: String,
    pub state: String,
    pub read: String,
    pub write: String,
    pub cksum: String,
}

/// A pool's `zpool status`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub state: String,
    /// `raidz1`, `mirror`, … (the first vdev's kind).
    pub layout: String,
    /// The `errors:` line.
    pub errors: String,
    /// The `scan:` line, and the progress line of a scrub or resilver running.
    pub scan: String,
    pub drives: Vec<Drive>,
}

impl Status {
    /// A new or returned drive is being filled now.
    pub fn rebuilds(&self) -> bool {
        self.scan.starts_with("resilver in progress") || self.scan.starts_with("draid rebuild in progress")
    }

    /// How many more drives may fail now with nothing lost; `None` when its layout is not one
    /// Magvault makes, or a new drive is being filled.
    pub fn may_fail(&self) -> Option<usize> {
        let layout = crate::shared::zmag_rules::ZLayout::parse(&self.layout)?;
        let out = self.drives.iter().filter(|d| d.state != "ONLINE").count();
        (!self.rebuilds()).then(|| layout.survives(self.drives.len()).saturating_sub(out))
    }
}

/// # Errors
/// `zpool` missing or failing.
pub fn status(pool: &str) -> Result<Status> {
    Ok(parse_status(&run("zpool", &["status", "-L", pool])?))
}

/// Rows of the config table that group drives rather than being one.
fn is_group(name: &str) -> bool {
    ["raidz", "mirror", "draid", "replacing", "spare-"].iter().any(|g| name.starts_with(g))
        || ["logs", "cache", "spares", "special", "dedup"].contains(&name)
}

/// `zpool status -L <pool>` (one pool).
pub fn parse_status(text: &str) -> Status {
    let mut s = Status::default();
    let mut pool = String::new();
    let mut in_config = false;
    let mut in_scan = false;
    for line in text.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("pool:") {
            pool = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("state:") {
            s.state = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("scan:") {
            s.scan = v.trim().to_string();
            in_scan = true;
        } else if let Some(v) = t.strip_prefix("errors:") {
            s.errors = v.trim().to_string();
            in_config = false;
        } else if t.starts_with("config:") {
            (in_config, in_scan) = (true, false);
        } else if in_scan && t.contains("% done") {
            s.scan = format!("{} · {}", s.scan, t);
        } else if in_config {
            config_row(t, &pool, &mut s);
        }
    }
    s
}

fn config_row(t: &str, pool: &str, s: &mut Status) {
    let f: Vec<&str> = t.split_whitespace().collect();
    let Some(name) = f.first() else { return };
    if *name == "NAME" || *name == pool {
        return;
    }
    if is_group(name) {
        if s.layout.is_empty() {
            s.layout = name.split('-').next().unwrap_or(name).to_string();
        }
        return;
    }
    let col = |i: usize| f.get(i).map_or("-", |v| v).to_string();
    s.drives.push(Drive { name: name.to_string(), state: col(1), read: col(2), write: col(3), cksum: col(4) });
}

/// A snapshot (`zfs list -t snapshot`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub name: String,
    /// Seconds since 1970.
    pub created: i64,
    pub used: u64,
    /// User holds (`zfs hold`): a held snapshot cannot be destroyed.
    pub holds: u64,
}

impl Snapshot {
    pub fn held(&self) -> bool {
        self.holds > 0
    }
}

/// The snapshots of a pool and its datasets, newest first.
///
/// # Errors
/// `zfs` missing or failing.
pub fn snapshots(pool: &str) -> Result<Vec<Snapshot>> {
    let text = run("zfs", &["list", "-H", "-p", "-t", "snapshot", "-o", "name,creation,used,userrefs", "-r", pool])?;
    Ok(parse_snapshots(&text))
}

/// The snapshots of one dataset itself, newest first.
///
/// # Errors
/// `zfs` missing or failing.
pub fn own_snapshots(dataset: &str) -> Result<Vec<Snapshot>> {
    let cols = "name,creation,used,userrefs";
    Ok(parse_snapshots(&run("zfs", &["list", "-H", "-p", "-t", "snapshot", "-o", cols, "-d", "1", dataset])?))
}

/// A dataset's space, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Space {
    pub used: u64,
    pub available: u64,
    /// What its snapshots hold together.
    pub snapshots: u64,
}

impl Space {
    /// Of what it could hold; of a pool's top dataset, of the pool.
    pub fn percent_left(&self) -> u64 {
        let all = u128::from(self.used) + u128::from(self.available);
        if all == 0 {
            return 0;
        }
        (u128::from(self.available) * 100 / all) as u64
    }
}

/// # Errors
/// `zfs` missing or failing, or an answer that is not three numbers.
pub fn space(dataset: &str) -> Result<Space> {
    let out = run("zfs", &["list", "-H", "-p", "-o", "used,available,usedbysnapshots", dataset])?;
    parse_space(&out)
        .ok_or_else(|| crate::error::Error::new(format!("zfs list of {dataset} answered {:?}", out.trim())))
}

fn parse_space(out: &str) -> Option<Space> {
    let n: Vec<u64> = out.trim().split('\t').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    let [used, available, snapshots] = n[..] else { return None };
    Some(Space { used, available, snapshots })
}

/// What destroying these snapshots (`dataset@a,b,c`) would free, in bytes: a dry run (`-n`),
/// which changes nothing and runs without root, so it could not either.
///
/// # Errors
/// `zfs` missing or failing, or an answer without the number.
pub fn would_free(list: &str) -> Result<u64> {
    let out = run("zfs", &["destroy", "-n", "-v", "-p", list])?;
    parse_reclaim(&out).ok_or_else(|| crate::error::Error::new("zfs did not say how much".to_string()))
}

/// `zfs destroy -nvp`: a `destroy` line per snapshot, then `reclaim<tab><bytes>`.
fn parse_reclaim(out: &str) -> Option<u64> {
    out.lines().find_map(|l| l.strip_prefix("reclaim\t"))?.trim().parse().ok()
}

/// The ZFS dataset holding `path`, and where it is mounted; `None` when it is not on ZFS.
pub fn dataset_of(path: &Path) -> Option<(String, PathBuf)> {
    let out = Cmd::new("findmnt")
        .args(["-n", "-o", "SOURCE,FSTYPE,TARGET", "-T"])
        .arg(path)
        .c_locale()
        .timeout(cmd::QUICK)
        .run()
        .ok()?;
    parse_findmnt(&out)
}

fn parse_findmnt(out: &str) -> Option<(String, PathBuf)> {
    let (source, rest) = out.trim().split_once(char::is_whitespace)?;
    let (fstype, target) = rest.trim_start().split_once(char::is_whitespace)?;
    (fstype == "zfs").then(|| (source.to_string(), PathBuf::from(target.trim())))
}

/// The dataset mounted at `path` itself: its snapshots hold that folder and nothing else.
///
/// # Errors
/// `path` is missing, not on ZFS, or a folder in a larger dataset.
pub fn dataset_at(path: &Path) -> Result<String> {
    let real = std::fs::canonicalize(path).ctx(format!("cannot open {}", path.display()))?;
    match dataset_of(&real) {
        Some((ds, target)) if target == real => Ok(ds),
        _ => crate::bail!("{} is not a ZFS dataset of its own: no snapshots", path.display()),
    }
}

/// `zfs list -H -p -t snapshot -o name,creation,used,userrefs`, newest first.
pub fn parse_snapshots(text: &str) -> Vec<Snapshot> {
    let mut v: Vec<Snapshot> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [name, created, used, holds] = f.as_slice() else { return None };
            Some(Snapshot {
                name: name.to_string(),
                created: created.parse().unwrap_or(0),
                used: used.parse().unwrap_or(0),
                holds: holds.parse().unwrap_or(0),
            })
        })
        .collect();
    v.sort_by(|a, b| b.created.cmp(&a.created).then(a.name.cmp(&b.name)));
    v
}

#[cfg(test)]
pub(crate) mod samples {
    /// `zpool status -L zmag-02` with a faulted drive and a scrub done.
    pub const STATUS: &str = "  pool: zmag-02
 state: DEGRADED
status: One or more devices are faulted in response to persistent errors.
action: Replace the faulted device, or use 'zpool clear' to mark the device
\trepaired.
  scan: scrub repaired 0B in 01:02:03 with 0 errors on Sat Nov  1 18:14:00 2025
config:

\tNAME        STATE     READ WRITE CKSUM
\tzmag-02     DEGRADED     0     0     0
\t  raidz1-0  DEGRADED     0     0     0
\t    sde     ONLINE       0     0     0
\t    sdf     ONLINE       0     0     0
\t    sdg     FAULTED     12     4     0  too many errors
\t    sdh     ONLINE       0     0     0

errors: No known data errors
";

    pub const LIST: &str = "tank\t2000398934016\t500000000000\tONLINE\t111\n\
zmag-01\t15942918602752\t3200000000000\tONLINE\t222\n\
zmag-02\t15942918602752\t3500000000000\tDEGRADED\t333\n";

    pub const PROPS: &str = "tank\tmagvault:type\t-\ntank\tmountpoint\t/tank\ntank\tmounted\tyes\n\
zmag-01\tmagvault:type\tzmag\nzmag-01\tmagvault:role\tprimary\nzmag-01\tmountpoint\t/mnt/zmags/zmag-01\nzmag-01\tmounted\tyes\n\
zmag-01\tused\t2400000000000\nzmag-01\tavailable\t9000000000000\n\
zmag-02\tmagvault:type\tzmag\nzmag-02\tmagvault:role\tbackup\nzmag-02\tmountpoint\t/mnt/zmags/zmag-02\nzmag-02\tmounted\tno\n";
}

#[cfg(test)]
mod tests {
    use super::samples::*;
    use super::*;

    #[test]
    fn a_pool_rebuilds_while_its_scan_line_says_so() {
        let at = |scan: &str| parse_status(&format!("  pool: zmag-01\n state: DEGRADED\n  scan: {scan}\nconfig:\n"));
        assert!(at("resilver in progress since Sat Nov  1 18:14:00 2025").rebuilds());
        assert!(!at("resilvered 1.2T in 05:00:00 with 0 errors on Sat Nov  1 23:14:00 2025").rebuilds());
        assert!(!at("scrub in progress since Sat Nov  1 18:14:00 2025").rebuilds());
    }

    #[test]
    fn only_pools_marked_zmag_are_zmags_with_their_role_and_mount() {
        let p = classify(parse_list(LIST), &parse_props(PROPS));
        assert_eq!(p.others.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["tank"]);
        assert_eq!(p.zmags.len(), 2);
        let z1 = &p.zmags[0];
        assert_eq!(
            (z1.name.as_str(), z1.role, z1.health.as_str(), z1.guid.as_str()),
            ("zmag-01", Some(Role::Primary), "ONLINE", "222")
        );
        assert_eq!(z1.mags_dir(), Some(PathBuf::from("/mnt/zmags/zmag-01/mags")));
        assert_eq!((z1.size, z1.alloc), (11_400_000_000_000, 2_400_000_000_000), "zfs used + available, not raw");
        assert_eq!((p.zmags[1].size, p.zmags[1].alloc), (15942918602752, 3500000000000), "no zfs figures: raw");
        assert_eq!((p.zmags[1].role, p.zmags[1].mountpoint.clone()), (Some(Role::Backup), None), "not mounted");
    }

    #[test]
    fn a_zmag_ejected_between_the_list_and_its_properties_is_gone_not_a_fault() {
        let calls = std::cell::Cell::new(0);
        let gone = "zmag-02";
        let list = || {
            calls.set(calls.get() + 1);
            let mut rows = parse_list(LIST);
            if calls.get() > 1 {
                rows.retain(|r| r.name != gone);
            }
            Ok(rows)
        };
        let props = |rows: &[ListRow]| match rows.iter().find(|r| r.name == gone) {
            Some(r) => Err(crate::error::Error::new(format!("cannot open '{}': dataset does not exist", r.name))),
            None => Ok(parse_props(PROPS)),
        };
        let p = pools_from(list, props).unwrap();
        assert_eq!((p.zmags.len(), p.zmags[0].name.as_str()), (1, "zmag-01"));
        // Every pool still there: the tool's own failure is told.
        let failing = |_: &[ListRow]| Err(crate::error::Error::new("zfs failed".into()));
        assert_eq!(pools_from(|| Ok(parse_list(LIST)), failing).unwrap_err().msg(), "zfs failed");
    }

    #[test]
    fn status_gives_state_layout_scan_errors_and_each_drive() {
        let s = parse_status(STATUS);
        assert_eq!((s.state.as_str(), s.layout.as_str()), ("DEGRADED", "raidz1"));
        assert_eq!(s.may_fail(), Some(0), "one drive is out already");
        assert_eq!(s.errors, "No known data errors");
        assert!(s.scan.starts_with("scrub repaired 0B in 01:02:03 with 0 errors"), "{}", s.scan);
        let names: Vec<&str> = s.drives.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["sde", "sdf", "sdg", "sdh"]);
        let g = &s.drives[2];
        assert_eq!(
            (g.state.as_str(), g.read.as_str(), g.write.as_str(), g.cksum.as_str()),
            ("FAULTED", "12", "4", "0")
        );
        let running = "  pool: zmag-01\n state: ONLINE\n  scan: scrub in progress since Tue Dec  8 10:00:00 2026\n\
\t1.20T / 3.20T scanned at 400M/s, 1.00T / 3.20T issued at 350M/s\n\t0B repaired, 31.25% done, 01:45:00 to go\n\
config:\n\n\tNAME  STATE READ WRITE CKSUM\n\tzmag-01 ONLINE 0 0 0\n\t  raidz1-0 ONLINE 0 0 0\n\t    sdi ONLINE 0 0 0\n\
\t    replacing-1 ONLINE 0 0 0\n\t      sdj ONLINE 0 0 0\n\t      sdm ONLINE 0 0 0\n\nerrors: No known data errors\n";
        let s = parse_status(running);
        assert!(s.scan.ends_with("· 0B repaired, 31.25% done, 01:45:00 to go"), "{}", s.scan);
        assert_eq!(s.drives.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["sdi", "sdj", "sdm"]);
    }

    #[test]
    fn space_a_dry_run_and_a_mount_are_read_whole_or_not_at_all() {
        let s = parse_space("900\t100\t30\n").unwrap();
        assert_eq!((s, s.percent_left()), (Space { used: 900, available: 100, snapshots: 30 }, 10));
        assert_eq!(
            (parse_space("900\t-\t30"), parse_space("900\t100"), Space::default().percent_left()),
            (None, None, 0)
        );
        assert_eq!(parse_reclaim("destroy\ttank/m@a\ndestroy\ttank/m@b\nreclaim\t4096\n"), Some(4096));
        assert_eq!(parse_reclaim("destroy\ttank/m@a\n"), None);
        let zfs = parse_findmnt("tank/m   zfs    /srv/the mags\n").unwrap();
        assert_eq!(zfs, ("tank/m".to_string(), PathBuf::from("/srv/the mags")));
        assert_eq!(parse_findmnt("/dev/sda1 ext4 /\n"), None);
    }

    #[test]
    fn snapshots_newest_first_with_holds() {
        let t = "zmag-02@first\t1759232520\t12000000000\t1\nzmag-02@auto-20251122-0200\t1763776800\t1200000000\t0\nbad line\n";
        let s = parse_snapshots(t);
        assert_eq!(
            s.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
            ["zmag-02@auto-20251122-0200", "zmag-02@first"]
        );
        assert!(s[1].held() && !s[0].held());
        assert_eq!(s[0].used, 1200000000);
    }
}
