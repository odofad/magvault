//! Operator-facing output of the ingest / sync / Prepare / Clean code. On the command line
//! it goes to stderr (`say!`) or stdout (`out!`) as before. While the TUI runs one of these
//! steps, it sets a sink and the same lines and progress arrive in the TUI instead, so the
//! TUI never drops to the raw terminal and runs exactly the code the CLI runs.

use crate::error::Result;
use crate::ui::Ui;
use std::io::{BufRead, IsTerminal, Write};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// A line the CLI would print (`err` = stderr).
    Line { err: bool, text: String },
    /// Progress of the current stage (hashing, copying, verifying, uploading, …).
    Progress { label: String, done: u64, total: u64 },
}

static SINK: Mutex<Option<Sender<Msg>>> = Mutex::new(None);

pub fn set_sink(s: Option<Sender<Msg>>) {
    *crate::util::lock(&SINK) = s;
}

pub fn active() -> bool {
    crate::util::lock(&SINK).is_some()
}

/// Send to the TUI if a sink is set; `false` means: print it yourself.
pub fn send(m: Msg) -> bool {
    match crate::util::lock(&SINK).as_ref() {
        Some(tx) => {
            // The TUI has closed its receiver: there is no screen to show the line on.
            let _ = tx.send(m);
            true
        }
        None => false,
    }
}

pub fn line(err: bool, text: String) {
    if !send(Msg::Line { err, text: text.clone() }) {
        let text = format!("{text}\n");
        match err {
            true => stderr(&text),
            false => raw_stdout(text.as_bytes()),
        }
    }
}

/// Write on stderr as it is. A terminal that was closed is no reason to stop: what runs still
/// cleans up after itself, where `eprintln!` would end it on the spot.
pub fn stderr(text: &str) {
    // Nobody is there to read it, nor to be told so.
    let _ = std::io::stderr().write_all(text.as_bytes());
}

/// Operator message on stderr (or into the TUI).
#[macro_export]
macro_rules! say {
    () => { $crate::out::line(true, String::new()) };
    ($($t:tt)*) => { $crate::out::line(true, format!($($t)*)) };
}

/// Result line on stdout (or into the TUI).
#[macro_export]
macro_rules! out {
    () => { $crate::out::line(false, String::new()) };
    ($($t:tt)*) => { $crate::out::line(false, format!($($t)*)) };
}

/// Ask a yes/no question on the terminal. Refuses when stdin is not a terminal.
pub fn confirm(question: &str) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        crate::bail!("confirmation needed but stdin is not a terminal; re-run with --yes after checking the values");
    }
    eprint!("{question} [y/N] ");
    std::io::stderr().flush().ok();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(matches!(line.trim().to_lowercase().as_str(), "y" | "yes"))
}

/// Choose one of `options` by number on the terminal (Enter or anything else: none).
/// Refuses when stdin is not a terminal.
pub fn choose(question: &str, options: &[&str]) -> Result<Option<usize>> {
    if !std::io::stdin().is_terminal() {
        crate::bail!("a choice is needed but stdin is not a terminal");
    }
    eprintln!("{question}");
    for (i, o) in options.iter().enumerate() {
        eprintln!("  {}  {o}", i + 1);
    }
    eprint!("number (Enter: none) ");
    std::io::stderr().flush().ok();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(chosen(&line, options.len()))
}

/// The option a typed answer names (1-based on screen).
pub fn chosen(answer: &str, count: usize) -> Option<usize> {
    answer.trim().parse::<usize>().ok().filter(|n| (1..=count).contains(n)).map(|n| n - 1)
}

/// Whether progress can be drawn on stderr.
pub fn stderr_is_terminal() -> bool {
    std::io::stderr().is_terminal()
}

/// The progress line on stderr, drawn over itself.
pub fn progress_line(label: &str, done: u64, total: u64) {
    let pct = (done * 100).checked_div(total).unwrap_or(100);
    stderr(&format!("\r{label}  {} / {}  ({pct}%)   ", crate::util::human(done), crate::util::human(total)));
}

/// The end of a progress line.
pub fn end_progress_line() {
    stderr("\n");
}

/// Bytes passed on to stdout as they come (rsync's progress, a result); a closed stdout must
/// not stop the copy.
pub fn raw_stdout(bytes: &[u8]) {
    let mut so = std::io::stdout();
    // Nobody is there to read it.
    let _ = so.write_all(bytes);
    // As above.
    let _ = so.flush();
}

/// The output sink as a [`Ui`] (code not on a `Ui` of its own yet): into the TUI while it
/// runs a step, else on the terminal.
pub struct Out;

impl Ui for Out {
    fn say(&self, l: &str) {
        line(true, l.to_string());
    }
    fn progress_every(&self) -> Option<Duration> {
        if active() {
            Some(Duration::from_millis(200))
        } else if stderr_is_terminal() {
            Some(Duration::from_millis(500))
        } else {
            None
        }
    }
    fn progress(&self, label: &str, done: u64, total: u64) {
        if !send(Msg::Progress { label: label.trim().to_string(), done, total }) {
            progress_line(label, done, total);
        }
    }
    fn progress_end(&self, label: &str, done: u64, total: u64) {
        if active() {
            self.progress(label, done, total);
        } else if stderr_is_terminal() {
            progress_line(label, done, total);
            end_progress_line();
        }
    }
    fn pass_through(&self, raw: &[u8]) -> bool {
        if active() {
            return false;
        }
        raw_stdout(raw);
        true
    }
    fn confirm(&self, question: &str) -> Result<bool> {
        confirm(question)
    }
    fn choose(&self, question: &str, options: &[&str]) -> Result<Option<usize>> {
        choose(question, options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_number_names_an_option_and_anything_else_none() {
        assert_eq!(chosen("1\n", 3), Some(0));
        assert_eq!(chosen(" 3 ", 3), Some(2));
        for none in ["", "\n", "0", "4", "x", "-1"] {
            assert_eq!(chosen(none, 3), None, "{none:?}");
        }
    }
}
