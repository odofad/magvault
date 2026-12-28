//! The rules of the daily snapshots of mags and proxies (PLAN.md D36, docs/app-access.md
//! §9): their names, the root-owned list of the datasets they are for, and which are too
//! many. The helper includes this file, so both sides agree; the helper decides.

/// The start of every snapshot Magvault's timers take. Nothing else is ever destroyed.
pub const AUTO: &str = "magvault-auto-";
/// How many daily snapshots of a dataset are kept.
pub const KEEP: usize = 7;
/// The datasets the daily snapshots are for: written by the helper, readable by all.
pub const CONF: &str = "/etc/magvault/snapshots.conf";
/// The database's dataset, for the hourly snapshots (PLAN.md D16): the same format.
pub const DB_CONF: &str = "/etc/magvault/db-snapshots.conf";
/// How many hourly snapshots of the database are kept, and of how many days the newest one.
pub const KEEP_HOURS: usize = 48;
pub const KEEP_DAYS: usize = 30;
const FORMAT: &str = "format: magvault-snapshots/1";
/// While this file lies in a dataset, a damaged mag there may still need one of its
/// snapshots (PLAN.md D66), so none is destroyed. serve writes it and takes it away.
pub const NEEDED: &str = ".snapshots-needed";

/// `magvault-auto-20261223-024000`, in UTC.
pub fn auto_name(t: &super::time::Utc) -> String {
    format!("{AUTO}{:04}{:02}{:02}-{:02}{:02}{:02}", t.y, t.mo, t.d, t.h, t.mi, t.s)
}

/// Exactly a name [`auto_name`] makes: a longer or shorter one is someone else's.
pub fn is_auto(name: &str) -> bool {
    let Some((day, time)) = name.strip_prefix(AUTO).and_then(|r| r.split_once('-')) else { return false };
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|c| c.is_ascii_digit());
    digits(day, 8) && digits(time, 6)
}

/// A dataset below a pool: `<pool>/<name>[/<name>…]`, plain characters only.
pub fn valid_dataset(ds: &str) -> bool {
    let plain = |s: &str| {
        s.bytes().next().is_some_and(|c| c.is_ascii_alphanumeric())
            && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.:".contains(&c))
    };
    ds.contains('/') && ds.len() < 200 && ds.split('/').all(plain)
}

/// The pool a dataset or a snapshot is on.
pub fn pool_of(name: &str) -> &str {
    name.split(['/', '@']).next().unwrap_or(name)
}

pub fn render_conf(datasets: &[String]) -> String {
    let mut t = format!("{FORMAT}\n# The datasets of the daily snapshots ({AUTO}…). Written by magvault-helper.\n");
    for d in datasets {
        t.push_str(&format!("dataset: {d}\n"));
    }
    t
}

/// The datasets of [`CONF`]; `Err` says what is wrong with it.
pub fn parse_conf(text: &str) -> Result<Vec<String>, String> {
    if text.lines().next() != Some(FORMAT) {
        return Err(format!("the first line is not `{FORMAT}`"));
    }
    let mut out = Vec::new();
    for l in text.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        match l.strip_prefix("dataset:").map(str::trim) {
            Some(d) if valid_dataset(d) => out.push(d.to_string()),
            _ => return Err(format!("{l:?} is not a `dataset: <pool>/<name>` line")),
        }
    }
    if out.is_empty() {
        return Err("it names no dataset".into());
    }
    Ok(out)
}

/// A snapshot as far as the rules go: its whole name, when it was made, and its holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub created: i64,
    pub held: bool,
}

/// The daily snapshots of one dataset beyond the [`KEEP`] newest, oldest first. A held one
/// stays (someone's `zfs hold`), and so does every snapshot that is not a daily one.
pub fn too_many(all: &[Found]) -> Vec<String> {
    let mut autos: Vec<&Found> =
        all.iter().filter(|s| s.name.split_once('@').is_some_and(|(_, n)| is_auto(n))).collect();
    autos.sort_by(|a, b| a.created.cmp(&b.created).then(a.name.cmp(&b.name)));
    let old = autos.len().saturating_sub(KEEP);
    autos[..old].iter().filter(|s| !s.held).map(|s| s.name.clone()).collect()
}

/// The hourly snapshots of the database that go: beyond the [`KEEP_HOURS`] newest, all but the
/// newest of each of the [`KEEP_DAYS`] newest days. Held ones and other people's stay.
pub fn too_many_hourly(all: &[Found]) -> Vec<String> {
    let mut autos: Vec<&Found> =
        all.iter().filter(|s| s.name.split_once('@').is_some_and(|(_, n)| is_auto(n))).collect();
    autos.sort_by(|a, b| b.created.cmp(&a.created).then(b.name.cmp(&a.name)));
    let mut days: Vec<i64> = Vec::new();
    let mut go = Vec::new();
    for (i, s) in autos.into_iter().enumerate() {
        let day = s.created.div_euclid(86_400);
        let newest_of_its_day = !days.contains(&day);
        if newest_of_its_day {
            days.push(day);
        }
        let stays = i < KEEP_HOURS || (newest_of_its_day && days.len() <= KEEP_DAYS) || s.held;
        if !stays {
            go.push(s.name.clone());
        }
    }
    go
}

/// `dataset@name` lists as `zfs destroy` takes them, one per dataset: `ds@a,b,c`.
pub fn per_dataset(snaps: &[String]) -> Vec<String> {
    let mut out: Vec<(String, Vec<&str>)> = Vec::new();
    for (ds, name) in snaps.iter().filter_map(|s| s.split_once('@')) {
        match out.iter_mut().find(|(d, _)| d == ds) {
            Some((_, names)) => names.push(name),
            None => out.push((ds.to_string(), vec![name])),
        }
    }
    out.into_iter().map(|(ds, names)| format!("{ds}@{}", names.join(","))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_timers_own_names_are_daily_snapshots() {
        let name = auto_name(&super::super::time::utc(1_798_000_000));
        assert!(is_auto(&name), "{name}");
        for other in [
            "golden",
            "magvault-auto-",
            "magvault-auto-20261223",
            "magvault-auto-20261223-0240",
            "magvault-auto-20261223-024000-keep",
            "magvault-auto-20261223-02400x",
            "magstudio-auto-20261223-024000",
            "Magvault-auto-20261223-024000",
            "magvault-auto-20261223-024000,golden",
            "magvault-auto-20261223-024000%",
        ] {
            assert!(!is_auto(other), "{other}");
        }
    }

    #[test]
    fn the_list_of_datasets_is_read_back_and_anything_odd_is_refused() {
        let ds = vec!["tank/magvault/mags".to_string(), "tank/magvault/proxies".to_string()];
        assert_eq!(parse_conf(&render_conf(&ds)).unwrap(), ds);
        assert!(parse_conf("dataset: tank/x\n").unwrap_err().contains("first line"));
        assert!(parse_conf(&render_conf(&[])).unwrap_err().contains("no dataset"));
        for bad in ["tank", "-r/x", "tank/x@y", "tank/../x", "tank//x", "tank/x y", "tank/x,y", ""] {
            assert!(parse_conf(&render_conf(&[bad.to_string()])).is_err(), "{bad}");
        }
        assert_eq!((pool_of("tank/a/b"), pool_of("tank@x")), ("tank", "tank"));
    }

    #[test]
    fn the_seven_newest_stay_and_so_do_held_ones_and_other_peoples() {
        let snap = |n: &str, created, held| Found { name: format!("t/m@{n}"), created, held };
        let mut all: Vec<Found> =
            (1..=10).map(|d| snap(&format!("magvault-auto-202612{d:02}-024000"), d, d == 2)).collect();
        all.push(snap("golden", 0, false));
        all.reverse();
        assert_eq!(too_many(&all), ["t/m@magvault-auto-20261201-024000", "t/m@magvault-auto-20261203-024000"]);
        assert!(too_many(&all[..7]).is_empty());
    }

    #[test]
    fn of_the_hourly_ones_two_days_stay_whole_and_thirty_days_with_one_each() {
        // 40 days of hourly snapshots, the newest at 23:00 of the last day.
        let snap = |h: i64| Found {
            name: format!("t/db@{}", auto_name(&super::super::time::utc(h * 3600))),
            created: h * 3600,
            held: h == 5,
        };
        let all: Vec<Found> =
            (0..40 * 24).map(snap).chain([Found { name: "t/db@golden".into(), created: 0, held: false }]).collect();
        let go = too_many_hourly(&all);
        let stay: Vec<i64> = all.iter().filter(|s| !go.contains(&s.name)).map(|s| s.created / 3600).collect();
        assert_eq!(
            stay.len(),
            48 + 28 + 1 + 1,
            "48 hours, the 28 days before them, the held one, the one made by hand"
        );
        assert!(stay.contains(&(10 * 24 + 23)) && !stay.contains(&(9 * 24 + 23)), "30 days, the newest of each");
        assert!(too_many_hourly(&all[..48]).is_empty());
    }

    #[test]
    fn a_destroy_is_one_call_per_dataset() {
        let s: Vec<String> = ["t/m@a", "t/p@a", "t/m@b"].map(String::from).into();
        assert_eq!(per_dataset(&s), ["t/m@a,b", "t/p@a"]);
    }
}
