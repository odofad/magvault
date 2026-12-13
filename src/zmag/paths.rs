//! The paths of a zmag's multipath drives (PLAN.md "Zmag creation rules": a dual-ported
//! disk is one drive): which are up, for pool health, and a watch in serve that logs a WARN
//! when a zmag drive loses a path and an INFO when it is back.
//!
//! A path's state is its SCSI device's (`/sys/class/block/<sdX>/device/state`: `offline`,
//! `blocked`, `transport-offline` … are down; `running` is up). Readable without root. A
//! path whose device is gone is no longer a slave of the map, so a multipath drive with one
//! path left counts as one path down too.

use crate::log::Log;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where the kernel lists block devices.
pub const SYS_BLOCK: &str = "/sys/class/block";

/// The SCSI device states (the kernel's words in `device/state`) of a path that carries
/// no I/O. Any other (`running`, or nothing to read) is up.
const DOWN: &[&str] = &["offline", "transport-offline", "blocked", "created-blocked", "cancel", "deleted", "quiesce"];

/// One path of a multipath drive and its SCSI state (empty when it has none to read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathState {
    pub name: String,
    pub state: String,
}

impl PathState {
    /// Up unless its device says otherwise.
    pub fn up(&self) -> bool {
        !DOWN.contains(&self.state.as_str())
    }
}

/// The paths of `drive` (`dm-2` → `sdg`, `sdh`) with their states, under `sys`
/// ([`SYS_BLOCK`]; a scratch folder in tests). Empty for a drive that is not a map.
pub fn states(sys: &Path, drive: &str) -> Vec<PathState> {
    super::drives::paths_in(sys, drive)
        .into_iter()
        .map(|name| {
            let state = std::fs::read_to_string(sys.join(&name).join("device/state")).unwrap_or_default();
            PathState { state: state.trim().to_string(), name }
        })
        .collect()
}

/// How many of a multipath drive's paths are up, and how many it should have: two, or
/// more when more are listed.
pub fn counts(paths: &[PathState]) -> (usize, usize) {
    (paths.iter().filter(|p| p.up()).count(), paths.len().max(2))
}

/// Whether every path is up.
pub fn whole(paths: &[PathState]) -> bool {
    let (up, all) = counts(paths);
    up == all
}

/// What pool health shows beside a multipath drive: `multipath (sdg sdh)`, or with a path
/// down `multipath (sdg offline, sdh) · 1 of 2 paths up`.
pub fn note(paths: &[PathState]) -> String {
    let names: Vec<String> =
        paths.iter().map(|p| if p.up() { p.name.clone() } else { format!("{} {}", p.name, p.state) }).collect();
    if whole(paths) {
        return format!("multipath ({})", names.join(" "));
    }
    let (up, all) = counts(paths);
    format!("multipath ({}) · {up} of {all} paths up", names.join(", "))
}

/// The last path count seen per zmag drive, so a change is logged once.
#[derive(Debug, Default)]
pub struct Watch {
    seen: BTreeMap<(String, String), usize>,
}

impl Watch {
    /// The log line for `drive` of `pool` when its paths up changed since the last look:
    /// fewer is a WARN, back to all an INFO. The first look says something only when a path
    /// is already down.
    pub fn check(&mut self, pool: &str, drive: &str, paths: &[PathState]) -> Option<(Level, String)> {
        let (up, all) = counts(paths);
        let before = self.seen.insert((pool.into(), drive.into()), up).unwrap_or(all);
        let down: Vec<&str> = paths.iter().filter(|p| !p.up()).map(|p| p.name.as_str()).collect();
        let which = if down.is_empty() { String::new() } else { format!(" ({} down)", down.join(", ")) };
        match up.cmp(&before) {
            std::cmp::Ordering::Less => {
                Some((Level::Warn, format!("{pool} drive {drive} lost a path: {up} of {all} paths up{which}")))
            }
            std::cmp::Ordering::Greater if up == all => {
                Some((Level::Info, format!("{pool} drive {drive} has all {all} paths up again")))
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Warn,
    Info,
}

/// Look at every imported zmag's multipath drives once and log what changed; a lost path
/// is also a `problem` event for outside scripts (PLAN.md D29).
fn look(watch: &mut Watch, log: &Log, db: Option<&crate::db::Db>) {
    let Ok(pools) = super::zfs::pools() else { return };
    for p in &pools.zmags {
        let Ok(status) = super::zfs::status(&p.name) else { continue };
        for d in status.drives.iter().filter(|d| d.name.starts_with("dm-")) {
            match watch.check(&p.name, &d.name, &states(Path::new(SYS_BLOCK), &d.name)) {
                Some((Level::Warn, line)) => {
                    log.warn("zmag", &line);
                    if let Some(db) = db {
                        let place = [("zmag", p.name.clone()), ("drive", d.name.clone())];
                        crate::events::problem(db, log, crate::events::Problem::PathDown, &line, &place);
                    }
                }
                Some((Level::Info, line)) => log.info("zmag", &line),
                None => {}
            }
        }
    }
}

/// serve's path watch: every 5 s, on its own thread, so a long copy does not hide a path
/// that drops and comes back while it runs.
/// `db` (its own connection) records the events; without it the watch only logs.
pub fn watch(log: &Log, db: Option<crate::db::Db>, stop: &AtomicBool) {
    let mut w = Watch::default();
    while !stop.load(Ordering::SeqCst) {
        look(&mut w, log, db.as_ref());
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, state: &str) -> PathState {
        PathState { name: name.into(), state: state.into() }
    }

    #[test]
    fn a_paths_state_comes_from_its_scsi_device() {
        let sys = crate::testkit::scratch("zmag-path-states");
        for (path, state) in [("sdg", "offline\n"), ("sdh", "running\n")] {
            std::fs::create_dir_all(sys.join("dm-2/slaves").join(path)).unwrap();
            std::fs::create_dir_all(sys.join(path).join("device")).unwrap();
            std::fs::write(sys.join(path).join("device/state"), state).unwrap();
        }
        let s = states(&sys, "dm-2");
        assert_eq!(s, [p("sdg", "offline"), p("sdh", "running")]);
        assert_eq!(note(&s), "multipath (sdg offline, sdh) · 1 of 2 paths up");
        assert!(states(&sys, "sdk").is_empty());
        // ignore: the scratch folder is removed with the rest at the end of the run anyway
        let _ = std::fs::remove_dir_all(&sys);
    }

    #[test]
    fn pool_health_says_when_a_path_is_down_or_gone() {
        assert_eq!(note(&[p("sdg", "running"), p("sdh", "running")]), "multipath (sdg sdh)");
        assert_eq!(note(&[p("sdg", ""), p("sdh", "running")]), "multipath (sdg sdh)", "no state to read: up");
        assert_eq!(note(&[p("sdh", "running")]), "multipath (sdh) · 1 of 2 paths up", "a path that is gone");
        assert_eq!(
            note(&[p("sdg", "blocked"), p("sdh", "transport-offline")]).split(" · ").nth(1),
            Some("0 of 2 paths up")
        );
        assert!(!whole(&[p("sdh", "running")]) && whole(&[p("a", ""), p("b", ""), p("c", "")]));
    }

    #[test]
    fn the_watch_logs_a_lost_path_once_and_its_return() {
        let mut w = Watch::default();
        let both = [p("sdg", "running"), p("sdh", "running")];
        let one = [p("sdg", "offline"), p("sdh", "running")];
        assert_eq!(w.check("zmag-09", "dm-2", &both), None, "first look, all up");
        assert_eq!(
            w.check("zmag-09", "dm-2", &one),
            Some((Level::Warn, "zmag-09 drive dm-2 lost a path: 1 of 2 paths up (sdg down)".into()))
        );
        assert_eq!(w.check("zmag-09", "dm-2", &one), None, "said once");
        assert_eq!(
            w.check("zmag-09", "dm-2", &both),
            Some((Level::Info, "zmag-09 drive dm-2 has all 2 paths up again".into()))
        );
        // Down at the first look (serve started with a path down): said at once.
        let mut w = Watch::default();
        assert_eq!(w.check("zmag-09", "dm-2", &[p("sdh", "running")]).map(|x| x.0), Some(Level::Warn));
    }
}
