//! The helper's verbs for the daily snapshots of mags and proxies (PLAN.md D36,
//! docs/app-access.md §9). Only the datasets of the root-owned list are ever touched, and
//! of their snapshots only those the timer took: never the database's, never one made by
//! hand, never a held one.
//!
//!   snapshots-setup <mags folder> <proxies folder>
//!       Write that list, take the first snapshots, and install and start the daily timer.
//!       Each folder must be the caller's own and a ZFS dataset of its own, on a pool that
//!       is no zmag, without a database in it.
//!   snapshots-take
//!       What the timer runs: one snapshot of each dataset, all of a pool at one instant,
//!       then the oldest go until 7 are left. None goes while a damaged mag may need it.
//!   snapshots-clear <dataset@snapshot>…
//!       Destroy these daily snapshots, unless a damaged mag may need them.

use super::readers::own_folder;
use super::snapshot_rules::{
    auto_name, is_auto, parse_conf, per_dataset, pool_of, render_conf, too_many, valid_dataset, Found, CONF, NEEDED,
};
use super::zmag::{capture, status_untimed};
use super::zmag_rules::{STEP, TYPE_PROP, TYPE_VALUE};
use super::{die, mounts, only_roots, run, time};
use std::path::Path;

const UNITS: [(&str, &str); 2] = [
    (
        "/etc/systemd/system/magvault-snapshots.service",
        include_str!("../../../share/systemd/magvault-snapshots.service"),
    ),
    ("/etc/systemd/system/magvault-snapshots.timer", include_str!("../../../share/systemd/magvault-snapshots.timer")),
];
const TIMER: &str = "magvault-snapshots.timer";
const NIGHT: i64 = 25 * 3600;
/// More than two datasets ever have of daily snapshots.
const MOST: usize = 100;

/// A file of root's, whole or not at all.
fn write(path: &str, text: &str) {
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

/// The datasets the daily snapshots are for.
fn listed() -> Vec<String> {
    if !only_roots(CONF) {
        die(&format!("the daily snapshots are not set up: {CONF} is missing, or others than root may write it"));
    }
    let text = match std::fs::read_to_string(CONF) {
        Ok(text) => text,
        Err(e) => die(&format!("cannot read {CONF}: {e}")),
    };
    parse_conf(&text).unwrap_or_else(|e| die(&format!("{CONF}: {e}")))
}

/// The dataset mounted at the caller's folder itself.
fn dataset_of(folder: &str) -> String {
    let (_, path) = own_folder(folder);
    if path.join("magvault.sqlite").exists() {
        die(&format!("{folder} holds a database; its snapshots are the restore points and not these"));
    }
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
    let [mags, proxies] = args else { die("usage: snapshots-setup <mags folder> <proxies folder>") };
    let datasets = vec![dataset_of(mags), dataset_of(proxies)];
    write(CONF, &render_conf(&datasets));
    println!("{STEP}{CONF} written: {}", datasets.join(", "));
    // Taking one drops the oldest: setting up again and again must not eat the week.
    if datasets.iter().all(|d| fresh(&snapshots(d), time::now_secs())) {
        println!("last night's snapshots are there: none taken now");
    } else {
        take();
        println!("the first snapshots are taken");
    }
    for (path, text) in UNITS {
        write(path, text);
    }
    run("systemctl", &["daemon-reload"]);
    run("systemctl", &["enable", "--now", "--quiet", TIMER]);
    println!("a snapshot of the mags and the proxies is taken every night, and the 7 newest are kept");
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

/// Is there a daily snapshot from the last [`NIGHT`]?
fn fresh(all: &[Found], now: i64) -> bool {
    let daily = all.iter().filter(|f| f.name.split_once('@').is_some_and(|(_, n)| is_auto(n)));
    daily.map(|f| f.created).max().is_some_and(|t| now - t < NIGHT)
}

/// May a damaged mag still need a snapshot of this dataset? Serve's file in it says so.
fn needed(ds: &str) -> bool {
    let of = |(source, mount): (String, String)| (source == ds).then_some(mount);
    let mount = mounts().into_iter().rev().find_map(of);
    mount.is_some_and(|m| std::fs::symlink_metadata(Path::new(&m).join(NEEDED)).is_ok())
}

fn take() {
    let datasets = listed();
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
    let old: Vec<String> = free.iter().flat_map(|d| too_many(&snapshots(d))).collect();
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
    let datasets = listed();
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
    println!("{} daily snapshot(s) destroyed", go.len());
}

/// Run a snapshots verb. Returns false when it is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    match verb {
        "snapshots-setup" => setup(args),
        "snapshots-take" if args.is_empty() => take(),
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
        assert!(fresh(&[at("magvault-auto-20261223-024000", 1_000_000)], 1_000_000 + 24 * 3600));
        assert!(!fresh(&[at("magvault-auto-20261223-024000", 1_000_000)], 1_000_000 + 26 * 3600));
        assert!(!fresh(&[at("golden", 1_000_000)], 1_000_000), "not a daily one");
        assert!(!fresh(&[], 0));
    }

    #[test]
    fn the_units_run_this_helper_and_keep_what_was_missed() {
        assert!(UNITS[0].1.contains("ExecStart=/usr/lib/magvault/magvault-helper snapshots-take\n"));
        assert!(UNITS[1].1.contains("Persistent=true") && UNITS[1].1.contains("WantedBy=timers.target"));
    }
}
