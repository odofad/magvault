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

/// serve: clean up `dir` now, keeping `setting` days (`log_retention_days`, checked when the
/// config was loaded; unset: [`DEFAULT_DAYS`]), logging what was removed (one INFO line) and
/// what could not be (one WARN line).
pub fn run(dir: &Path, setting: Option<u64>, log: &Log) {
    // A century at most, so the date arithmetic stays in range.
    let days = setting.map_or(DEFAULT_DAYS, |d| i64::try_from(d.min(36_500)).unwrap_or(DEFAULT_DAYS));
    let today = time::now_secs().div_euclid(86_400);
    let r = remove_old(dir, today, days);
    if !r.files.is_empty() {
        log.info(
            "system",
            &format!(
                "log retention: removed {files} older than {days} days; oldest date kept {}",
                oldest_kept(today, days),
                files = crate::util::count(r.files.len(), "day file")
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
    fn a_cleanup_logs_one_info_line_and_nothing_when_nothing_goes() {
        let dir = crate::testkit::scratch("logretention-run");
        let old = "2020-01-01.log";
        std::fs::write(dir.join(old), b"x").unwrap();
        let log = Log::new(&dir);
        run(&dir, None, &log);
        assert!(!dir.join(old).exists());
        let text = std::fs::read_to_string(dir.join(format!("{}.log", time::utc_date(time::now_secs())))).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 1, "{text}");
        assert!(
            lines[0]
                .contains("INFO   system    log retention: removed 1 day file older than 30 days; oldest date kept "),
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
