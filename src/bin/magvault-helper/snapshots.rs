//! The helper's verbs for the daily snapshots of mags and proxies (PLAN.md D36,
//! docs/app-access.md §9). Only the datasets of the root-owned list are ever touched, and
//! of their snapshots only those the timer took: never the database's, never one made by
//! hand, never a held one.
//!
//!   snapshots-setup <mags folder> <proxies folder> [<database folder>]
//!       Write that list, take the first snapshots, and install and start the daily timer.
//!       Each folder must be the caller's own and a ZFS dataset of its own, on a pool that
//!       is no zmag, without a database in it. The database's own dataset gets a list and a
//!       timer of its own: every hour, those of 48 hours and 30 days kept (PLAN.md D16).
//!   snapshots-take-db
//!       What the hourly timer runs, for the database's dataset.
//!   snapshots-take
//!       What the timer runs: one snapshot of each dataset, all of a pool at one instant,
//!       then the oldest go until 7 are left. None goes while a damaged mag may need it.
//!   snapshots-clear <dataset@snapshot>…
//!       Destroy these daily snapshots, unless a damaged mag may need them.

use super::readers::own_folder;
use super::snapshot_rules::{
    auto_name, is_auto, parse_conf, per_dataset, pool_of, render_conf, too_many, too_many_hourly, valid_dataset, Found,
    CONF, DB_CONF, NEEDED,
};
use super::zmag::{capture, status_untimed};
use super::zmag_rules::{STEP, TYPE_PROP, TYPE_VALUE};
use super::{die, mounts, only_roots, run, time};
use std::path::Path;

/// A round of snapshots: whose datasets, and the units that take them.
struct Round {
    conf: &'static str,
    /// The unit's name, its service and its timer.
    unit: &'static str,
    service: &'static str,
    timer: &'static str,
    /// Which of a dataset's snapshots go after a new one is taken.
    too_many: fn(&[Found]) -> Vec<String>,
}

const NIGHTLY: Round = Round {
    conf: CONF,
    unit: "magvault-snapshots",
    service: include_str!("../../../share/systemd/magvault-snapshots.service"),
    timer: include_str!("../../../share/systemd/magvault-snapshots.timer"),
    too_many,
};
const HOURLY: Round = Round {
    conf: DB_CONF,
    unit: "magvault-db-snapshots",
    service: include_str!("../../../share/systemd/magvault-db-snapshots.service"),
    timer: include_str!("../../../share/systemd/magvault-db-snapshots.timer"),
    too_many: too_many_hourly,
};
const NIGHT: i64 = 25 * 3600;
const HOUR: i64 = 3600;
/// More than two datasets ever have of daily snapshots.
const MOST: usize = 100;

/// A file of root's, whole or not at all.
pub(super) fn write(path: &str, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    let tmp = format!("{path}.new");
    let done = std::fs::create_dir_all(Path::new(path).parent().unwrap_or(Path::new("/")))
        .and_then(|()| std::fs::write(&tmp, text))
        .and_then(|()| std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644)))
        .and_then(|()| std::fs::rename(&tmp, path));
    if let Err(e) = done {
        die(&format!("cannot write {path}: {e}"));
    }
}

/// The datasets a round is for.
fn listed(conf: &str) -> Vec<String> {
    if !only_roots(conf) {
        die(&format!("these snapshots are not set up: {conf} is missing, or others than root may write it"));
    }
    let text = match std::fs::read_to_string(conf) {
        Ok(text) => text,
        Err(e) => die(&format!("cannot read {conf}: {e}")),
    };
    parse_conf(&text).unwrap_or_else(|e| die(&format!("{conf}: {e}")))
}

const DATABASE: &str = "magvault.sqlite";

/// `own_folder` or `archives_folder` (readers.rs).
type Own = fn(&str) -> (std::fs::File, std::path::PathBuf);

/// The dataset mounted at the folder itself, which holds no database. `own` is the check of
/// whose it is.
pub(super) fn media_of(folder: &str, own: Own) -> String {
    let (_, path) = own(folder);
    if path.join(DATABASE).exists() {
        die(&format!("{folder} holds a database; its snapshots are the restore points and not these"));
    }
    dataset_of(folder, &path)
}

/// The dataset of the database folder.
pub(super) fn database_of(folder: &str, own: Own) -> String {
    let (_, path) = own(folder);
    if !path.join(DATABASE).exists() {
        die(&format!("{folder} holds no database; nothing was changed"));
    }
    dataset_of(folder, &path)
}

fn dataset_of(folder: &str, path: &Path) -> String {
    let at = |(source, mount): (String, String)| (Path::new(&mount) == path).then_some(source);
    let Some(ds) = mounts().into_iter().rev().find_map(at) else {
        die(&format!("{folder} is not a ZFS dataset of its own; nothing was changed"))
    };
    if !valid_dataset(&ds) {
        die(&format!("{ds} on {folder} is no dataset below a pool; nothing was changed"));
    }
    if capture("zfs", &["list", "-H", "-o", "name", &ds]).0 != Some(0) {
        die(&format!("{folder} is not a ZFS dataset of its own; nothing was changed"));
    }
    if capture("zfs", &["get", "-H", "-o", "value", TYPE_PROP, pool_of(&ds)]).1.trim() == TYPE_VALUE {
        die(&format!("{ds} is on a zmag; nothing was changed"));
    }
    ds
}

fn setup(args: &[String]) {
    let [mags, proxies, db @ ..] = args else {
        die("usage: snapshots-setup <mags folder> <proxies folder> [<database folder>]")
    };
    let media = [media_of(mags, own_folder), media_of(proxies, own_folder)];
    match db {
        [] => keep(&media, None),
        [db] => keep(&media, Some(&database_of(db, own_folder))),
        _ => die("usage: snapshots-setup <mags folder> <proxies folder> [<database folder>]"),
    }
}

/// Take snapshots of these datasets from now on: of the media every night, of the database
/// every hour.
pub(super) fn keep(media: &[String], db: Option<&str>) {
    start(&NIGHTLY, media, NIGHT);
    println!("a snapshot of the mags and the proxies is taken every night, and the 7 newest are kept");
    if let Some(db) = db {
        start(&HOURLY, &[db.to_string()], HOUR);
        println!("a snapshot of the database is taken every hour, and those of 48 hours and 30 days are kept");
    }
}

fn start(r: &Round, datasets: &[String], within: i64) {
    write(r.conf, &render_conf(datasets));
    println!("{STEP}{} written: {}", r.conf, datasets.join(", "));
    // Taking one drops the oldest: setting up again and again must not eat the week.
    if datasets.iter().all(|d| fresh(&snapshots(d), time::now_secs(), within)) {
        println!("{STEP}the last snapshots are there: none taken now");
    } else {
        take(r);
        println!("{STEP}the first snapshots are taken");
    }
    for (kind, text) in [("service", r.service), ("timer", r.timer)] {
        write(&format!("/etc/systemd/system/{}.{kind}", r.unit), text);
    }
    run("systemctl", &["daemon-reload"]);
    run("systemctl", &["enable", "--now", "--quiet", &format!("{}.timer", r.unit)]);
}

/// The snapshots of one dataset itself, not of what is below it.
fn snapshots(ds: &str) -> Vec<Found> {
    let (code, out) =
        capture("zfs", &["list", "-H", "-p", "-t", "snapshot", "-d", "1", "-o", "name,creation,userrefs", ds]);
    if code != Some(0) {
        die(&format!("cannot list the snapshots of {ds}"));
    }
    parse(&out)
}

/// A line that cannot be read whole is left out: it is then never destroyed.
fn parse(out: &str) -> Vec<Found> {
    let one = |l: &str| {
        let mut f = l.split('\t');
        let (name, created, holds) = (f.next()?, f.next()?.parse().ok()?, f.next()?.parse::<u64>().ok()?);
        Some(Found { name: name.to_string(), created, held: holds > 0 })
    };
    out.lines().filter_map(one).collect()
}

/// Is there a snapshot of a timer's from the last `within` seconds?
fn fresh(all: &[Found], now: i64, within: i64) -> bool {
    let daily = all.iter().filter(|f| f.name.split_once('@').is_some_and(|(_, n)| is_auto(n)));
    daily.map(|f| f.created).max().is_some_and(|t| now - t < within)
}

/// May a damaged mag still need a snapshot of this dataset? Serve's file in it says so.
fn needed(ds: &str) -> bool {
    let of = |(source, mount): (String, String)| (source == ds).then_some(mount);
    let mount = mounts().into_iter().rev().find_map(of);
    mount.is_some_and(|m| std::fs::symlink_metadata(Path::new(&m).join(NEEDED)).is_ok())
}

fn take(r: &Round) {
    let datasets = listed(r.conf);
    let name = auto_name(&time::utc(time::now_secs()));
    let mut pools: Vec<&str> = datasets.iter().map(|d| pool_of(d)).collect();
    pools.dedup();
    for pool in pools {
        let new: Vec<String> = datasets.iter().filter(|d| pool_of(d) == pool).map(|d| format!("{d}@{name}")).collect();
        let mut args = vec!["snapshot"];
        args.extend(new.iter().map(String::as_str));
        run("zfs", &args);
        println!("{STEP}snapshot taken: {}", new.join(", "));
    }
    let (stay, free): (Vec<String>, Vec<String>) = datasets.into_iter().partition(|d| needed(d));
    for ds in &stay {
        println!("{STEP}a mag is damaged: every snapshot of {ds} stays until it is mended");
    }
    let old: Vec<String> = free.iter().flat_map(|d| (r.too_many)(&snapshots(d))).collect();
    destroy(&old);
}

/// One call per dataset. One that fails does not keep the others from going.
fn destroy(snaps: &[String]) {
    let mut failed = Vec::new();
    for list in per_dataset(snaps) {
        if status_untimed("zfs", &["destroy", &list]) == Some(0) {
            println!("{STEP}destroyed: {list}");
        } else {
            failed.push(list);
        }
    }
    if !failed.is_empty() {
        die(&format!("not destroyed: {}", failed.join("; ")));
    }
}

fn clear(args: &[String]) {
    if args.is_empty() || args.len() > MOST {
        die("usage: snapshots-clear <dataset@snapshot>…");
    }
    let datasets = listed(CONF);
    // Every name is checked before the first one goes.
    for snap in args {
        match snap.split_once('@') {
            Some((ds, name)) if is_auto(name) && datasets.iter().any(|d| d == ds) => {
                if needed(ds) {
                    die(&format!("a mag is damaged and may need a snapshot of {ds}; nothing was destroyed"));
                }
            }
            _ => die(&format!("{snap:?} is not a daily snapshot of the mags or the proxies; nothing was destroyed")),
        }
    }
    let there: Vec<Found> = datasets.iter().flat_map(|d| snapshots(d)).collect();
    let mut go = Vec::new();
    for snap in args {
        match there.iter().find(|f| f.name == *snap) {
            Some(f) if f.held => println!("{STEP}{snap} is held and stays"),
            Some(_) => go.push(snap.clone()),
            None => println!("{STEP}{snap} is gone already"),
        }
    }
    destroy(&go);
    println!("daily snapshots destroyed: {}", go.len());
}

/// Run a snapshots verb. Returns false when it is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    match verb {
        "snapshots-setup" => setup(args),
        "snapshots-take" if args.is_empty() => take(&NIGHTLY),
        "snapshots-take-db" if args.is_empty() => take(&HOURLY),
        "snapshots-clear" => clear(args),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_cannot_be_read_is_no_snapshot_to_destroy() {
        let out = "t/m@a\t100\t0\nt/m@b\tx\t0\nt/m@c\t100\t-\nt/m@d\t100\t2\nnonsense\n";
        let names: Vec<(String, bool)> = parse(out).into_iter().map(|f| (f.name, f.held)).collect();
        assert_eq!(names, [("t/m@a".to_string(), false), ("t/m@d".to_string(), true)]);
    }

    #[test]
    fn setting_up_again_takes_none_when_last_nights_is_there() {
        let at = |n: &str, created| Found { name: format!("t/m@{n}"), created, held: false };
        assert!(fresh(&[at("magvault-auto-20261223-024000", 1_000_000)], 1_000_000 + 24 * 3600, NIGHT));
        assert!(!fresh(&[at("magvault-auto-20261223-024000", 1_000_000)], 1_000_000 + 26 * 3600, NIGHT));
        assert!(!fresh(&[at("golden", 1_000_000)], 1_000_000, NIGHT), "not a daily one");
        assert!(!fresh(&[], 0, NIGHT));
    }

    #[test]
    fn the_units_run_this_helper_and_keep_what_was_missed() {
        for (r, verb) in [(NIGHTLY, "snapshots-take"), (HOURLY, "snapshots-take-db")] {
            assert!(r.service.contains(&format!("ExecStart=/usr/lib/magvault/magvault-helper {verb}\n")));
            assert!(r.timer.contains("Persistent=true") && r.timer.contains("WantedBy=timers.target"));
        }
    }
}
