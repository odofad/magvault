//! The Encoder screen (PLAN.md "Encoder"): the queue and the selected job. It shows, and it
//! takes two actions: pause, and a failed job tried again (D63). Every other action is in
//! `magvault encoder`. Files: this one (keys), `view`.

use super::*;
use crate::tui::nav;
use crate::tui::question::Question;

pub mod view;

impl App {
    pub(super) fn job_request(&self, action: RequestAction) -> Option<Request> {
        Request::on_job(action, &self.selected_job()?.id).ok()
    }

    pub(super) fn encoder_key(&mut self, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            c if nav::moves(c) => {
                self.jsel = nav::step(c, self.jsel, self.data.jobs.len());
                self.jfollow = false;
                None
            }
            _ if self.busy() => None,
            KeyCode::Char('p') => {
                use RequestAction::{EncoderPause, EncoderResume};
                let r = Request::bare(if self.data.paused { EncoderResume } else { EncoderPause }).ok()?;
                Some(Action::Submit(vec![r]))
            }
            KeyCode::Char('r') => Some(Action::Refresh),
            KeyCode::Enter => {
                self.try_again();
                None
            }
            _ => None,
        }
    }

    /// Enter: the selected job is tried again, after a question. For any other job it says
    /// which jobs that is for.
    fn try_again(&mut self) {
        let Some(j) = self.selected_job() else { return };
        let what =
            format!("{} job {} for {}", j.kind, crate::encoder::short(&j.id), crate::mag::shown::on_screen(&j.name));
        let retry = match j.status {
            JobStatus::Failed | JobStatus::Cancelled => self.job_request(RequestAction::JobRetry),
            _ => None,
        };
        self.popup = Some(match retry {
            Some(r) => Popup::Confirm(Question {
                text: vec![format!("Try {what} again?"), "It is queued again; clips already done are kept.".into()],
                yes: "try it again",
                reqs: vec![r],
            }),
            None => Popup::Message(vec![format!("{what} is {}: only a failed job is tried again.", j.status)]),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, app, ch, key, press, screen};
    use super::*;

    /// Pause and try again are the screen's only actions: no other letter does a thing.
    #[test]
    fn the_encoder_only_pauses_and_tries_a_failed_job_again() {
        let mut a = admin();
        press(&mut a, &[ch('t')]);
        for c in ['n', 'c', 'u', 'U', 'R', 'e', 'x', '+', '-'] {
            assert!(press(&mut a, &[ch(c)]).is_empty(), "{c}");
            assert!(a.popup.is_none() && a.screen == Screen::Encoder, "{c}");
        }
        a.jsel = a.data.jobs.iter().position(|j| j.status == JobStatus::Failed).unwrap();
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty(), "asks first");
        assert!(screen(&a, 120, 36).contains("clips already done are kept"));
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::JobRetry), "{acts:?}");
    }

    #[test]
    fn encoder_is_admin_only() {
        let mut a = app();
        assert!(!screen(&a, 120, 36).contains("t  Encoder"));
        // The producer stays on the dashboard; serve gets the attempt (it refuses and logs it).
        let acts = press(&mut a, &[ch('t')]);
        assert!(
            matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::EncoderOpen),
            "{acts:?}"
        );
        assert_eq!(a.screen, Screen::Dashboard);
        assert!(
            matches!(&a.popup, Some(Popup::Notice(t, m)) if t == "Encoder" && m[0].contains("Encoder is for the admin"))
        );
        assert!(screen(&a, 120, 36).contains("Encoder"));
        let mut a = admin();
        assert!(screen(&a, 120, 36).contains("t  Encoder"));
        assert_eq!(press(&mut a, &[ch('t')]), vec![Action::Refresh]);
        assert_eq!(a.screen, Screen::Encoder);
    }
}
