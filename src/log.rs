//! Daily log files `logs/YYYY-MM-DD.log` (UTC day), one entry per line:
//! `2026-11-22T21:15:03Z  INFO   ingest    message` (PLAN.md "Logs module").
//! Context lines start with two spaces and are written in the same write(2) as their entry.
//! Every control character in a message or context line is escaped (`\u{1b}`, `\n`), so a
//! card file name cannot inject lines or terminal sequences (PLAN.md Threat model).

use crate::time;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }
    pub fn parse(s: &str) -> Option<Level> {
        Some(match s {
            "DEBUG" => Level::Debug,
            "INFO" => Level::Info,
            "WARN" => Level::Warn,
            "ERROR" => Level::Error,
            _ => return None,
        })
    }
}

// ---- process-wide settings (PLAN.md "Debug logging") ---------------------------------------
//
// `configure` is called once the config is loaded: the log folder for code that has no
// `Log` at hand (rsync, hash verify, helper calls), whether DEBUG lines are written
// (`debug: yes` in magvault.conf, or --verbose / --debug), and on a client the forwarder
// that queues lines for the server log (client issues).

static DEBUG: AtomicBool = AtomicBool::new(false);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
type Forward = std::sync::Arc<dyn Fn(Level, &str, &str) + Send + Sync>;
static FORWARD: Mutex<Option<Forward>> = Mutex::new(None);

pub fn configure(dir: &Path, debug: bool) {
    *crate::util::lock(&DIR) = Some(dir.to_path_buf());
    DEBUG.store(debug, Ordering::SeqCst);
}

pub fn set_forward(f: Option<Forward>) {
    *crate::util::lock(&FORWARD) = f;
}

pub fn debug_enabled() -> bool {
    DEBUG.load(Ordering::SeqCst)
}

/// A DEBUG line in the configured log folder (no-op when debug is off or no folder is set).
pub fn dbg(module: &str, msg: &str) {
    if !debug_enabled() {
        return;
    }
    let dir = crate::util::lock(&DIR).clone();
    if let Some(d) = dir {
        Log::new(&d).write(Level::Debug, module, msg, &[]);
    }
}

pub struct Log {
    dir: PathBuf,
}

impl Log {
    pub fn new(dir: &Path) -> Log {
        Log { dir: dir.to_path_buf() }
    }

    pub fn write(&self, level: Level, module: &str, message: &str, context: &[String]) {
        if let Err(e) = self.try_write(level, module, message, context) {
            let path = self.dir.join(format!("{}.log", time::utc_date(time::now_secs())));
            eprintln!("warning: cannot write log {}: {e}", path.display());
        }
    }

    /// Write an entry and say whether it was written, printing nothing (a screen that owns
    /// the terminal; an account that may not write the log, such as the producer's).
    ///
    /// # Errors
    /// The log file cannot be opened or written.
    pub fn try_write(&self, level: Level, module: &str, message: &str, context: &[String]) -> std::io::Result<()> {
        let now = time::now_secs();
        let one_line = |s: &str| crate::util::esc(s);
        let mut entry =
            format!("{}  {:<5}  {:<8}  {}\n", time::iso_utc(now), level.as_str(), module, one_line(message));
        for c in context {
            entry.push_str("  ");
            entry.push_str(&one_line(c));
            entry.push('\n');
        }
        let path = self.dir.join(format!("{}.log", time::utc_date(now)));
        let res = std::fs::create_dir_all(&self.dir)
            .and_then(|_| OpenOptions::new().create(true).append(true).open(&path))
            .and_then(|mut f| f.write_all(entry.as_bytes()));
        // Client: DEBUG lines are also queued for the server log (operational problems are
        // queued explicitly, see client::issue).
        let fwd = crate::util::lock(&FORWARD).clone();
        if let (Some(f), Level::Debug) = (fwd, level) {
            f(level, module, message);
        }
        res
    }

    pub fn debug(&self, module: &str, msg: &str) {
        if debug_enabled() {
            self.write(Level::Debug, module, msg, &[]);
        }
    }

    pub fn info(&self, module: &str, msg: &str) {
        self.write(Level::Info, module, msg, &[]);
    }
    pub fn warn(&self, module: &str, msg: &str) {
        self.write(Level::Warn, module, msg, &[]);
    }
    pub fn error(&self, module: &str, msg: &str, context: &[String]) {
        self.write(Level::Error, module, msg, context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn an_entry_is_one_line_with_time_level_module_and_message_and_its_context_under_it() {
        let dir = testkit::scratch("log-entry").join("logs");
        let log = Log::new(&dir);
        log.info("ingest", "Mag x ingested");
        log.error("sync", "Mag y not synced", &["upload failed".into(), "rsync: reset".into()]);
        let text = testkit::log_text(&dir);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{text}");
        let (time, rest) = lines[0].split_once("  ").unwrap();
        assert!(time::parse_iso(time).is_some(), "an ISO UTC time first: {time}");
        assert_eq!(rest, "INFO   ingest    Mag x ingested", "level and module in fixed columns");
        assert!(lines[1].ends_with("  ERROR  sync      Mag y not synced"));
        assert_eq!(&lines[2..], ["  upload failed", "  rsync: reset"]);
        assert!(dir.join(format!("{}.log", time::utc_date(time::now_secs()))).is_file(), "one file per UTC day");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn a_card_name_cannot_add_lines_or_terminal_sequences_to_the_log() {
        let dir = testkit::scratch("log-escape");
        Log::new(&dir).warn("ingest", "C0001.MP4\n2026-12-01T00:00:00Z  INFO   fake  entry\u{1b}[31m");
        Log::new(&dir).error("ingest", "x", &["context\nline".into()]);
        let text = testkit::log_text(&dir);
        assert_eq!(text.lines().count(), 3, "{text}");
        assert!(!text.contains('\u{1b}'), "no escape character reaches the file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn levels_read_back_from_their_words_and_debug_lines_need_debug_on() {
        for l in [Level::Debug, Level::Info, Level::Warn, Level::Error] {
            assert_eq!(Level::parse(l.as_str()), Some(l));
        }
        assert_eq!(Level::parse("warn"), None, "the words are upper case");
        let dir = testkit::scratch("log-debug");
        assert!(!debug_enabled(), "off unless magvault.conf or --debug turns it on");
        Log::new(&dir).debug("hash", "start");
        assert_eq!(testkit::log_text(&dir), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
