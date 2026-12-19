//! A request to serve (every module's, not only the Project manager's): the action words, the request file (`<spool>/<id>.req`) and
//! serve's answer (`<results>/<id>.result`), and the round trip from the TUI or the CLI
//! (submit, then wait for the answer).

use super::{results_dir, set_mode};
use crate::cardinfo::Requirements;
use crate::cliplog::{ClipLog, ShotType};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::textfile::{check_card_field, parse_config, version_line, versioned};
use std::path::{Path, PathBuf};
use std::time::Duration;

crate::text_enum! {
    /// A request's `action:`. The Project manager's actions (a Job card change is
    /// `requirements` too), then the admin's Encoder actions; serve applies both. A request
    /// built in code starts as `create` (`Request::default()`).
    #[derive(Default)]
    pub enum RequestAction {
        #[default]
        Create = "create",
        Merge = "merge",
        Approve = "approve",
        Rename = "rename",
        Requirements = "requirements",
        Close = "close",
        Reopen = "reopen",
        EncoderOpen = "encoder-open",
        EncoderPause = "encoder-pause",
        EncoderResume = "encoder-resume",
        JobRetry = "job-retry",
        JobCancel = "job-cancel",
        JobRequeue = "job-requeue",
        JobPriority = "job-priority",
        JobNew = "job-new",
        LogClip = "log-clip",
        LogCard = "log-card",
        LogComplete = "log-complete",
        LogReopen = "log-reopen",
        LogRevert = "log-revert",
        ExportCreate = "export-create",
        ExportAdd = "export-add",
        ExportStart = "export-start",
        SettingsSave = "settings-save",
        KeyAdd = "key-add",
        KeyRevoke = "key-revoke",
        ZmagCopy = "zmag-copy",
        ZmagAuto = "zmag-auto",
        MagEvict = "mag-evict",
        MagUnevict = "mag-unevict",
        MagPurge = "mag-purge",
        ZmagForget = "zmag-forget",
        DriveFailing = "drive-failing",
    }
}

/// The module a request belongs to: who applies it, which log module it goes under, and
/// who may send it. Every action has exactly one ([`RequestAction::group`]), so a new action
/// does not compile until it has one, and a new group not until it is dispatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// The Project manager (and a Job card change).
    Project,
    /// The Encoder (admin only).
    Encoder,
    /// Logging (PLAN.md "Logging module"): any account that may send requests.
    Logging,
    /// The Library (PLAN.md "Library module"): an export and its card.
    Library,
    /// Settings (admin only): new `path.conf` roots.
    Settings,
    /// The Key module (admin only): a client key added or revoked.
    Keys,
    /// The Zmag manager (admin only): copies, auto-backup, evict, unevict, purge, forget,
    /// and a drive SMART calls failing (`drive-failing`: its serial in `name`, what the
    /// helper said in `notes`).
    Zmag,
}

impl Group {
    /// The module serve logs the request under.
    pub fn module(self) -> &'static str {
        match self {
            Group::Project => "project",
            Group::Encoder => "encoder",
            Group::Logging => "logging",
            Group::Library => "library",
            Group::Settings => "settings",
            Group::Keys => "keys",
            Group::Zmag => "zmag",
        }
    }

    /// The admin's only (the account serve runs as).
    pub fn admin_only(self) -> bool {
        match self {
            Group::Encoder | Group::Settings | Group::Keys | Group::Zmag => true,
            Group::Project | Group::Logging | Group::Library => false,
        }
    }
}

impl RequestAction {
    pub fn group(self) -> Group {
        use RequestAction::*;
        match self {
            Create | Merge | Approve | Rename | Requirements | Close | Reopen => Group::Project,
            EncoderOpen | EncoderPause | EncoderResume | JobRetry | JobCancel | JobRequeue | JobPriority | JobNew => {
                Group::Encoder
            }
            LogClip | LogCard | LogComplete | LogReopen | LogRevert => Group::Logging,
            ExportCreate | ExportAdd | ExportStart => Group::Library,
            SettingsSave => Group::Settings,
            KeyAdd | KeyRevoke => Group::Keys,
            ZmagCopy | ZmagAuto | MagEvict | MagUnevict | MagPurge | ZmagForget | DriveFailing => Group::Zmag,
        }
    }

    /// The admin's only: the Encoder, Settings, keys, zmags.
    pub fn is_admin_only(self) -> bool {
        self.group().admin_only()
    }

    /// The module serve logs the request under.
    pub fn module(self) -> &'static str {
        self.group().module()
    }
}

/// One request to serve, of any module (its action says which).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    pub id: String,
    pub action: RequestAction,
    /// The project acted on (all actions but `create`).
    pub project: String,
    /// `merge`: the real project the temp goes into.
    pub target: String,
    /// `create`, `rename`, `approve` (optional there); the client label of key actions; the
    /// zmag of `zmag-copy`; `on` / `off` for `zmag-auto`.
    pub name: String,
    /// `create`, `requirements`.
    pub requirements: Option<Requirements>,
    /// `create`.
    pub notes: String,
    /// Encoder actions (admin only, [`RequestAction::is_encoder`]): the job, a priority, and for
    /// `job-new` the mag, the profile and the files (none = the whole mag).
    pub job: String,
    pub priority: Option<i64>,
    pub mag: String,
    pub profile: String,
    pub files: Vec<String>,
    /// Logging (PLAN.md "Logging module"): `log-clip` sends a clip's whole logging; the other
    /// Logging actions name the mag.
    pub clip: String,
    pub log: ClipLog,
    /// Library (PLAN.md "Library module"): the export (`export-create` names it with `name`
    /// and its project with `project`; `export-add` adds `clip`).
    pub export: String,
    /// Settings (`settings-save`): the changed `path.conf` roots as (key, value), written
    /// `setting: <key> <value>`.
    pub settings: Vec<(String, String)>,
    /// Keys (`key-add`): the client's public key line, `<type> <base64>`; the label is
    /// `name`. Never a private key.
    pub public_key: String,
    /// `seq:` (decision D2): the request's place in its spool, written after the version
    /// line. The writer takes the spool's next number ([`next_seq`]); serve applies a spool's
    /// requests in this order.
    pub seq: Option<u64>,
}

impl Request {
    pub fn new(action: RequestAction) -> Result<Request> {
        Ok(Request { id: crate::util::uuid_v4()?, action, ..Default::default() })
    }

    pub fn render(&self) -> String {
        let mut s = String::from("format: magvault-request/1\n");
        if let Some(n) = self.seq {
            s.push_str(&format!("seq: {n}\n"));
        }
        s.push_str(&format!("request_id: {}\naction: {}\n", self.id, self.action));
        for (k, v) in
            [("project", &self.project), ("target", &self.target), ("name", &self.name), ("notes", &self.notes)]
        {
            if !v.is_empty() {
                s.push_str(&format!("{k}: {v}\n"));
            }
        }
        if let Some(r) = &self.requirements {
            s.push_str(&format!("requirements: {}\n", r.render()));
        }
        for (k, v) in [("job", &self.job), ("mag", &self.mag), ("profile", &self.profile), ("export", &self.export)] {
            if !v.is_empty() {
                s.push_str(&format!("{k}: {v}\n"));
            }
        }
        if let Some(p) = self.priority {
            s.push_str(&format!("priority: {p}\n"));
        }
        for f in &self.files {
            s.push_str(&format!("file: {f}\n"));
        }
        for (k, v) in &self.settings {
            s.push_str(&format!("setting: {k} {v}\n"));
        }
        if !self.public_key.is_empty() {
            s.push_str(&format!("public_key: {}\n", self.public_key));
        }
        if self.action == RequestAction::LogClip {
            s.push_str(&render_log(&self.clip, &self.log));
        } else if !self.clip.is_empty() {
            s.push_str(&format!("clip: {}\n", self.clip));
        }
        s
    }

    pub fn parse(text: &str) -> Result<Request> {
        let kv = parse_config(text);
        let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
        if get("format") != "magvault-request/1" {
            crate::bail!("not a magvault-request/1 file");
        }
        // The action is checked after the other fields, as it always was (the same first error).
        let action = get("action");
        let mut r = Request {
            id: get("request_id"),
            action: RequestAction::Create,
            project: get("project"),
            target: get("target"),
            name: get("name"),
            // §14 allowed: the request file's `requirements:` key, not the action.
            requirements: kv.iter().find(|(k, _)| k == "requirements").map(|(_, v)| Requirements::parse(v)),
            notes: get("notes"),
            job: get("job"),
            priority: match get("priority").as_str() {
                "" => None,
                p => Some(p.parse::<i64>().map_err(|_| Error::new(format!("priority {p:?} is not a number")))?),
            },
            mag: get("mag"),
            profile: get("profile"),
            files: kv.iter().filter(|(k, _)| k == "file").map(|(_, v)| v.clone()).collect(),
            clip: get("clip"),
            log: parse_log(&kv)?,
            export: get("export"),
            settings: parse_settings(&kv),
            public_key: get("public_key"),
            seq: match get("seq").as_str() {
                "" => None,
                n => Some(n.parse::<u64>().map_err(|_| Error::new(format!("seq {n:?} is not a number")))?),
            },
        };
        if !crate::util::uuid_ok(&r.id) {
            crate::bail!("bad request_id");
        }
        if !crate::util::uuid_ok(&r.job) && !r.job.is_empty() {
            crate::bail!("job is not a job UUID");
        }
        for f in &r.files {
            crate::catalog::safe_rel(f)?;
        }
        check_card_field("mag", &r.mag)?;
        check_card_field("profile", &r.profile)?;
        r.action = action.parse().map_err(|_| Error::new(format!("unknown action {action:?}")))?;
        check_fields(&r)?;
        Ok(r)
    }
}

/// A request's fields as its action needs them (after the action is known).
fn check_fields(r: &Request) -> Result<()> {
    for (what, v) in [("project", &r.project), ("target", &r.target)] {
        if !v.is_empty() && !crate::util::uuid_ok(v) {
            crate::bail!("{what} is not a project UUID");
        }
    }
    check_card_field("project name", &r.name)?;
    check_card_field("project notes", &r.notes)?;
    use super::checks::*;
    match r.action.group() {
        Group::Logging => check_logging(r),
        Group::Library => check_library(r),
        Group::Settings => check_settings(r),
        Group::Keys => check_keys(r),
        Group::Zmag => check_zmag(r),
        Group::Project | Group::Encoder => Ok(()),
    }
}

/// `setting: <key> <value>` lines.
fn parse_settings(kv: &[(String, String)]) -> Vec<(String, String)> {
    kv.iter()
        .filter(|(k, _)| k == "setting")
        .map(|(_, v)| {
            let (k, v) = v.split_once(' ').unwrap_or((v, ""));
            (k.to_string(), v.to_string())
        })
        .collect()
}

/// A `log-clip` request's fields: every one, so serve stores the clip's whole logging.
fn render_log(clip: &str, l: &ClipLog) -> String {
    let mut s = format!("clip: {clip}\n");
    for (k, v) in [("description", &l.description), ("technical_note", &l.technical_note)] {
        s.push_str(&format!("{k}: {v}\n"));
    }
    s.push_str(&format!("rating: {}\n", l.rating.map(|r| r.to_string()).unwrap_or_default()));
    s.push_str(&format!("slow_motion: {}\n", if l.slow_motion { "yes" } else { "no" }));
    s.push_str(&format!("shot_type: {}\n", l.shot_type.map(ShotType::as_str).unwrap_or_default()));
    for (k, names) in [("tag", &l.tags), ("camera_operator", &l.camera_operators), ("director_producer", &l.directors)]
    {
        for n in names {
            s.push_str(&format!("{k}: {n}\n"));
        }
    }
    s
}

fn parse_log(kv: &[(String, String)]) -> Result<ClipLog> {
    let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let all = |k: &str| kv.iter().filter(|(a, _)| a == k).map(|(_, v)| v.clone()).collect();
    Ok(ClipLog {
        description: get("description"),
        technical_note: get("technical_note"),
        rating: match get("rating").as_str() {
            "" => None,
            n => Some(n.parse::<u8>().map_err(|_| Error::new(format!("rating {n:?} is not 1-5")))?),
        },
        slow_motion: get("slow_motion") == "yes",
        shot_type: match get("shot_type").as_str() {
            "" => None,
            t => Some(t.parse()?),
        },
        tags: all("tag"),
        camera_operators: all("camera_operator"),
        directors: all("director_producer"),
    })
}

/// What `serve` answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub ok: bool,
    pub message: String,
    pub project: String,
}

pub(super) fn render_outcome(o: &Outcome) -> String {
    format!(
        "format: {OUTCOME_FORMAT}\nstatus: {}\nproject: {}\nmessage: {}\n",
        if o.ok { "ok" } else { "refused" },
        o.project,
        o.message.replace('\n', " ")
    )
}

/// The version line (rulebook §17) of serve's answers, `<id>.result` (Project manager) and
/// `jobcard-<id>.result`, their first line. Answers without it (before Wave 6) are read too.
pub const OUTCOME_FORMAT: &str = "magvault-outcome/1";

/// serve's answer; one in another format version is a refusal that says so.
pub(super) fn parse_outcome(text: &str) -> Outcome {
    let text = match crate::textfile::versioned(text, OUTCOME_FORMAT) {
        Ok(t) => t,
        Err(e) => return Outcome { ok: false, message: e, project: String::new() },
    };
    let kv = parse_config(text);
    let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    Outcome { ok: get("status") == "ok", message: get("message"), project: get("project") }
}

/// Is `serve` running (its heartbeat is fresh)?
pub fn serve_alive(cfg: &Config) -> std::result::Result<(), String> {
    crate::gate::serve_state(&results_dir(cfg)).alive()
}

/// D2: a spool's counter file, `<spool>/seq`: its version line and the last number given out.
pub const SEQ_FILE: &str = "seq";
/// The counter file's version line (rulebook §17).
pub const SEQ_FORMAT: &str = "magvault-seq/1";

/// D2: the next sequence number for a request written into the spool `dir`. One counter per
/// spool (the Project manager's, and each client key's Job card folder), kept in
/// `<dir>/seq` under a file lock, so two writers never take the same number; it survives
/// restarts. Numbers only grow; a request that is then not written leaves a gap.
pub fn next_seq(dir: &Path) -> Result<u64> {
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
    set_mode(&path, 0o660);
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

/// D2: the order serve applies a spool's requests in. Those with a `seq:` first, lowest
/// first; then those without one (written before D2, or unreadable, which are answered as
/// such) in the spool's own order `key`, which also breaks ties between equal numbers.
pub(super) fn in_seq_order<K: Ord>(reqs: Vec<(K, PathBuf)>) -> Vec<PathBuf> {
    let mut keyed: Vec<_> = reqs
        .into_iter()
        .map(|(key, path)| {
            let seq = std::fs::read_to_string(&path).ok().and_then(|t| Request::parse(&t).ok()).and_then(|r| r.seq);
            (seq.is_none(), seq.unwrap_or(0), key, path)
        })
        .collect();
    keyed.sort();
    keyed.into_iter().map(|(_, _, _, path)| path).collect()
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
        req.seq = Some(next_seq(&dir)?);
    }
    let tmp = dir.join(format!("{}.tmp", req.id));
    std::fs::write(&tmp, req.render()).map_err(|e| {
        Error::new(format!("cannot write {}: {e} (is this account in group magvault-producer?)", tmp.display()))
    })?;
    set_mode(&tmp, 0o660);
    std::fs::rename(&tmp, dir.join(format!("{}.req", req.id)))
        .map_err(|e| Error::new(format!("cannot queue the request: {e}")))?;
    Ok(())
}

/// The result of a request, if serve has written it.
pub fn result(cfg: &Config, id: &str) -> Option<Outcome> {
    std::fs::read_to_string(results_dir(cfg).join(format!("{id}.result"))).ok().map(|t| parse_outcome(&t))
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

/// Submit and wait: the request's outcome as a result (refused → error).
pub fn run(cfg: &Config, req: &Request, timeout: Duration) -> Result<Outcome> {
    submit(cfg, req)?;
    let o = wait(cfg, &req.id, timeout)?;
    if !o.ok {
        crate::bail!("refused by serve: {}", o.message);
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_spool(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mv-seq-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_spools_sequence_numbers_grow_and_survive_a_restart() {
        let d = temp_spool("grow");
        assert_eq!([next_seq(&d).unwrap(), next_seq(&d).unwrap(), next_seq(&d).unwrap()], [1, 2, 3]);
        // The counter is a file: a new run (a new process) goes on from it.
        assert_eq!(std::fs::read_to_string(d.join(SEQ_FILE)).unwrap(), "format: magvault-seq/1\n3\n");
        assert_eq!(next_seq(&d).unwrap(), 4);
        // Grows past a longer number, in place.
        std::fs::write(d.join(SEQ_FILE), "format: magvault-seq/1\n99\n").unwrap();
        assert_eq!(next_seq(&d).unwrap(), 100);
        assert_eq!(std::fs::read_to_string(d.join(SEQ_FILE)).unwrap(), "format: magvault-seq/1\n100\n");
        // An unreadable counter refuses rather than start again from 1.
        std::fs::write(d.join(SEQ_FILE), "format: magvault-seq/1\nlots\n").unwrap();
        assert!(next_seq(&d).unwrap_err().msg().contains("unreadable"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn writers_at_the_same_time_never_share_a_sequence_number() {
        let d = temp_spool("race");
        let writers: Vec<_> = (0..8)
            .map(|_| {
                let d = d.clone();
                std::thread::spawn(move || (0..25).map(|_| next_seq(&d).unwrap()).collect::<Vec<u64>>())
            })
            .collect();
        let mut all: Vec<u64> = writers.into_iter().flat_map(|w| w.join().unwrap()).collect();
        all.sort_unstable();
        assert_eq!(all, (1..=200).collect::<Vec<u64>>());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_spool_is_applied_by_seq_then_the_requests_without_one_in_its_own_order() {
        let d = temp_spool("order");
        let write = |name: &str, seq: Option<u64>| {
            let mut r = Request::new(RequestAction::EncoderPause).unwrap();
            r.seq = seq;
            let p = d.join(format!("{name}.req"));
            std::fs::write(&p, r.render()).unwrap();
            p
        };
        // (the spool's own key, the file): the key alone would give a, b, c, d, e.
        let reqs = vec![
            (1, write("a", None)),
            (2, write("b", Some(3))),
            (3, write("c", Some(1))),
            (4, write("d", Some(1))),
            (5, write("e", Some(2))),
        ];
        std::fs::write(d.join("f.req"), "not a request\n").unwrap();
        let mut with_bad = reqs.clone();
        with_bad.push((0, d.join("f.req")));
        let names: Vec<String> =
            in_seq_order(with_bad).iter().map(|p| p.file_stem().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["c", "d", "e", "b", "f", "a"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_log_clip_request_carries_the_whole_logging_and_reads_back() {
        let mut r = Request::new(RequestAction::LogClip).unwrap();
        r.clip = "cce28b9f-0000-4000-8000-000000000011".into();
        r.log = ClipLog {
            description: "Sun setting: stage left".into(),
            rating: Some(4),
            slow_motion: true,
            shot_type: Some(ShotType::Close),
            tags: vec!["sunset".into(), "crowd".into()],
            camera_operators: vec!["Thabo".into()],
            directors: vec!["Naledi Dlamini".into()],
            ..Default::default()
        };
        let text = r.render();
        assert!(text.contains("technical_note: \n"), "an empty field is sent too: {text}");
        assert_eq!(Request::parse(&text).unwrap(), r);
        // Cleared fields read back cleared.
        r.log = ClipLog::default();
        assert_eq!(Request::parse(&r.render()).unwrap(), r);
        // What serve could not store is refused when read.
        let bad = |from: &str, to: &str| Request::parse(&r.render().replacen(from, to, 1)).unwrap_err().into_msg();
        assert!(bad("rating: \n", "rating: 7\n").contains("rating 7"));
        assert!(bad("shot_type: \n", "shot_type: dolly\n").contains("dolly"));
        assert!(bad("clip: cce28b9f", "clip: x").contains("clip is not a clip UUID"));
        let mut card = Request::new(RequestAction::LogCard).unwrap();
        assert!(Request::parse(&card.render()).unwrap_err().msg().contains("mag is not a mag UUID"));
        card.mag = "cce28b9f-0000-4000-8000-000000000012".into();
        assert_eq!(Request::parse(&card.render()).unwrap(), card);
        assert!(!card.render().contains("clip:"), "only log-clip sends the fields");
        assert_eq!(
            [RequestAction::LogClip, RequestAction::JobNew, RequestAction::Merge].map(RequestAction::module),
            ["logging", "encoder", "project"]
        );
    }

    #[test]
    fn export_requests_carry_their_export_and_read_back() {
        let x = "cce28b9f-0000-4000-8000-000000000021";
        let mut add = Request::new(RequestAction::ExportAdd).unwrap();
        (add.export, add.clip) = (x.into(), "cce28b9f-0000-4000-8000-000000000022".into());
        assert_eq!(Request::parse(&add.render()).unwrap(), add);
        let mut create = Request::new(RequestAction::ExportCreate).unwrap();
        (create.export, create.name, create.project) =
            (x.into(), "Bamba-Cutaways".into(), "cce28b9f-0000-4000-8000-000000000023".into());
        assert_eq!(Request::parse(&create.render()).unwrap(), create);
        create.name = "has space".into();
        assert!(Request::parse(&create.render()).unwrap_err().msg().contains("export name"));
        let start = Request::new(RequestAction::ExportStart).unwrap();
        assert!(Request::parse(&start.render()).unwrap_err().msg().contains("export is not an export UUID"));
        assert_eq!(RequestAction::ExportStart.module(), "library");
    }

    #[test]
    fn request_actions_are_the_words_of_the_request_format() {
        // `action:` in magvault-request/1 files (rulebook §8): never renamed.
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
                "job-priority",
                "job-new",
                "log-clip",
                "log-card",
                "log-complete",
                "log-reopen",
                "log-revert",
                "export-create",
                "export-add",
                "export-start",
                "settings-save",
                "key-add",
                "key-revoke",
                "zmag-copy",
                "zmag-auto",
                "mag-evict",
                "mag-unevict",
                "mag-purge",
                "zmag-forget",
                "drive-failing"
            ]
        );
        let encoder: Vec<&str> =
            RequestAction::ALL.iter().filter(|a| a.group() == Group::Encoder).map(|a| a.as_str()).collect();
        assert_eq!(encoder.len(), 8);
        assert!(encoder.iter().all(|a| a.starts_with("encoder-") || a.starts_with("job-")));
    }

    #[test]
    fn a_key_request_carries_a_label_and_only_a_public_key() {
        let mut r = Request::new(RequestAction::KeyAdd).unwrap();
        r.name = "dit-cart-a".into();
        r.public_key = crate::keys::fixtures::ED_B.into();
        let text = r.render();
        assert!(text.contains(&format!("public_key: {}\n", crate::keys::fixtures::ED_B)), "{text}");
        assert_eq!(Request::parse(&text).unwrap(), r);
        assert!(r.action.is_admin_only() && RequestAction::KeyRevoke.is_admin_only());
        assert_eq!(r.action.module(), "keys");
        let bad = text.replace("public_key: ssh-ed25519", "public_key: ssh-dss");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("not a public key type"));
        let bad = text.replace("name: dit-cart-a", "name: Not A Label");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("not a client label"));
        let mut r = Request::new(RequestAction::KeyRevoke).unwrap();
        r.name = "dit-cart-a".into();
        assert_eq!(Request::parse(&r.render()).unwrap(), r, "a revoke has no key");
    }

    #[test]
    fn a_settings_request_carries_its_roots_and_is_the_admins() {
        let mut r = Request::new(RequestAction::SettingsSave).unwrap();
        r.settings = vec![("logs".into(), "/var/log/magvault".into()), ("bins".into(), "/srv/my bins".into())];
        let text = r.render();
        assert!(text.contains("setting: logs /var/log/magvault\nsetting: bins /srv/my bins\n"), "{text}");
        assert_eq!(Request::parse(&text).unwrap(), r, "a path with a space too");
        assert!(
            r.action.is_admin_only() && RequestAction::JobNew.is_admin_only() && !RequestAction::Close.is_admin_only()
        );
        assert_eq!(r.action.module(), "settings");
        let bad = text.replace("setting: logs", "setting: incoming");
        assert!(Request::parse(&bad).unwrap_err().msg().contains("not a path.conf root"));
        r.settings.clear();
        assert!(Request::parse(&r.render()).unwrap_err().msg().contains("at least one root"));
    }

    #[test]
    fn request_roundtrip_and_validation() {
        let mut r = Request::new(RequestAction::Create).unwrap();
        r.name = "Night unit".into();
        r.notes = "B cam".into();
        r.requirements = Some(Requirements { fps: Some(25), ..Default::default() });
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
        let mut r = Request::new(RequestAction::Rename).unwrap();
        r.project = "cce28b9f-0000-4000-8000-000000000001".into();
        r.name = "Night".into();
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
        let o = Outcome { ok: false, message: "x\ny".into(), project: "p".into() };
        let back = parse_outcome(&render_outcome(&o));
        assert_eq!((back.ok, back.message.as_str(), back.project.as_str()), (false, "x y", "p"));
        // As written (the version line first), and without the line (before Wave 6).
        for o in [o, Outcome { ok: true, message: "requirements changed".into(), project: "Night".into() }] {
            let text = render_outcome(&o);
            let line = format!("format: {OUTCOME_FORMAT}\n");
            assert!(text.starts_with(&line));
            let now = parse_outcome(&text[line.len()..]);
            let with = parse_outcome(&text);
            assert_eq!((with.ok, with.message, with.project), (now.ok, now.message, now.project));
        }
        let newer = parse_outcome(&format!(
            "format: magvault-outcome/2\n{}",
            render_outcome(&Outcome { ok: true, message: String::new(), project: String::new() })
        ));
        assert!(!newer.ok && newer.message.contains("magvault-outcome/2"));
    }

    #[test]
    fn every_action_is_in_one_group_with_its_log_module_and_admin_rule() {
        let mut by_group: Vec<(&str, bool, usize)> = Vec::new();
        for a in RequestAction::ALL {
            let g = a.group();
            assert_eq!((a.module(), a.is_admin_only()), (g.module(), g.admin_only()), "{a}");
            match by_group.iter_mut().find(|(m, _, _)| *m == g.module()) {
                Some(row) => row.2 += 1,
                None => by_group.push((g.module(), g.admin_only(), 1)),
            }
        }
        by_group.sort();
        assert_eq!(
            by_group,
            [
                ("encoder", true, 8),
                ("keys", true, 2),
                ("library", false, 3),
                ("logging", false, 5),
                ("project", false, 7),
                ("settings", true, 1),
                ("zmag", true, 7),
            ]
        );
    }
}
