//! What serve remembers of the spools from one pass to the next: requests that wait for a
//! busy database, answered ones that could not be removed, and how often each program was
//! refused of late.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a request waits in its spool for a busy database before it is answered.
pub const HOLD_AT_MOST: Duration = Duration::from_secs(600);

/// What to do with a request the database was too busy to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wait {
    /// Held for the first time: leave it, and say so once.
    First,
    /// Held before, within [`HOLD_AT_MOST`]: leave it, quietly.
    Again,
    /// Busy for longer than that: answer it.
    GiveUp,
}

/// The requests left in their spool because the database was busy, with when each was
/// first held. A busy database is not the sender's fault: the
/// request waits, in its place, rather than being refused and lost. serve keeps one from
/// one pass to the next.
#[derive(Debug, Default)]
pub struct Held {
    busy: BTreeMap<PathBuf, Instant>,
    /// Requests answered that could not be removed (a folder with something in it, a
    /// program's folder closed to serve): never applied again, for as long as they stay.
    stuck: BTreeSet<PathBuf>,
    /// Each program's refusals in the minute that began then.
    refusals: BTreeMap<String, (Instant, usize)>,
}

/// The refusals of one program logged in a minute: a program must not fill the log.
pub(super) const REFUSALS_LOGGED: usize = 20;

/// Is one more refusal of a program logged?
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Say {
    Yes,
    /// The last of this minute.
    Last,
    No,
}

impl Held {
    pub(super) fn busy(&mut self, path: &Path, now: Instant, limit: Duration) -> Wait {
        match self.busy.get(path) {
            None => {
                self.busy.insert(path.to_path_buf(), now);
                Wait::First
            }
            Some(first) if now.duration_since(*first) < limit => Wait::Again,
            Some(_) => {
                self.busy.remove(path);
                Wait::GiveUp
            }
        }
    }

    /// The request was answered: it waits no longer.
    pub(super) fn done(&mut self, path: &Path) {
        self.busy.remove(path);
    }

    /// No request waits for the database.
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.busy.is_empty()
    }

    /// One more refusal of `sender` at `now`.
    pub(super) fn refusal(&mut self, sender: String, now: Instant) -> Say {
        let (since, n) = self.refusals.entry(sender).or_insert((now, 0));
        if now.duration_since(*since) >= Duration::from_secs(60) {
            (*since, *n) = (now, 0);
        }
        *n += 1;
        match (*n).cmp(&REFUSALS_LOGGED) {
            std::cmp::Ordering::Less => Say::Yes,
            std::cmp::Ordering::Equal => Say::Last,
            std::cmp::Ordering::Greater => Say::No,
        }
    }

    /// The answered request at `path` that is still there; `false` when that is known.
    pub(super) fn stays(&mut self, path: &Path) -> bool {
        self.stuck.insert(path.to_path_buf())
    }

    /// Was it answered before?
    pub(super) fn answered(&self, path: &Path) -> bool {
        self.stuck.contains(path)
    }

    /// Those removed by now: another of the same name is a new request.
    pub(super) fn forget_gone(&mut self) {
        self.stuck.retain(|p| std::fs::symlink_metadata(p).is_ok());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_is_refused_again_and_again_does_not_fill_the_log() {
        let (mut held, t) = (Held::default(), Instant::now());
        let mut say = |at: u64| held.refusal("uid:7".into(), t + Duration::from_secs(at));
        let said: Vec<Say> = (0..40).map(|_| say(0)).collect();
        assert_eq!(said.iter().filter(|s| **s != Say::No).count(), REFUSALS_LOGGED);
        assert_eq!(said[REFUSALS_LOGGED - 1], Say::Last);
        assert_eq!((say(59), say(60)), (Say::No, Say::Yes), "a minute later they are logged again");
    }

    #[test]
    fn a_held_request_waits_quietly_until_the_limit_then_is_answered() {
        let mut held = Held::default();
        let (a, b) = (Path::new("/s/a.req"), Path::new("/s/b.req"));
        let t = Instant::now();
        let limit = Duration::from_secs(600);
        assert_eq!(held.busy(a, t, limit), Wait::First);
        assert_eq!(held.busy(a, t + Duration::from_secs(599), limit), Wait::Again);
        assert_eq!(held.busy(b, t + Duration::from_secs(599), limit), Wait::First, "each request its own clock");
        assert_eq!(held.busy(a, t + limit, limit), Wait::GiveUp);
        assert_eq!(held.busy(a, t + limit, limit), Wait::First, "given up: a new start");
        held.done(b);
        assert_eq!(held.busy(b, t + limit, limit), Wait::First, "answered: forgotten");
    }
}
