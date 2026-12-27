//! The command line's [`Ui`]: lines and progress on stderr (progress only when stderr is a
//! terminal), rsync's progress passed through to stdout, questions asked on the terminal.

use crate::error::Result;
use crate::out;
use crate::ui::Ui;
use std::time::Duration;

pub struct Terminal;

impl Ui for Terminal {
    fn say(&self, line: &str) {
        out::stderr(&format!("{line}\n"));
    }
    fn progress_every(&self) -> Option<Duration> {
        out::stderr_is_terminal().then_some(Duration::from_millis(500))
    }
    fn progress(&self, label: &str, done: u64, total: u64) {
        out::progress_line(label, done, total);
    }
    fn progress_end(&self, label: &str, done: u64, total: u64) {
        if out::stderr_is_terminal() {
            out::progress_line(label, done, total);
            out::end_progress_line();
        }
    }
    fn pass_through(&self, raw: &[u8]) -> bool {
        out::raw_stdout(raw);
        true
    }
    fn confirm(&self, question: &str) -> Result<bool> {
        out::confirm(question)
    }
    fn choose(&self, question: &str, options: &[&str]) -> Result<Option<usize>> {
        out::choose(question, options)
    }
}
