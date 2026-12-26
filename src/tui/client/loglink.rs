//! The thread that sends what was logged on this client and fetches the server's catalogue, so
//! the screen never waits for the network. It runs as long as the TUI does: what was logged
//! offline goes out when the server answers again, whichever screen is shown.

use crate::client::outbox::{Outbox, Sender as Outgoing, State, Turn};
use crate::client::{logging, Transport};
use crate::config::ClientConfig;
use crate::error::Error;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// serve looks at its inboxes about as often.
const HEAR_EVERY: Duration = Duration::from_secs(1);
/// After a failure.
const TRY_AGAIN: Duration = Duration::from_secs(30);
/// While the Logging screen is shown.
const FETCH_EVERY: Duration = Duration::from_secs(120);
const IDLE: Duration = Duration::from_secs(3600);

/// What the TUI tells the thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// The Logging screen is shown, on this mag (its folder).
    Shown(Option<String>),
    Left,
    /// There is something in the outbox.
    Send,
}

/// What the thread tells the TUI.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Turn(Turn),
    /// The server was not reached, or takes no Logging: everything waits here.
    NotSent(String),
    Fetched(Result<(), String>),
}

/// The thread's state: what is due when.
pub(super) struct Link {
    cc: ClientConfig,
    t: Transport,
    outgoing: Outgoing,
    /// The mag shown; `None` while the screen is not.
    shown: Option<Option<String>>,
    send_at: Option<Instant>,
    fetch_at: Option<Instant>,
}

impl Link {
    /// `None` without a server.
    pub(super) fn new(cc: &ClientConfig) -> Option<Link> {
        let t = Transport::new(cc)?;
        // What an earlier run left goes out at once.
        let left = Outbox::of(cc).entries().is_ok_and(|v| v.iter().any(|e| e.state == State::Waiting));
        Some(Link {
            cc: cc.clone(),
            t,
            outgoing: Outgoing::default(),
            shown: None,
            send_at: left.then(Instant::now),
            fetch_at: None,
        })
    }

    /// Until the TUI has gone.
    pub(super) fn run(mut self, asks: &Receiver<Ask>, tell: &dyn Fn(Heard)) {
        loop {
            let next = [self.send_at, self.fetch_at].into_iter().flatten().min();
            let wait = next.map_or(IDLE, |at| at.saturating_duration_since(Instant::now()));
            match asks.recv_timeout(wait) {
                Ok(ask) => self.asked(ask),
                Err(RecvTimeoutError::Timeout) => self.due(tell),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn asked(&mut self, ask: Ask) {
        match ask {
            Ask::Shown(mag) => {
                if self.shown.is_none() {
                    self.fetch_at = Some(Instant::now());
                }
                self.shown = Some(mag);
            }
            Ask::Left => (self.shown, self.fetch_at) = (None, None),
            Ask::Send => self.send_at = Some(Instant::now()),
        }
    }

    /// Do what is due.
    pub(super) fn due(&mut self, tell: &dyn Fn(Heard)) {
        let now = Instant::now();
        if self.send_at.is_some_and(|at| at <= now) {
            let sent = self.outgoing.turn(&self.t, &Outbox::of(&self.cc));
            self.send_at = match &sent {
                Ok(t) if t.waiting == 0 => None,
                Ok(_) => Some(Instant::now() + HEAR_EVERY),
                Err(_) => Some(Instant::now() + TRY_AGAIN),
            };
            tell(sent.map_or_else(|e| Heard::NotSent(e.into_msg()), Heard::Turn));
        }
        if self.fetch_at.is_some_and(|at| at <= now) {
            let got = logging::fetch(&self.cc, &self.t).map_err(Error::into_msg);
            self.fetch_at = Some(Instant::now() + if got.is_ok() { FETCH_EVERY } else { TRY_AGAIN });
            tell(Heard::Fetched(got));
            self.renew(tell);
        }
    }

    /// The claim on the mag that is open does not run out under its logger.
    fn renew(&mut self, tell: &dyn Fn(Heard)) {
        let Some(Some(mag)) = &self.shown else { return };
        match self.outgoing.renew(&self.t, mag) {
            Ok(None) => {}
            Ok(held) => tell(Heard::Turn(Turn { held, ..Turn::default() })),
            Err(e) => crate::log::dbg("logging", &format!("the claim of {mag} is not renewed: {}", e.msg())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ServerLink;
    use crate::mag::store::LogMag;
    use std::cell::RefCell;

    #[test]
    fn what_was_left_is_sent_at_once_and_a_failure_is_tried_again_later() {
        let mut cc = ClientConfig::for_tests(&crate::testkit::scratch("tui-loglink"));
        assert!(Link::new(&cc).is_none(), "no server");
        cc.server = Some(ServerLink::Local {
            spool: cc.dir.join("spool"),
            results: cc.dir.join("results"),
            label: "dit-a".into(),
            config: None,
            exe: Some(cc.dir.join("no-such-gate")),
        });
        assert!(Link::new(&cc).unwrap().send_at.is_none(), "nothing to send");
        let id = "cce28b9f-0000-4000-8000-0000000000d2";
        let note = crate::projects::Request::note_on_mag(id, "wind").unwrap();
        Outbox::of(&cc).add(&LogMag { id: id.into(), ..LogMag::default() }, &note).unwrap();
        let mut link = Link::new(&cc).unwrap();
        let heard = RefCell::new(Vec::new());
        let tell = |h| heard.borrow_mut().push(h);
        link.due(&tell);
        assert!(matches!(heard.borrow().as_slice(), [Heard::NotSent(_)]), "{heard:?}");
        assert!(link.send_at.is_some_and(|at| at > Instant::now()));
        // The screen opens: the catalogue is fetched, and not again for another mag.
        link.asked(Ask::Shown(None));
        link.due(&tell);
        assert!(matches!(heard.borrow().as_slice(), [_, Heard::Fetched(Err(_))]), "{heard:?}");
        let next = link.fetch_at;
        link.asked(Ask::Shown(Some("20261201_a".into())));
        assert_eq!(link.fetch_at, next);
        link.asked(Ask::Left);
        assert!(link.fetch_at.is_none() && link.send_at.is_some(), "it still sends");
        assert_eq!(Outbox::of(&cc).entries().unwrap()[0].state, State::Waiting);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
