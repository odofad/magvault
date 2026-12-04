//! The TUI's [`Ui`] for a step it runs (a pull): lines and progress go to the job pane over
//! the TUI's message channel. The TUI asks its questions in its popups before the step
//! starts and runs the step with `--yes`, so a question here is refused.

use crate::error::Result;
use crate::out::Msg;
use crate::ui::Ui;
use std::sync::mpsc::Sender;
use std::time::Duration;

pub struct JobPane {
    tx: Sender<Msg>,
}

impl JobPane {
    pub fn new(tx: Sender<Msg>) -> JobPane {
        JobPane { tx }
    }

    /// A result line (what the command line prints on stdout).
    pub fn result(&self, text: &str) {
        self.send(Msg::Line { err: false, text: text.into() });
    }

    fn send(&self, m: Msg) {
        // The TUI has closed its receiver: there is no screen to show it on.
        let _ = self.tx.send(m);
    }
}

impl Ui for JobPane {
    fn say(&self, line: &str) {
        self.send(Msg::Line { err: true, text: line.into() });
    }
    fn progress_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }
    fn progress(&self, label: &str, done: u64, total: u64) {
        self.send(Msg::Progress { label: label.trim().to_string(), done, total });
    }
    fn progress_end(&self, label: &str, done: u64, total: u64) {
        self.progress(label, done, total);
    }
    fn pass_through(&self, _raw: &[u8]) -> bool {
        false
    }
    fn confirm(&self, question: &str) -> Result<bool> {
        crate::bail!("the TUI asks before it starts a step, not during it: {question}")
    }
    fn choose(&self, question: &str, _options: &[&str]) -> Result<Option<usize>> {
        crate::bail!("the TUI asks before it starts a step, not during it: {question}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pane_gets_lines_and_trimmed_progress_and_refuses_questions() {
        let (tx, rx) = std::sync::mpsc::channel();
        let pane = JobPane::new(tx);
        pane.say("copying with rsync → /x");
        pane.progress("hashing ", 1, 2);
        pane.progress_end("hashing ", 2, 2);
        pane.result("ingested 20261201_a");
        assert!(pane.confirm("Pull?").is_err());
        assert!(pane.choose("Which?", &["a"]).is_err());
        assert!(!pane.pass_through(b"raw"));
        let got: Vec<Msg> = rx.try_iter().collect();
        assert_eq!(
            got,
            [
                Msg::Line { err: true, text: "copying with rsync → /x".into() },
                Msg::Progress { label: "hashing".into(), done: 1, total: 2 },
                Msg::Progress { label: "hashing".into(), done: 2, total: 2 },
                Msg::Line { err: false, text: "ingested 20261201_a".into() },
            ]
        );
    }
}
