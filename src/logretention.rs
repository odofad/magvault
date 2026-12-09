//! Log retention (PLAN.md "Logs module": "Retention is configurable. Default is 30 days.
//! Older files are deleted on startup and daily"): serve removes the day files
//! `logs/YYYY-MM-DD.log` older than `log_retention_days` (magvault.conf) when it starts and
//! every 24 h while it runs. Today's file is never removed, nor a file dated later; other
//! files in `logs/` are not touched.

use crate::log::Log;
use crate::time;
use std::path::Path;

/// Days kept when `log_retention_days` is not set.
pub const DEFAULT_DAYS: i64 = 30;

/// `log_retention_days` as days: unset is the default; anything but a whole number of at
/// least 1 is refused (the caller keeps the default and says so).
pub fn days(setting: Option<&str>) -> Result<i64, String> {
    let Some(v) = setting.map(str::trim) else { return Ok(DEFAULT_DAYS) };
    match v.parse::<i64>() {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err(format!("log_retention_days {v:?} is not a whole number of days (1 or more)")),
    }
}

/// The oldest day kept: `today` (days since 1970-01-01) minus `days`.
pub fn oldest_kept(today: i64, days: i64) -> String {
    let (y, m, d) = time::civil_from_days(today - days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// What a cleanup did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Removed {
    pub files: Vec<String>,
    /// Files that could not be removed, with why.
    pub failed: Vec<String>,
}

/// Remove the day files in `dir` dated before [`oldest_kept`]. A file is named by its UTC
/// day, so the comparison is on the name.
pub fn remove_old(dir: &Path, today: i64, days: i64) -> Removed {
    let keep_from = format!("{}.log", oldest_kept(today, days));
    let mut r = Removed::default();
    for (name, _) in crate::logview::files(dir) {
        if name >= keep_from {
            continue;
        }
        match std::fs::remove_file(dir.join(&name)) {
            Ok(()) => r.files.push(name),
            Err(e) => r.failed.push(format!("{name}: {e}")),
        }
    }
    r.files.sort();
    r
}

/// serve: clean up `dir` now, logging what was removed (one INFO line), what could not be
/// (one WARN line) and a `log_retention_days` that cannot be used (WARN; the default is
/// used).
pub fn run(dir: &Path, setting: Option<&str>, log: &Log) {
    let days = match days(setting) {
        Ok(d) => d,
        Err(e) => {
            log.warn("system", &format!("{e}; keeping {DEFAULT_DAYS} days"));
            DEFAULT_DAYS
        }
    };
    let today = time::now_secs().div_euclid(86_400);
    let r = remove_old(dir, today, days);
    if !r.files.is_empty() {
        log.info(
            "system",
            &format!(
                "log retention: removed {} day file(s) older than {days} days; oldest date kept {}",
                r.files.len(),
                oldest_kept(today, days)
            ),
        );
    }
    if !r.failed.is_empty() {
        log.warn("system", &format!("log retention: cannot remove {}", r.failed.join("; ")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_whole_days_and_unset_is_30() {
        assert_eq!(days(None), Ok(30));
        assert_eq!(days(Some("7")), Ok(7));
        assert_eq!(days(Some(" 90 ")), Ok(90));
        for bad in ["0", "-3", "thirty", "1.5", ""] {
            assert!(days(Some(bad)).unwrap_err().contains("not a whole number"), "{bad}");
        }
    }

    #[test]
    fn files_older_than_the_window_go_and_today_and_others_stay() {
        let dir = crate::testkit::scratch("logretention");
        let today = time::days_from_civil(2026, 12, 9);
        assert_eq!(oldest_kept(today, 30), "2026-11-09");
        for name in [
            "2026-10-01.log",
            "2026-11-08.log",
            "2026-11-09.log",
            "2026-12-09.log",
            "2026-12-10.log",
            "notes.log",
            "2026-10-01.txt",
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let r = remove_old(&dir, today, 30);
        assert_eq!(r.files, ["2026-10-01.log", "2026-11-08.log"]);
        assert!(r.failed.is_empty());
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["2026-10-01.txt", "2026-11-09.log", "2026-12-09.log", "2026-12-10.log", "notes.log"]);
        // One day: a file one day old (yesterday's) is not older than that; it stays.
        assert_eq!(remove_old(&dir, today, 1).files, ["2026-11-09.log"]);
        assert_eq!(remove_old(&dir, today, 1), Removed::default(), "nothing more");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cleanup_logs_one_info_line_and_a_bad_setting_one_warn_line() {
        let dir = crate::testkit::scratch("logretention-run");
        let old = "2020-01-01.log";
        std::fs::write(dir.join(old), b"x").unwrap();
        let log = Log::new(&dir);
        run(&dir, Some("not-a-number"), &log);
        assert!(!dir.join(old).exists());
        let text = std::fs::read_to_string(dir.join(format!("{}.log", time::utc_date(time::now_secs())))).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].contains("WARN   system") && lines[0].contains("keeping 30 days"), "{text}");
        assert!(
            lines[1].contains(
                "INFO   system    log retention: removed 1 day file(s) older than 30 days; oldest date kept "
            ),
            "{text}"
        );
        // Nothing to remove: nothing logged; today's file (just written) stays.
        run(&dir, None, &log);
        assert_eq!(
            std::fs::read_to_string(dir.join(format!("{}.log", time::utc_date(time::now_secs())))).unwrap(),
            text
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
