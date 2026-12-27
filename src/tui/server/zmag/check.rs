//! `v` and `V` on the Zmag manager: the copies on the selected zmag checked again by serve
//! (`zmag-check`), one or all of them, and the checks still to come stopped.

use super::Pane;
use crate::projects::Request;
use crate::tui::server::{Action, App};
use crate::tui::widgets::Note;
use crate::zmag::store::PlacementStatus;

impl App {
    /// `v`: the selected mag's copy on the selected zmag (the mag of the pane in use).
    pub(super) fn check_one(&mut self) -> Option<Action> {
        let z = &self.zmag;
        let Some(t) = z.zmag() else { return self.no_check("select a zmag first".into()) };
        let mag = match z.pane {
            Pane::Mags => z.mag().map(|m| (m.id.clone(), m.folder.clone())),
            Pane::Contents => z.data.contents(&t.id).get(z.csel).map(|(p, f, _)| (p.mag_id.clone(), f.clone())),
        };
        let Some((id, folder)) = mag else { return self.no_check("select a mag first".into()) };
        if !z.data.placement(&id, &t.id).is_some_and(|p| p.status == PlacementStatus::Complete) {
            let why = format!(
                "{} has no complete copy on {}: nothing to check",
                crate::mag::shown::on_screen(z.data.name(&folder)),
                t.id
            );
            return self.no_check(why);
        }
        let r = Request::zmag_check(&t.id, &[id]).ok()?;
        self.zmag_submit(r)
    }

    /// `V`: every complete copy on the selected zmag; while checks of it wait, stop them.
    pub(super) fn check_all_or_stop(&mut self) -> Option<Action> {
        let z = &self.zmag;
        let Some(t) = z.zmag() else { return self.no_check("select a zmag first".into()) };
        let r =
            if z.data.checks_of(&t.id) > 0 { Request::zmag_check_stop(&t.id) } else { Request::zmag_check(&t.id, &[]) };
        let r = r.ok()?;
        self.zmag_submit(r)
    }

    fn no_check(&mut self, why: String) -> Option<Action> {
        self.status = Some(Note::warn(why));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::zmag_app;
    use crate::projects::{Request, RequestAction};
    use crate::tui::server::tests::{ch, key, press, screen};
    use crate::tui::server::{Action, App};
    use ratatui::crossterm::event::KeyCode;

    fn sent(a: &mut App, k: char) -> Option<Request> {
        match press(a, &[ch(k)]).into_iter().next() {
            Some(Action::Submit(mut r)) => r.pop(),
            _ => None,
        }
    }

    #[test]
    fn one_copy_or_all_of_them_are_checked_and_the_rest_stopped() {
        let mut a = zmag_app();
        // The first mag is not on zmag-01; the second is.
        assert_eq!(sent(&mut a, 'v'), None);
        assert!(a.status.as_ref().unwrap().text.contains("no complete copy on zmag-01"));
        press(&mut a, &[key(KeyCode::Down)]);
        let r = sent(&mut a, 'v').unwrap();
        let body = r.zmag().unwrap();
        assert_eq!(
            (r.action, &body.mag, body.zmag.as_str()),
            (RequestAction::ZmagCheck, &a.zmag.mag().unwrap().id, "zmag-01")
        );
        // In the contents pane: the copy selected there.
        press(&mut a, &[key(KeyCode::Tab)]);
        let first = a.zmag.data.contents("zmag-01")[0].0.mag_id.clone();
        assert_eq!(sent(&mut a, 'v').unwrap().zmag().unwrap().mag, first);
        let all = sent(&mut a, 'V').unwrap();
        assert_eq!((all.action, all.zmag().unwrap().mag.as_str()), (RequestAction::ZmagCheck, ""));
        for p in a.zmag.data.placements.iter_mut().filter(|p| p.zmag_id == "zmag-01") {
            p.check_asked = true;
        }
        let n = a.zmag.data.checks_of("zmag-01");
        a.zmag.data.jobs.clear();
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            assert!(s.contains("check waits") && s.contains(&format!("copies on zmag-01: {n} to go")), "{s}");
        }
        // x stops the rest and, once serve has, asks for the password to eject; V only stops.
        assert_eq!(sent(&mut a, 'x').unwrap().action, RequestAction::ZmagCheckStop);
        assert_eq!(a.zmag.eject_after.as_deref(), Some("zmag-01"));
        assert_eq!(sent(&mut a, 'V').unwrap().action, RequestAction::ZmagCheckStop);
    }
}
