//! Client → server transport (Phase 1).
//!
//! The client only ever talks to `magvault gate` on the server (forced command for its SSH
//! key): `ping`, `projects`, upload with rsync into its own spool, `commit <folder>`,
//! `status <folder>`. The server (`magvault serve`) verifies and commits; the client marks a
//! mag synced (field set) or removes it (local staging) only after `status` says
//! `committed`.
//!
//! `server_transport: local` (test only) runs the gate as a local process and rsyncs
//! straight into the spool folder; everything else is identical.
//!
//! Server status (PLAN.md "Client ↔ server status"): the server is ready only when the
//! gate answers *and* reports `serve alive`; SSH up with serve down is "server up,
//! committer down". Ingest and sync wait for a committer that is down for at most
//! `committer_wait` seconds, then stop with a clear message (the mag stays pending).
//!
//! Client issues (PLAN.md "Client issues on the server log"): operational problems and,
//! with debug on, DEBUG lines are queued in `<config>/issues.pending` and sent with the
//! gate's `log` verb when the gate answers. Bounded, identical lines rate-limited.

use crate::cardinfo::Requirements;
use crate::config::{ClientConfig, ServerLink};
use crate::error::{Context, Error, Result};
use crate::ingest::{self, Kind};
use crate::interrupt;
use crate::log::Level;
use crate::temps;
use crate::textfile::atomic_write;
use crate::util::esc;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct Transport {
    link: ServerLink,
}

/// What `ping` found when the gate answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerStatus {
    /// Gate up and `magvault serve` alive: commits are accepted.
    Ready,
    /// Gate up, committer down (the reason from the heartbeat).
    CommitterDown(String),
}

pub const COMMITTER_DOWN: &str = "server up, committer down";

const SSH_OPTS: &[&str] = &["-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "StrictHostKeyChecking=yes"];

impl Transport {
    pub fn new(cc: &ClientConfig) -> Option<Transport> {
        cc.server.clone().map(|link| Transport { link })
    }

    pub fn describe(&self) -> String {
        match &self.link {
            ServerLink::Ssh { user, host, .. } => format!("{user}@{host}"),
            ServerLink::Local { label, .. } => format!("local test gate ({label})"),
        }
    }

    fn ssh_base(user: &str, host: &str, key: &Option<PathBuf>) -> Vec<String> {
        let mut v: Vec<String> = SSH_OPTS.iter().map(|s| s.to_string()).collect();
        if let Some(k) = key {
            v.push("-i".into());
            v.push(k.display().to_string());
        }
        v.push(format!("{user}@{host}"));
        v
    }

    /// Run one gate command; stdout on success.
    pub fn call(&self, cmd: &str) -> Result<String> {
        self.call_input(cmd, None)
    }

    /// Run one gate command with `input` on its stdin (the `log` verb).
    pub fn call_input(&self, cmd: &str, input: Option<&str>) -> Result<String> {
        let mut c = match &self.link {
            ServerLink::Ssh { user, host, key } => {
                let mut c = Command::new("ssh");
                c.args(Self::ssh_base(user, host, key)).arg(cmd);
                c
            }
            ServerLink::Local { spool, results, label } => {
                let mut c = Command::new(std::env::current_exe().ctx("cannot find the magvault binary")?);
                c.arg("gate").arg("--spool").arg(spool).arg("--results").arg(results).arg("--client").arg(label);
                c.env("SSH_ORIGINAL_COMMAND", cmd);
                c
            }
        };
        let verb = cmd.split(' ').next().unwrap_or("");
        if verb != "log" {
            crate::log::dbg("gate", &format!("call {verb}"));
        }
        let mut child = c
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ctx("cannot reach the server")?;
        if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
            use std::io::Write;
            // A gate that exits early fails the call itself, which is reported.
            let _ = stdin.write_all(text.as_bytes());
        }
        let out = child.wait_with_output().ctx("cannot reach the server")?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            crate::bail!("server gate refused `{verb}`: {}", esc(err.trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// `Err`: the gate cannot be reached (offline). Otherwise ready or committer down.
    pub fn ping(&self) -> Result<ServerStatus> {
        let out = match self.call("ping") {
            Ok(o) => o,
            Err(e) => {
                queue_issue(Level::Warn, &format!("cannot reach the server: {}", first_line(e.msg())));
                return Err(e);
            }
        };
        let mut lines = out.lines();
        if !lines.next().unwrap_or("").starts_with("magvault-gate ok") {
            crate::bail!("unexpected answer from the server: {}", esc(&out));
        }
        let st = parse_serve(lines.next().unwrap_or(""));
        if let ServerStatus::CommitterDown(why) = &st {
            queue_issue(Level::Warn, &format!("{COMMITTER_DOWN} ({why})"));
        }
        flush_issues(self);
        Ok(st)
    }

    /// Ready, or wait up to `wait` seconds for a committer that is down. `what` names the
    /// waiting step for the messages ("ingest", "sync").
    pub fn wait_ready(&self, wait: u64, what: &str) -> Result<()> {
        let start = Instant::now();
        let mut said = false;
        loop {
            match self.ping()? {
                ServerStatus::Ready => {
                    if said {
                        crate::say!("server committer is back; continuing");
                    }
                    return Ok(());
                }
                ServerStatus::CommitterDown(why) => {
                    if !said {
                        crate::say!("WARNING: {COMMITTER_DOWN} ({why}); {what} waits up to {wait} s");
                        queue_issue(Level::Warn, &format!("{COMMITTER_DOWN}; {what} waiting"));
                        said = true;
                    }
                    if start.elapsed() >= Duration::from_secs(wait) {
                        let msg = format!(
                            "{COMMITTER_DOWN} for {wait} s ({why}); {what} stopped waiting, the mag stays pending here (run `magvault sync` once `magvault serve` runs on the server)"
                        );
                        queue_issue(
                            Level::Error,
                            &format!("timeout: {COMMITTER_DOWN} for {wait} s; {what} gave up, mag pending"),
                        );
                        crate::bail!("{msg}");
                    }
                }
            }
            sleep_checked(Duration::from_secs(wait.clamp(1, 5)))?;
        }
    }

    /// Open projects on the server: (uuid, name, kind).
    pub fn projects(&self) -> Result<Vec<(String, String, Kind)>> {
        Ok(parse_projects(&self.call("projects")?))
    }

    /// Is this client's key a producer key (may change the Job card)?
    pub fn producer(&self) -> Result<bool> {
        Ok(self.call("role")?.trim() == "producer")
    }

    /// Change an open project's requirements from the Job card (producer keys only); the
    /// gate waits for serve and returns its message.
    pub fn jobcard(&self, project: &str, req: &Requirements) -> Result<String> {
        // A refusal comes back as the gate's own error line ("error: …"): keep only the
        // reason, so it is printed once (hardware test 2026-12-02: "error: error: …").
        let out = self.call(&format!("jobcard {project} {}", req.render())).map_err(|e| {
            let m = e.msg().trim_start_matches("server gate refused `jobcard`: ");
            Error::new(m.strip_prefix("error: ").unwrap_or(m).to_string())
        })?;
        Ok(out.strip_prefix("ok ").unwrap_or(&out).to_string())
    }

    /// Mag → project on the server (raw `assignments` lines; see `pullback`).
    pub fn assignments(&self) -> Result<String> {
        self.call("assignments")
    }

    /// Requirements of open projects on the server (`uuid | fps=25 res=HD`).
    pub fn requirements(&self) -> Result<BTreeMap<String, Requirements>> {
        // §14 allowed: the gate verb `requirements` (a list), not a request action.
        Ok(parse_requirements(&self.call("requirements")?))
    }

    /// The server's camera profiles (id with its formats, gammas, gamuts). `None` when the
    /// server does not publish them yet (older gate, or serve has not run since the update).
    pub fn cameras(&self) -> Result<Option<Vec<ServerCamera>>> {
        let out = match self.call("cameras") {
            Ok(o) => o,
            Err(e) if e.msg().contains("command refused") => return Ok(None),
            Err(e) => return Err(e),
        };
        let v = parse_cameras(&out);
        Ok((!v.is_empty()).then_some(v))
    }

    /// rsync `rels` (relative to `src_root`) into the spool folder `<folder>/` on the server.
    pub fn upload(&self, src_root: &Path, rels: &[&str], folder: &str, list_file: &Path) -> Result<()> {
        match &self.link {
            ServerLink::Ssh { user, host, key } => {
                let mut e = String::from("ssh");
                for o in SSH_OPTS {
                    e.push(' ');
                    e.push_str(o);
                }
                if let Some(k) = key {
                    e.push_str(&format!(" -i {}", k.display()));
                }
                ingest::rsync_to(src_root, rels, &format!("{user}@{host}:{folder}/"), list_file, &["-e".into(), e])
            }
            ServerLink::Local { spool, label, .. } => {
                let dest = spool.join(label).join(folder);
                std::fs::create_dir_all(&dest).ctx(format!("cannot create {}", dest.display()))?;
                ingest::rsync_copy(src_root, rels, &dest, list_file)
            }
        }
    }

    pub fn commit(&self, folder: &str) -> Result<()> {
        let out = self.call(&format!("commit {folder}"))?;
        if out != crate::gate::CommitAnswer::Queued.as_str() {
            crate::bail!("server did not queue {folder}: {}", esc(&out));
        }
        Ok(())
    }

    /// The commit state of `folder` and the committer state.
    pub fn status(&self, folder: &str) -> Result<(String, ServerStatus)> {
        let out = self.call(&format!("status {folder}"))?;
        let mut lines = out.lines();
        let st = lines.next().unwrap_or("").trim().to_string();
        Ok((st, parse_serve(lines.next().unwrap_or(""))))
    }

    /// Wait until the server has verified and committed `folder`. Ctrl+C stops waiting (the
    /// mag stays pending and is picked up by the next sync). A committer that stays down
    /// for `wait` seconds ends the wait with a clear message.
    pub fn wait_committed(&self, folder: &str, wait: u64) -> Result<()> {
        let start = Instant::now();
        let mut last_note = Instant::now();
        let mut down_since: Option<Instant> = None;
        loop {
            interrupt::check()?;
            let (st, serve) = self.status(folder)?;
            use crate::gate::CommitAnswer;
            match st.parse::<CommitAnswer>() {
                Ok(CommitAnswer::Committed) => return Ok(()),
                Ok(CommitAnswer::Queued | CommitAnswer::Verifying) => {}
                _ if st.starts_with("error") => {
                    crate::bail!("the server refused {folder}: {}", esc(&st))
                }
                _ => crate::bail!("the server has no commit request for {folder} ({})", esc(&st)),
            }
            match &serve {
                ServerStatus::Ready => down_since = None,
                ServerStatus::CommitterDown(why) => {
                    let since = *down_since.get_or_insert_with(|| {
                        crate::say!(
                            "WARNING: {COMMITTER_DOWN} ({why}); waiting up to {wait} s for the commit of {folder}"
                        );
                        queue_issue(Level::Warn, &format!("{COMMITTER_DOWN}; commit of {folder} waiting"));
                        Instant::now()
                    });
                    if since.elapsed() >= Duration::from_secs(wait) {
                        queue_issue(
                            Level::Error,
                            &format!("timeout: {COMMITTER_DOWN} for {wait} s; {folder} uploaded but not committed"),
                        );
                        crate::bail!(
                            "{COMMITTER_DOWN} for {wait} s ({why}); {folder} is uploaded and queued on the server but not committed; it stays pending here (run `magvault sync` once `magvault serve` runs)"
                        );
                    }
                }
            }
            if start.elapsed() > Duration::from_secs(6 * 3600) {
                crate::bail!("no answer from the server for {folder} after 6 hours; it stays pending");
            }
            if last_note.elapsed() > Duration::from_secs(30) {
                crate::say!("waiting for the server to verify {folder} ({st}) …");
                last_note = Instant::now();
            }
            crate::out::send(crate::out::Msg::Progress { label: format!("server {st}"), done: 0, total: 0 });
            sleep_checked(Duration::from_secs(2))?;
        }
    }
}

fn sleep_checked(d: Duration) -> Result<()> {
    let end = Instant::now() + d;
    while Instant::now() < end {
        interrupt::check()?;
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").to_string()
}

/// The gate's committer line: `serve alive` or `serve down: …` (an old gate without the
/// line counts as down: nobody vouches for the committer).
pub fn parse_serve(line: &str) -> ServerStatus {
    let l = line.trim();
    if l == "serve alive" {
        ServerStatus::Ready
    } else if let Some(why) = l.strip_prefix("serve down: ") {
        ServerStatus::CommitterDown(why.to_string())
    } else {
        ServerStatus::CommitterDown("the server does not report its committer".into())
    }
}

// ---- client issues → server log ----------------------------------------------------------

const ISSUES_FILE: &str = "issues.pending";
const ISSUES_MAX_LINES: usize = 200;
const SAME_LINE_SECONDS: u64 = 60;

struct Issues {
    path: PathBuf,
    recent: std::collections::HashMap<String, Instant>,
    dropped: usize,
}

static ISSUES: std::sync::Mutex<Option<Issues>> = std::sync::Mutex::new(None);

/// Start the client-issue queue for this run; DEBUG lines are queued too (log forwarder).
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn start_issues(cc: &ClientConfig) {
    *ISSUES.lock().unwrap() = Some(Issues { path: cc.dir.join(ISSUES_FILE), recent: Default::default(), dropped: 0 });
    crate::log::set_forward(Some(|level, module, msg| queue_issue(level, &format!("{module}: {msg}"))));
}

/// Queue an operational problem (or a DEBUG line) for the server log. Never secrets: the
/// callers pass Magvault's own messages; the server cleans each line again.
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn queue_issue(level: Level, msg: &str) {
    let mut g = ISSUES.lock().unwrap();
    let Some(q) = g.as_mut() else { return };
    let key = format!("{} {msg}", level.as_str());
    if q.recent.get(&key).is_some_and(|t| t.elapsed() < Duration::from_secs(SAME_LINE_SECONDS)) {
        return;
    }
    q.recent.insert(key, Instant::now());
    let existing = std::fs::read_to_string(&q.path).map(|t| t.lines().count()).unwrap_or(0);
    if existing >= ISSUES_MAX_LINES {
        q.dropped += 1;
        return;
    }
    let line = format!(
        "{} [{}] {}\n",
        level.as_str(),
        crate::time::iso_utc(crate::time::now_secs()),
        crate::gate::clean_line(msg)
    );
    use std::io::Write;
    // Best effort: the issue is already in the client log; only its copy for the server is lost.
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&q.path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}

/// Send queued lines with the gate's `log` verb (best effort; kept on failure).
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn flush_issues(t: &Transport) {
    let (path, dropped) = {
        let mut g = ISSUES.lock().unwrap();
        let Some(q) = g.as_mut() else { return };
        (q.path.clone(), std::mem::take(&mut q.dropped))
    };
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    if dropped > 0 {
        text.push_str(&format!("WARN {dropped} more client line(s) dropped (client queue full)\n"));
    }
    if text.trim().is_empty() {
        return;
    }
    let sending = path.with_extension("sending");
    if std::fs::rename(&path, &sending).is_err() && dropped == 0 {
        return;
    }
    // Not through `call` (its DEBUG line would queue another line while sending).
    let ok = t.call_input("log", Some(&text)).is_ok();
    if ok {
        // Already sent; a leftover file is sent again next time (the server log may show it twice).
        let _ = std::fs::remove_file(&sending);
    } else {
        // Put the lines back in front of anything queued meanwhile.
        let newer = std::fs::read_to_string(&path).unwrap_or_default();
        // Best effort: the lines stay in the sending file, which is retried next time.
        let _ = std::fs::write(&path, format!("{}{newer}", std::fs::read_to_string(&sending).unwrap_or_default()));
        // Already sent; a leftover file is sent again next time (the server log may show it twice).
        let _ = std::fs::remove_file(&sending);
    }
}

/// End of a client command: send what is still queued if the server answers.
pub fn finish_issues(cc: &ClientConfig) {
    let has = std::fs::metadata(cc.dir.join(ISSUES_FILE)).map(|m| m.len() > 0).unwrap_or(false);
    if has {
        if let Some(t) = Transport::new(cc) {
            // Without the forwarder: a failed send must not queue more lines.
            crate::log::set_forward(None);
            flush_issues(&t);
        }
    }
}

/// `uuid | name | kind` lines (`uuid | name` from a Phase 1 server: every project there is
/// real).
pub fn parse_projects(text: &str) -> Vec<(String, String, Kind)> {
    text.lines()
        .filter_map(|l| {
            let (id, rest) = l.split_once(" | ")?;
            let (name, kind) = match rest.rsplit_once(" | ") {
                Some((n, k)) if Kind::parse(k).is_some() => (n, Kind::parse(k).expect("checked")),
                _ => (rest, Kind::Real),
            };
            (crate::util::uuid_ok(id) && !name.is_empty()).then(|| (id.to_string(), name.to_string(), kind))
        })
        .collect()
}

/// One camera profile as the server publishes it (`results/cameras.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCamera {
    pub id: String,
    pub formats: Vec<String>,
    pub gamma: Vec<String>,
    pub gamut: Vec<String>,
}

/// `id | fmt, fmt | gamma, gamma | gamut, gamut` per line (the `.cam` list values, which
/// never contain commas).
pub fn render_cameras(cams: &[crate::profiles::CameraProfile]) -> String {
    cams.iter()
        .map(|c| {
            format!("{} | {} | {} | {}\n", c.id, c.file_formats.join(", "), c.gamma.join(", "), c.gamut.join(", "))
        })
        .collect()
}

pub fn parse_cameras(text: &str) -> Vec<ServerCamera> {
    let list = |s: &str| crate::textfile::split_list(s);
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split(" | ").collect();
            let [id, f, g, m] = p.as_slice() else { return None };
            crate::profiles::valid_id(id).then(|| ServerCamera {
                id: id.to_string(),
                formats: list(f),
                gamma: list(g),
                gamut: list(m),
            })
        })
        .collect()
}

/// Camera values a mag will carry, checked against the server's profiles before anything
/// is uploaded (the server checks again on commit; it is authoritative).
pub fn check_server_camera(
    cams: &[ServerCamera],
    id: &str,
    format: &str,
    gamma: &str,
    gamut: &str,
) -> std::result::Result<(), String> {
    let Some(c) = cams.iter().find(|c| c.id == id) else {
        return Err(format!(
            "camera profile {id:?} is not on the server (the server has: {}); ask the admin to install it there, or pick a profile the server has",
            cams.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", ")
        ));
    };
    for (what, v, list) in [("format", format, &c.formats), ("gamma", gamma, &c.gamma), ("gamut", gamut, &c.gamut)] {
        if !list.iter().any(|x| x == v) {
            return Err(format!(
                "{what} {v:?} is not offered by the server's camera profile {id} (server: {})",
                list.join(", ")
            ));
        }
    }
    Ok(())
}

fn cameras_cache(cc: &ClientConfig) -> PathBuf {
    cc.dir.join("cameras.cache")
}

/// The server's camera profiles: fetched when online (and cached), else the cache.
/// `None` when nothing is known (no server list yet).
pub fn server_cameras(cc: &ClientConfig, t: Option<&Transport>) -> Option<Vec<ServerCamera>> {
    if let Some(t) = t {
        if let Ok(Some(v)) = t.cameras() {
            let text: String = v
                .iter()
                .map(|c| {
                    format!("{} | {} | {} | {}\n", c.id, c.formats.join(", "), c.gamma.join(", "), c.gamut.join(", "))
                })
                .collect();
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cameras_cache(cc), text.as_bytes());
            return Some(v);
        }
    }
    let v = parse_cameras(&std::fs::read_to_string(cameras_cache(cc)).ok()?);
    (!v.is_empty()).then_some(v)
}

pub fn parse_requirements(text: &str) -> BTreeMap<String, Requirements> {
    text.lines()
        .filter_map(|l| l.split_once(" | "))
        .filter(|(id, _)| crate::util::uuid_ok(id))
        .map(|(id, r)| (id.to_string(), Requirements::parse(r)))
        .filter(|(_, r)| !r.is_empty())
        .collect()
}

fn req_cache_path(cc: &ClientConfig) -> PathBuf {
    cc.dir.join("requirements.cache")
}

/// Requirements of known projects: the server's (fetched when online, else cached) plus
/// those of the temp projects this client created that the server does not list yet.
pub fn requirements(cc: &ClientConfig, t: Option<&Transport>) -> BTreeMap<String, Requirements> {
    let mut server = None;
    if let Some(t) = t {
        if let Ok(r) = t.requirements() {
            let text: String = r.iter().map(|(id, q)| format!("{id} | {}\n", q.render())).collect();
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&req_cache_path(cc), text.as_bytes());
            server = Some(r);
        }
    }
    let mut all =
        server.unwrap_or_else(|| parse_requirements(&std::fs::read_to_string(req_cache_path(cc)).unwrap_or_default()));
    for t in temps::load(cc) {
        all.entry(t.id).or_insert(t.req);
    }
    all
}

/// Whether this client's key is a producer key: asked when online (and cached in
/// `<config>/role.cache`), else the cache; `None` when never known.
pub fn producer_role(cc: &ClientConfig, t: Option<&Transport>) -> Option<bool> {
    let path = cc.dir.join("role.cache");
    if let Some(t) = t {
        if let Ok(p) = t.producer() {
            // The cache only serves offline use; the fresh answer is returned either way.
            let _ = atomic_write(&path, if p { b"producer\n" } else { b"operator\n" });
            return Some(p);
        }
    }
    std::fs::read_to_string(path).ok().map(|t| t.trim() == "producer")
}

fn cache_path(cc: &ClientConfig) -> PathBuf {
    cc.dir.join("projects.cache")
}

/// Open projects: from the server when reachable (and cached), else from the cache, plus the
/// temp projects this client created that the server does not list yet. No project is
/// ever matched by name (PLAN.md "Temp project names").
pub fn projects(cc: &ClientConfig, t: Option<&Transport>) -> Vec<temps::Known> {
    let mut server = None;
    if let Some(t) = t {
        if let Ok(p) = t.projects() {
            let text: String = p.iter().map(|(id, n, k)| format!("{id} | {n} | {}\n", k.as_str())).collect();
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cache_path(cc), text.as_bytes());
            server = Some(p);
        }
    }
    let online = server.is_some();
    let list = server
        .unwrap_or_else(|| std::fs::read_to_string(cache_path(cc)).map(|t| parse_projects(&t)).unwrap_or_default());
    temps::merge(cc, list, online)
}

/// Keep a new temp chosen on the command line (`--project <new name> --require-fps …`).
pub fn remember_project(cc: &ClientConfig, project: &ingest::ProjectChoice) -> Result<()> {
    if let ingest::ProjectChoice::New { id, name, req, notes } = project {
        temps::remember(cc, id, name, *req, notes)?;
    }
    Ok(())
}

/// Client project choice (PLAN.md "Producer key"): `--project-id` must be a known open
/// project; `--project` takes the open real project with that name, then a known temp
/// project, then a new temp project (needs `--require-fps`; refused when the name is in use
/// in another letter case). A local temp (not on the server yet) is sent as new: the server
/// creates it from the magcard.
pub fn choose_project(
    cc: &ClientConfig,
    a: &ingest::Args,
    known: &[temps::Known],
    reqs: &BTreeMap<String, Requirements>,
) -> Result<ingest::ProjectChoice> {
    let p = if let Some(id) = &a.project_id {
        let k = known.iter().find(|k| &k.id == id).ok_or_else(|| {
            Error::new(format!("project {id} is not an open project known to this client (connect once to refresh)"))
        })?;
        ingest::ProjectChoice::Existing { id: k.id.clone(), name: k.name.clone(), status: "open".into(), kind: k.kind }
    } else {
        let name = ingest::project_name_arg(a)?;
        let rows: Vec<ingest::Known> = known
            .iter()
            .filter(|k| k.name == name)
            .map(|k| ingest::Known { id: k.id.clone(), name: k.name.clone(), open: true, kind: k.kind })
            .collect();
        ingest::pick_project(&name, &rows)?
    };
    let p = match p {
        ingest::ProjectChoice::Existing { id, .. } if known.iter().any(|k| k.id == id && k.local()) => {
            let t = temps::get(cc, &id)
                .ok_or_else(|| Error::new(format!("temp project {id} vanished from {}", temps::FILE)))?;
            ingest::ProjectChoice::New { id: t.id, name: t.name, req: t.req, notes: t.notes }
        }
        ingest::ProjectChoice::New { name, .. } => {
            let req = a.requirements.unwrap_or_default();
            let name =
                temps::check(known, &name, &req, "", None).map_err(|e| match e.msg().contains("frame rate") {
                    true => Error::new(ingest::FPS_NEEDED.into()),
                    false => e,
                })?;
            return Ok(ingest::ProjectChoice::New { id: crate::util::uuid_v4()?, name, req, notes: String::new() });
        }
        p => p,
    };
    // Flags on a project that exists (here or on the server) must match its requirements.
    let current = reqs.get(p.id()).copied().unwrap_or_default();
    if let Some(r) = &a.requirements {
        if *r != current {
            crate::bail!(
                "project {} already exists with requirements {}; requirements are set when a project is created (given: {})",
                p.name(),
                current.display(),
                r.display()
            );
        }
    }
    Ok(p)
}

/// Requirements of the chosen project (a new one: its own).
pub fn project_requirements(p: &ingest::ProjectChoice, reqs: &BTreeMap<String, Requirements>) -> Requirements {
    match p {
        ingest::ProjectChoice::New { req, .. } => *req,
        ingest::ProjectChoice::Existing { id, .. } => reqs.get(id).copied().unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_camera_list_roundtrip_and_check() {
        let cam = crate::profiles::parse_camera(
            Path::new("sony-a7siii.cam"),
            "name: Sony A7S III\nid: sony-a7siii\nvendor: Sony\nfile_formats: XAVC S, ProRes RAW\ndefault_format: XAVC S\n\
             gamma: S-Log3, Rec.709\ndefault_gamma: S-Log3\ngamut: S-Gamut3.Cine\ndefault_gamut: S-Gamut3.Cine\n",
        )
        .unwrap();
        let list = parse_cameras(&render_cameras(&[cam]));
        assert_eq!(list[0].formats, vec!["XAVC S".to_string(), "ProRes RAW".to_string()]);
        assert!(check_server_camera(&list, "sony-a7siii", "XAVC S", "S-Log3", "S-Gamut3.Cine").is_ok());
        assert!(check_server_camera(&list, "sony-fx6", "XAVC S", "S-Log3", "S-Gamut3.Cine")
            .unwrap_err()
            .contains("not on the server"));
        assert!(check_server_camera(&list, "sony-a7siii", "XAVC S", "HLG", "S-Gamut3.Cine")
            .unwrap_err()
            .contains("gamma \"HLG\""));
        let r = parse_requirements("cce28b9f-0000-4000-8000-000000000001 | fps=25 res=HD\nnot-a-uuid | fps=25\n");
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn project_resolution_real_then_temp_then_new_temp() {
        use crate::temps::{Known, Lock};
        let dir = std::env::temp_dir().join(format!("mv-choose-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cc = ClientConfig::for_tests(&dir);
        // Phase 1 server lines (no kind) are real; Phase 2 lines carry it.
        let p = parse_projects(
            "cce28b9f-0000-4000-8000-000000000001 | Old\ncce28b9f-0000-4000-8000-000000000002 | A | b | temp\n",
        );
        assert_eq!(p[0].2, Kind::Real);
        assert_eq!((p[1].1.as_str(), p[1].2), ("A | b", Kind::Temp));
        let local =
            crate::temps::create(&cc, &[], "Local", Requirements { fps: Some(25), ..Default::default() }, "n").unwrap();
        let known = vec![
            Known {
                id: "cce28b9f-0000-4000-8000-000000000001".into(),
                name: "Night".into(),
                kind: Kind::Real,
                lock: Lock::Real,
            },
            Known {
                id: "cce28b9f-0000-4000-8000-000000000002".into(),
                name: "Night".into(),
                kind: Kind::Temp,
                lock: Lock::OnServer,
            },
            Known {
                id: "cce28b9f-0000-4000-8000-000000000003".into(),
                name: "Day".into(),
                kind: Kind::Temp,
                lock: Lock::OnServer,
            },
            Known { id: local.id.clone(), name: "Local".into(), kind: Kind::Temp, lock: Lock::Free },
        ];
        let reqs = BTreeMap::new();
        let args = |name: &str, fps: Option<&str>| ingest::Args {
            project: Some(name.into()),
            requirements: fps.map(|f| Requirements::from_flags(Some(f), None, None).unwrap()),
            ..Default::default()
        };
        let pick = |a: &ingest::Args| choose_project(&cc, a, &known, &reqs);
        // Real first, then a known temp.
        assert!(matches!(
            pick(&args("Night", None)).unwrap(),
            ingest::ProjectChoice::Existing { kind: Kind::Real, .. }
        ));
        assert!(matches!(pick(&args("Day", None)).unwrap(), ingest::ProjectChoice::Existing { kind: Kind::Temp, .. }));
        // A local temp is sent as new, with its stored requirements and notes.
        match pick(&args("Local", None)).unwrap() {
            ingest::ProjectChoice::New { id, req, notes, .. } => {
                assert_eq!((id, req.render(), notes), (local.id.clone(), "fps=25".into(), "n".into()))
            }
            p => panic!("{p:?}"),
        }
        // A new name: a new temp, FPS required; a name in another case is in use.
        assert!(pick(&args("Dusk", None)).unwrap_err().msg().contains("--require-fps"));
        assert!(
            matches!(pick(&args("Dusk", Some("50"))).unwrap(), ingest::ProjectChoice::New { req, .. } if req.fps == Some(50))
        );
        assert!(pick(&args("night", Some("25"))).unwrap_err().msg().contains("already used"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn committer_line_decides_ready() {
        assert_eq!(parse_serve("serve alive"), ServerStatus::Ready);
        assert_eq!(
            parse_serve("serve down: no heartbeat for 40 s"),
            ServerStatus::CommitterDown("no heartbeat for 40 s".into())
        );
        // An answer without the committer line is never "ready".
        assert!(matches!(parse_serve(""), ServerStatus::CommitterDown(_)));
    }

    #[test]
    fn rsync_progress2_lines() {
        assert_eq!(
            ingest::parse_progress2("     1,000,000  50%    1.00MB/s    0:00:01 (xfr#1, to-chk=1/2)"),
            Some((1_000_000, 2_000_000))
        );
        assert_eq!(ingest::parse_progress2("        32,768 100%  1.00MB/s"), Some((32_768, 32_768)));
        assert_eq!(ingest::parse_progress2("sending incremental file list"), None);
    }

    #[test]
    fn debug_setting_yes_no() {
        let f = Path::new("magvault.conf");
        let m = |v: &str| std::collections::BTreeMap::from([("debug".to_string(), v.to_string())]);
        assert!(!crate::config::debug_setting(&Default::default(), f).unwrap());
        assert!(crate::config::debug_setting(&m("yes"), f).unwrap());
        assert!(!crate::config::debug_setting(&m("no"), f).unwrap());
        assert!(crate::config::debug_setting(&m("maybe"), f).is_err());
    }
}
