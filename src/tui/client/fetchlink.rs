//! The thread that fetches proxies into this client's cache (PLAN.md D41), so neither the
//! screen nor what is logged ever waits for a large file. It runs as long as the TUI does:
//! mirrored projects are kept current on any screen.

use crate::client::logging::mirrored;
use crate::client::proxies::{Fetcher, Step, Want};
use crate::config::ClientConfig;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// After a failure.
const TRY_AGAIN: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(3600);

/// What the TUI tells the thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Want(Want),
    /// This one does not play: fetch it whole again.
    Again(String),
    /// The catalogue's copy is new: other proxies may be mirrored.
    Catalogue,
}

/// What the thread tells the TUI.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Step(Step),
    /// The server was not reached, or the cache cannot be written.
    Stuck(String),
}

pub(super) struct Link {
    cc: ClientConfig,
    fetcher: Fetcher,
    /// Until the next step; [`IDLE`] when nothing is wanted.
    wait: Duration,
}

impl Link {
    /// `None` without a server.
    pub(super) fn new(cc: &ClientConfig) -> Option<Link> {
        Some(Link { cc: cc.clone(), fetcher: Fetcher::new(cc)?, wait: Duration::ZERO })
    }

    /// Until the TUI has gone.
    pub(super) fn run(mut self, asks: &Receiver<Ask>, tell: &dyn Fn(Heard)) {
        self.mirror(tell);
        loop {
            match asks.recv_timeout(self.wait) {
                Ok(ask) => self.asked(ask, tell),
                Err(RecvTimeoutError::Timeout) => self.due(tell),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn mirror(&mut self, tell: &dyn Fn(Heard)) {
        match mirrored(&self.cc) {
            Ok(all) => self.fetcher.catalogue(all),
            Err(e) => tell(Heard::Stuck(e.into_msg())),
        }
    }

    fn asked(&mut self, ask: Ask, tell: &dyn Fn(Heard)) {
        match ask {
            Ask::Want(w) => self.fetcher.want(w),
            Ask::Again(rel) => self.fetcher.again(&rel),
            Ask::Catalogue => self.mirror(tell),
        }
        self.wait = Duration::ZERO;
    }

    /// The next step.
    fn due(&mut self, tell: &dyn Fn(Heard)) {
        let step = self.fetcher.step();
        self.wait = match &step {
            Ok(Step::Idle) => IDLE,
            Ok(_) => Duration::ZERO,
            Err(_) => TRY_AGAIN,
        };
        tell(step.map_or_else(|e| Heard::Stuck(e.into_msg()), Heard::Step));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ServerLink;
    use std::sync::mpsc::channel;

    #[test]
    fn it_waits_when_nothing_is_wanted_and_tries_again_after_a_failure() {
        let mut cc = ClientConfig::for_tests(&crate::testkit::scratch("tui-fetchlink"));
        assert!(Link::new(&cc).is_none(), "no server");
        let nowhere = cc.dir.join("no-such-server");
        cc.server = Some(ServerLink::Local {
            spool: nowhere.clone(),
            results: nowhere.clone(),
            label: "dit-a".into(),
            config: Some(nowhere),
            exe: None,
        });
        let mut link = Link::new(&cc).unwrap();
        let (tx, rx) = channel();
        let tell = |h| tx.send(h).unwrap();
        link.due(&tell);
        link.due(&tell);
        assert!(matches!(rx.try_recv(), Ok(Heard::Step(Step::Went(_)))), "how full the cache is");
        assert_eq!((rx.try_recv(), link.wait), (Ok(Heard::Step(Step::Idle)), IDLE));
        link.asked(Ask::Want(Want { mag: vec!["db/a/1.mp4".into()], ..Want::default() }), &tell);
        assert_eq!(link.wait, Duration::ZERO);
        link.due(&tell);
        link.due(&tell);
        assert!(matches!(rx.try_iter().last(), Some(Heard::Stuck(_))) && link.wait == TRY_AGAIN);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
