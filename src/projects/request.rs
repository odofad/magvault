//! A request to serve (every module's, not only the Project manager's): the action words, the request file (`<spool>/<id>.req`) and
//! serve's answer (`<results>/<id>.result`), and the round trip from the TUI or the CLI
//! (submit, then wait for the answer).

use super::action::{Group, RequestAction};
use super::body::{
    Body, EncoderBody, KeyBody, LibraryBody, ListBody, LogBody, ProfileBody, ProjectBody, SettingsBody, ZmagBody,
};
use super::set_mode;
use crate::config::Config;
use crate::error::{Error, ErrorKind, Result};
use crate::layout::PRODUCER_ANSWERS;
use crate::textfile::{parse_config, version_line, versioned};
use std::path::Path;
use std::time::Duration;

/// The lines every request file has, whatever its action.
const HEAD_WORDS: [&str; 4] = ["format", "seq", "request_id", "action"];

/// One request to serve, of any module (its action says which).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    pub id: String,
    pub action: RequestAction,
    /// `seq:` (decision D2): the request's place in its spool, written after the version
    /// line. The writer takes the spool's next number ([`next_request_seq`]); serve applies a spool's
    /// requests in this order.
    pub seq: Option<u64>,
    /// Its fields, held by its action's group ([`Body`]). A writer uses the action's
    /// constructor (`projects/build.rs`); a reader the group's accessor ([`Request::zmag`], …).
    pub body: Body,
}

/// A request's fields to change, by group: a request changed after it was made, or (in
/// tests) one a constructor would refuse. Another group's request is a bug: it panics.
macro_rules! body_mut {
    ($($f:ident: $t:ty => $v:ident),*) => {
        impl Request {$(
            pub fn $f(&mut self) -> &mut $t {
                match &mut self.body {
                    Body::$v(b) => b,
                    other => panic!("{} carries {other:?}, not a {}", self.action, stringify!($v)),
                }
            }
        )*}
    };
}

body_mut!(project_mut: ProjectBody => Project, encoder_mut: EncoderBody => Encoder, logging_mut: LogBody => Logging,
    library_mut: LibraryBody => Library, settings_mut: SettingsBody => Settings, keys_mut: KeyBody => Keys,
    zmag_mut: ZmagBody => Zmag);

/// A reader asked a request for another group's fields: a bug, said as an error.
fn not_of(r: &Request, what: &str) -> Error {
    Error::new(format!("{} is not a {what} request", r.action))
}

impl Request {
    pub fn new(action: RequestAction) -> Result<Request> {
        Ok(Request { id: crate::util::uuid_v4()?, action, seq: None, body: Body::empty(action.group()) })
    }

    pub fn project_body(&self) -> Result<&ProjectBody> {
        match &self.body {
            Body::Project(b) => Ok(b),
            _ => Err(not_of(self, "Project manager")),
        }
    }

    pub fn encoder(&self) -> Result<&EncoderBody> {
        match &self.body {
            Body::Encoder(b) => Ok(b),
            _ => Err(not_of(self, "Encoder")),
        }
    }

    pub fn logging(&self) -> Result<&LogBody> {
        match &self.body {
            Body::Logging(b) => Ok(b),
            _ => Err(not_of(self, "Logging")),
        }
    }

    pub fn library(&self) -> Result<&LibraryBody> {
        match &self.body {
            Body::Library(b) => Ok(b),
            _ => Err(not_of(self, "Library")),
        }
    }

    pub fn settings(&self) -> Result<&SettingsBody> {
        match &self.body {
            Body::Settings(b) => Ok(b),
            _ => Err(not_of(self, "Settings")),
        }
    }

    pub fn profile(&self) -> Result<&ProfileBody> {
        match &self.body {
            Body::Profiles(b) => Ok(b),
            _ => Err(not_of(self, "Profile Editor")),
        }
    }

    pub fn keys(&self) -> Result<&KeyBody> {
        match &self.body {
            Body::Keys(b) => Ok(b),
            _ => Err(not_of(self, "Key module")),
        }
    }

    pub fn list(&self) -> Result<&ListBody> {
        match &self.body {
            Body::Lists(b) => Ok(b),
            _ => Err(not_of(self, "lists")),
        }
    }

    pub fn zmag(&self) -> Result<&ZmagBody> {
        match &self.body {
            Body::Zmag(b) => Ok(b),
            _ => Err(not_of(self, "Zmag manager")),
        }
    }

    /// The project a request concerns, for its answer; empty when none.
    pub fn project_id(&self) -> &str {
        match &self.body {
            Body::Project(b) => &b.project,
            Body::Library(b) => &b.project,
            _ => "",
        }
    }

    pub fn render(&self) -> String {
        let mut s = version_line(self.action.format());
        if let Some(n) = self.seq {
            s.push_str(&format!("seq: {n}\n"));
        }
        s.push_str(&format!("request_id: {}\naction: {}\n", self.id, self.action));
        self.body.render(self.action, &mut s);
        s
    }

    pub fn parse(text: &str) -> Result<Request> {
        let kv = parse_config(text);
        let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let format = get("format");
        if !["magvault-request/1", "magvault-request/2"].contains(&format.as_str()) {
            crate::bail!("not a magvault-request/1 or /2 file");
        }
        let id = get("request_id");
        if !crate::util::uuid_ok(&id) {
            crate::bail!("bad request_id");
        }
        let seq = match get("seq").as_str() {
            "" => None,
            n => Some(n.parse::<u64>().map_err(|_| Error::new(format!("seq {n:?} is not a number")))?),
        };
        let action = get("action");
        let action: RequestAction = action.parse().map_err(|_| Error::new(format!("unknown action {action:?}")))?;
        if format != action.format() {
            crate::bail!("{action} is a {} request, not {format}", action.format());
        }
        only_its_keys(action, &kv)?;
        let r = Request { id, action, seq, body: Body::parse(action, &kv)? };
        check_fields(&r)?;
        Ok(r)
    }
}

/// A request file carries only its action's fields (a `job-retry` with a `public_key:`
/// line was taken without a word).
fn only_its_keys(action: RequestAction, kv: &[(String, String)]) -> Result<()> {
    let keys = action.keys();
    for (k, _) in kv {
        if HEAD_WORDS.contains(&k.as_str()) || keys.iter().any(|slot| slot.words().contains(&k.as_str())) {
            continue;
        }
        crate::bail!("{action} does not take a {k:?} field");
    }
    Ok(())
}

/// A request's fields as its action needs them (after the action is known; the card-field
/// and UUID checks every group has are in [`Body::parse`]).
fn check_fields(r: &Request) -> Result<()> {
    use super::checks::*;
    match r.action.group() {
        Group::Logging => check_logging(r),
        Group::Library => check_library(r),
        Group::Settings => check_settings(r),
        Group::Keys => check_keys(r),
        Group::Zmag => check_zmag(r),
        Group::Profiles => check_profile(r),
        Group::Project | Group::Encoder => Ok(()),
        // A name is needed; serve checks its form against the list (D37, D39).
        Group::Lists if r.list()?.name.trim().is_empty() => crate::bail!("{} needs a name", r.action),
        Group::Lists if r.action == RequestAction::PersonRename && !crate::util::uuid_ok(&r.list()?.person) => {
            crate::bail!("{} needs the person's id", r.action)
        }
        Group::Lists => Ok(()),
    }
}

crate::text_enum! {
    /// serve's answer, its `status:` line: done; refused by a rule (the sender can change
    /// the request); or failed for a reason that is not the sender's (a disk, a tool, a
    /// database busy for minutes). `failed` was added on 2026-12-19; a reader
    /// from before takes any word but `ok` as not done.
    pub enum Status {
        Ok = "ok",
        Refused = "refused",
        Failed = "failed",
    }
}

/// What `serve` answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub status: Status,
    pub message: String,
    pub project: String,
}

impl Outcome {
    pub fn done(message: String, project: String) -> Outcome {
        Outcome { status: Status::Ok, message, project }
    }

    pub fn refused(message: String, project: String) -> Outcome {
        Outcome { status: Status::Refused, message, project }
    }

    /// A refusal or a failure, by the error's kind ([`crate::error::ErrorKind::is_failure`]).
    pub fn not_done(e: &Error, project: String) -> Outcome {
        let status = if e.kind().is_failure() { Status::Failed } else { Status::Refused };
        Outcome { status, message: e.msg().to_string(), project }
    }

    /// Was it done?
    pub fn ok(&self) -> bool {
        self.status == Status::Ok
    }

    /// For a person: the message, or `refused: …` / `failed: …`.
    pub fn said(&self) -> String {
        match self.status {
            Status::Ok => self.message.clone(),
            Status::Refused | Status::Failed => format!("{}: {}", self.status, self.message),
        }
    }

    /// As an error for a caller that waited: `refused by serve: …` or `failed on serve: …`.
    pub fn into_result(self) -> Result<Outcome> {
        match self.status {
            Status::Ok => Ok(self),
            Status::Refused => Err(Error::with(ErrorKind::Refused, format!("refused by serve: {}", self.message))),
            // serve is the tool that ran and failed, for the one who waited.
            Status::Failed => Err(Error::with(ErrorKind::ToolFailed, format!("failed on serve: {}", self.message))),
        }
    }
}

pub(super) fn render_outcome(o: &Outcome) -> String {
    format!(
        "format: {OUTCOME_FORMAT}\nstatus: {}\nproject: {}\nmessage: {}\n",
        o.status,
        o.project,
        o.message.replace('\n', " ")
    )
}

/// The version line (rulebook §17) of serve's answers, `<id>.result` (Project manager) and
/// `jobcard-<id>.result`, their first line. Answers without it (from an older build) are read too.
pub const OUTCOME_FORMAT: &str = "magvault-outcome/1";

/// serve's answer; one in another format version is a refusal that says so.
pub fn parse_outcome(text: &str) -> Outcome {
    let text = match crate::textfile::versioned(text, OUTCOME_FORMAT) {
        Ok(t) => t,
        Err(e) => return Outcome::refused(e, String::new()),
    };
    let kv = parse_config(text);
    let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    // A word from a newer serve is not done; its message says why.
    let status = get("status").parse().unwrap_or(Status::Refused);
    Outcome { status, message: get("message"), project: get("project") }
}

/// Is `serve` running (its heartbeat is fresh)?
pub fn serve_alive(cfg: &Config) -> std::result::Result<(), String> {
    crate::gate::serve_state(&PRODUCER_ANSWERS.at(cfg)).alive()
}

/// D2: a spool's counter file, `<spool>/seq`: its version line and the last number given out.
pub const SEQ_FILE: &str = "seq";
/// The counter file's version line (rulebook §17).
pub const SEQ_FORMAT: &str = "magvault-seq/1";

/// D2: the next sequence number for a request written into the spool `dir`. One counter per
/// spool (the Project manager's, and each client key's Job card folder), kept in
/// `<dir>/seq` under a file lock, so two writers never take the same number; it survives
/// restarts. Numbers only grow; a request that is then not written leaves a gap.
pub fn next_request_seq(dir: &Path) -> Result<u64> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let path = dir.join(SEQ_FILE);
    let what = |e: std::io::Error| Error::new(format!("cannot use the request counter {}: {e}", path.display()));
    let mut f =
        std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path).map_err(what)?;
    f.lock().map_err(what)?;
    let mut text = String::new();
    f.read_to_string(&mut text).map_err(what)?;
    let Some(last) = last_seq(&text) else {
        crate::bail!("the request counter {} is unreadable; fix or remove it (nothing was sent)", path.display());
    };
    let next = last + 1;
    // The new text is never shorter than the old (the number only grows): written in place.
    let body = format!("{}{next}\n", version_line(SEQ_FORMAT));
    f.seek(SeekFrom::Start(0)).map_err(what)?;
    f.write_all(body.as_bytes()).map_err(what)?;
    f.set_len(body.len() as u64).map_err(what)?;
    // Every producer account writes the Project manager's counter.
    set_mode(&path, crate::layout::REQUEST_FILE);
    Ok(next)
}

/// The last number in a counter file: 0 for a new (empty) one, `None` when unreadable.
fn last_seq(text: &str) -> Option<u64> {
    let n = versioned(text, SEQ_FORMAT).ok()?.trim();
    if n.is_empty() {
        Some(0)
    } else {
        n.parse().ok()
    }
}

/// Write the request into the spool, with the spool's next sequence number unless it has
/// one (refused, with nothing written, when serve is down: a request that waits for a later
/// start would surprise the producer).
pub fn submit(cfg: &Config, req: &Request) -> Result<()> {
    if let Err(st) = serve_alive(cfg) {
        crate::bail!("{st}; the Project manager needs serve running (nothing was sent)");
    }
    let dir = super::my_spool(cfg);
    if !dir.is_dir() {
        crate::bail!("the request spool {} does not exist; start serve once as the magvault user", dir.display());
    }
    let mut req = req.clone();
    if req.seq.is_none() {
        req.seq = Some(next_request_seq(&dir)?);
    }
    // Every producer account may write the spool: the request is the group's to read.
    crate::textfile::atomic_write_mode(
        &dir.join(format!("{}.req", req.id)),
        req.render().as_bytes(),
        crate::layout::REQUEST_FILE,
    )
    .map_err(|e| {
        Error::new(format!("cannot queue the request: {} (is this account in group magvault-producer?)", e.msg()))
    })
}

/// The result of a request, if serve has written it.
pub fn result(cfg: &Config, id: &str) -> Option<Outcome> {
    std::fs::read_to_string(super::my_answers(cfg).join(format!("{id}.result"))).ok().map(|t| parse_outcome(&t))
}

/// Wait for serve's answer.
pub fn wait(cfg: &Config, id: &str, timeout: Duration) -> Result<Outcome> {
    let end = std::time::Instant::now() + timeout;
    loop {
        if let Some(o) = result(cfg, id) {
            return Ok(o);
        }
        if std::time::Instant::now() > end {
            crate::bail!(
                "no answer from serve within {} s; the request stays queued and is applied when serve gets to it",
                timeout.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Submit and wait: the request's outcome as a result (refused → error), with the mags in it
/// by name.
pub fn run(cfg: &Config, req: &Request, timeout: Duration) -> Result<Outcome> {
    submit(cfg, req)?;
    let mut o = wait(cfg, &req.id, timeout)?;
    o.message = crate::mag::names::in_answer(cfg, &o.message, str::to_string);
    o.into_result()
}

#[cfg(test)]
mod tests {
    use super::super::action::Slot;
    use super::*;
    use crate::cardinfo::Requirements;
    use crate::cliplog::{ClipType, Movement, SlowMotion, Value};

    fn temp_spool(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("mv-seq-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_spools_sequence_numbers_grow_and_survive_a_restart() {
        let d = temp_spool("grow");
        assert_eq!(
            [next_request_seq(&d).unwrap(), next_request_seq(&d).unwrap(), next_request_seq(&d).unwrap()],
            [1, 2, 3]
        );
        // The counter is a file: a new run (a new process) goes on from it.
        assert_eq!(std::fs::read_to_string(d.join(SEQ_FILE)).unwrap(), "format: magvault-seq/1\n3\n");
        assert_eq!(next_request_seq(&d).unwrap(), 4);
        // Grows past a longer number, in place.
        std::fs::write(d.join(SEQ_FILE), "format: magvault-seq/1\n99\n").unwrap();
        assert_eq!(next_request_seq(&d).unwrap(), 100);
        assert_eq!(std::fs::read_to_string(d.join(SEQ_FILE)).unwrap(), "format: magvault-seq/1\n100\n");
        // An unreadable counter refuses rather than start again from 1.
        std::fs::write(d.join(SEQ_FILE), "format: magvault-seq/1\nlots\n").unwrap();
        assert!(next_request_seq(&d).unwrap_err().msg().contains("unreadable"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn writers_at_the_same_time_never_share_a_sequence_number() {
        let d = temp_spool("race");
        let writers: Vec<_> = (0..8)
            .map(|_| {
                let d = d.clone();
                std::thread::spawn(move || (0..25).map(|_| next_request_seq(&d).unwrap()).collect::<Vec<u64>>())
            })
            .collect();
        let mut all: Vec<u64> = writers.into_iter().flat_map(|w| w.join().unwrap()).collect();
        all.sort_unstable();
        assert_eq!(all, (1..=200).collect::<Vec<u64>>());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_log_items_request_carries_only_the_fields_that_change() {
        const U: &str = "cce28b9f-0000-4000-8000-000000000011";
        let values = vec![
            Value::Type(Some(ClipType::BRoll)),
            Value::Movements(vec![Movement::Zoom, Movement::Pan]),
            Value::Animals(Vec::new()),
            Value::Description("Sun setting: stage left".into()),
            Value::Rating(None),
            Value::SlowMotion(SlowMotion::Yes),
        ];
        let r = Request::log_items(vec![U.into()], values).unwrap();
        let text = r.render();
        assert!(text.starts_with("format: magvault-request/2\n"), "{text}");
        assert!(text.contains("movement: zoom\nmovement: pan\nanimal: \n"), "a cleared field is sent empty: {text}");
        assert!(!text.contains("size:") && !text.contains("person:"), "{text}");
        assert_eq!(Request::parse(&text).unwrap(), r);
        // What serve could not store is refused when read.
        let bad = |from: &str, to: &str| Request::parse(&text.replacen(from, to, 1)).unwrap_err().into_msg();
        assert!(bad("rating: \n", "rating: 7\n").contains("\"7\" is not 1-5"));
        assert!(bad("type: b-roll", "type: dolly").contains("dolly"));
        assert!(bad("item: cce28b9f", "item: x").contains("is not a clip's id"));
        assert!(bad("request/2", "request/1").contains("log-items is a magvault-request/2 request"));
        let none = Request::log_items(vec![U.into()], Vec::new()).unwrap();
        assert!(Request::parse(&none.render()).unwrap_err().msg().contains("at least one field"));
        let mut card = Request::new(RequestAction::LogCard).unwrap();
        assert!(Request::parse(&card.render()).unwrap_err().msg().contains("mag is not a mag UUID"));
        card.logging_mut().mag = "cce28b9f-0000-4000-8000-000000000012".into();
        assert_eq!(Request::parse(&card.render()).unwrap(), card);
        assert!(card.render().starts_with("format: magvault-request/1\n"), "as version 1 had it");
        assert_eq!(
            [RequestAction::LogItems, RequestAction::JobNew, RequestAction::Merge].map(RequestAction::module),
            ["logging", "encoder", "project"]
        );
    }

    #[test]
    fn a_note_is_on_one_clip_or_one_mag_and_a_mags_operator_may_be_cleared() {
        const U: &str = "cce28b9f-0000-4000-8000-000000000011";
        for r in [
            Request::note_on_clip(U, "who is this?").unwrap(),
            Request::note_on_mag(U, "wind").unwrap(),
            Request::log_mag(U, U).unwrap(),
            Request::log_mag(U, "").unwrap(),
        ] {
            assert_eq!(Request::parse(&r.render()).unwrap(), r);
        }
        let refused = |r: Request| Request::parse(&r.render()).unwrap_err().into_msg();
        assert!(refused(Request::note_on_mag(U, "").unwrap()).contains("needs a text"));
        assert!(refused(Request::note_on_mag(U, "a | b").unwrap()).contains("note"));
        let mut both = Request::note_on_mag(U, "x").unwrap();
        both.logging_mut().items = vec![U.into()];
        assert!(refused(both).contains("one clip or on one mag"));
        assert!(refused(Request::log_mag(U, "John").unwrap()).contains("not a person's id"));
        assert!(refused(Request::log_mag("", U).unwrap()).contains("mag is not a mag UUID"));
    }

    #[test]
    fn export_requests_carry_their_export_and_read_back() {
        let x = "cce28b9f-0000-4000-8000-000000000021";
        let add = Request::export_add(x, "cce28b9f-0000-4000-8000-000000000022").unwrap();
        assert_eq!(Request::parse(&add.render()).unwrap(), add);
        let mut create = Request::export_create(x, "cce28b9f-0000-4000-8000-000000000023", "Bamba-Cutaways").unwrap();
        assert_eq!(Request::parse(&create.render()).unwrap(), create);
        create.library_mut().name = "has space".into();
        assert!(Request::parse(&create.render()).unwrap_err().msg().contains("export name"));
        let empty = Request::new(RequestAction::ExportAdd).unwrap();
        assert!(Request::parse(&empty.render()).unwrap_err().msg().contains("export is not an export UUID"));
        assert_eq!(RequestAction::ExportAdd.module(), "library");
        assert!(RequestAction::ExportAdd.is_admin_only(), "exports are the admin's (D35)");
    }

    #[test]
    fn request_actions_are_the_words_of_the_request_format() {
        // `action:` in request files (rulebook §8): never renamed.
        let words: Vec<&str> = RequestAction::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(
            words,
            [
                "create",
                "merge",
                "approve",
                "rename",
                "requirements",
                "close",
                "reopen",
                "encoder-open",
                "encoder-pause",
                "encoder-resume",
                "job-retry",
                "job-cancel",
                "job-requeue",
                "job-requeue-320p",
                "job-priority",
                "job-new",
                "log-items",
                "note-add",
                "proxy-fault",
                "log-mag",
                "log-card",
                "log-complete",
                "log-reopen",
                "log-release",
                "log-import",
                "export-create",
                "export-add",
                "export-check",
                "mag-move",
                "mag-copy",
                "mag-remove",
                "settings-save",
                "key-add",
                "key-revoke",
                "reader-key-add",
                "reader-key-set",
                "zmag-copy",
                "mag-evict",
                "mag-unevict",
                "mag-purge",
                "mag-pull",
                "pull-cancel",
                "mag-look",
                "mag-mend",
                "zmag-forget",
                "zmag-check",
                "zmag-check-stop",
                "drive-failing",
                "profile-save",
                "profile-delete",
                "location-add",
                "location-retire",
                "person-add",
                "person-rename"
            ]
        );
        let encoder: Vec<&str> =
            RequestAction::ALL.iter().filter(|a| a.group() == Group::Encoder).map(|a| a.as_str()).collect();
        assert_eq!(encoder.len(), 9);
        assert!(encoder.iter().all(|a| a.starts_with("encoder-") || a.starts_with("job-")));
    }

    #[test]
    fn a_key_request_carries_a_label_and_only_a_public_key() {
        let r = Request::key_add("dit-cart-a", crate::keys::fixtures::ED_B).unwrap();
        let text = r.render();
        assert!(text.contains(&format!("public_key: {}\n", crate::keys::fixtures::ED_B)), "{text}");
        assert_eq!(Request::parse(&text).unwrap(), r);
        assert!(r.action.is_admin_only() && RequestAction::KeyRevoke.is_admin_only());
        assert_eq!(r.action.module(), "keys");
        let bad = text.replace("public_key: ssh-ed25519", "public_key: ssh-dss");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("not a public key type"));
        let bad = text.replace("name: dit-cart-a", "name: Not A Label");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("not a client label"));
        let r = Request::key_revoke("dit-cart-a").unwrap();
        assert_eq!(Request::parse(&r.render()).unwrap(), r, "a revoke has no key");
    }

    #[test]
    fn a_settings_request_carries_its_roots_and_is_the_admins() {
        let mut r = Request::settings_save(vec![
            ("logs".into(), "/var/log/magvault".into()),
            ("bins".into(), "/srv/my bins".into()),
        ])
        .unwrap();
        let text = r.render();
        assert!(text.contains("setting: logs /var/log/magvault\nsetting: bins /srv/my bins\n"), "{text}");
        assert_eq!(Request::parse(&text).unwrap(), r, "a path with a space too");
        assert!(
            r.action.is_admin_only() && RequestAction::JobNew.is_admin_only() && !RequestAction::Close.is_admin_only()
        );
        assert_eq!(r.action.module(), "settings");
        let bad = text.replace("setting: logs", "setting: incoming");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("not a path.conf root"));
        r.settings_mut().roots.clear();
        assert!(Request::parse(&r.render()).unwrap_err().msg().contains("at least one root"));
    }

    #[test]
    fn request_roundtrip_and_validation() {
        let r =
            Request::create("Night unit", Some(Requirements { fps: Some(25), ..Default::default() }), "B cam").unwrap();
        assert_eq!(Request::parse(&r.render()).unwrap(), r);
        let bad = r.render().replace("action: create", "action: drop");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("unknown action"));
        let bad = r.render() + "project: ../etc\n";
        assert!(Request::parse(&bad).is_err());
        let bad = r.render().replace("Night unit", "Night | unit");
        assert!(Request::parse(&bad).is_err());
        assert!(Request::parse("action: create\n").unwrap_err().msg().contains("magvault-request/1"));
    }

    #[test]
    fn request_seq_line_is_read_when_present() {
        let r = Request::named(RequestAction::Rename, "cce28b9f-0000-4000-8000-000000000001", "Night").unwrap();
        let now = r.render();
        assert!(!now.contains("seq:"), "no seq, no line");
        assert_eq!(Request::parse(&now).unwrap(), r);
        let sent = Request { seq: Some(7), ..r.clone() };
        let with = sent.render();
        assert!(with.starts_with("format: magvault-request/1\nseq: 7\n"), "{with}");
        assert_eq!(Request::parse(&with).unwrap(), sent);
        let bad = now.replacen("format: magvault-request/1\n", "format: magvault-request/1\nseq: seven\n", 1);
        assert!(Request::parse(&bad).unwrap_err().msg().contains("seq \"seven\""));
    }

    #[test]
    fn outcome_roundtrip() {
        let o = Outcome::refused("x\ny".into(), "p".into());
        let back = parse_outcome(&render_outcome(&o));
        assert_eq!((back.ok(), back.message.as_str(), back.project.as_str()), (false, "x y", "p"));
        // As written (the version line first), and without the line (from an older build).
        for o in [o, Outcome::done("requirements changed".into(), "Night".into())] {
            let text = render_outcome(&o);
            let line = format!("format: {OUTCOME_FORMAT}\n");
            assert!(text.starts_with(&line));
            let now = parse_outcome(&text[line.len()..]);
            let with = parse_outcome(&text);
            assert_eq!((with.ok(), with.message, with.project), (now.ok(), now.message, now.project));
        }
        let newer = parse_outcome(&format!(
            "format: magvault-outcome/2\n{}",
            render_outcome(&Outcome::done(String::new(), String::new()))
        ));
        assert!(!newer.ok() && newer.message.contains("magvault-outcome/2"));
    }

    #[test]
    fn a_failure_is_its_own_status_and_an_unknown_word_is_not_done() {
        let failed = Outcome::not_done(&Error::with(ErrorKind::Io, "disk full"), "p".into());
        let text = render_outcome(&failed);
        assert!(text.contains("\nstatus: failed\n"), "{text}");
        assert_eq!(parse_outcome(&text), failed);
        assert_eq!(failed.said(), "failed: disk full");
        assert_eq!(failed.into_result().unwrap_err().msg(), "failed on serve: disk full");
        let rule = Outcome::not_done(&Error::new("no project X".into()), String::new());
        assert_eq!((rule.status, rule.said()), (Status::Refused, "refused: no project X".to_string()));
        assert_eq!(rule.into_result().unwrap_err().msg(), "refused by serve: no project X");
        let later = parse_outcome(&format!("format: {OUTCOME_FORMAT}\nstatus: postponed\nmessage: m\n"));
        assert_eq!((later.status, later.message.as_str()), (Status::Refused, "m"), "a newer word is not done");
    }

    /// A request of `action` with every field it carries set to a value its checks take,
    /// read from the lines of its file.
    fn full(action: RequestAction) -> Request {
        const U: &str = "cce28b9f-0000-4000-8000-0000000000a1";
        let name = match action {
            RequestAction::KeyAdd | RequestAction::KeyRevoke => "cart-p",
            RequestAction::ReaderKeyAdd | RequestAction::ReaderKeySet => "cuda",
            RequestAction::ZmagCopy
            | RequestAction::ZmagForget
            | RequestAction::ZmagCheck
            | RequestAction::ZmagCheckStop => "zmag-01",
            RequestAction::DriveFailing => "Z1Z91EMK",
            RequestAction::ExportCreate => "night-select",
            _ => "Night",
        };
        let id = Request::new(action).unwrap().id;
        let mut text = format!("format: {}\nseq: 7\nrequest_id: {id}\naction: {action}\n", action.format());
        for slot in action.keys() {
            let lines = match slot {
                Slot::Project => format!("project: {U}"),
                Slot::Target => "target: cce28b9f-0000-4000-8000-0000000000a2".into(),
                Slot::Name => format!("name: {name}"),
                Slot::Notes => "notes: smart: FAILING_NOW".into(),
                Slot::Requirements => "requirements: fps=25".into(),
                Slot::Job => format!("job: {U}"),
                Slot::Priority => "priority: 2".into(),
                // A note is on a clip or on a mag.
                Slot::Item if action == RequestAction::NoteAdd => continue,
                Slot::Item if action == RequestAction::ProxyFault => format!("item: {U}"),
                Slot::Item => format!("item: {U}\nitem: cce28b9f-0000-4000-8000-0000000000a2"),
                Slot::Text => "text: who is this: ranger or guest?".into(),
                Slot::Operator => format!("operator: {U}"),
                Slot::Import => format!("import: speciesnet {} 0.80", "ab".repeat(32)),
                Slot::Mag => format!("mag: {U}"),
                Slot::Profile => "profile: 320p".into(),
                Slot::File => "file: A/C1.MP4\nfile: A/C2.MP4".into(),
                Slot::Export => format!("export: {U}"),
                Slot::Setting => "setting: bins /srv/bins".into(),
                Slot::PublicKey => format!("public_key: {}", crate::keys::fixtures::ED_B),
                Slot::Folders => "folders: mags,proxies".into(),
                Slot::Limit => "kbps: 5000".into(),
                Slot::Pulls => "pulls: yes".into(),
                Slot::Reason => "reason: species run".into(),
                Slot::Pull => format!("pull: {U}"),
                Slot::Log => format!(
                    "type: wildlife\nsize: wide\nmovement: zoom\nmovement: pan\nperson: \nanimal: {U}\n\
                     location: Mana-Pools\ndescription: The big male\nrating: 3\nslow_motion: auto"
                ),
                Slot::Kind => "kind: encoder".into(),
                Slot::New => "new: yes".into(),
                Slot::From => "from: default-320p".into(),
                Slot::Value => "value: name Review 540\nvalue: height 540".into(),
                Slot::Person => format!("person: {U}"),
            };
            text.push_str(&lines);
            text.push('\n');
        }
        Request::parse(&text).unwrap_or_else(|e| panic!("{action}: {}", e.msg()))
    }

    #[test]
    fn every_action_round_trips_with_its_fields_and_refuses_another() {
        for &action in RequestAction::ALL {
            let r = full(action);
            let back = Request::parse(&r.render()).unwrap_or_else(|e| panic!("{action}: {}", e.msg()));
            assert_eq!(back, r, "{action}");
        }
        // A field of another action: refused, not ignored.
        let stray = Request::on_job(RequestAction::JobRetry, "cce28b9f-0000-4000-8000-0000000000a1").unwrap();
        let text = format!("{}public_key: {}\n", stray.render(), crate::keys::fixtures::ED_B);
        assert_eq!(Request::parse(&text).unwrap_err().msg(), "job-retry does not take a \"public_key\" field");
        let text = format!("{}animal: Lion\n", full(RequestAction::LogCard).render());
        assert!(Request::parse(&text).unwrap_err().msg().contains("log-card does not take a \"animal\" field"));
    }

    /// Every action's file as its version writes it, with every field set: pinned byte for byte, so a
    /// change of how a request is held in memory cannot change what serve and older readers
    /// see (testdata/request.txt; regenerate only for a deliberate format change).
    #[test]
    fn request_files_stay_byte_for_byte() {
        let mut all = String::new();
        for &action in RequestAction::ALL {
            let mut r = full(action);
            r.id = "cce28b9f-0000-4000-8000-0000000000ff".into();
            all.push_str(&r.render());
            all.push_str("---\n");
        }
        if std::env::var_os("MAGVAULT_WRITE_REQUEST_GOLDEN").is_some() {
            std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/projects/testdata/request.txt"), &all).unwrap();
        }
        assert_eq!(all, include_str!("testdata/request.txt"));
    }
}
