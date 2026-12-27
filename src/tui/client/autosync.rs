//! Mags that wait go to the server by themselves when it answers (PLAN.md D63). Such a sync
//! is quiet: every key works, its progress is in the header. A step a person starts comes
//! first: the sync stops, and the mags it did not send wait for the next one.

use super::app::{Action, App, Job};
use crate::util::human;

/// Seconds before a sync that left mags waiting is tried again.
const AGAIN: i64 = 300;

impl App {
    /// Start a sync now: the server is ready, mags wait that can be sent, and nothing runs.
    pub(super) fn sync_due(&mut self) -> bool {
        if !self.snap.ready() {
            // It is tried at once when the server is back.
            self.synced_at = None;
            return false;
        }
        let rests = self.job.is_none() && !self.refreshing && self.synced_at.is_none_or(|t| self.now() - t >= AGAIN);
        rests && self.sendable() > 0
    }

    /// Mags that can go now: a field set needs both its drives.
    fn sendable(&self) -> usize {
        let whole = self.snap.sets.iter().filter(|s| s.status == crate::fieldset::SetStatus::Valid);
        self.snap.staging_pending.len() + whole.map(|s| s.pending().len()).sum::<usize>()
    }

    /// The sync Magvault starts itself.
    pub(super) fn start_quiet_sync(&mut self) {
        self.job = Some(Job { title: "Sending waiting mags".into(), quiet: true, ..Job::default() });
    }

    pub(super) fn quiet(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.quiet)
    }

    /// Hold `action` until the quiet sync has stopped.
    /// Handed back when nothing quiet runs, or when the person asks to quit a second time.
    pub(super) fn after_quiet(&mut self, action: Action) -> Result<Stop, Box<Action>> {
        let waits = matches!(
            action,
            Action::Pull(_)
                | Action::Sync
                | Action::PrepareMaster { .. }
                | Action::PrepareSlave { .. }
                | Action::Clean { .. }
                | Action::Quit
        );
        let again = matches!((&action, &self.held), (Action::Quit, Some(Action::Quit)));
        match &mut self.job {
            Some(j) if j.quiet && waits && !again => {
                let first = !j.cancelling;
                j.cancelling = true;
                self.held = Some(action);
                self.popup = None;
                Ok(if first { Stop::Now } else { Stop::Asked })
            }
            _ => Err(Box::new(action)),
        }
    }

    /// The quiet sync ended: only the log says how, and what was held is done now.
    pub(super) fn quiet_done(&mut self, r: &Result<String, String>) -> Option<Action> {
        self.synced_at = Some(self.now());
        self.job = None;
        self.log(match r {
            Ok(s) => format!("sent            {s}"),
            Err(e) => format!("mags still wait {}", e.lines().next().unwrap_or("")),
        });
        self.held.take()
    }

    /// What the header says of a quiet sync.
    pub(super) fn quiet_text(&self) -> Option<String> {
        let j = self.job.as_ref().filter(|j| j.quiet)?;
        Some(match (j.cancelling, j.total) {
            (true, _) => "sending stops first…".to_string(),
            (false, 0) => "sending waiting mags…".to_string(),
            (false, t) => format!("sending waiting mags: {} of {}", human(j.done), human(t)),
        })
    }
}

/// Whether the running sync still has to be told to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    Now,
    Asked,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::data::ServerState;
    use crate::tui::client::tests::*;
    use ratatui::crossterm::event::KeyCode;

    fn waiting() -> App {
        let mut app = in_ingest_with_card();
        app.snap.staging_pending = vec![F1.into()];
        app.project = app.snap.projects.first().cloned();
        app.clock = Some(1_000_000);
        app
    }

    #[test]
    fn waiting_mags_are_sent_when_the_server_answers_and_not_over_and_over() {
        let mut app = waiting();
        assert!(app.sync_due());
        app.start_quiet_sync();
        assert!(!app.sync_due(), "one at a time");
        assert!(app.quiet_done(&Err("the server is full".into())).is_none());
        assert!(app.popup.is_none(), "nobody asked for it, so nothing interrupts");
        assert!(!app.sync_due());
        app.clock = Some(1_000_000 + AGAIN);
        assert!(app.sync_due());
        app.quiet_done(&Ok("1 synced".into()));
        // The server went away and came back: at once.
        let was = std::mem::replace(&mut app.snap.server, ServerState::Offline("h".into(), "gone".into()));
        assert!(!app.sync_due());
        app.snap.server = was;
        assert!(app.sync_due());
        app.snap.staging_pending.clear();
        assert!(!app.sync_due(), "nothing waits");
    }

    #[test]
    fn a_card_comes_before_the_sync_and_every_key_works_meanwhile() {
        let mut app = waiting();
        app.start_quiet_sync();
        assert!(screen(&app, 120, 36, "quiet-sync").contains("sending waiting mags…"));
        press(&mut app, &[key(KeyCode::Right)]);
        assert_eq!(app.pane, crate::tui::client::app::Pane::Card, "the keys are not locked");
        let mut acts = press(&mut app, &[ch('p')]);
        let pull = acts.pop().expect("a pull");
        assert_eq!(app.after_quiet(pull).ok(), Some(Stop::Now));
        assert!(screen(&app, 120, 36, "quiet-stops").contains("sending stops first…"));
        assert!(matches!(app.quiet_done(&Err("interrupted".into())), Some(Action::Pull(_))));
        // Nothing quiet runs: done at once.
        assert!(matches!(app.after_quiet(Action::Sync), Err(a) if matches!(*a, Action::Sync)));
    }

    #[test]
    fn quitting_waits_for_the_sync_to_stop_and_a_second_time_does_not() {
        let mut app = waiting();
        app.start_quiet_sync();
        assert_eq!(app.after_quiet(Action::Quit).ok(), Some(Stop::Now));
        assert!(matches!(app.after_quiet(Action::Quit), Err(a) if matches!(*a, Action::Quit)));
    }
}
