//! The player ended by itself (docs/magplay-answers.md, D84): it is started again once for each
//! clip, on the same frame and paused. A second time on that clip, the clip is reported.

use super::*;

/// The clip the player may be started again on, and whether it was.
#[derive(Debug, Default)]
pub(super) struct Again {
    clip: String,
    pub(super) used: bool,
    /// The proxy and the frame to go back to.
    back: Option<(String, i64)>,
}

impl Again {
    /// Where proxy `rel` opens: the frame where the player ended on it, once, else its first.
    pub(super) fn back_to(&mut self, rel: &str) -> i64 {
        self.back.take().filter(|(of, _)| of == rel).map_or(0, |(_, frame)| frame)
    }
}

impl PlayLink {
    /// Another clip is selected: the count begins afresh, and so does a player that stays down.
    pub(super) fn another(&mut self, d: &mut Deck) {
        if self.clip.is_empty() || self.clip == self.again.clip {
            return;
        }
        self.again = Again { clip: self.clip.clone(), ..Again::default() };
        if d.running == Running::Stops {
            self.start(d);
        }
    }

    /// The player has gone, and Magvault did not ask for it.
    pub(super) fn ended(&mut self, app: &mut App, code: Option<i32>) -> Option<Out> {
        let l = &mut app.logbook;
        let d = &mut l.deck;
        if matches!(d.running, Running::No(_) | Running::Stops) {
            return None;
        }
        let ran = d.running == Running::Ready;
        let how = code.map_or("was stopped".to_string(), |c| format!("ended (exit {c})"));
        let (shown, frame) = (self.shows.clone(), d.at.frame);
        self.no(d, format!("it {how}"));
        if !ran {
            // It does not come up at all: that is not the clip's doing.
            return None;
        }
        if !self.again.used {
            self.start(d);
            d.again = shown.is_some() && self.player.is_some();
            (self.again.used, self.again.back) = (true, shown.map(|rel| (rel, frame)));
            return None;
        }
        let rel = shown?;
        d.running = Running::Stops;
        if self.trouble.insert(rel.clone(), Trouble::Reported) == Some(Trouble::Reported) {
            return None;
        }
        let clip = l.open.proxies.iter().find(|(_, r)| **r == rel).map(|(c, _)| c)?;
        let why = format!("frame {frame}: the player {how} on it, twice");
        Request::proxy_fault(clip, &why).ok().map(|r| Out::Tell(Box::new(r)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;
    use crate::tui::client::tests::{ch, key, press as type_};
    use crate::tui::logging::tests::clip_id;

    /// The player is killed, as by the system.
    fn kill(b: &mut Bench) {
        let pid = std::fs::read_to_string(b.cc.dir.join("pid")).unwrap();
        assert!(crate::sys::signal_process(pid.trim().parse().unwrap(), 9));
    }

    #[test]
    fn a_player_that_ends_comes_back_once_on_the_same_frame_and_paused() {
        let mut b = Bench::new("tui-play-again", Some(0));
        b.proxy(1, "");
        b.proxy(2, "");
        b.shows(1);
        b.until("it plays by itself", |b| b.deck().at.rate == 1);
        b.press(Press::Jump(4));
        b.until("it is at four seconds", |b| b.deck().at.frame == 100);
        let began = Instant::now();
        kill(&mut b);
        b.until("it is back", |b| b.deck().again && b.deck().at.frame == 100);
        assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
        b.link.tick(&mut b.app);
        assert_eq!((b.deck().at.rate, b.deck().running.clone()), (0, Running::Ready), "paused, and it stays so");
        // Any key takes the line away.
        type_(&mut b.app, &[ch('.')]);
        assert!(!b.deck().again);
        // A second time on this clip: it stays down, and the clip is reported.
        kill(&mut b);
        let out = b.until("it stays down", |b| b.deck().running == Running::Stops);
        let [Out::Tell(r)] = out.as_slice() else { panic!("{out:?}") };
        let body = r.logging().unwrap();
        assert_eq!(body.items, [clip_id(1)]);
        assert_eq!(body.text, "frame 100: the player was stopped on it, twice");
        b.press(Press::Toggle);
        b.link.tick(&mut b.app);
        assert_eq!(b.deck().running, Running::Stops);
        // The next clip has a player again, with a count of its own.
        type_(&mut b.app, &[key(KeyCode::Down)]);
        b.shows(2);
        b.until("the next one plays", |b| b.deck().at.rate == 1);
        kill(&mut b);
        b.until("and it comes back there too", |b| b.deck().again && b.deck().open.is_some());
        b.end();
    }

    #[test]
    fn a_player_that_does_not_come_up_is_not_the_clips_doing() {
        let mut b = Bench::new("tui-play-not-up", None);
        b.proxy(1, "");
        b.shows(1);
        b.link.how.program = "/no/such/magplay".into();
        kill(&mut b);
        b.until("there is none", |b| matches!(b.deck().running, Running::No(_)));
        assert!(!b.deck().again);
        assert_eq!(b.deck().running, Running::No("/no/such/magplay is not installed".into()));
        assert!(b.link.trouble.is_empty());
        b.end();
    }
}
