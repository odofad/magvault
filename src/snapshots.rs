//! The daily snapshots of mags and proxies, and freeing their space (PLAN.md D36,
//! docs/app-access.md §9), the side without root: what they hold, whether they are taken,
//! and what each choice would free. Taking and destroying them is the root helper's
//! ([`crate::zmag::helper::Op::SnapshotsClear`]); the rules are shared with it
//! (`shared/snapshot_rules.rs`). Magvault never frees anything by itself.

use crate::config::Config;
use crate::shared::snapshot_rules::{is_auto, parse_conf, per_dataset, pool_of, CONF, KEEP};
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
    /// The daily ones, newest first.
    pub daily: Vec<Snapshot>,
    /// Snapshots someone else took: shown as a number, never touched.
    pub others: usize,
}

/// The daily snapshots as they are now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    pub kept: Vec<Kept>,
    /// Why the nightly timer is not set up for these datasets; `None`: it is.
    pub not_set_up: Option<String>,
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
            Ok(dataset) => v.kept.push(Kept { root, dataset, ..Kept::default() }),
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
    Ok(())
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

    /// When the newest daily one was taken: of the dataset that is furthest behind.
    fn newest(&self) -> Option<i64> {
        self.kept.iter().map(|k| k.daily.first().map(|s| s.created)).min().flatten()
    }

    /// What is wrong, each with what to do; the Dashboard, the popup and the CLI show it.
    pub fn problems(&self, now: i64) -> Vec<String> {
        let mut out = Vec::new();
        if self.kept.is_empty() {
            return out;
        }
        match self.newest() {
            _ if self.not_set_up.is_some() => out.extend(self.not_set_up.clone()),
            None => out.push("no daily snapshot is there; the next one is taken tonight".into()),
            Some(t) if now - t > LATE => {
                out.push(format!("the newest is from {}: the nightly timer does not run", ago(now - t)));
            }
            Some(_) => {}
        }
        for (pool, left) in &self.low {
            out.push(format!("{pool} has {left}% left; the snapshots hold {}", human(self.held())));
        }
        out
    }

    /// `12.3 GB held · 7 mags, 7 proxies · newest 5 hours ago`.
    pub fn summary(&self, now: i64) -> String {
        let counts: Vec<String> = self.kept.iter().map(|k| format!("{} of {}", k.daily.len(), k.root)).collect();
        let newest = self.newest().map_or(String::new(), |t| format!(" · newest {}", ago(now - t)));
        format!("{} held · {} daily{newest}", human(self.held()), counts.join(", "))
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
        let old = |s: &&Snapshot| !s.held() && days.is_none_or(|d| now - s.created > d * DAY);
        let names: Vec<String> =
            self.kept.iter().flat_map(|k| k.daily.iter().filter(old)).map(|s| s.name.clone()).collect();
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
    /// Bytes, from a dry run; or why that is not known.
    pub frees: Result<u64, String>,
}

impl Choice {
    /// `8 snapshot(s) · frees 410.0 GB`.
    pub fn says(&self) -> String {
        match &self.frees {
            _ if self.names.is_empty() => "none".into(),
            Ok(b) => format!("{} snapshot(s) · frees {}", self.names.len(), human(*b)),
            Err(why) => format!("{} snapshot(s) · what they free is not known: {why}", self.names.len()),
        }
    }

    pub fn op(&self) -> Op {
        Op::SnapshotsClear { names: self.names.clone(), what: self.what.clone() }
    }
}

/// The action that sets the nightly timer up for this server's folders.
pub fn setup(cfg: &Config) -> Op {
    Op::SnapshotsSetup { mags: full_path(&cfg.paths.mags), proxies: full_path(&cfg.paths.proxies) }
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
        let kept =
            |root, held, others| Kept { root, dataset: format!("tank/{root}"), held, daily: nights(root), others };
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
        assert_eq!(view(now, 5).summary(now), "410.0 GB held · 7 of mags, 7 of proxies daily · newest 5 hours ago");
        assert!(view(now, 72).problems(now)[0].contains("from 3 days ago: the nightly timer does not run"));
        let mut v = view(now, 5);
        v.kept[1].daily.clear();
        assert_eq!(
            v.problems(now),
            ["no daily snapshot is there; the next one is taken tonight"],
            "one dataset is behind"
        );
        v.not_set_up = why_not("dataset: x/y\n", &v.kept);
        assert!(v.not_set_up.as_ref().unwrap().contains("set the daily snapshots up again"));
        assert_eq!(why_not("format: magvault-snapshots/1\ndataset: tank/mags\ndataset: tank/proxies\n", &v.kept), None);
        let half = why_not("format: magvault-snapshots/1\ndataset: tank/mags\n", &v.kept);
        assert!(half.unwrap().contains("taken of tank/proxies"));
        v.low = vec![("tank".into(), 8)];
        assert_eq!(v.problems(now).len(), 2);
        assert!(v.problems(now)[1].contains("tank has 8% left; the snapshots hold 410.0 GB"));
        assert!(v.on_clear().unwrap().contains("up to 7 nights more (they hold 410.0 GB now)"));
        assert_eq!(View::default().on_clear(), None);
        assert!(View { none: Some("not ZFS".into()), ..View::default() }.problems(now).is_empty());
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
        assert_eq!(c.says(), "6 snapshot(s) · frees 5.0 MB");
        assert_eq!(c.op().what(), "Free snapshot space (older than 3 days)");
    }
}
