//! Event files for scripts outside Magvault (PLAN.md D29). A step records its event in the
//! database (`event_outbox`), in its own transaction where it has one, so an event exists
//! only for a step that is done. serve writes the pending events into the `events:` folder
//! as files (`magvault-event/1`, docs/formats.md) and deletes the rows. Magvault never reads
//! that folder back and never waits for a script.

use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::log::Log;
use crate::time;
use std::path::Path;

pub const FORMAT: &str = "magvault-event/1";
/// Event files older than this many days are deleted by serve.
pub const KEEP_DAYS: i64 = 30;
/// The most events one pass writes (the rest come 2 s later).
const BATCH: i64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    MagCommitted,
    ProxiesDone,
    MagLogged,
    MagClaimed,
    MagReleased,
    ClaimExpired,
    ClaimCleared,
    ZmagCopyDone,
    MagPulled,
    /// The damaged files of a mag are put back and the whole mag checks out (D66).
    MagMended,
    ExportStarted,
    ExportDone,
    ExportRemoved,
    Problem,
}

impl Event {
    pub fn as_str(self) -> &'static str {
        match self {
            Event::MagCommitted => "mag-committed",
            Event::ProxiesDone => "proxies-done",
            Event::MagLogged => "mag-logged",
            Event::MagClaimed => "mag-claimed",
            Event::MagReleased => "mag-released",
            Event::ClaimExpired => "claim-expired",
            Event::ClaimCleared => "claim-cleared",
            Event::ZmagCopyDone => "zmag-copy-done",
            Event::MagPulled => "mag-pulled",
            Event::MagMended => "mag-mended",
            Event::ExportStarted => "export-started",
            Event::ExportDone => "export-done",
            Event::ExportRemoved => "export-removed",
            Event::Problem => "problem",
        }
    }
}

/// A `problem` event's `kind:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    EncodeFailed,
    /// A proxy that is done does not play.
    ProxyBroken,
    CopyFailed,
    Integrity,
    DriveFailing,
    PathDown,
}

impl Problem {
    pub fn as_str(self) -> &'static str {
        match self {
            Problem::EncodeFailed => "encode-failed",
            Problem::ProxyBroken => "proxy-broken",
            Problem::CopyFailed => "copy-failed",
            Problem::Integrity => "integrity",
            Problem::DriveFailing => "drive-failing",
            Problem::PathDown => "path-down",
        }
    }
}

/// Record an event with its fields. Inside a step's transaction it commits (or not) with
/// the step.
///
/// # Errors
/// A database error.
pub fn record(db: &Db, event: Event, fields: &[(&str, String)]) -> Result<()> {
    let body: String = fields.iter().map(|(k, v)| format!("{k}: {}\n", crate::util::esc(v))).collect();
    db.execute(
        "INSERT INTO event_outbox (at, event, body) VALUES (?1, ?2, ?3)",
        &[time::iso_utc(time::now_secs()).into(), event.as_str().into(), body.into()],
    )?;
    Ok(())
}

/// [`record`] for a step that has already happened: a failure is a WARN, the step stands.
pub fn record_or_warn(db: &Db, log: &Log, event: Event, fields: &[(&str, String)]) {
    if let Err(e) = record(db, event, fields) {
        log.warn("events", &format!("{} event not recorded: {}", event.as_str(), e.msg()));
    }
}

/// A `problem` event: its kind, what happened (one line), and where (`mag`, `zmag`, …).
pub fn problem(db: &Db, log: &Log, kind: Problem, what: &str, place: &[(&str, String)]) {
    let mut f = vec![("kind", kind.as_str().to_string()), ("what", what.to_string())];
    f.extend(place.iter().cloned());
    record_or_warn(db, log, Event::Problem, &f);
}

/// `<YYYYMMDDTHHMMSSZ>-<seq, 8 digits>-<event>.txt`: names sort in time and `seq` order.
pub fn file_name(at: &str, seq: i64, event: &str) -> String {
    let compact: String = at.chars().filter(char::is_ascii_alphanumeric).collect();
    format!("{compact}-{seq:08}-{event}.txt")
}

/// An event file's text: the four fixed lines, then the event's fields.
pub fn file_text(seq: i64, event: &str, at: &str, body: &str) -> String {
    format!("format: {FORMAT}\nseq: {seq}\nevent: {event}\nat: {at}\n{body}")
}

/// An event file read back as `key`, value pairs (in order).
///
/// # Errors
/// Another format, or no `format:` line.
pub fn parse(text: &str) -> Result<Vec<(String, String)>> {
    let pairs = crate::textfile::parse_config(text);
    match pairs.first() {
        Some((k, v)) if k == "format" && v == FORMAT => Ok(pairs),
        _ => crate::bail!("not a {FORMAT} file"),
    }
}

/// An event recorded and not yet written.
struct Pending {
    seq: i64,
    at: String,
    event: String,
    body: String,
}

impl crate::db::FromRow for Pending {
    fn from_row(r: &crate::db::NamedRow) -> Result<Self> {
        Ok(Pending { seq: r.int("seq")?, at: r.text("at")?, event: r.text("event")?, body: r.text("body")? })
    }
}

/// serve's writer of event files (one per serve), and what it last said.
#[derive(Default)]
pub struct Publisher {
    /// The last write error, said once until writing works again.
    failing: Option<String>,
    /// The day (days since 1970) old event files were last deleted.
    pruned: Option<i64>,
    /// The `problem` events handled since [`Publisher::take_problems`] (their `at` and
    /// body), for the health file (D34).
    problems: Vec<(String, String)>,
}

impl Publisher {
    /// Every 2 s: write the pending events as files and delete their rows. No `events:`
    /// root: the rows are deleted unwritten. Returns how many files were written.
    pub fn publish(&mut self, cfg: &Config, db: &Db, log: &Log) -> usize {
        let Some(dir) = &cfg.paths.events else {
            // No events folder: recorded events have nowhere to go; the health file still
            // hears of the problems.
            // A read that fails deletes nothing: the problems would be lost for the health
            // file too.
            let sql = "SELECT seq, at, event, body FROM event_outbox WHERE event = ?1 ORDER BY seq";
            match db.query_as::<Pending>(sql, &[Event::Problem.as_str().into()]) {
                Ok(rows) => self.problems.extend(rows.into_iter().map(|p| (p.at, p.body))),
                Err(e) => return self.said(log, format!("events not read: {}", e.msg())),
            }
            if let Err(e) = db.execute("DELETE FROM event_outbox", &[]) {
                return self.said(log, format!("events not cleared: {}", e.msg()));
            }
            return 0;
        };
        self.prune(dir, log);
        let sql = "SELECT seq, at, event, body FROM event_outbox ORDER BY seq LIMIT ?1";
        let rows = match db.query_as::<Pending>(sql, &[BATCH.into()]) {
            Ok(r) => r,
            Err(e) => return self.said(log, format!("events not read: {}", e.msg())),
        };
        let mut written = 0;
        for Pending { seq, at, event, body } in rows {
            let name = file_name(&at, seq, &event);
            let done = write(&dir.join(&name), &file_text(seq, &event, &at, &body))
                .and_then(|()| db.execute("DELETE FROM event_outbox WHERE seq = ?1", &[seq.into()]).map(drop));
            if let Err(e) = done {
                return self.said(log, format!("event {seq} not written to {}: {}", dir.display(), e.msg()));
            }
            // A trace of every event in the daily log.
            log.info("events", &format!("event {seq} {event} written: {name}"));
            if event == Event::Problem.as_str() {
                self.problems.push((at, body));
            }
            written += 1;
        }
        if written > 0 && self.failing.take().is_some() {
            log.info("events", &format!("event files are written to {} again", dir.display()));
        }
        written
    }

    /// The `problem` events handled since the last call.
    pub fn take_problems(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.problems)
    }

    /// A write problem, logged when it is new (not every 2 s).
    fn said(&mut self, log: &Log, msg: String) -> usize {
        if self.failing.as_deref() != Some(msg.as_str()) {
            log.warn("events", &msg);
            self.failing = Some(msg);
        }
        0
    }

    /// Once a day: delete event files older than [`KEEP_DAYS`].
    fn prune(&mut self, dir: &Path, log: &Log) {
        let today = time::now_secs().div_euclid(86_400);
        if self.pruned == Some(today) {
            return;
        }
        self.pruned = Some(today);
        let n = remove_old(dir, today);
        if n > 0 {
            log.info(
                "events",
                &format!("{files} older than {KEEP_DAYS} days deleted", files = crate::util::count(n, "event file")),
            );
        }
    }
}

/// Write one event file atomically, readable by the events folder's group.
fn write(path: &Path, text: &str) -> Result<()> {
    crate::textfile::atomic_write_mode(path, text.as_bytes(), crate::layout::SHARED_FILE)
}

/// Delete the event files in `dir` from before the [`KEEP_DAYS`] window; other files stay.
fn remove_old(dir: &Path, today: i64) -> usize {
    let keep_from = crate::logretention::oldest_kept(today, KEEP_DAYS).replace('-', "");
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut n = 0;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let day = name.get(..8).unwrap_or("");
        let ours = name.ends_with(".txt") && day.len() == 8 && day.bytes().all(|b| b.is_ascii_digit());
        if ours && day < keep_from.as_str() && std::fs::remove_file(e.path()).is_ok() {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_file_reads_back_with_its_fields_on_one_line_each() {
        let body: String = [("mag", "20261203_x".to_string()), ("project", "Lions\nAt\u{1b}[31mHome".to_string())]
            .iter()
            .map(|(k, v)| format!("{k}: {}\n", crate::util::esc(v)))
            .collect();
        let text = file_text(42, "mag-committed", "2026-12-13T14:35:02Z", &body);
        assert!(text.starts_with("format: magvault-event/1\nseq: 42\nevent: mag-committed\nat: 2026-12-13T14:35:02Z\n"));
        assert_eq!(text.lines().count(), 6, "{text}");
        let back = parse(&text).unwrap();
        assert_eq!(back[1], ("seq".to_string(), "42".to_string()));
        assert_eq!(back[5].1, "Lions\\nAt\\u{1b}[31mHome");
        assert!(parse("format: magvault-event/2\nseq: 1\n").is_err());
        assert!(parse("seq: 1\n").is_err());
        assert_eq!(file_name("2026-12-13T14:35:02Z", 42, "proxies-done"), "20261213T143502Z-00000042-proxies-done.txt");
    }

    #[test]
    fn old_event_files_go_and_others_stay() {
        let dir = crate::testkit::scratch("events-prune");
        std::fs::create_dir_all(&dir).unwrap();
        let today = 20_435; // 2025-12-13
        for n in [
            "20251101T000000Z-00000001-problem.txt",
            "20251113T000000Z-00000002-problem.txt",
            "20251212T000000Z-00000003-problem.txt",
            "notes.txt",
            "20251101.sh",
        ] {
            std::fs::write(dir.join(n), "").unwrap();
        }
        assert_eq!(remove_old(&dir, today), 1);
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(
            left,
            [
                "20251101.sh",
                "20251113T000000Z-00000002-problem.txt",
                "20251212T000000Z-00000003-problem.txt",
                "notes.txt"
            ]
        );
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&dir);
    }
}
