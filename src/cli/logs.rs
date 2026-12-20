//! `magvault logs` (PLAN.md "Logs module"; parity gap G11): the daily log files, newest
//! first, filtered by module and level as the Logs viewer filters them; `--follow` prints
//! new entries as they are written. Read-only. Works on the server and on a client (each
//! reads its own `logs/`).

use super::args::Cli;
use crate::error::{Error, Result};
use crate::log::Level;
use crate::logview::{self, Entry};
use crate::util;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

/// What `--module`, `--level` and `--context` let through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Filter {
    module: Option<String>,
    /// Exactly this level, as the viewer's level row.
    level: Option<Level>,
    context: Context,
}

/// Whether an entry's context lines (those under it) are printed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Context {
    #[default]
    Hide,
    Show,
}

impl Filter {
    fn lets(&self, e: &Entry) -> bool {
        self.module.as_deref().is_none_or(|m| e.module == m) && self.level.is_none_or(|l| e.level == l)
    }

    /// The entry as its log line (escaped again: the files can be edited by hand), then its
    /// context lines when asked for.
    fn lines(&self, e: &Entry) -> Vec<String> {
        let mut out = vec![format!(
            "{}  {:<5}  {:<8}  {}",
            e.time,
            e.level.as_str(),
            util::esc(&e.module),
            util::esc(&e.message)
        )];
        if self.context == Context::Show {
            out.extend(e.context.iter().map(|c| format!("  {}", util::esc(c))));
        }
        out
    }
}

/// `magvault logs [--module <m>] [--level <LEVEL>] [--lines <n>] [--context] [--follow]`.
pub(super) fn logs(dir: &Path, cli: &mut Cli) -> Result<()> {
    let level = match cli.take("--level") {
        Some(l) => Some(
            Level::parse(&l.to_ascii_uppercase())
                .ok_or_else(|| Error::new(format!("--level {:?}: DEBUG, INFO, WARN or ERROR", util::esc(&l))))?,
        ),
        None => None,
    };
    let n = match cli.take("--lines") {
        Some(v) => {
            v.parse::<usize>().map_err(|_| Error::new(format!("--lines {:?}: a whole number", util::esc(&v))))?
        }
        None => 50,
    };
    let context = if cli.flag(&["--context"]) { Context::Show } else { Context::Hide };
    let f = Filter { module: cli.take("--module"), level, context };
    let follow = cli.flag(&["--follow", "-f"]);
    cli.reject_unknown(&["--context", "--follow", "-f"])?;
    if !cli.positional.is_empty() {
        bail!("logs takes no arguments (filters are --module, --level)");
    }
    let read = logview::read(dir).map_err(|e| Error::new(format!("cannot read {}: {e}", dir.display())))?;
    let mut shown: Vec<&Entry> = read.entries.iter().filter(|e| f.lets(e)).take(n).collect();
    let mut out = std::io::stdout().lock();
    if !follow {
        for l in shown.iter().flat_map(|e| f.lines(e)) {
            say(&mut out, &l)?;
        }
        if shown.is_empty() {
            say(&mut out, &format!("no entries in {}", dir.display()))?;
        }
        return Ok(());
    }
    // Following: the latest entries oldest first, so new ones come at the bottom.
    shown.reverse();
    for l in shown.iter().flat_map(|e| f.lines(e)) {
        say(&mut out, &l)?;
    }
    let mut at = Tail::at_end(dir);
    loop {
        std::thread::sleep(Duration::from_secs(1));
        for e in at.new_entries(dir).iter().filter(|e| f.lets(e)) {
            for l in f.lines(e) {
                say(&mut out, &l)?;
            }
        }
    }
}

/// A line to stdout; a closed pipe (`| head`) ends the command quietly.
fn say(out: &mut impl Write, line: &str) -> Result<()> {
    writeln!(out, "{line}").and_then(|()| out.flush()).map_err(|e| Error::new(format!("stdout: {e}")))
}

/// Where following has read to: the newest day file and the bytes of it already read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Tail {
    file: String,
    offset: u64,
}

impl Tail {
    /// The end of the newest day file (nothing printed again).
    fn at_end(dir: &Path) -> Tail {
        logview::files(dir).into_iter().next().map(|(file, offset)| Tail { file, offset }).unwrap_or_default()
    }

    /// The whole lines written since the last call: the rest of the current day file, then
    /// any newer day file (a new day) from its start.
    fn new_entries(&mut self, dir: &Path) -> Vec<Entry> {
        let mut newer: Vec<(String, u64)> =
            logview::files(dir).into_iter().filter(|(name, _)| *name >= self.file).collect();
        newer.reverse();
        let mut out = Vec::new();
        for (name, _) in newer {
            if name != self.file {
                *self = Tail { file: name.clone(), offset: 0 };
            }
            let Ok(bytes) = std::fs::read(dir.join(&name)) else { continue };
            let from = (self.offset as usize).min(bytes.len());
            // Only whole lines: a line being written is read on the next call.
            let Some(end) = bytes[from..].iter().rposition(|b| *b == b'\n').map(|i| from + i + 1) else { continue };
            let (entries, _) = logview::parse(&name, &String::from_utf8_lossy(&bytes[from..end]));
            out.extend(entries);
            self.offset = end as u64;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY1: &str = "2026-11-21T22:31:30Z  INFO   ingest    Mag ingested\n";
    const DAY2: &str = "2026-11-22T21:00:00Z  INFO   system    started\n\
                        2026-11-22T21:15:05Z  ERROR  zmag      zmag-02 degraded\n  \
                          state: DEGRADED\n";

    #[test]
    fn the_filter_and_the_line_format_match_the_viewer() {
        let (day, _) = logview::parse("2026-11-22.log", DAY2);
        let f = Filter { module: Some("zmag".into()), level: None, context: Context::Show };
        assert!(!f.lets(&day[0]) && f.lets(&day[1]));
        assert_eq!(f.lines(&day[1]), ["2026-11-22T21:15:05Z  ERROR  zmag      zmag-02 degraded", "  state: DEGRADED"]);
        let f = Filter { level: Some(Level::Info), ..Filter::default() };
        assert!(f.lets(&day[0]) && !f.lets(&day[1]));
        assert_eq!(f.lines(&day[0]).len(), 1, "no context unless asked");
    }

    #[test]
    fn following_reads_only_whole_new_lines_and_moves_to_a_new_day() {
        let dir = crate::testkit::scratch("cli-logs-tail");
        std::fs::write(dir.join("2026-11-21.log"), DAY1).unwrap();
        let mut t = Tail::at_end(&dir);
        assert_eq!(t, Tail { file: "2026-11-21.log".into(), offset: DAY1.len() as u64 });
        assert!(t.new_entries(&dir).is_empty(), "nothing new");
        let half = "2026-11-21T23:00:00Z  WARN   gate      half";
        std::fs::write(dir.join("2026-11-21.log"), format!("{DAY1}{half}")).unwrap();
        assert!(t.new_entries(&dir).is_empty(), "a line being written waits");
        std::fs::write(dir.join("2026-11-21.log"), format!("{DAY1}{half} line\n")).unwrap();
        let got = t.new_entries(&dir);
        assert_eq!((got.len(), got[0].message.as_str()), (1, "half line"));
        std::fs::write(dir.join("2026-11-22.log"), DAY2).unwrap();
        let got: Vec<String> = t.new_entries(&dir).into_iter().map(|e| e.message).collect();
        assert_eq!(got, ["started", "zmag-02 degraded"]);
        assert_eq!(t.file, "2026-11-22.log");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
