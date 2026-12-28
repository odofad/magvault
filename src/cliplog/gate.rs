//! A client's Logging through the gate (PLAN.md D41, D42): claim a mag, hand over the changes
//! made on the client, and ask for serve's answers to them. Each answer has a version line
//! (rulebook §17); the client reads it with the parser beside its writer here.
//!
//! - `log-claim <mag folder>`: claim the mag for this key, or renew its claim. Needs the server
//!   config, for the claimbox.
//! - `log-send`: request files on stdin, one after the other, in the order they were made. They
//!   wait in the key's inbox, also while serve is down. One that is there already, or was
//!   answered, is not queued twice, so a client whose connection broke sends them again.
//! - `log-answers <id> …`: how each request stands.

use crate::claims::{self, Claim, Holder, Taken};
use crate::config::Config;
use crate::error::{Context, Error, Result};
use crate::layout::ClientRequests;
use crate::projects::{next_request_seq, parse_outcome, Group, Request, Status};
use crate::textfile::{version_line, versioned};
use std::path::{Path, PathBuf};

pub const CLAIM_FORMAT: &str = "magvault-log-claim/1";
pub const SENT_FORMAT: &str = "magvault-log-sent/1";
pub const ANSWERS_FORMAT: &str = "magvault-log-answers/1";
const SEP: &str = " | ";
/// The most one `log-send` takes; a client sends more in turns.
pub const SEND_MOST: usize = 200;
const SEND_BYTES: u64 = 8 << 20;
/// The most ids one `log-answers` takes.
pub const ASK_MOST: usize = 200;

crate::text_enum! {
    /// The gate's Logging verbs.
    pub enum LogVerb {
        Claim = "log-claim",
        Send = "log-send",
        Answers = "log-answers",
    }
}

/// The folders of the key that asks.
pub struct Key<'a> {
    pub label: &'a str,
    /// The client spool and the results folder its key line names.
    pub spool: &'a Path,
    pub results: &'a Path,
}

/// The reply to a Logging verb; `None` when `words` is not one. `cfg` loads the server config.
pub fn gate_verb(key: &Key, words: &[&str], cfg: &dyn Fn() -> Result<Config>) -> Option<Result<String>> {
    let (first, args) = words.split_first()?;
    let v = first.parse::<LogVerb>().ok()?;
    Some(match v {
        LogVerb::Claim => cfg().and_then(|cfg| claim(&cfg, key, args)),
        LogVerb::Send => sent_text().and_then(|text| send(key, &text)),
        LogVerb::Answers => answers(key, args),
    })
}

fn sent_text() -> Result<String> {
    use std::io::Read;
    let mut text = String::new();
    std::io::stdin().take(SEND_BYTES + 1).read_to_string(&mut text).ctx("cannot read the requests")?;
    if text.len() as u64 > SEND_BYTES {
        crate::bail!("too many requests at once; nothing was queued");
    }
    Ok(text)
}

/// `claimed | <name> | <until>`, or `held | <name> | <until>`.
fn claim(cfg: &Config, key: &Key, args: &[&str]) -> Result<String> {
    let [folder] = args else { crate::bail!("log-claim needs one mag folder") };
    if !crate::shared::rules::is_mag_folder(folder) {
        crate::bail!("not a mag folder name");
    }
    let Some(dir) = claims::folder(cfg) else { crate::bail!("this server has no event folder to claim mags in") };
    // The client logs from the published catalogue: a mag that is not in it is not there yet.
    let catalogue = crate::catalogue::copy::open(&key.results.join(crate::catalogue::build::FILE))?;
    if !crate::mag::store::folder_exists(&catalogue, folder)? {
        crate::bail!("no mag {folder}");
    }
    let hours = crate::config::claim_hours(&cfg.dir)?;
    let taken = claims::take(&dir, folder, &Holder::key(key.label), hours, crate::time::now_secs())?;
    Ok(render_taken(&taken))
}

fn render_taken(t: &Taken) -> String {
    let line = match t {
        Taken::Yes(c) => format!("claimed{SEP}{}{SEP}{}", c.holder.name, c.until),
        Taken::Held(c) => format!("held{SEP}{}{SEP}{}", c.holder.name, c.until),
    };
    format!("{}{line}\n", version_line(CLAIM_FORMAT))
}

/// What a client reads from `log-claim`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The mag is this key's to log; its label.
    Ours(String),
    /// Who else logs it.
    Theirs(Claim),
}

///
/// # Errors
/// Not an answer of this version.
pub fn parse_claim(folder: &str, text: &str) -> Result<Asked> {
    let line = versioned(text, CLAIM_FORMAT).map_err(Error::new)?.trim();
    let f: Vec<&str> = line.split(SEP).collect();
    match f.as_slice() {
        ["claimed", name, _] => Ok(Asked::Ours(name.to_string())),
        ["held", name, until] => Ok(Asked::Theirs(Claim::other(folder, name, until))),
        _ => crate::bail!("unexpected answer to log-claim: {line:?}"),
    }
}

/// The request files in `text`, each from its `format:` line on.
fn split(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in text.lines() {
        if l.starts_with("format:") {
            out.push(String::new());
        }
        if let Some(r) = out.last_mut() {
            r.push_str(l);
            r.push('\n');
        }
    }
    out
}

/// The key's own inbox. Only serve may make it, on a pass after the key first connects.
fn inbox(key: &Key, requests: &ClientRequests) -> Result<PathBuf> {
    let dir = requests.folder(key.label);
    if !dir.is_dir() {
        crate::bail!("the server has no inbox for the key {} yet (serve makes it); nothing was sent", key.label);
    }
    Ok(dir)
}

fn request_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.req"))
}

fn send(key: &Key, text: &str) -> Result<String> {
    // Every one is read before one is queued: all of a turn, or none.
    let reqs: Vec<Request> = split(text).iter().map(|t| Request::parse(t)).collect::<Result<_>>()?;
    if reqs.len() > SEND_MOST {
        crate::bail!("more than {SEND_MOST} requests at once; nothing was queued");
    }
    if let Some(r) = reqs.iter().find(|r| r.action.group() != Group::Logging) {
        crate::bail!("{} is not a Logging request; nothing was queued", r.action);
    }
    let requests = ClientRequests::beside(key.spool, key.results)?;
    let dir = inbox(key, &requests)?;
    let mut n = 0;
    for mut r in reqs {
        let to = request_file(&dir, &r.id);
        if to.exists() || key.results.join(key.label).join(requests.answer_name(&r.id)).exists() {
            continue;
        }
        r.seq = Some(next_request_seq(&dir)?);
        crate::textfile::atomic_write_mode(&to, r.render().as_bytes(), crate::layout::REQUEST_FILE)?;
        n += 1;
    }
    Ok(format!("{}queued {n}\n", version_line(SENT_FORMAT)))
}

/// How a request stands on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// In the inbox.
    Waiting,
    /// serve's answer, and when it was written by the server's clock.
    Answered { status: Status, at: i64, message: String },
    /// The server never had it, or its answer is gone.
    Unknown,
}

fn standing(key: &Key, requests: &ClientRequests, id: &str) -> Standing {
    // serve answers before it takes the request away: looked at in this order, one of the two
    // is there.
    if request_file(&requests.folder(key.label), id).exists() {
        return Standing::Waiting;
    }
    let path = key.results.join(key.label).join(requests.answer_name(id));
    let Ok(text) = std::fs::read_to_string(&path) else { return Standing::Unknown };
    let at = std::fs::metadata(&path).and_then(|m| m.modified()).map(crate::time::system_time_secs);
    let Ok(at) = at else { return Standing::Unknown };
    let o = parse_outcome(&text);
    Standing::Answered { status: o.status, at, message: o.message }
}

fn answers(key: &Key, ids: &[&str]) -> Result<String> {
    if ids.len() > ASK_MOST || !ids.iter().all(|id| crate::util::uuid_ok(id)) {
        crate::bail!("log-answers needs request ids, {ASK_MOST} at most");
    }
    let requests = ClientRequests::beside(key.spool, key.results)?;
    let mut out = version_line(ANSWERS_FORMAT);
    for id in ids {
        let line = match standing(key, &requests, id) {
            Standing::Waiting => "waiting".to_string(),
            Standing::Unknown => "unknown".to_string(),
            Standing::Answered { status, at, message } => format!("{status}{SEP}{at}{SEP}{message}"),
        };
        out.push_str(&format!("{id}{SEP}{line}\n"));
    }
    Ok(out)
}

/// What a client reads from `log-answers`: each request's id and how it stands.
///
/// # Errors
/// Not an answer of this version.
pub fn parse_answers(text: &str) -> Result<Vec<(String, Standing)>> {
    let one = |l: &str| -> Option<(String, Standing)> {
        let (id, rest) = l.split_once(SEP)?;
        let st = match rest {
            "waiting" => Standing::Waiting,
            "unknown" => Standing::Unknown,
            _ => {
                let mut f = rest.splitn(3, SEP);
                let (status, at) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?);
                Standing::Answered { status, at, message: f.next().unwrap_or_default().to_string() }
            }
        };
        Some((id.to_string(), st))
    };
    versioned(text, ANSWERS_FORMAT)
        .map_err(Error::new)?
        .lines()
        .map(|l| one(l).ok_or_else(|| Error::new(format!("unexpected line in the answers: {l:?}"))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipType, Value};
    use crate::projects::spool::{apply_clients, Held};
    use crate::projects::RequestAction;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000d1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000d2";

    /// A server with a mag of one clip, and what the key dit-a's gate runs with.
    fn install(name: &str) -> (testkit::Server, PathBuf, PathBuf) {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Night", crate::projects::Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("C1.MP4", b"one")]);
        let (spool, results) = (crate::layout::CLIENT_SPOOL.at(&s.cfg), crate::layout::CLIENT_ANSWERS.at(&s.cfg));
        std::fs::create_dir_all(spool.join("dit-a")).unwrap();
        crate::event_folder::client_inboxes(&s.cfg, &s.log);
        (s, spool, results)
    }

    #[test]
    fn a_clients_changes_wait_for_serve_and_are_never_applied_twice() {
        let (s, spool, results) = install("log-gate-send");
        let key = Key { label: "dit-a", spool: &spool, results: &results };
        let clip = testkit::clip_id(M, 0);
        let set = Request::log_items(vec![clip.clone()], vec![Value::Type(Some(ClipType::BRoll))]).unwrap();
        let note = Request::note_on_mag(M, "wind all day").unwrap();
        let both = set.render() + &note.render();
        assert!(send(&key, &both).unwrap().ends_with("\nqueued 2\n"));
        assert!(send(&key, &both).unwrap().ends_with("\nqueued 0\n"), "sent again while they wait");
        let ask = |ids: &[&str]| -> Vec<Standing> {
            parse_answers(&answers(&key, ids).unwrap()).unwrap().into_iter().map(|(_, st)| st).collect()
        };
        assert_eq!(ask(&[&set.id, &note.id, M]), [Standing::Waiting, Standing::Waiting, Standing::Unknown]);
        let requests = ClientRequests::of(&s.cfg);
        let pass = || apply_clients(&s.cfg, &s.db, &s.log, (&requests, &results), &mut Held::default());
        assert_eq!(pass(), 2);
        let [Standing::Answered { status: Status::Ok, at, message }, Standing::Answered { status: Status::Ok, .. }] =
            &ask(&[&set.id, &note.id])[..]
        else {
            panic!("both done")
        };
        assert!(*at > 0 && message.ends_with("saved type"), "{message}");
        assert!(send(&key, &both).unwrap().ends_with("\nqueued 0\n"), "sent again after the answer");
        assert_eq!(pass(), 0);
        assert_eq!(crate::mag::store::notes_of(&s.db, M).unwrap()[0].note.by, "client key dit-a");
        assert_eq!(claims::current(&claims::folder(&s.cfg).unwrap(), 0)[0].holder, Holder::key("dit-a"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn nothing_but_logging_is_taken_and_a_bad_request_queues_none() {
        let (s, spool, results) = install("log-gate-refuse");
        let key = Key { label: "dit-a", spool: &spool, results: &results };
        let note = Request::note_on_mag(M, "wind").unwrap().render();
        let close = Request::on_project(RequestAction::Close, P).unwrap().render();
        for bad in [close, "format: magvault-request/9\n".to_string()] {
            assert!(send(&key, &(note.clone() + &bad)).is_err());
        }
        assert!(answers(&key, &["../x"]).is_err());
        let inbox = ClientRequests::of(&s.cfg).folder("dit-a");
        assert_eq!(std::fs::read_dir(inbox).unwrap().count(), 0);
        let none = Key { label: "dit-z", ..key };
        assert!(send(&none, &note).unwrap_err().msg().contains("no inbox for the key dit-z yet"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_claim_through_the_gate_says_who_else_logs_the_mag() {
        let (s, spool, results) = install("log-gate-claim");
        let folder = testkit::folder(M);
        let take = |label: &str, args: &[&str]| claim(&s.cfg, &Key { label, spool: &spool, results: &results }, args);
        assert!(take("dit-a", &[&folder]).is_err(), "nothing is published yet");
        crate::catalogue::once(&s.cfg, &s.log);
        let ask = |label: &str| parse_claim(&folder, &take(label, &[&folder]).unwrap()).unwrap();
        assert_eq!(ask("dit-a"), Asked::Ours("dit-a".into()));
        assert_eq!(ask("dit-a"), Asked::Ours("dit-a".into()), "its own again");
        let Asked::Theirs(c) = ask("dit-b") else { panic!("dit-a has it") };
        assert!(c.said().starts_with("being logged by dit-a, until "));
        assert!(take("dit-a", &["20200101_nothere"]).is_err() && take("dit-a", &[]).is_err());
        assert!(parse_claim(&folder, "claimed").is_err(), "no version line");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
