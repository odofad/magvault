//! The computer stays awake while a step runs (PLAN.md D71): a laptop on its battery would go
//! to sleep in the middle of a card, and a closed lid would do the same. systemd is asked,
//! through a child that ends with Magvault whatever becomes of it.

use crate::cmd::Cmd;
use crate::log::Log;
use std::path::Path;
use std::process::Child;

/// Holds the computer awake while there is a child in it.
pub struct Awake {
    log: Log,
    held: Option<Child>,
    /// It cannot be held here (no systemd, or not allowed): not tried at every turn.
    cannot: bool,
}

impl Awake {
    /// `logs`: the folder of the log that says when it cannot be held.
    pub fn new(logs: &Path) -> Awake {
        Awake { log: Log::new(logs), held: None, cannot: false }
    }

    /// Awake while there is a `step`, by its title; free to sleep again without one.
    pub fn during(&mut self, step: Option<&str>) {
        // systemd refuses after it was started: the child has ended, and nothing is held.
        if let Some(Ok(Some(_))) = self.held.as_mut().map(Child::try_wait) {
            self.held = None;
            self.refused("the system does not allow it here");
        }
        match (step, self.held.is_some()) {
            (Some(title), false) if !self.cannot => self.hold(title),
            (None, true) => self.let_go(),
            _ => {}
        }
    }

    fn hold(&mut self, title: &str) {
        let why = format!("--why={title}");
        // Never a question for a password: the system's own would be written over the screens.
        let quietly = "--no-ask-password";
        let ask = [quietly, "--what=sleep:handle-lid-switch", "--mode=block", "--who=Magvault", &why, "cat"];
        // `cat` ends when its input closes: at `let_go`, or when Magvault is gone.
        match Cmd::new("systemd-inhibit").args(ask).converse() {
            Ok(child) => self.held = Some(child),
            Err(e) => self.refused(e.msg()),
        }
    }

    /// Said once: it is not tried again.
    fn refused(&mut self, why: &str) {
        self.cannot = true;
        self.log.info("system", &format!("the computer may sleep during a step: {why}"));
    }

    fn let_go(&mut self) {
        let Some(mut child) = self.held.take() else { return };
        drop(child.stdin.take());
        // It has nothing left to do but end; a short step may be over before it was refused.
        if child.wait().is_ok_and(|s| !s.success()) {
            self.refused("the system does not allow it here");
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.let_go();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_held_once_for_a_step_and_let_go_after_it() {
        let logs = crate::testkit::scratch("awake");
        let mut a = Awake::new(&logs);
        a.cannot = true;
        a.during(Some("Pull CARD"));
        assert!(a.held.is_none(), "not tried again where it cannot be");
        // Any child that ends with its input stands in for systemd's here.
        a.held = Some(Cmd::new("cat").converse().unwrap());
        let id = a.held.as_ref().map(Child::id);
        a.during(Some("Pull CARD"));
        assert_eq!(a.held.as_ref().map(Child::id), id, "one for the whole step");
        a.during(None);
        assert!(a.held.is_none());
        assert_eq!(crate::testkit::log_text(&logs), "", "nothing to say");
    }

    #[test]
    fn a_refusal_after_the_start_is_said_once_and_not_tried_again() {
        let logs = crate::testkit::scratch("awake-refused");
        for step_goes_on in [true, false] {
            let mut a = Awake::new(&logs);
            a.held = Some(Cmd::new("false").converse().unwrap());
            while step_goes_on && a.held.is_some() {
                a.during(Some("Pull CARD"));
            }
            a.during(None);
            a.during(Some("Pull CARD"));
            assert!(a.cannot && a.held.is_none());
        }
        assert_eq!(crate::testkit::log_text(&logs).lines().count(), 2, "once for each run");
    }
}
