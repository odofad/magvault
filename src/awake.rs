//! The computer stays awake while a step runs (PLAN.md D71): a laptop on its battery would go
//! to sleep in the middle of a card, and a closed lid would do the same. systemd is asked,
//! through a child that ends with Magvault whatever becomes of it.

use crate::cmd::Cmd;
use std::process::Child;

/// Holds the computer awake while there is a child in it.
#[derive(Default)]
pub struct Awake {
    held: Option<Child>,
    /// It cannot be held here (no systemd, or not allowed): not tried at every turn.
    cannot: bool,
}

impl Awake {
    /// Awake while there is a `step`, by its title; free to sleep again without one.
    pub fn during(&mut self, step: Option<&str>) {
        match (step, self.held.is_some()) {
            (Some(title), false) if !self.cannot => self.hold(title),
            (None, true) => self.let_go(),
            _ => {}
        }
    }

    fn hold(&mut self, title: &str) {
        let why = format!("--why={title}");
        let ask = ["--what=sleep:handle-lid-switch", "--mode=block", "--who=Magvault", &why, "cat"];
        // `cat` ends when its input closes: at `let_go`, or when Magvault is gone.
        match Cmd::new("systemd-inhibit").args(ask).converse() {
            Ok(child) => self.held = Some(child),
            Err(e) => {
                self.cannot = true;
                crate::log::dbg("system", &format!("the computer may sleep during a step: {}", e.msg()));
            }
        }
    }

    fn let_go(&mut self) {
        let Some(mut child) = self.held.take() else { return };
        drop(child.stdin.take());
        // It has nothing left to do but end.
        let _ = child.wait();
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
        let mut a = Awake { held: None, cannot: true };
        a.during(Some("Pull CARD"));
        assert!(a.held.is_none(), "not tried again where it cannot be");
        // Any child that ends with its input stands in for systemd's here.
        a.held = Some(Cmd::new("cat").converse().unwrap());
        let id = a.held.as_ref().map(Child::id);
        a.during(Some("Pull CARD"));
        assert_eq!(a.held.as_ref().map(Child::id), id, "one for the whole step");
        a.during(None);
        assert!(a.held.is_none());
    }
}
