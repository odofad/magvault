//! The daily snapshots of mags and proxies, and freeing their space (PLAN.md D36,
//! docs/app-access.md §9), the side without root: what they hold, whether they are taken,
//! and what each choice would free. Taking and destroying them is the root helper's
//! ([`crate::zmag::helper::Op::SnapshotsClear`]); the rules are shared with it
//! (`shared/snapshot_rules.rs`). Magvault never frees anything by itself.

use crate::config::Config;
use crate::shared::snapshot_rules::{is_auto, parse_conf, per_dataset, pool_of, CONF, KEEP, NEEDED};
use crate::util::{full_path, human};
use crate::zmag::helper::Op;
use crate::zmag::zfs::{self, Snapshot};

const DAY: i64 = 86_400;
/// Older than this, the newest one says that none are being taken (they are daily).
const LATE: i64 = 2 * DAY;
/// A pool with less than this left, in percent, is low.
const LOW: u64 = 10;

/// One dataset and its snapshots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// `mags` or `proxies`.
    pub root: &'static str,
    pub dataset: String,
    /// What all its snapshots hold together, in bytes.
    pub held: u64,
    /// About what destroying the daily ones that nobody holds would give back, in bytes.
    pub can_go: u64,
    /// The daily ones, newest first.
    pub daily: Vec<Snapshot>,
    /// A damaged mag may still need one of them, so none is freed.
    pub needed: bool,
    /// Snapshots someone else took: shown as a number, never touched.
    pub others: usize,
}

/// The daily snapshots as they are now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    pub kept: Vec<Kept>,
    /// Why the nightly timer is not set up for these datasets; `None`: it is.
    pub not_set_up: Option<String>,
    /// When the nightly timer last ran, by systemd; `None` when that is not known.
    pub last_run: Option<i64>,
    /// The nightly run failed.
    pub failed: bool,
    /// Pools running low: name and percent left.
    pub low: Vec<(String, u64)>,
    /// Why there is nothing to show (not on ZFS, a tool that failed).
    pub none: Option<String>,
}

/// Read them. Nothing here needs root or changes anything.
pub fn read(cfg: &Config) -> View {
    let mut v = View::default();
    for (root, path) in [("mags", &cfg.paths.mags), ("proxies", &cfg.paths.proxies)] {
        match zfs::dataset_at(path) {
            Ok(dataset) => {
                let needed = path.join(NEEDED).exists();
                v.kept.push(Kept { root, dataset, needed, ..Kept::default() });
            }
            Err(e) => return View { none: Some(e.into_msg()), ..View::default() },
        }
    }
    if let Err(e) = fill(&mut v) {
        v.none = Some(format!("the snapshots cannot be read: {}", e.msg()));
        v.kept.clear();
    }
    v
}

fn fill(v: &mut View) -> crate::error::Result<()> {
    for k in &mut v.kept {
        let all = zfs::own_snapshots(&k.dataset)?;
        let total = all.len();
        k.daily = all.into_iter().filter(|s| s.name.split_once('@').is_some_and(|(_, n)| is_auto(n))).collect();
        k.others = total - k.daily.len();
        k.held = zfs::space(&k.dataset)?.snapshots;
        for list in per_dataset(&k.free_names(|_| true)) {
            k.can_go += zfs::would_free(&list)?;
        }
        let pool = pool_of(&k.dataset);
        let left = zfs::space(pool)?.percent_left();
        if left < LOW && !v.low.iter().any(|(p, _)| p == pool) {
            v.low.push((pool.to_string(), left));
        }
    }
    v.not_set_up = match std::fs::read_to_string(CONF) {
        Ok(text) => why_not(&text, &v.kept),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Some("no daily snapshots are taken yet: set them up".into())
        }
        Err(e) => Some(format!("{CONF} cannot be read: {e}")),
    };
    if v.not_set_up.is_none() {
        (v.last_run, v.failed) = nightly();
    }
    Ok(())
}

/// When the nightly timer last ran (systemd keeps a stamp file of a persistent timer), and
/// whether its service failed.
fn nightly() -> (Option<i64>, bool) {
    let stamp = std::fs::metadata("/var/lib/systemd/timers/stamp-magvault-snapshots.timer");
    let since = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH);
    // Without the stamp the snapshots themselves tell.
    let ran = match stamp.and_then(|m| m.modified()).map(since) {
        Ok(Ok(d)) => i64::try_from(d.as_secs()).ok(),
        _ => None,
    };
    let failed = crate::cmd::Cmd::new("systemctl")
        .args(["is-failed", "--quiet", "magvault-snapshots.service"])
        .timeout(crate::cmd::QUICK)
        .run()
        .is_ok();
    (ran, failed)
}

impl Kept {
    /// The daily ones that nobody holds, of those `old` says; none while a damaged mag may
    /// need them.
    fn free_names(&self, old: impl Fn(&Snapshot) -> bool) -> Vec<String> {
        self.daily.iter().filter(|s| !self.needed && !s.held() && old(s)).map(|s| s.name.clone()).collect()
    }

    /// `400.0 GB held · about 390.0 GB can be freed · 7 daily · 1 of others`.
    pub fn says(&self) -> String {
        let others = if self.others == 0 { String::new() } else { format!(" · {} of others", self.others) };
        let free = match self.needed {
            true => "all stay until the damaged mag is mended".to_string(),
            false => format!("about {} can be freed", human(self.can_go)),
        };
        format!("{} held · {free} · {} daily{others}", human(self.held), self.daily.len())
    }
}

/// What is wrong with the list of datasets, for these.
fn why_not(text: &str, kept: &[Kept]) -> Option<String> {
    match parse_conf(text) {
        Err(why) => Some(format!("{CONF}: {why}; set the daily snapshots up again")),
        Ok(l) => {
            let left = kept.iter().find(|k| !l.contains(&k.dataset))?;
            Some(format!("no daily snapshots are taken of {}: set them up again", left.dataset))
        }
    }
}

impl View {
    /// What the snapshots of both hold.
    pub fn held(&self) -> u64 {
        self.kept.iter().map(|k| k.held).sum()
    }

    /// About what freeing all the daily ones would give back.
    pub fn can_go(&self) -> u64 {
        self.kept.iter().map(|k| k.can_go).sum()
    }

    /// When the newest daily one was taken: of the dataset that is furthest behind.
    fn newest(&self) -> Option<i64> {
        self.kept.iter().map(|k| k.daily.first().map(|s| s.created)).min().flatten()
    }

    /// The nightly snapshots are not taken as they should be; setting the timer up again is the
    /// cure.
    pub fn timer_wrong(&self, now: i64) -> bool {
        let last = self.last_run.or(self.newest());
        let late = last.is_none_or(|t| now - t > LATE);
        !self.kept.is_empty() && (self.not_set_up.is_some() || self.failed || late)
    }

    /// What is wrong, each with what to do; the Dashboard, the popup and the CLI show it.
    pub fn problems(&self, now: i64) -> Vec<String> {
        let mut out = Vec::new();
        if self.kept.is_empty() {
            return out;
        }
        // An admin may have freed them all a minute ago: then only the timer itself tells.
        let last = self.last_run.or(self.newest());
        if let Some(why) = &self.not_set_up {
            out.push(why.clone());
        } else if self.failed {
            out.push("the last nightly run failed (magvault-snapshots.service)".into());
        } else if last.is_none_or(|t| now - t > LATE) {
            let when = last.map_or("never".to_string(), |t| ago(now - t));
            out.push(format!("the last nightly run was {when}"));
        }
        for (pool, left) in &self.low {
            let can = human(self.can_go());
            out.push(format!("{pool} has {left}% left; freeing these gives back about {can}"));
        }
        out
    }

    /// In two parts, a row each on the Dashboard: `12.3 GB held · about 11.0 GB can be freed`
    /// and `7 of mags, 7 of proxies · newest 5 hours ago`.
    pub fn summary(&self, now: i64) -> [String; 2] {
        let counts: Vec<String> = self.kept.iter().map(|k| format!("{} of {}", k.daily.len(), k.root)).collect();
        let newest = match self.newest() {
            Some(t) => format!(" · newest {}", ago(now - t)),
            None if self.not_set_up.is_none() && !self.failed => " · the next one tonight".into(),
            None => String::new(),
        };
        let space = format!("{} held · about {} can be freed", human(self.held()), human(self.can_go()));
        [space, format!("{}{newest}", counts.join(", "))]
    }

    /// What to know when mags are cleared from the server: their space does not come back at
    /// once. Nothing when there is no daily snapshot.
    pub fn on_clear(&self) -> Option<String> {
        self.kept.iter().any(|k| !k.daily.is_empty()).then(|| {
            format!(
                "The daily snapshots keep the files of cleared mags for up to {KEEP} nights more (they hold {} now). \
                 Free snapshot space gives it back sooner: f on the Dashboard, or `magvault snapshots`.",
                human(self.held())
            )
        })
    }

    /// The daily snapshots older than `days` (`None`: all), and what they free together. A
    /// held one is not among them.
    pub fn choice(&self, days: Option<i64>, now: i64) -> Choice {
        let old = |s: &Snapshot| days.is_none_or(|d| now - s.created > d * DAY);
        let names: Vec<String> = self.kept.iter().flat_map(|k| k.free_names(old)).collect();
        let what = match days {
            None => "all".to_string(),
            Some(1) => "older than 1 day".to_string(),
            Some(d) => format!("older than {d} days"),
        };
        let frees = per_dataset(&names).iter().map(|list| zfs::would_free(list)).sum::<crate::error::Result<u64>>();
        Choice { what, names, frees: frees.map_err(|e| e.into_msg()) }
    }
}

/// The choices the popup and the CLI offer.
pub const DAYS: [Option<i64>; 3] = [Some(3), Some(1), None];

/// Some daily snapshots to destroy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// `older than 3 days`, `all`.
    pub what: String,
    pub names: Vec<String>,
    /// Bytes, from a dry run; or why that is not known. The pool gets a little less back
    /// (489 MB of 540 MB), so it is said with "about".
    pub frees: Result<u64, String>,
}

impl Choice {
    /// `8 snapshots · frees about 410.0 GB`.
    pub fn says(&self) -> String {
        match &self.frees {
            _ if self.names.is_empty() => "none".into(),
            Ok(b) => format!(
                "{snapshots} · frees about {}",
                human(*b),
                snapshots = crate::util::count(self.names.len(), "snapshot")
            ),
            Err(why) => format!(
                "{snapshots} · what they free is not known: {why}",
                snapshots = crate::util::count(self.names.len(), "snapshot")
            ),
        }
    }

    pub fn op(&self) -> Op {
        Op::SnapshotsClear { names: self.names.clone(), what: self.what.clone() }
    }
}

/// The action that sets the timers up for this server's folders.
pub fn setup(cfg: &Config) -> Op {
    let db = zfs::dataset_at(&cfg.paths.db_dir).is_ok().then(|| full_path(&cfg.paths.db_dir));
    Op::SnapshotsSetup { mags: full_path(&cfg.paths.mags), proxies: full_path(&cfg.paths.proxies), db }
}

/// `5 hours ago`, `3 days ago`.
fn ago(secs: i64) -> String {
    let (n, unit) = match secs.max(0) {
        s if s < 3600 => (s / 60, "minute"),
        s if s < 2 * DAY => (s / 3600, "hour"),
        s => (s / DAY, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
pub(crate) mod samples {
    use super::*;

    /// Seven nights of both, the newest `hours` before `now`.
    pub fn view(now: i64, hours: i64) -> View {
        let nights = |ds: &str| -> Vec<Snapshot> {
            (0..7)
                .map(|d| Snapshot {
                    name: format!("tank/{ds}@magvault-auto-202612{:02}-024000", 23 - d),
                    created: now - hours * 3600 - d * DAY,
                    used: 1000,
                    holds: u64::from(d == 6),
                })
                .collect()
        };
        let kept = |root, held, others| {
            let can_go = held / 10 * 9;
            Kept { root, dataset: format!("tank/{root}"), held, can_go, daily: nights(root), needed: false, others }
        };
        View { kept: vec![kept("mags", 400_000_000_000, 1), kept("proxies", 10_000_000_000, 0)], ..View::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::samples::view;
    use super::*;

    #[test]
    fn what_is_wrong_is_said_with_the_cause() {
        let now = 1_798_000_000;
        assert!(view(now, 5).problems(now).is_empty());
        assert_eq!(
            view(now, 5).summary(now),
            ["410.0 GB held · about 369.0 GB can be freed", "7 of mags, 7 of proxies · newest 5 hours ago"]
        );
        assert_eq!(view(now, 5).kept[0].says(), "400.0 GB held · about 360.0 GB can be freed · 7 daily · 1 of others");
        assert!(view(now, 72).problems(now)[0].contains("run was 3 days ago"));
        // All freed by an admin: no problem while the timer runs, by its stamp.
        let mut v = view(now, 72);
        v.last_run = Some(now - 5 * 3600);
        v.kept[1].daily.clear();
        assert!(v.problems(now).is_empty() && v.summary(now)[1].ends_with("0 of proxies · the next one tonight"));
        v.failed = true;
        assert!(v.problems(now)[0].starts_with("the last nightly run failed"));
        assert!(!v.summary(now)[1].contains("tonight"), "not said as if all were well");
        (v.failed, v.last_run) = (false, None);
        assert!(v.problems(now)[0].contains("run was never"));
        v.not_set_up = why_not("dataset: x/y\n", &v.kept);
        assert!(v.not_set_up.as_ref().unwrap().contains("set the daily snapshots up again"));
        assert_eq!(why_not("format: magvault-snapshots/1\ndataset: tank/mags\ndataset: tank/proxies\n", &v.kept), None);
        let half = why_not("format: magvault-snapshots/1\ndataset: tank/mags\n", &v.kept);
        assert!(half.unwrap().contains("taken of tank/proxies"));
        v.low = vec![("tank".into(), 8)];
        assert_eq!(v.problems(now).len(), 2);
        assert!(v.problems(now)[1].contains("tank has 8% left; freeing these gives back about 369.0 GB"));
        assert!(v.on_clear().unwrap().contains("up to 7 nights more (they hold 410.0 GB now)"));
        assert_eq!(View::default().on_clear(), None);
        assert!(View { none: Some("not ZFS".into()), ..View::default() }.problems(now).is_empty());
    }

    #[test]
    fn while_a_mag_is_damaged_no_snapshot_of_the_mags_is_offered() {
        let now = 1_798_000_000;
        let mut v = view(now, 5);
        v.kept[0].needed = true;
        let all = v.choice(None, now);
        assert!(!all.names.is_empty() && all.names.iter().all(|n| n.starts_with("tank/proxies@")), "{:?}", all.names);
        assert!(v.kept[0].says().contains("all stay until the damaged mag is mended"));
    }

    #[test]
    fn a_choice_takes_old_ones_of_both_and_never_a_held_one() {
        let now = 1_798_000_000;
        let v = view(now, 5);
        let three = v.choice(Some(3), now);
        assert_eq!((three.what.as_str(), three.names.len()), ("older than 3 days", 6), "of 4 nights, one is held");
        assert!(three.names.iter().all(|n| !n.contains("20261217") && !n.contains("20261221")));
        assert_eq!(v.choice(None, now).names.len(), 12);
        assert_eq!(v.choice(Some(30), now).says(), "none");
        let c = Choice { frees: Ok(5_000_000), ..three };
        assert_eq!(c.says(), "6 snapshots · frees about 5.0 MB");
        assert_eq!(c.op().what(), "Free snapshot space (older than 3 days)");
    }
}
