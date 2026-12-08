//! A Project manager request: the action words, the request file (`<spool>/<id>.req`) and
//! serve's answer (`<results>/<id>.result`), and the round trip from the TUI or the CLI
//! (submit, then wait for the answer).

use super::{results_dir, set_mode, spool_dir};
use crate::cardinfo::Requirements;
use crate::config::Config;
use crate::error::{Error, Result};
use crate::textfile::{check_card_field, parse_config};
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
    }
}

impl RequestAction {
    /// An Encoder action (admin only).
    pub fn is_encoder(self) -> bool {
        matches!(
            self,
            RequestAction::EncoderOpen
                | RequestAction::EncoderPause
                | RequestAction::EncoderResume
                | RequestAction::JobRetry
                | RequestAction::JobCancel
                | RequestAction::JobRequeue
                | RequestAction::JobPriority
                | RequestAction::JobNew
        )
    }
}

/// One Project manager request.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    pub id: String,
    pub action: RequestAction,
    /// The project acted on (all actions but `create`).
    pub project: String,
    /// `merge`: the real project the temp goes into.
    pub target: String,
    /// `create`, `rename`, `approve` (optional there).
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
    /// `seq:` (decision D2): the order of requests sent together. Written after the version
    /// line when set, read when present. Nothing sets it yet, and serve does not order by it.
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
        for (k, v) in [("job", &self.job), ("mag", &self.mag), ("profile", &self.profile)] {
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
        for (what, v) in [("project", &r.project), ("target", &r.target)] {
            if !v.is_empty() && !crate::util::uuid_ok(v) {
                crate::bail!("{what} is not a project UUID");
            }
        }
        check_card_field("project name", &r.name)?;
        check_card_field("project notes", &r.notes)?;
        Ok(r)
    }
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
    let st = crate::gate::serve_state(&results_dir(cfg));
    if st == "serve alive" {
        Ok(())
    } else {
        Err(st)
    }
}

/// Write the request into the spool (refused, with nothing written, when serve is down: a
/// request that waits for a later start would surprise the producer).
pub fn submit(cfg: &Config, req: &Request) -> Result<()> {
    if let Err(st) = serve_alive(cfg) {
        crate::bail!("{st}; the Project manager needs serve running (nothing was sent)");
    }
    let dir = spool_dir(cfg);
    if !dir.is_dir() {
        crate::bail!("the producer spool {} does not exist; start serve once as the magvault user", dir.display());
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
                "job-new"
            ]
        );
        let encoder: Vec<&str> = RequestAction::ALL.iter().filter(|a| a.is_encoder()).map(|a| a.as_str()).collect();
        assert_eq!(encoder.len(), 8);
        assert!(encoder.iter().all(|a| a.starts_with("encoder-") || a.starts_with("job-")));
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
}
