//! What the Logs viewer reads (PLAN.md "Logs module"): the daily files
//! `logs/YYYY-MM-DD.log`, never the database. One entry per line
//! (`2026-11-22T21:15:03Z  INFO   ingest    message`); the lines after it that start with
//! two spaces are its context. Entries come newest first: the newest file first, and in a
//! file the last line first. Read-only.

use crate::log::Level;
use std::path::{Path, PathBuf};

/// The most entries read (the newest); older ones are left out and counted.
pub const MAX_ENTRIES: usize = 20_000;

/// A log entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its day file's name (`2026-11-22.log`).
    pub file: String,
    pub time: String,
    pub level: Level,
    pub module: String,
    pub message: String,
    /// The lines that follow it (without their two leading spaces).
    pub context: Vec<String>,
}

impl Entry {
    /// `21:15:03` from `2026-11-22T21:15:03Z`.
    pub fn clock(&self) -> &str {
        self.time.get(11..19).unwrap_or(&self.time)
    }
}

/// What a read found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Read {
    pub entries: Vec<Entry>,
    /// Entries left out past [`MAX_ENTRIES`].
    pub left_out: usize,
    /// Lines that are neither an entry nor context.
    pub odd_lines: usize,
}

/// The day files in `dir`, newest first, with their sizes (a change in either means the
/// files changed).
pub fn files(dir: &Path) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().into_string().ok()?;
                    let day = name.strip_suffix(".log")?;
                    is_day(day).then(|| (name.clone(), e.metadata().map(|m| m.len()).unwrap_or(0)))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

/// `YYYY-MM-DD`.
fn is_day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Every entry of the day files in `dir`, newest first.
///
/// # Errors
/// `dir` cannot be read (a missing folder is an empty log).
pub fn read(dir: &Path) -> std::io::Result<Read> {
    if !dir.exists() {
        return Ok(Read::default());
    }
    std::fs::read_dir(dir)?;
    let mut r = Read::default();
    for (name, _) in files(dir) {
        let text =
            std::fs::read(path_of(dir, &name)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let (mut day, odd) = parse(&name, &text);
        r.odd_lines += odd;
        day.reverse();
        let room = MAX_ENTRIES - r.entries.len();
        if day.len() > room {
            r.left_out += day.len() - room;
            day.truncate(room);
        }
        r.entries.extend(day);
    }
    Ok(r)
}

fn path_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

/// A day file's entries in file order, and how many lines were neither entry nor context.
pub fn parse(file: &str, text: &str) -> (Vec<Entry>, usize) {
    let mut out: Vec<Entry> = Vec::new();
    let mut odd = 0;
    for line in text.lines() {
        if let Some(ctx) = line.strip_prefix("  ") {
            match out.last_mut() {
                Some(e) => e.context.push(ctx.to_string()),
                None => odd += 1,
            }
            continue;
        }
        match entry(file, line) {
            Some(e) => out.push(e),
            None if line.trim().is_empty() => {}
            None => odd += 1,
        }
    }
    (out, odd)
}

/// `time  LEVEL  module  message`.
fn entry(file: &str, line: &str) -> Option<Entry> {
    let (time, rest) = line.split_once(' ')?;
    if !time.ends_with('Z') {
        return None;
    }
    let rest = rest.trim_start();
    let (level, rest) = rest.split_once(' ')?;
    let level = Level::parse(level)?;
    let rest = rest.trim_start();
    let (module, message) = rest.split_once(' ').unwrap_or((rest, ""));
    Some(Entry {
        file: file.into(),
        time: time.into(),
        level,
        module: module.into(),
        message: message.trim_start().into(),
        context: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY1: &str = "2026-11-21T22:31:30Z  INFO   ingest    Mag 20250520_b71e04 ingested (61 GB)\n\
                        2026-11-21T23:58:10Z  INFO   system    magvault stopped\n";
    const DAY2: &str = "2026-11-22T21:00:00Z  INFO   system    magvault started\n\
                        2026-11-22T21:15:05Z  ERROR  zmag      zmag-02 degraded: sdg faulted\n  \
                          pool: zmag-02\n  \
                          state: DEGRADED\n\
                        not a log line\n\
                        2026-11-22T21:16:40Z  DEBUG  gate      gate status\n";

    #[test]
    fn entries_come_newest_first_with_their_context() {
        let (day, odd) = parse("2026-11-22.log", DAY2);
        assert_eq!((day.len(), odd), (3, 1));
        assert_eq!(
            (day[1].level, day[1].module.as_str(), day[1].message.as_str()),
            (Level::Error, "zmag", "zmag-02 degraded: sdg faulted")
        );
        assert_eq!(day[1].context, ["pool: zmag-02", "state: DEGRADED"]);
        assert_eq!(day[1].clock(), "21:15:05");

        let dir = crate::testkit::scratch("logview-read");
        std::fs::write(dir.join("2026-11-21.log"), DAY1).unwrap();
        std::fs::write(dir.join("2026-11-22.log"), DAY2).unwrap();
        std::fs::write(dir.join("notes.log"), "x").unwrap();
        std::fs::write(dir.join("2026-11-23.txt"), "x").unwrap();
        let r = read(&dir).unwrap();
        let got: Vec<(&str, &str)> = r.entries.iter().map(|e| (e.file.as_str(), e.clock())).collect();
        assert_eq!(
            got,
            [
                ("2026-11-22.log", "21:16:40"),
                ("2026-11-22.log", "21:15:05"),
                ("2026-11-22.log", "21:00:00"),
                ("2026-11-21.log", "23:58:10"),
                ("2026-11-21.log", "22:31:30"),
            ]
        );
        assert_eq!((r.left_out, r.odd_lines), (0, 1));
        assert_eq!(files(&dir).iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["2026-11-22.log", "2026-11-21.log"]);
        assert_eq!(read(&dir.join("none")).unwrap(), Read::default(), "no logs yet");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_writers_lines_read_back() {
        let dir = crate::testkit::scratch("logview-writer");
        let log = crate::log::Log::new(&dir);
        log.write(Level::Warn, "encoder", "Proxy failed for A001_C005.mov: timeout", &["ffmpeg said: x".into()]);
        log.info("settings", "path.conf saved");
        let r = read(&dir).unwrap();
        assert_eq!(r.entries.len(), 2);
        assert_eq!((r.entries[0].module.as_str(), r.entries[0].level), ("settings", Level::Info));
        assert_eq!(r.entries[1].message, "Proxy failed for A001_C005.mov: timeout");
        assert_eq!(r.entries[1].context, ["ffmpeg said: x"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
