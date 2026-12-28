//! The client's outbox (PLAN.md D41, D60): every change made in Logging on this client, one
//! file each (`magvault-outbox/1`) in the order made, written before the screen shows it. It
//! waits there without a server, is sent through the gate when there is one, and stays until
//! the client's copy of the catalogue has it. A change serve refused stays too, with the
//! reason, until a person sends it again or drops it.
//!
//! [`Outbox`] is the folder; [`Sender`] sends and hears back. What the screens show of it is
//! laid over the copy by `client::logging`.

use super::{state, Transport};
use crate::claims::{Claim, RENEW_EVERY};
use crate::cliplog::gate::{Asked, Standing, ASK_MOST, SEND_MOST};
use crate::config::ClientConfig;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::mag::store::LogMag;
use crate::projects::{next_request_seq, Request, RequestAction, Status};
use crate::textfile::{atomic_write, version_line, versioned};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const FORMAT: &str = "magvault-outbox/1";
const EXT: &str = "change";
/// Held while one program of this client sends.
const SENDING: &str = ".sending.lock";

/// This client's name as a logger (`magvault-logger/1`), once the server has said it.
const ME: &str = "logger.txt";
const ME_FORMAT: &str = "magvault-logger/1";

/// Where a change stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Not applied yet, as far as this client knows.
    Waiting,
    /// serve applied it at this time by the server's clock.
    Done(i64),
    /// serve's reason.
    Refused(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub seq: u64,
    /// The mag it is about: its id and its folder.
    pub mag: String,
    pub folder: String,
    pub state: State,
    pub request: Request,
}

impl Entry {
    fn render(&self) -> String {
        let state = match &self.state {
            State::Waiting => "waiting".to_string(),
            State::Done(at) => format!("applied {at}"),
            State::Refused(why) => format!("refused {}", why.replace(['\n', '\r'], " ")),
        };
        format!(
            "{}seq: {}\nmag: {}\nfolder: {}\nstate: {state}\n\n{}",
            version_line(FORMAT),
            self.seq,
            self.mag,
            self.folder,
            self.request.render()
        )
    }

    fn parse(text: &str) -> Result<Entry> {
        let (head, request) = versioned(text, FORMAT)
            .map_err(Error::new)?
            .split_once("\n\n")
            .ok_or_else(|| Error::new("it holds no request".to_string()))?;
        let kv = crate::textfile::parse_config(head);
        let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str()).unwrap_or_default();
        let (word, rest) = get("state").split_once(' ').unwrap_or((get("state"), ""));
        let state = match word {
            "waiting" => State::Waiting,
            "applied" => State::Done(rest.parse().ctx("no time in its state")?),
            "refused" => State::Refused(rest.to_string()),
            other => crate::bail!("unknown state {other:?}"),
        };
        Ok(Entry {
            seq: get("seq").parse().ctx("no number")?,
            mag: get("mag").to_string(),
            folder: get("folder").to_string(),
            state,
            request: Request::parse(request)?,
        })
    }

    /// Changes values, which only the logger the mag is reserved for may do; a note is only
    /// ever added.
    fn needs_claim(&self) -> bool {
        matches!(self.request.action, RequestAction::LogItems | RequestAction::LogMag)
    }
}

/// The folder; made with the first change.
#[derive(Debug, Clone)]
pub struct Outbox {
    dir: PathBuf,
}

impl Outbox {
    pub fn of(cc: &ClientConfig) -> Outbox {
        Outbox { dir: state::OUTBOX.at(cc) }
    }

    fn file(&self, seq: u64) -> PathBuf {
        self.dir.join(format!("{seq:012}.{EXT}"))
    }

    /// This key's label, as the server last said it; `None` before the first mag it reserved.
    ///
    /// # Errors
    /// The file is there and cannot be read.
    pub fn me(&self) -> Result<Option<String>> {
        let path = self.dir.join(ME);
        let what = || format!("cannot read {}", path.display());
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).ctx(what()),
        };
        let kv = crate::textfile::parse_config(versioned(&text, ME_FORMAT).map_err(Error::new).ctx(what())?);
        Ok(kv.into_iter().find(|(k, _)| k == "label").map(|(_, v)| v))
    }

    fn keep_me(&self, label: &str) -> Result<()> {
        if self.me()?.as_deref() == Some(label) {
            return Ok(());
        }
        atomic_write(&self.dir.join(ME), format!("{}label: {label}\n", version_line(ME_FORMAT)).as_bytes())
    }

    /// Every change, in the order made.
    ///
    /// # Errors
    /// One cannot be read: nothing is skipped, as it is somebody's work.
    pub fn entries(&self) -> Result<Vec<Entry>> {
        let what = || format!("cannot read {}", self.dir.display());
        let files = match std::fs::read_dir(&self.dir) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).ctx(what()),
        };
        let mut out = Vec::new();
        for f in files {
            let path = f.ctx(what())?.path();
            if path.extension().is_none_or(|e| e != EXT) {
                continue;
            }
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                // Another program of this client took it away meanwhile.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e).ctx(format!("cannot read {}", path.display())),
            };
            out.push(Entry::parse(&text).map_err(|e| Error::new(format!("{}: {}", path.display(), e.msg())))?);
        }
        out.sort_by_key(|e| e.seq);
        Ok(out)
    }

    /// Keep a change to `mag`, after the ones before it.
    pub fn add(&self, mag: &LogMag, r: &Request) -> Result<()> {
        std::fs::create_dir_all(&self.dir).ctx(format!("cannot create {}", self.dir.display()))?;
        self.put(&Entry {
            seq: next_request_seq(&self.dir)?,
            mag: mag.id.clone(),
            folder: mag.folder.clone(),
            state: State::Waiting,
            request: r.clone(),
        })
    }

    pub(crate) fn put(&self, e: &Entry) -> Result<()> {
        atomic_write(&self.file(e.seq), e.render().as_bytes())
    }

    /// Take a change away.
    pub fn drop_entry(&self, seq: u64) -> Result<()> {
        let path = self.file(seq);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).ctx(format!("cannot remove {}", path.display()))
            }
            _ => Ok(()),
        }
    }

    /// Send a refused change again: as a new request, after everything made since, for serve
    /// answers a request once.
    pub fn again(&self, e: &Entry) -> Result<()> {
        let request = Request { id: crate::util::uuid_v4()?, ..e.request.clone() };
        self.put(&Entry { seq: next_request_seq(&self.dir)?, state: State::Waiting, request, ..e.clone() })?;
        self.drop_entry(e.seq)
    }

    /// Take away what a copy of the catalogue built at `built_at` (server clock) has.
    pub fn settled(&self, built_at: i64) -> Result<()> {
        for e in self.entries()? {
            if matches!(e.state, State::Done(at) if at < built_at) {
                self.drop_entry(e.seq)?;
            }
        }
        Ok(())
    }

    /// The right to send, for one program at a time; `None` while another has it.
    fn sending(&self) -> Result<Option<File>> {
        let path = self.dir.join(SENDING);
        let what = format!("cannot use {}", path.display());
        let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).ctx(what.clone())?;
        match f.try_lock() {
            Ok(()) => Ok(Some(f)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(e).ctx(what),
        }
    }
}

/// What one turn of sending came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    /// Changes the server has not answered yet.
    pub waiting: usize,
    /// How many it applied, and what it refused, this turn.
    pub done: usize,
    pub refused: Vec<String>,
    /// Another logger has a mag these change: they will be refused.
    pub held: Option<Claim>,
    /// This key's label, once the server has said it.
    pub me: Option<String>,
}

/// Sends an outbox; one per run, as it remembers what it sent and claimed.
#[derive(Default)]
pub struct Sender {
    sent: BTreeSet<String>,
    /// When each mag was last claimed, by folder.
    claimed: BTreeMap<String, Instant>,
    me: Option<String>,
}

impl Sender {
    /// Send what waits and hear what became of it.
    ///
    /// # Errors
    /// The server cannot be reached, or does not take Logging from a client: everything stays.
    pub fn turn(&mut self, t: &Transport, outbox: &Outbox) -> Result<Turn> {
        let mut out = Turn::default();
        if !outbox.entries()?.iter().any(|e| e.state == State::Waiting) {
            return Ok(out);
        }
        // Read again once nobody else sends.
        let lock = outbox.sending()?;
        let waiting: Vec<Entry> = outbox.entries()?.into_iter().filter(|e| e.state == State::Waiting).collect();
        out.waiting = waiting.len();
        if lock.is_none() {
            return Ok(out);
        }
        let new: Vec<&Entry> = waiting.iter().filter(|e| !self.sent.contains(&e.request.id)).collect();
        for e in new.iter().filter(|e| e.needs_claim()) {
            out.held = self.claim(t, &e.folder)?.or(out.held);
        }
        if let Some(me) = &self.me {
            outbox.keep_me(me)?;
        }
        out.me = self.me.clone();
        for some in new.chunks(SEND_MOST) {
            t.log_send(&some.iter().map(|e| e.request.render()).collect::<String>())?;
            self.sent.extend(some.iter().map(|e| e.request.id.clone()));
        }
        for some in waiting.chunks(ASK_MOST) {
            let ids: Vec<&str> = some.iter().map(|e| e.request.id.as_str()).collect();
            let answers: BTreeMap<String, Standing> = t.log_answers(&ids)?.into_iter().collect();
            for e in some {
                self.heard(outbox, e, answers.get(&e.request.id), &mut out)?;
            }
        }
        Ok(out)
    }

    fn heard(&mut self, outbox: &Outbox, e: &Entry, answer: Option<&Standing>, out: &mut Turn) -> Result<()> {
        let (status, at, message) = match answer {
            Some(Standing::Answered { status, at, message }) => (*status, *at, message),
            Some(Standing::Waiting) => return Ok(()),
            Some(Standing::Unknown) | None => {
                // Never arrived: it goes with the next turn.
                self.sent.remove(&e.request.id);
                return Ok(());
            }
        };
        self.sent.remove(&e.request.id);
        out.waiting -= 1;
        if status != Status::Ok {
            out.refused.push(message.clone());
            return outbox.put(&Entry { state: State::Refused(message.clone()), ..e.clone() });
        }
        out.done += 1;
        if matches!(e.request.action, RequestAction::LogRelease | RequestAction::LogComplete) {
            self.claimed.remove(&e.folder);
        }
        if e.request.action == RequestAction::LogCard {
            // The mag card only: nothing of it is in the catalogue.
            return outbox.drop_entry(e.seq);
        }
        outbox.put(&Entry { state: State::Done(at), ..e.clone() })
    }

    /// Claim `folder`, or renew its claim when that is due: who else has it, if someone does.
    fn claim(&mut self, t: &Transport, folder: &str) -> Result<Option<Claim>> {
        let every = Duration::from_secs(RENEW_EVERY.unsigned_abs());
        if self.claimed.get(folder).is_some_and(|at| at.elapsed() < every) {
            return Ok(None);
        }
        match t.log_claim(folder) {
            Ok(Asked::Ours(me)) => {
                self.claimed.insert(folder.to_string(), Instant::now());
                self.me = Some(me);
                Ok(None)
            }
            Ok(Asked::Theirs(c)) => Ok(Some(c)),
            // No such mag, say: serve's answer to the change tells it.
            Err(e) if e.kind() == ErrorKind::Refused => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Keep the claim on a mag that is open, when this run made one.
    pub fn renew(&mut self, t: &Transport, folder: &str) -> Result<Option<Claim>> {
        if !self.claimed.contains_key(folder) {
            return Ok(None);
        }
        self.claim(t, folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipType, Value};

    const M: &str = "4f1c9a2e-0000-4000-8000-000000000001";

    fn outbox(name: &str) -> (PathBuf, Outbox, LogMag) {
        let dir = crate::testkit::scratch(name);
        let o = Outbox::of(&ClientConfig::for_tests(&dir));
        (dir, o, LogMag { id: M.into(), folder: crate::testkit::folder(M), ..LogMag::default() })
    }

    #[test]
    fn changes_are_kept_in_order_with_what_became_of_them() {
        let (dir, o, mag) = outbox("outbox-order");
        assert!(o.entries().unwrap().is_empty() && o.me().unwrap().is_none(), "no folder yet");
        let set = Request::log_items(vec![M.into()], vec![Value::Type(Some(ClipType::BRoll))]).unwrap();
        let note = Request::note_on_mag(M, "wind all day").unwrap();
        for r in [&set, &note, &set] {
            o.add(&mag, r).unwrap();
        }
        let all = o.entries().unwrap();
        assert_eq!(all.iter().map(|e| e.seq).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!((&all[0].request, &all[1].request, &all[0].folder), (&set, &note, &mag.folder));
        assert!(all[0].needs_claim() && !all[1].needs_claim());
        o.keep_me("dit-a").unwrap();
        assert_eq!((o.me().unwrap().as_deref(), o.entries().unwrap().len()), (Some("dit-a"), 3));
        // Applied at 100: it stays until a copy built after that.
        o.put(&Entry { state: State::Done(100), ..all[0].clone() }).unwrap();
        o.put(&Entry { state: State::Refused("no\nclip".into()), ..all[1].clone() }).unwrap();
        o.settled(100).unwrap();
        assert_eq!(o.entries().unwrap()[0].state, State::Done(100));
        o.settled(101).unwrap();
        let left = o.entries().unwrap();
        assert_eq!((left.len(), &left[0].state), (2, &State::Refused("no clip".into())));
        // Sent again it is a new request, after the others.
        o.again(&left[0]).unwrap();
        let left = o.entries().unwrap();
        assert_eq!((left.len(), left[1].seq, &left[1].state), (2, 4, &State::Waiting));
        assert_ne!(left[1].request.id, note.id);
        assert_eq!(left[1].request.logging().unwrap().text, note.logging().unwrap().text);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_said_and_never_skipped() {
        let (dir, o, mag) = outbox("outbox-bad");
        o.add(&mag, &Request::note_on_mag(M, "wind").unwrap()).unwrap();
        std::fs::write(o.file(2), "format: magvault-outbox/9\n").unwrap();
        assert!(o.entries().unwrap_err().msg().contains("000000000002.change"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn one_program_sends_at_a_time() {
        let (dir, o, mag) = outbox("outbox-lock");
        o.add(&mag, &Request::note_on_mag(M, "wind").unwrap()).unwrap();
        let held = o.sending().unwrap();
        assert!(held.is_some() && o.sending().unwrap().is_none());
        drop(held);
        // A program that another test starts at this moment holds the file until it runs.
        let free = || {
            (0..100).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(20));
                o.sending().unwrap().is_some()
            })
        };
        assert!(free());
        let _ = std::fs::remove_dir_all(dir);
    }
}
