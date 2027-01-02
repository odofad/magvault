//! One spool pass for every queue serve reads: the admin's, the producers', and each client
//! key's.
//!
//! Each request file is read safely (a plain file with one link: [`read_request`]), ordered
//! by its `seq:` (D2), checked against what its queue lets its sender ask ([`allowed`]),
//! applied, logged with its [`Sender`], answered, and removed. A failed answer is logged.
//!
//! Who sent a request comes from the queue it was in, and for a local account from the
//! file's owner; never from the request's content (PLAN D42).

use super::action::{Group, RequestAction};
use super::askers::Asker;
pub use super::held::{Held, HOLD_AT_MOST};
use super::held::{Say, Wait, REFUSALS_LOGGED};
use super::request::{render_outcome, Outcome, Request, Status};
use super::sender::Sender;
use super::{is_admin, own_uid, user_name};
use crate::access::{came::Came, User};
use crate::config::Config;
use crate::db::Db;
use crate::error::ErrorKind;
use crate::layout::{
    ClientRequests, Folder, ADMIN_ANSWERS, ADMIN_SPOOL, CLIENT_SPOOL, PRODUCER_ANSWERS, PRODUCER_SPOOL, SHARED_FILE,
};
use crate::log::Log;
use crate::textfile::atomic_write_mode;
use std::cell::{Cell, RefCell};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A queue serve reads, which decides what its sender may ask and where the answer goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Queue<'a> {
    Admin,
    Producer,
    /// A client key's requests: its Logging (D41), and `requirements` (the Job card) from a
    /// producer key. It has no other queue: its Library requests went with D35, and a
    /// `library/` folder a client uploads is never read.
    Client(&'a str),
    /// A program's requests for cold mags (`mag-pull`), and nothing else.
    Pulls(&'a Asker),
}

/// The most of a program's requests taken in one pass: more wait for the next.
const PROGRAM_TURN: usize = 40;

impl Queue<'_> {
    /// The log module of a request that cannot even be read.
    fn module(self) -> &'static str {
        match self {
            Queue::Pulls(_) => "zmag",
            _ => "project",
        }
    }

    /// How many of its requests one pass takes.
    fn turn(self) -> usize {
        match self {
            Queue::Pulls(_) => PROGRAM_TURN,
            _ => usize::MAX,
        }
    }

    /// Who sent the request file `owner` owns; `people` are those with access here.
    fn sender(self, owner: u32, people: &[User]) -> std::result::Result<Sender, String> {
        match self {
            Queue::Client(label) => {
                Ok(Sender::Client { label: label.into(), came: Came::by_account(people, owner, label) })
            }
            Queue::Pulls(Asker { sender: Sender::Program { uid, name }, .. }) if *uid != owner => {
                Err(format!("the request file is not {name}'s own"))
            }
            Queue::Pulls(asker) => Ok(asker.sender.clone()),
            Queue::Admin if is_admin(owner, own_uid()) => Ok(Sender::Admin { uid: owner, name: user_name(owner) }),
            Queue::Admin | Queue::Producer => Ok(Sender::Producer { uid: owner, name: user_name(owner) }),
        }
    }
}

/// A Job card change by a client key: its lines in the log say so.
fn is_job_card(queue: Queue, r: &Request) -> bool {
    matches!(queue, Queue::Client(_)) && r.action == RequestAction::Requirements
}

/// A request turned away before it is applied: what its sender reads, and the WARN line.
struct Refusal {
    message: String,
    log: Option<String>,
}

/// Is this request the admin's only? A cold mag that a person asked back is the exception
/// (PLAN.md D66): anybody here may take that request back.
fn admins(db: &Db, r: &Request) -> bool {
    // A request that cannot be read is the admin's.
    let persons = |id: &str| matches!(crate::zmag::asks::by_person(db, id), Ok(true));
    match (r.action, r.zmag()) {
        (RequestAction::PullCancel, Ok(b)) if persons(&b.pull) => false,
        _ => r.action.is_admin_only(),
    }
}

/// What a queue lets its sender ask: the rules as data, one place (the admin's actions from
/// the admin's own spool only, S2; the Job card's requirements from a producer key).
fn allowed(db: &Db, queue: Queue, sender: &Sender, r: &Request, producers: &[String]) -> Result<(), Refusal> {
    match queue {
        Queue::Admin | Queue::Producer if !matches!(sender, Sender::Admin { .. }) && admins(db, r) => {
            let why = super::apply::not_admin(r.action);
            Err(Refusal { message: why.into(), log: Some(format!("{} by {sender} refused: {why}", r.action)) })
        }
        Queue::Admin | Queue::Producer => Ok(()),
        Queue::Pulls(asker) => {
            let other = "a program asks for cold mags (mag-pull) and nothing else".to_string();
            let no = if r.action == RequestAction::MagPull { asker.refused.clone() } else { Some(other) };
            match no {
                Some(why) => {
                    Err(Refusal { log: Some(format!("{} by {sender} refused: {why}", r.action)), message: why })
                }
                None => Ok(()),
            }
        }
        Queue::Client(_) if r.action == RequestAction::LogImport => {
            Err(Refusal { message: "a whole import is applied on the server (`y` takes a clip's)".into(), log: None })
        }
        Queue::Client(_) if r.action.group() == Group::Logging => Ok(()),
        Queue::Client(_) if r.action != RequestAction::Requirements => {
            Err(Refusal { message: "a client key logs clips and changes the Job card, nothing else".into(), log: None })
        }
        Queue::Client(_) => match sender {
            Sender::Client { label, .. } if producers.contains(label) => Ok(()),
            Sender::Client { label, .. } => Err(Refusal {
                message: format!("the key {label} is not a producer key; the Job card is read-only for it"),
                log: Some(format!("Job card by {sender} refused: not a producer key")),
            }),
            _ => Err(Refusal { message: "the Job card comes from a client key".into(), log: None }),
        },
    }
}

/// Where a queue's answers go: `<answers>/<id>.result`, with a mode, for the admin, the
/// producers and the programs; the key's folder in `<answers>` for a client key, where the
/// gate waits.
enum Answers<'a> {
    Local(&'a Path, u32),
    Client { requests: &'a ClientRequests, results: &'a Path, label: &'a str },
}

impl Answers<'_> {
    fn write(&self, stem: &str, outcome: &Outcome, log: &Log) {
        if !crate::util::uuid_ok(stem) {
            return;
        }
        let (path, mode) = match self {
            Answers::Local(dir, mode) => (dir.join(format!("{stem}.result")), *mode),
            Answers::Client { requests, results, label } => {
                let dir = results.join(label);
                if let Err(e) = crate::event_folder::mkdir_mode(&dir, crate::layout::CLIENT_ANSWERS_MODE) {
                    log.error("project", &format!("no answer to {stem}: {}", e.msg()), &[]);
                    return;
                }
                (dir.join(requests.answer_name(stem)), SHARED_FILE)
            }
        };
        if let Err(e) = atomic_write_mode(&path, render_outcome(outcome).as_bytes(), mode) {
            log.error("project", &format!("cannot write the answer to request {stem}: {}", e.msg()), &[]);
        }
    }
}

/// The largest request file read; the longest list of clips is far below it.
const REQUEST_MAX: u64 = 4 << 20;

/// A request file read safely: a plain file with one link (not a symlink, not a hard link
/// to someone else's file), its owner from the file that was opened. The reason is kept
/// when it cannot be read (it was "not a magvault-request/1 file" in the client queues).
fn read_request(path: &Path) -> std::result::Result<(u32, String), String> {
    use std::io::Read;
    let named = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !named.file_type().is_file() {
        return Err("not a plain request file (a link or a folder); refused".into());
    }
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let open = f.metadata().map_err(|e| e.to_string())?;
    let same = (named.dev(), named.ino()) == (open.dev(), open.ino());
    if !same || open.nlink() != 1 {
        return Err("not a plain request file (a link); refused".into());
    }
    if open.len() > REQUEST_MAX {
        return Err("larger than a request can be; refused".into());
    }
    let mut text = String::new();
    f.take(REQUEST_MAX).read_to_string(&mut text).map_err(|e| format!("cannot read it: {e}"))?;
    Ok((open.uid(), text))
}

/// One request file, read once.
struct Queued {
    path: PathBuf,
    stem: String,
    read: std::result::Result<(u32, String), String>,
    /// Its `seq:` (D2), when it has one and can be read.
    seq: Option<u64>,
    mtime: i64,
}

/// A queue's request files, each read once, in the order serve applies them: by `seq:`
/// (D2), then those without one, oldest first, then by name. `most`: how many are read.
fn queued(dir: &Path, most: usize) -> Vec<Queued> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Queued> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "req"))
        .take(most)
        .map(|path| {
            let read = read_request(&path);
            let seq = read.as_ref().ok().and_then(|(_, t)| Request::parse(t).ok()).and_then(|r| r.seq);
            let mtime = std::fs::symlink_metadata(&path).map(|m| m.mtime()).unwrap_or(i64::MAX);
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            Queued { path, stem, read, seq, mtime }
        })
        .collect();
    out.sort_by(|a, b| (a.seq.is_none(), a.seq, a.mtime, &a.path).cmp(&(b.seq.is_none(), b.seq, b.mtime, &b.path)));
    out
}

/// What one pass needs.
struct Pass<'a> {
    cfg: &'a Config,
    db: &'a Db,
    log: &'a Log,
    /// The producer keys (`producer_keys` in magvault.conf), for the Job card; why not, when
    /// magvault.conf cannot be read.
    producers: crate::error::Result<Vec<String>>,
    /// The people and computers with access, for the names in the records.
    people: Vec<User>,
    /// A request waits for a busy database: the rest of this pass waits too, in order.
    busy: Cell<bool>,
    held: RefCell<&'a mut Held>,
}

impl Pass<'_> {
    fn new<'a>(
        cfg: &'a Config,
        db: &'a Db,
        log: &'a Log,
        producers: crate::error::Result<Vec<String>>,
        held: &'a mut Held,
    ) -> Pass<'a> {
        let people = crate::access::read(&cfg.dir).unwrap_or_else(|e| {
            // Nobody can come in then either; a request that waits names its computer.
            log.debug("system", &format!("who has access is not known: {}", e.msg()));
            Vec::new()
        });
        Pass { cfg, db, log, producers, people, busy: Cell::new(false), held: RefCell::new(held) }
    }

    /// Every request of one queue: read, checked, applied, logged, answered, removed. One
    /// that waits for a busy database stays, and so do the ones after it (D2's order).
    fn run(&self, dir: &Path, queue: Queue, answers: &Answers) -> usize {
        let mut n = 0;
        self.held.borrow_mut().forget_gone();
        for q in queued(dir, queue.turn()) {
            if self.busy.get() {
                break;
            }
            if self.held.borrow().answered(&q.path) {
                continue;
            }
            let Some(outcome) = self.one(&q, queue) else {
                self.busy.set(true);
                break;
            };
            self.held.borrow_mut().done(&q.path);
            answers.write(&q.stem, &outcome, self.log);
            // A folder in its place goes too, when it is empty.
            let gone = std::fs::remove_file(&q.path).or_else(|_| std::fs::remove_dir(&q.path));
            if let (Err(e), true) = (gone, self.held.borrow_mut().stays(&q.path)) {
                let shown = q.path.display();
                self.log.warn(queue.module(), &format!("{shown} is answered and cannot be removed: {e}; remove it"));
            }
            n += 1;
        }
        n
    }

    /// The answer to one request; `None` while it waits for a busy database.
    fn one(&self, q: &Queued, queue: Queue) -> Option<Outcome> {
        self.decide(q, queue, Instant::now(), HOLD_AT_MOST)
    }

    fn decide(&self, q: &Queued, queue: Queue, now: Instant, limit: Duration) -> Option<Outcome> {
        let refused = |message: String, project: &str| Outcome::refused(message, project.into());
        let (r, sender) = match self.read(q, queue) {
            Ok(read) => read,
            Err(why) => return Some(refused(why, "")),
        };
        let producers = match self.producers(queue, &sender, &r) {
            Ok(p) => p,
            Err(failed) => return Some(failed),
        };
        if let Err(no) = allowed(self.db, queue, &sender, &r, producers) {
            if let Some(line) = &no.log {
                self.say_refused(queue, r.action.module(), line);
            }
            return Some(refused(no.message, r.project_id()));
        }
        // The Job card says so in its lines; the others name their action.
        let head = if is_job_card(queue, &r) { "Job card".to_string() } else { r.action.to_string() };
        let (by, id) = (sender.to_string(), sender.id());
        match super::apply(self.cfg, self.db, self.log, &r, super::Who { by: &by, id: &id }) {
            Ok((message, project)) => {
                let line = format!("{head} by {sender}: {message}");
                // The Logging screen saves every value as it is set: debug only.
                if r.action == RequestAction::LogItems {
                    self.log.debug(r.action.module(), &line);
                } else {
                    self.log.info(r.action.module(), &line);
                }
                Some(Outcome::done(message, project))
            }
            Err(e) if e.kind() == ErrorKind::Busy => {
                self.wait(&q.path, &r, &format!("{head} by {sender}"), &e, now, limit)
            }
            Err(e) => {
                let o = Outcome::not_done(&e, r.project_id().into());
                let line = format!("{head} by {sender} {}", o.said());
                // Not the sender's fault: an ERROR, for the admin to look at.
                if o.status == Status::Failed {
                    self.log.error(r.action.module(), &line, &[]);
                } else {
                    self.say_refused(queue, r.action.module(), &line);
                }
                Some(o)
            }
        }
    }

    /// A refusal, in the log: every one but a program's that sends too many of them.
    fn say_refused(&self, queue: Queue, module: &'static str, line: &str) {
        let Queue::Pulls(asker) = queue else { return self.log.warn(module, line) };
        let say = self.held.borrow_mut().refusal(asker.sender.to_string(), Instant::now());
        if say != Say::No {
            self.log.warn(module, line);
        }
        if say == Say::Last {
            let much = format!("{REFUSALS_LOGGED} refusals in a minute: more of them are not logged");
            self.log.warn(module, &format!("{}: {much}", asker.sender));
        }
    }

    /// The request and who sent it, or why it is refused unread.
    fn read(&self, q: &Queued, queue: Queue) -> std::result::Result<(Request, Sender), String> {
        let warn = |why: &str| {
            let from = if let Queue::Pulls(asker) = queue { format!(" from {}", asker.sender) } else { String::new() };
            self.say_refused(queue, queue.module(), &format!("request {}{from} refused: {why}", q.stem));
        };
        let (owner, text) = q.read.as_ref().map_err(|why| {
            warn(why);
            why.clone()
        })?;
        let read = Request::parse(text).map_err(|e| format!("bad request: {e}")).and_then(|r| {
            if r.id != q.stem {
                return Err("request_id does not match the file name".into());
            }
            Ok((r, queue.sender(*owner, &self.people)?))
        });
        // A program's every refusal is in the log (docs/app-access.md §10b).
        if let (Err(why), Queue::Pulls(_)) = (&read, queue) {
            warn(why);
        }
        read
    }

    /// The producer keys, for the Job card's rule. When magvault.conf cannot be read, a Job
    /// card request is answered as failed (not the sender's fault; it can be sent again).
    fn producers(&self, queue: Queue, sender: &Sender, r: &Request) -> std::result::Result<&[String], Outcome> {
        match (&self.producers, queue) {
            (Ok(p), _) => Ok(p.as_slice()),
            (Err(e), Queue::Client(_)) if is_job_card(queue, r) => {
                let why = format!("the producer keys cannot be read: {}", e.msg());
                self.log.error(r.action.module(), &format!("Job card by {sender} failed: {why}"), &[]);
                Err(Outcome { status: Status::Failed, message: why, project: r.project_id().into() })
            }
            (Err(_), _) => Ok(&[]),
        }
    }

    /// A request the database was too busy for: `None` while it waits (one WARN, the
    /// first time), its answer once it has waited `limit`.
    fn wait(
        &self,
        path: &Path,
        r: &Request,
        who: &str,
        e: &crate::error::Error,
        now: Instant,
        limit: Duration,
    ) -> Option<Outcome> {
        let module = r.action.module();
        match self.held.borrow_mut().busy(path, now, limit) {
            Wait::First => {
                self.log.warn(module, &format!("{who} waits: {}; it is tried again on the next pass", e.msg()));
                None
            }
            Wait::Again => None,
            Wait::GiveUp => {
                let mins = limit.as_secs() / 60;
                let why = format!(
                    "{}; the database stayed busy for {mins} minutes, nothing was changed; send it again",
                    e.msg()
                );
                self.log.error(module, &format!("{who} failed: {why}"), &[]);
                Some(Outcome { status: Status::Failed, message: why, project: r.project_id().into() })
            }
        }
    }
}

/// The local queues, in the order they are applied, with where each is answered.
const LOCAL: [(Folder, Queue<'static>, Folder); 2] =
    [(ADMIN_SPOOL, Queue::Admin, ADMIN_ANSWERS), (PRODUCER_SPOOL, Queue::Producer, PRODUCER_ANSWERS)];

/// `serve`: the admin's spool, then the producers', each in order. Returns how many were
/// handled.
pub fn apply_local(cfg: &Config, db: &Db, log: &Log, held: &mut Held) -> usize {
    let pass = Pass::new(cfg, db, log, Ok(Vec::new()), held);
    let run = |(from, queue, to): (Folder, Queue, Folder)| {
        pass.run(&from.at(cfg), queue, &Answers::Local(&to.at(cfg), SHARED_FILE))
    };
    LOCAL.into_iter().map(run).sum()
}

/// `serve`: every client key's requests, each key's in order, answered in `results`.
pub fn apply_clients(
    cfg: &Config,
    db: &Db,
    log: &Log,
    (requests, results): (&ClientRequests, &Path),
    held: &mut Held,
) -> usize {
    let Ok(clients) = std::fs::read_dir(requests.root()) else { return 0 };
    let pass = Pass::new(cfg, db, log, super::producer_keys(cfg), held);
    let mut n = 0;
    for c in clients.flatten() {
        let label = c.file_name().to_string_lossy().into_owned();
        // In the inbox a program's own folder may stand beside the clients' (D36).
        let programs = matches!(requests, ClientRequests::Inbox(_)) && super::askers::is_programs(&c.path());
        if !crate::gate::client_label(&label) || programs {
            continue;
        }
        let answers = Answers::Client { requests, results, label: &label };
        n += pass.run(&requests.folder(&label), Queue::Client(&label), &answers);
        if pass.busy.get() {
            break;
        }
    }
    n
}

/// A program that closed its folder in the inbox, and one whose folder is open again: said
/// once each (the health file says it for as long as it lasts).
fn say_inboxes(cfg: &Config, log: &Log, held: &mut Held) {
    let (closed, opened) = held.inboxes(super::askers::closed_to_serve(cfg));
    for name in closed {
        log.warn(
            "readers",
            &format!(
                "{name} closed its folder in the inbox, so serve cannot read its requests; \
                 Access (k), then s, sets it right"
            ),
        );
    }
    for name in opened {
        log.info("readers", &format!("serve can read the requests of {name} again"));
    }
}

/// How long a client's answers are kept: a client that was away for less finds them.
const KEEP_ANSWERS: i64 = 30 * 86_400;

/// Once a day: old answers to the client keys' requests go. The answers to their uploads
/// (`<mag folder>.result`) stay.
pub fn prune_answers(cfg: &Config, now: i64) {
    let Ok(keys) = std::fs::read_dir(crate::layout::CLIENT_ANSWERS.at(cfg)) else { return };
    let answer = |name: &str| name.strip_suffix(".result").is_some_and(crate::util::uuid_ok);
    for key in keys.flatten().filter(|k| k.path().is_dir()) {
        crate::textfile::remove_old(&key.path(), KEEP_ANSWERS, now, answer);
    }
}

/// `serve`: what programs ask for (D36), each program's in its own folder.
pub fn apply_programs(cfg: &Config, db: &Db, log: &Log, held: &mut Held) -> usize {
    let (askers, unread) = super::askers::asking(cfg);
    let file = crate::keys::reader::path(&cfg.dir);
    match unread {
        // Said once, as for a busy database.
        Some(e) if held.busy(&file, Instant::now(), Duration::MAX) == Wait::First => {
            log.warn("readers", &format!("the reader keys' requests wait: {}", e.msg()));
        }
        Some(_) => {}
        None => held.done(&file),
    }
    say_inboxes(cfg, log, held);
    for (who, n) in held.left_out(Instant::now()) {
        log.warn(
            "zmag",
            &format!("{who}: {refusals} in that minute not logged", refusals = crate::util::count(n, "more refusal")),
        );
    }
    let pass = Pass::new(cfg, db, log, Ok(Vec::new()), held);
    askers.iter().map(|a| pass.run(&a.inbox, Queue::Pulls(a), &Answers::Local(&a.answers, a.mode))).sum()
}

/// `serve`, once, as the event folder takes over (PLAN D42): what still waits in the old
/// folders, answered in the new ones. The clients' old request folders go with it: a client
/// can upload files there, and from now on an upload is never a request.
pub fn apply_left_behind(cfg: &Config, db: &Db, log: &Log) -> usize {
    let mut held = Held::default();
    let mut n = 0;
    {
        let pass = Pass::new(cfg, db, log, Ok(Vec::new()), &mut held);
        for (from, queue, to) in LOCAL {
            if let Some(old) = from.before(cfg) {
                n += pass.run(&old, queue, &Answers::Local(&to.at(cfg), SHARED_FILE));
            }
        }
    }
    let old = ClientRequests::Spool(CLIENT_SPOOL.at(cfg));
    let results = crate::layout::CLIENT_ANSWERS.at(cfg);
    n += apply_clients(cfg, db, log, (&old, &results), &mut held);
    let Ok(clients) = std::fs::read_dir(old.root()) else { return n };
    for c in clients.flatten() {
        let dir = old.folder(&c.file_name().to_string_lossy());
        // Never read again: what cannot be removed here does nothing there.
        let _ = std::fs::remove_file(dir.join(super::SEQ_FILE));
        // Most clients have no such folder; one with something in it stays, unread.
        let _ = std::fs::remove_dir(&dir);
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anybody_here_asks_for_a_cold_mag_and_takes_a_persons_request_back() {
        use crate::library::store::{ask_pull, open_pulls};
        let s = crate::testkit::server("spool-persons");
        let (p, m) = ("cce28b9f-0000-4000-8000-0000000000f1", "cce28b9f-0000-4000-8000-0000000000f2");
        crate::testkit::project(&s.db, p, "Bamba", crate::projects::Kind::Real, None);
        crate::testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
        let anna = Sender::Producer { uid: 1001, name: "anna".into() };
        let may = |queue: Queue, who: &Sender, r: &Request| allowed(&s.db, queue, who, r, &[]).is_ok();
        assert!(may(Queue::Producer, &anna, &Request::mag_pull(m, "").unwrap()));
        assert!(!may(Queue::Producer, &anna, &Request::on_mag(RequestAction::MagEvict, m).unwrap()));
        let client = Sender::Client { label: "dit-a".into(), came: None };
        assert!(!may(Queue::Client("dit-a"), &client, &Request::mag_pull(m, "").unwrap()), "not a client key");
        let (theirs, programs) = ("cce28b9f-0000-4000-8000-0000000000e1", "cce28b9f-0000-4000-8000-0000000000e2");
        ask_pull(&s.db, theirs, m, "naledi", "", "t").unwrap();
        ask_pull(&s.db, programs, m, "program speciesnet", "", "t").unwrap();
        assert_eq!(open_pulls(&s.db).unwrap().len(), 2);
        assert!(may(Queue::Producer, &anna, &Request::pull_cancel(theirs).unwrap()));
        assert!(!may(Queue::Producer, &anna, &Request::pull_cancel(programs).unwrap()), "the admin's");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn requests_are_ordered_by_seq_then_age_then_name_reading_each_once() {
        let d = crate::testkit::scratch("spool-order");
        let write = |name: &str, seq: Option<u64>| {
            let mut r = Request::new(RequestAction::EncoderPause).unwrap();
            r.seq = seq;
            std::fs::write(d.join(format!("{name}.req")), r.render()).unwrap();
        };
        write("a", None);
        write("b", Some(3));
        write("c", Some(1));
        write("d", Some(1));
        write("e", Some(2));
        std::fs::write(d.join("f.req"), "not a request\n").unwrap();
        let names: Vec<String> = queued(&d, usize::MAX).into_iter().map(|q| q.stem).collect();
        assert_eq!(&names[..4], ["c", "d", "e", "b"]);
        let mut rest = names[4..].to_vec();
        rest.sort();
        assert_eq!(rest, ["a", "f"], "then those without a seq");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_library_request_a_client_uploads_is_never_read() {
        // A client key may upload any file into its spool (rrsync -wo); exports and sorting
        // are the admin's (D35), so serve reads no `library/` folder there.
        let s = crate::testkit::server("spool-client-library");
        let (spool, results) = (s.root.join("gate/spool"), s.root.join("gate/results"));
        let lib = spool.join("dit-a").join("library");
        std::fs::create_dir_all(&lib).unwrap();
        let p = crate::projects::store::UNASSIGNED_ID;
        let r = Request::export_create("cce28b9f-0000-4000-8000-0000000000f3", p, "Stolen").unwrap();
        std::fs::write(lib.join(format!("{}.req", r.id)), r.render()).unwrap();
        let log = Log::new(&s.root.join("logs"));
        assert_eq!(
            apply_clients(&s.cfg, &s.db, &log, (&ClientRequests::Spool(spool), &results), &mut Held::default()),
            0
        );
        assert!(crate::library::store::names(&s.db).unwrap().is_empty(), "no export made");
        assert!(lib.join(format!("{}.req", r.id)).exists(), "left alone, unread");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_request_that_cannot_be_removed_is_answered_and_logged_once() {
        let s = crate::testkit::server("spool-stuck");
        let (spool, results) = (s.root.join("gate/spool"), s.root.join("gate/results"));
        let a = "cce28b9f-0000-4000-8000-0000000000f1";
        let dir = spool.join("dit-a").join(crate::layout::JOBCARD).join(format!("{a}.req"));
        std::fs::create_dir_all(dir.join("in it")).unwrap();
        let mut held = Held::default();
        let requests = ClientRequests::Spool(spool);
        let mut pass = || apply_clients(&s.cfg, &s.db, &s.log, (&requests, &results), &mut held);
        assert_eq!((pass(), pass(), pass()), (1, 0, 0));
        let log = crate::testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(log.matches("cannot be removed").count(), 1, "{log}");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(pass(), 0);
        std::fs::create_dir(&dir).unwrap();
        assert_eq!(pass(), 1, "a new one of that name is read");
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_link_or_a_folder_in_a_client_queue_is_refused_with_its_reason_and_answered() {
        let s = crate::testkit::server("spool-client-links");
        let (spool, results) = (s.root.join("gate/spool"), s.root.join("gate/results"));
        let lib = spool.join("dit-a").join(crate::layout::JOBCARD);
        std::fs::create_dir_all(&lib).unwrap();
        let outside = s.root.join("secret.txt");
        std::fs::write(&outside, "format: magvault-request/1\n").unwrap();
        let (a, b) = ("cce28b9f-0000-4000-8000-0000000000f1", "cce28b9f-0000-4000-8000-0000000000f2");
        std::os::unix::fs::symlink(&outside, lib.join(format!("{a}.req"))).unwrap();
        std::fs::create_dir(lib.join(format!("{b}.req"))).unwrap();
        let logs = s.root.join("logs");
        let log = Log::new(&logs);
        assert_eq!(
            apply_clients(&s.cfg, &s.db, &log, (&ClientRequests::Spool(spool), &results), &mut Held::default()),
            2
        );
        for id in [a, b] {
            let answer = std::fs::read_to_string(results.join("dit-a").join(format!("jobcard-{id}.result"))).unwrap();
            assert!(answer.contains("status: refused") && answer.contains("not a plain request file"), "{answer}");
        }
        assert!(std::fs::read_dir(&lib).unwrap().next().is_none(), "both removed");
        assert!(outside.exists(), "the link's target is left alone");
        let text = crate::testkit::log_text(&logs);
        assert_eq!(
            text.lines().filter(|l| l.contains("  WARN   project ") && l.contains("refused")).count(),
            2,
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_request_busy_past_the_limit_is_answered_failed_with_an_error_line() {
        let s = crate::testkit::server("spool-give-up");
        let logs = s.root.join("logs");
        let log = Log::new(&logs);
        let mut held = Held::default();
        let pass = Pass::new(&s.cfg, &s.db, &log, Ok(Vec::new()), &mut held);
        let r = Request::new(RequestAction::EncoderPause).unwrap();
        let e = crate::error::Error::with(ErrorKind::Busy, "database is locked");
        let (path, t) = (Path::new("/s/a.req"), Instant::now());
        assert_eq!(pass.wait(path, &r, "encoder-pause by odofad", &e, t, HOLD_AT_MOST), None);
        let o = pass.wait(path, &r, "encoder-pause by odofad", &e, t + HOLD_AT_MOST, HOLD_AT_MOST).unwrap();
        assert_eq!(o.status, Status::Failed);
        assert!(o.message.starts_with("database is locked; the database stayed busy for 10 minutes"), "{}", o.message);
        let text = crate::testkit::log_text(&logs);
        assert!(text.contains("  ERROR  encoder   encoder-pause by odofad failed: database is locked"), "{text}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_job_card_is_answered_failed_while_the_producer_keys_cannot_be_read() {
        let s = crate::testkit::server("spool-no-conf");
        let (spool, results) = (s.root.join("gate/spool"), s.root.join("gate/results"));
        let jobcards = spool.join("dit-a").join(crate::layout::JOBCARD);
        std::fs::create_dir_all(&jobcards).unwrap();
        let req = crate::cardinfo::Requirements { fps: Some(25), ..Default::default() };
        let r = Request::requirements("cce28b9f-0000-4000-8000-0000000000a1", req).unwrap();
        std::fs::write(jobcards.join(format!("{}.req", r.id)), r.render()).unwrap();
        let conf = s.cfg.dir.join(crate::config::CONF_FILE);
        std::fs::remove_file(&conf).unwrap();
        std::fs::create_dir(&conf).unwrap();
        let mut held = Held::default();
        assert_eq!(apply_clients(&s.cfg, &s.db, &s.log, (&ClientRequests::Spool(spool), &results), &mut held), 1);
        let answer = std::fs::read_to_string(results.join("dit-a").join(format!("jobcard-{}.result", r.id))).unwrap();
        assert!(answer.contains("status: failed") && answer.contains("the producer keys cannot be read"), "{answer}");
        assert!(crate::testkit::log_text(&s.cfg.paths.logs)
            .contains("ERROR  project   Job card by client key dit-a failed"));
    }

    #[test]
    fn a_busy_database_leaves_the_request_and_those_after_it_in_the_spool() {
        let s = crate::testkit::server("spool-busy");
        let logs = s.root.join("logs");
        let log = Log::new(&logs);
        let spool = crate::layout::ADMIN_SPOOL.at(&s.cfg);
        std::fs::create_dir_all(&spool).unwrap();
        let ids = ["cce28b9f-0000-4000-8000-0000000000b1", "cce28b9f-0000-4000-8000-0000000000b2"];
        for (n, (id, action)) in ids.iter().zip([RequestAction::EncoderPause, RequestAction::EncoderResume]).enumerate()
        {
            let mut r = Request::new(action).unwrap();
            (r.id, r.seq) = ((*id).into(), Some(n as u64 + 1));
            std::fs::write(spool.join(format!("{id}.req")), r.render()).unwrap();
        }
        // Another connection holds the write lock past the busy timeout.
        let other = Db::open(&s.cfg.paths.db_file()).unwrap();
        other.exec("BEGIN IMMEDIATE;").unwrap();
        let mut held = Held::default();
        assert_eq!(apply_local(&s.cfg, &s.db, &log, &mut held), 0, "nothing answered");
        let answers = ADMIN_ANSWERS.at(&s.cfg);
        std::fs::create_dir_all(&answers).unwrap();
        for id in ids {
            assert!(spool.join(format!("{id}.req")).is_file(), "{id} still queued");
            assert!(!answers.join(format!("{id}.result")).exists(), "{id} not answered");
        }
        let text = crate::testkit::log_text(&logs);
        assert_eq!(text.lines().filter(|l| l.contains("waits: ")).count(), 1, "one WARN, for the first: {text}");
        other.exec("ROLLBACK;").unwrap();
        assert_eq!(apply_local(&s.cfg, &s.db, &log, &mut held), 2, "both applied once the database is free");
        assert!(held.is_empty(), "answered: no longer held");
        for id in ids {
            let answer = std::fs::read_to_string(answers.join(format!("{id}.result"))).unwrap();
            assert!(answer.contains("status: ok"), "{answer}");
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn old_answers_to_client_requests_go_and_the_answers_to_uploads_stay() {
        let s = crate::testkit::server("spool-prune");
        let dir = crate::layout::CLIENT_ANSWERS.at(&s.cfg).join("dit-a");
        std::fs::create_dir_all(&dir).unwrap();
        let (request, upload) = ("cce28b9f-0000-4000-8000-0000000000b1.result", "20261201_a.result");
        [request, upload].iter().for_each(|f| std::fs::write(dir.join(f), "x").unwrap());
        let there = || [request, upload].map(|f| dir.join(f).exists());
        let now = crate::time::now_secs();
        prune_answers(&s.cfg, now + KEEP_ANSWERS - 60);
        assert_eq!(there(), [true, true]);
        prune_answers(&s.cfg, now + KEEP_ANSWERS + 60);
        assert_eq!(there(), [false, true]);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
