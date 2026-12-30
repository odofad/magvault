//! The stages of taking a card in, as Ingest shows them (Forgejo issue 81): copy from the
//! card, check, send to the server, the server checks. A pull locks the screen for the first
//! two; from then on the mag is safe here, and it is sent while the next card is taken in.

use super::app::{App, Job};
use crate::tui::look;
use crate::tui::widgets::{accent, dim, good};
use ratatui::text::{Line, Span};

/// What a pipeline's progress label says of the stage, and what is done then. The server's
/// come last: its label has "verifying" in it too.
const LABELS: [(&str, Stage, &str); 6] = [
    ("hashing", Stage::Copy, "reading the card"),
    ("copying", Stage::Copy, "copying from the card"),
    ("verifying", Stage::Check, "checking the copy"),
    ("uploading", Stage::Send, "sending to the server"),
    ("server", Stage::Server, "the server is checking it"),
    ("server queued", Stage::Server, "waits its turn on the server"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Copy,
    Check,
    Send,
    Server,
}

const ROW: [(Stage, &str); 4] = [
    (Stage::Copy, "copy from the card"),
    (Stage::Check, "check"),
    (Stage::Send, "send to the server"),
    (Stage::Server, "the server checks"),
];

fn of(label: &str) -> Option<(Stage, &'static str)> {
    let s = label.to_lowercase();
    LABELS.iter().rev().find(|(k, ..)| s.contains(k)).map(|&(_, stage, says)| (stage, says))
}

impl Job {
    /// What is done now, in a person's words.
    pub(super) fn doing(&self) -> &'static str {
        match self.cancelling {
            true => "stopping…",
            false => of(&self.stage).map_or("starting", |(_, says)| says),
        }
    }

    /// Why nothing else can be done now. On the direct route the server gets the mag from the
    /// card itself, so the card is read to the end of the sending.
    pub(super) fn why_locked(&self) -> String {
        match of(&self.stage) {
            Some((Stage::Send, _)) if self.direct && !self.cancelling => {
                "The card is still being read. The next card when this one is done.".into()
            }
            _ => format!("{}; the card stays in until it is done.", self.doing()),
        }
    }

    /// `✓ copy from the card   ● check   ○ send to the server   ○ the server checks`; the
    /// last two only on the way to a server.
    pub(super) fn row(&self) -> Line<'static> {
        let now = of(&self.stage).map(|(stage, _)| stage);
        let mut spans = vec![Span::raw(" ")];
        for (stage, name) in ROW {
            if stage >= Stage::Send && !self.to_server && now < Some(stage) {
                continue;
            }
            let (mark, style) = match now {
                Some(n) if stage < n => (look::DONE, good()),
                Some(n) if stage == n => (look::NOW, accent()),
                _ => (look::NOT_YET, dim()),
            };
            spans.push(Span::styled(format!("{mark} {name}"), style));
            spans.push(Span::raw("   "));
        }
        Line::from(spans)
    }
}

impl App {
    /// A pull has the screen: its card stays in, and nothing can be changed.
    pub(super) fn locked(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.inline && !j.quiet)
    }

    /// The pull whose mag is on its way to the server while the screen is free.
    pub(super) fn sending(&self) -> Option<&Job> {
        self.job.as_ref().filter(|j| j.inline && j.quiet)
    }

    /// The pull's copy is made and checked, and its sending began: from here it is as a sync
    /// that nobody waits for (`autosync`). Not on the direct route, which reads the card.
    pub(super) fn copy_is_done(&mut self) {
        let Some(j) = &mut self.job else { return };
        let sends = of(&j.stage).is_some_and(|(stage, _)| stage >= Stage::Send);
        if sends && self.locked_job_has_a_copy() {
            if let Some(j) = &mut self.job {
                j.quiet = true;
            }
            (self.source, self.preview, self.probing) = (None, None, false);
            self.reread = true;
        }
    }

    fn locked_job_has_a_copy(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.inline && !j.quiet && !j.cancelling && !j.direct)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::client_ingest::Via;
    use crate::out::Msg;
    use crate::tui::client::app::{Action, Popup, Screen};
    use crate::tui::client::tests::*;
    use ratatui::crossterm::event::KeyCode;

    fn at(app: &mut App, label: &str) {
        app.job_msg(Msg::Progress { label: label.into(), done: 5_000_000, total: 10_000_000 });
    }

    #[test]
    fn the_bar_says_what_is_done_now() {
        let mut j = Job { to_server: true, ..Job::default() };
        assert_eq!(j.doing(), "starting", "before the first of them");
        for (label, says, stage) in [
            ("hashing", "reading the card", "● copy from the card"),
            ("copying", "copying from the card", "● copy from the card"),
            ("verifying", "checking the copy", "● check"),
            ("uploading", "sending to the server", "● send to the server"),
            ("server queued", "waits its turn on the server", "● the server checks"),
            ("server verifying", "the server is checking it", "● the server checks"),
        ] {
            j.stage = label.into();
            assert_eq!(j.doing(), says);
            assert!(j.row().to_string().contains(stage), "{}", j.row());
        }
        assert_eq!(j.row().to_string().matches(look::DONE).count(), 3);
        // To field drives alone there is no server's part.
        let j = Job { stage: "copying".into(), ..Job::default() };
        assert_eq!(j.row().to_string().trim(), "● copy from the card   ○ check");
    }

    #[test]
    fn once_the_copy_is_checked_the_next_card_can_go_in() {
        let mut app = in_ingest_with_card();
        app.start_pull("Pull A7SIII_128", Via::Staging);
        at(&mut app, "verifying");
        assert!(app.locked() && press(&mut app, &[key(KeyCode::Right)]).is_empty());
        at(&mut app, "uploading");
        assert!(!app.locked() && app.sending().is_some() && app.source.is_none());
        assert!(std::mem::take(&mut app.reread), "the card's line is read again");
        assert!(app.card().is_none() && app.req_check().is_none(), "nothing of the old card is left (issue 82)");
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&app, w, h, "pull-sending");
            for want in [
                "You can take in the next card. This mag is sent after it.",
                "sending to the server",
                "5.0 MB / 10.0 MB",
                "p pull",
            ] {
                assert!(s.contains(want), "{w}x{h} misses {want:?}\n{s}");
            }
        }
        // Every key works; the next pull waits for the sending to stop, and comes then.
        assert!(app.after_quiet(Action::Quit).is_ok());
        assert!(matches!(app.quiet_done(&Ok("ingested X".into())), Some(Action::Quit)));
        assert!(app.job.is_none() && app.synced_at.is_none() && app.log.iter().any(|l| l.contains("ingested X")));
    }

    #[test]
    fn a_pull_without_a_local_copy_keeps_its_card_to_the_end() {
        let mut app = in_ingest_with_card();
        app.start_pull("Pull A7SIII_128", Via::Direct);
        at(&mut app, "uploading");
        assert!(app.locked() && app.source.is_some());
        let s = screen(&app, 120, 36, "pull-direct");
        assert!(s.contains("The card is still being read. The next card when this one is done."), "{s}");
        assert!(s.contains("waits until the mag is on the server") && !s.contains("You can take in the next card"));
        at(&mut app, "server verifying");
        let s = screen(&app, 120, 36, "pull-direct-checking");
        assert!(s.contains("the server is checking it; the card stays in until it is done."), "{s}");
    }

    #[test]
    fn a_failure_after_the_copy_is_said_and_never_over_a_popup() {
        for busy in [false, true] {
            let mut app = in_ingest_with_card();
            app.start_pull("Pull A7SIII_128", Via::Staging);
            at(&mut app, "uploading");
            app.popup = busy.then_some(Popup::Help(Screen::Ingest));
            app.quiet_done(&Err("the ledger cannot be written".into()));
            let said = matches!(&app.popup, Some(Popup::Message(m)) if m[1].contains("ledger"));
            assert_eq!(said, !busy);
            assert!(app.log.iter().any(|l| l.contains("ledger")));
        }
    }
}
