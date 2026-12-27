//! How a pipeline (the server and client ingest) talks to the operator (rulebook §9): lines,
//! progress, a yes/no question, a choice. Each front end implements [`Ui`]: the command line
//! prints on the terminal and asks there (`cli::ui::Terminal`), the TUI shows lines and
//! progress in its job pane and asks its questions in its own popups before a pipeline
//! starts. Code that is not on a `Ui` yet (sync, serve, Prepare / Clean) uses
//! [`crate::out::Out`], the output sink the TUI catches.

use crate::error::Result;
use std::time::{Duration, Instant};

/// The operator's side of a pipeline. `Sync`: rsync's progress arrives on a reader thread.
pub trait Ui: Sync {
    /// A line for the operator (stderr on the command line).
    fn say(&self, line: &str);
    /// How often progress is drawn; `None`: not at all (stderr is not a terminal).
    fn progress_every(&self) -> Option<Duration>;
    /// Progress of a stage (hashing, copying, verifying, uploading).
    fn progress(&self, label: &str, done: u64, total: u64);
    /// Nobody wants the work any more: what runs ends at its next step.
    fn stopped(&self) -> bool {
        false
    }
    /// The stage is over.
    fn progress_end(&self, label: &str, done: u64, total: u64);
    /// rsync's own progress output: `true` when it was passed on as it came (the terminal),
    /// `false` when the caller is to parse it into [`Ui::progress`].
    fn pass_through(&self, raw: &[u8]) -> bool;
    /// A yes/no question. Refused where nobody can answer it.
    fn confirm(&self, question: &str) -> Result<bool>;
    /// One of `options` (its index; `None`: none chosen). Refused where nobody can answer.
    fn choose(&self, question: &str, options: &[&str]) -> Result<Option<usize>>;
}

/// Progress of one stage, drawn through a [`Ui`] at most every `progress_every`.
pub struct Progress<'a> {
    ui: &'a dyn Ui,
    label: String,
    total: u64,
    done: u64,
    last: Instant,
}

impl<'a> Progress<'a> {
    pub fn new(ui: &'a dyn Ui, label: &str, total: u64) -> Self {
        // The first `add` draws at once.
        Progress { ui, label: label.into(), total, done: 0, last: Instant::now() - Duration::from_secs(1) }
    }

    pub fn add(&mut self, n: u64) {
        self.done += n;
        if let Some(every) = self.ui.progress_every() {
            if self.last.elapsed() >= every {
                self.ui.progress(&self.label, self.done, self.total);
                self.last = Instant::now();
            }
        }
    }

    pub fn finish(&self) {
        self.ui.progress_end(&self.label, self.done, self.total);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Records what a pipeline tells the operator; answers questions with `answer` (none:
    /// a question is a test failure).
    #[derive(Default)]
    pub struct Recorder {
        pub lines: Mutex<Vec<String>>,
        pub progress: Mutex<Vec<(String, u64, u64)>>,
        pub ended: Mutex<Vec<(String, u64, u64)>>,
        pub questions: Mutex<Vec<String>>,
        pub answer: Option<bool>,
    }

    impl Ui for Recorder {
        fn say(&self, line: &str) {
            self.lines.lock().unwrap().push(line.into());
        }
        fn progress_every(&self) -> Option<Duration> {
            Some(Duration::ZERO)
        }
        fn progress(&self, label: &str, done: u64, total: u64) {
            self.progress.lock().unwrap().push((label.into(), done, total));
        }
        fn progress_end(&self, label: &str, done: u64, total: u64) {
            self.ended.lock().unwrap().push((label.into(), done, total));
        }
        fn pass_through(&self, _raw: &[u8]) -> bool {
            false
        }
        fn confirm(&self, question: &str) -> Result<bool> {
            self.questions.lock().unwrap().push(question.into());
            self.answer.ok_or_else(|| crate::error::Error::new(format!("unexpected question: {question}")))
        }
        fn choose(&self, question: &str, _options: &[&str]) -> Result<Option<usize>> {
            self.questions.lock().unwrap().push(question.into());
            crate::bail!("unexpected choice: {question}")
        }
    }

    #[test]
    fn progress_is_drawn_through_the_ui_and_ended_with_the_final_count() {
        let r = Recorder::default();
        let mut p = Progress::new(&r, "hashing ", 300);
        for _ in 0..3 {
            p.add(100);
        }
        p.finish();
        assert_eq!(
            *r.progress.lock().unwrap(),
            [("hashing ".into(), 100, 300), ("hashing ".into(), 200, 300), ("hashing ".into(), 300, 300)]
        );
        assert_eq!(*r.ended.lock().unwrap(), [("hashing ".into(), 300, 300)]);
    }

    /// A front end that never draws progress (a command line whose stderr is not a terminal).
    struct Quiet;
    impl Ui for Quiet {
        fn say(&self, _: &str) {}
        fn progress_every(&self) -> Option<Duration> {
            None
        }
        fn progress(&self, _: &str, _: u64, _: u64) {
            panic!("progress drawn although the front end draws none")
        }
        fn progress_end(&self, _: &str, _: u64, _: u64) {}
        fn pass_through(&self, _: &[u8]) -> bool {
            true
        }
        fn confirm(&self, _: &str) -> Result<bool> {
            Ok(false)
        }
        fn choose(&self, _: &str, _: &[&str]) -> Result<Option<usize>> {
            Ok(None)
        }
    }

    #[test]
    fn progress_is_not_drawn_where_the_front_end_draws_none_and_throttled_where_it_does() {
        let mut p = Progress::new(&Quiet, "verifying", 10);
        p.add(10);
        p.finish();
        let r = Recorder::default();
        struct Slow<'a>(&'a Recorder);
        impl Ui for Slow<'_> {
            fn say(&self, l: &str) {
                self.0.say(l)
            }
            fn progress_every(&self) -> Option<Duration> {
                // Under the one second a new Progress waits, so the first add draws.
                Some(Duration::from_millis(900))
            }
            fn progress(&self, l: &str, d: u64, t: u64) {
                self.0.progress(l, d, t)
            }
            fn progress_end(&self, l: &str, d: u64, t: u64) {
                self.0.progress_end(l, d, t)
            }
            fn pass_through(&self, raw: &[u8]) -> bool {
                self.0.pass_through(raw)
            }
            fn confirm(&self, q: &str) -> Result<bool> {
                self.0.confirm(q)
            }
            fn choose(&self, q: &str, o: &[&str]) -> Result<Option<usize>> {
                self.0.choose(q, o)
            }
        }
        let slow = Slow(&r);
        let mut p = Progress::new(&slow, "copying", 10);
        for _ in 0..5 {
            p.add(2);
        }
        p.finish();
        assert_eq!(r.progress.lock().unwrap().len(), 1, "the first add draws at once, the rest wait");
        assert_eq!(*r.ended.lock().unwrap(), [("copying".into(), 10, 10)]);
    }
}
