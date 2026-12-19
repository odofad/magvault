//! The requests the server TUI sent to serve and waits for: one tracker for every screen
//! (maintainability audit 2026-12-19, A4).
//!
//! - A **batch** waits: one at a time. A new one while it waits is refused, with
//!   [`WAITING`], never written over.
//! - A request may be **kept** instead (the Zmag manager's quick `c`): it goes as the next
//!   batch once the one waiting is answered.
//! - A request may go **without waiting** (Logging's autosave): its answers are taken as
//!   they come, and the screen goes on meanwhile.
//!
//! Each has one timeout, the loop's `ANSWER_WAIT`. The tracker holds no files: the loop
//! asks it with a lookup of serve's answers, so its rules are tested without a terminal.

use crate::projects::{Outcome, Request};
use std::time::{Duration, Instant};

/// Why a request was not sent: the one before has no answer yet.
pub const WAITING: &str = "still waiting for serve's answer to the last request; nothing new was sent";

/// A batch sent and not answered yet.
#[derive(Debug, Clone)]
pub struct Pending {
    pub reqs: Vec<Request>,
    pub since: Instant,
    /// A refusal of the batch answered before this one (sent from what was kept): shown
    /// with this batch's answer, so it is not lost.
    pub before: Option<String>,
}

impl Pending {
    pub fn new(reqs: Vec<Request>) -> Pending {
        Pending { reqs, since: Instant::now(), before: None }
    }
}

#[derive(Debug, Default)]
pub struct Requests {
    /// The batch that waits.
    pub batch: Option<Pending>,
    /// Kept while the batch waits: the next batch, in order.
    kept: Vec<Request>,
    /// Sent without waiting: the request ids and when they went.
    unwaited: Vec<(String, Instant)>,
}

/// How the batch that waited ended.
#[derive(Debug, PartialEq)]
pub enum BatchEnd {
    /// Every request has its answer. `before`: a refusal of the batch before (see
    /// [`Pending::before`]).
    Answered { answers: Vec<Outcome>, before: Option<String> },
    /// No answer in time. What was kept is dropped too: it would go to a serve that
    /// does not answer.
    TimedOut,
}

/// What came back for the requests sent without waiting.
#[derive(Debug, PartialEq)]
pub enum UnwaitedEnd {
    /// Some (or all) answered: these, by request id. The rest still wait.
    Answers(Vec<(String, Outcome)>),
    /// None answered in time: none is waited for any more.
    TimedOut,
}

impl Requests {
    /// A batch waits for its answer.
    pub fn waiting(&self) -> bool {
        self.batch.is_some()
    }

    /// Requests sent without waiting have no answer yet.
    pub fn unwaited_open(&self) -> bool {
        !self.unwaited.is_empty()
    }

    /// A batch was sent; it waits from now.
    pub fn sent(&mut self, reqs: Vec<Request>, before: Option<String>) {
        self.batch = Some(Pending { before, ..Pending::new(reqs) });
    }

    /// Keep a request for the next batch; how many are kept now.
    pub fn keep(&mut self, r: Request) -> usize {
        self.kept.push(r);
        self.kept.len()
    }

    /// What was kept, to send now.
    pub fn take_kept(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.kept)
    }

    pub fn kept(&self) -> &[Request] {
        &self.kept
    }

    /// Requests sent without waiting, by id.
    pub fn sent_unwaited(&mut self, ids: Vec<String>, now: Instant) {
        self.unwaited.extend(ids.into_iter().map(|id| (id, now)));
    }

    /// The batch, once every answer is in or the time is up; `None` while it still waits
    /// (or nothing waits). `answer` looks up serve's answer to one request id.
    pub fn batch_end(
        &mut self,
        answer: impl Fn(&str) -> Option<Outcome>,
        now: Instant,
        wait: Duration,
    ) -> Option<BatchEnd> {
        let p = self.batch.as_ref()?;
        let answers: Vec<Option<Outcome>> = p.reqs.iter().map(|r| answer(&r.id)).collect();
        if answers.iter().all(Option::is_some) {
            let before = self.batch.take().and_then(|p| p.before);
            return Some(BatchEnd::Answered { answers: answers.into_iter().flatten().collect(), before });
        }
        if now.saturating_duration_since(p.since) > wait {
            self.batch = None;
            self.kept.clear();
            return Some(BatchEnd::TimedOut);
        }
        None
    }

    /// The answers to what was sent without waiting, as they come; after `wait` with none
    /// for the oldest, a time-out.
    pub fn unwaited_end(
        &mut self,
        answer: impl Fn(&str) -> Option<Outcome>,
        now: Instant,
        wait: Duration,
    ) -> Option<UnwaitedEnd> {
        let oldest = self.unwaited.first().map(|(_, at)| *at)?;
        let answers: Vec<(String, Outcome)> =
            self.unwaited.iter().filter_map(|(id, _)| answer(id).map(|o| (id.clone(), o))).collect();
        if answers.is_empty() {
            if now.saturating_duration_since(oldest) > wait {
                self.unwaited.clear();
                return Some(UnwaitedEnd::TimedOut);
            }
            return None;
        }
        self.unwaited.retain(|(id, _)| !answers.iter().any(|(a, _)| a == id));
        Some(UnwaitedEnd::Answers(answers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::RequestAction;
    use std::collections::HashMap;

    fn req() -> Request {
        Request::new(RequestAction::Close).unwrap()
    }

    fn ok(m: &str) -> Outcome {
        Outcome { ok: true, message: m.into(), project: String::new() }
    }

    const WAIT: Duration = Duration::from_secs(30);

    #[test]
    fn a_batch_ends_when_every_answer_is_in_with_the_refusal_before_it() {
        let mut t = Requests::default();
        let (a, b) = (req(), req());
        t.sent(vec![a.clone(), b.clone()], Some("x: refused".into()));
        let now = Instant::now();
        let mut answers = HashMap::new();
        answers.insert(a.id.clone(), ok("one"));
        assert_eq!(t.batch_end(|id| answers.get(id).cloned(), now, WAIT), None, "b has no answer yet");
        assert!(t.waiting());
        answers.insert(b.id.clone(), ok("two"));
        assert_eq!(
            t.batch_end(|id| answers.get(id).cloned(), now, WAIT),
            Some(BatchEnd::Answered { answers: vec![ok("one"), ok("two")], before: Some("x: refused".into()) })
        );
        assert!(!t.waiting());
        assert_eq!(t.batch_end(|_| None, now, WAIT), None, "nothing waits");
    }

    #[test]
    fn a_batch_times_out_and_drops_what_was_kept() {
        let mut t = Requests::default();
        t.sent(vec![req()], None);
        assert_eq!(t.keep(req()), 1);
        assert_eq!(t.keep(req()), 2);
        let late = Instant::now() + WAIT + Duration::from_secs(1);
        assert_eq!(t.batch_end(|_| None, late, WAIT), Some(BatchEnd::TimedOut));
        assert!(!t.waiting() && t.kept().is_empty());
    }

    #[test]
    fn what_was_kept_goes_in_order() {
        let mut t = Requests::default();
        let (a, b) = (req(), req());
        t.keep(a.clone());
        t.keep(b.clone());
        let ids: Vec<String> = t.take_kept().into_iter().map(|r| r.id).collect();
        assert_eq!(ids, [a.id, b.id]);
        assert!(t.kept().is_empty());
    }

    #[test]
    fn answers_to_what_went_without_waiting_come_as_they_arrive() {
        let mut t = Requests::default();
        let now = Instant::now();
        t.sent_unwaited(vec!["a".into(), "b".into()], now);
        assert!(t.unwaited_open() && !t.waiting(), "a batch may still be sent");
        assert_eq!(t.unwaited_end(|_| None, now, WAIT), None);
        let got = t.unwaited_end(|id| (id == "a").then(|| ok("saved")), now, WAIT);
        assert_eq!(got, Some(UnwaitedEnd::Answers(vec![("a".into(), ok("saved"))])));
        assert!(t.unwaited_open(), "b still waits");
        let late = now + WAIT + Duration::from_secs(1);
        assert_eq!(t.unwaited_end(|_| None, late, WAIT), Some(UnwaitedEnd::TimedOut));
        assert!(!t.unwaited_open());
        assert_eq!(t.unwaited_end(|_| None, late, WAIT), None);
    }
}
