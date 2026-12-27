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

use super::proxies::How;
use super::Issues;
use crate::cardinfo::Requirements;
use crate::cliplog::gate::{self as logs, LogVerb};
use crate::cmd::Cmd;
use crate::config::{ClientConfig, ServerLink};
use crate::error::{Context, Error, ErrorKind, Result};
use crate::ingest::{self};
use crate::interrupt;
use crate::library::gate::{self as lib, LibraryVerb};
use crate::log::Level;
use crate::published::{parse_cameras, parse_projects, parse_requirements, ProjectRow, ServerCamera};
use crate::ui::Ui;
use crate::util::{esc, human};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Transport {
    link: ServerLink,
    /// The run's issue queue (lines for the server log), if it has one.
    issues: Option<Issues>,
    /// The shared SSH connection's socket (`state::ssh_control`); none when its path would
    /// be too long.
    control: Option<PathBuf>,
}

/// What `ping` found when the gate answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerStatus {
    /// Gate up and `magvault serve` alive: commits are accepted.
    Ready,
    /// Gate up, committer down (the reason from the heartbeat).
    CommitterDown(String),
}

/// How a commit stands on the server: [`Transport::status`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// A [`crate::gate::CommitAnswer`], or `error: <reason>`.
    pub state: String,
    pub serve: ServerStatus,
    /// While serve checks the upload: the bytes it has read, and all of them. None from an
    /// older server.
    pub read: Option<(u64, u64)>,
}

/// What the server says of itself: [`Transport::hello`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub status: ServerStatus,
    /// Its clock against this computer's, in seconds; none: a server that does not tell it.
    pub clock_off: Option<i64>,
}

pub const COMMITTER_DOWN: &str = "server up, committer down";

/// How long one gate call may take: a connection (`ConnectTimeout=10`), and the gate's
/// longest answer (a Job card change waits up to 30 s for serve).
const GATE_TIMEOUT: Duration = Duration::from_secs(120);

/// How long one fetch may take, the catalogue's copy or proxies: over a slow link the first
/// one is the longest.
const FETCH_TIMEOUT: Duration = Duration::from_secs(1800);

/// Every ssh the client runs: no questions, a bounded connect, and a link that went quiet
/// noticed within 30 s (a shared connection over a dropped WAN link would otherwise hang).
const SSH_OPTS: &[&str] = &[
    "-o",
    "BatchMode=yes",
    "-o",
    "ConnectTimeout=10",
    "-o",
    "StrictHostKeyChecking=yes",
    "-o",
    "ServerAliveInterval=10",
    "-o",
    "ServerAliveCountMax=3",
];

/// How long the shared connection stays open after its last call (audit 2026-12-19, B13:
/// a TUI refresh was five handshakes).
const SSH_PERSIST: &str = "ControlPersist=60";

/// ssh's options, the key and the shared connection, without the destination.
fn ssh_args(key: &Option<PathBuf>, control: &Option<PathBuf>) -> Vec<String> {
    let mut v: Vec<String> = SSH_OPTS.iter().map(|s| s.to_string()).collect();
    if let Some(c) = control {
        let path = format!("ControlPath={}", c.display());
        v.extend(["-o".into(), "ControlMaster=auto".into(), "-o".into(), path, "-o".into(), SSH_PERSIST.into()]);
    }
    if let Some(k) = key {
        v.push("-i".into());
        v.push(k.display().to_string());
    }
    v
}

/// How a picker list's text is read (`lists::parse_*`).
pub type ParseList<T> = fn(&str) -> std::result::Result<Vec<T>, String>;

impl Transport {
    pub fn new(cc: &ClientConfig) -> Option<Transport> {
        let control = super::state::ssh_control(cc);
        cc.server.clone().map(|link| Transport { link, issues: cc.issues.clone(), control })
    }

    /// Queue a line for the server log in the run's queue.
    fn issue(&self, level: Level, msg: &str) {
        if let Some(q) = &self.issues {
            q.queue(level, msg);
        }
    }

    pub fn describe(&self) -> String {
        match &self.link {
            ServerLink::Ssh { user, host, .. } => format!("{user}@{host}"),
            ServerLink::Local { label, .. } => format!("local test gate ({label})"),
        }
    }

    fn ssh_base(&self, user: &str, host: &str, key: &Option<PathBuf>) -> Vec<String> {
        let mut v = ssh_args(key, &self.control);
        v.push(format!("{user}@{host}"));
        v
    }

    /// Run one gate command; stdout on success.
    pub fn call(&self, cmd: &str) -> Result<String> {
        self.call_input(cmd, None)
    }

    /// Run one gate command with `input` on its stdin (the `log` verb).
    pub fn call_input(&self, cmd: &str, input: Option<&str>) -> Result<String> {
        let tool = match &self.link {
            ServerLink::Ssh { user, host, key } => Cmd::new("ssh").args(self.ssh_base(user, host, key)).arg(cmd),
            ServerLink::Local { spool, results, label, config, exe } => {
                let exe = match exe {
                    Some(e) => e.clone(),
                    None => std::env::current_exe().ctx("cannot find the magvault binary")?,
                };
                let exe = Cmd::new(exe);
                let exe = match config {
                    Some(c) => exe.arg("--config").arg(c),
                    None => exe,
                };
                exe.arg("gate")
                    .arg("--spool")
                    .arg(spool)
                    .arg("--results")
                    .arg(results)
                    .arg("--client")
                    .arg(label)
                    .env("SSH_ORIGINAL_COMMAND", cmd)
            }
        };
        let verb = cmd.split(' ').next().unwrap_or("");
        if verb != "log" {
            crate::log::dbg("gate", &format!("call {verb}"));
        }
        // Magvault's process group: a Ctrl+C on the terminal stops the call, as it stops
        // Magvault.
        let tool = tool.same_group().timeout(GATE_TIMEOUT);
        let tool = match input {
            Some(text) => tool.stdin_bytes(text),
            None => tool,
        };
        let out = tool.output().map_err(|e| Error::with(e.kind(), format!("cannot reach the server: {}", e.msg())))?;
        if out.timed_out {
            return Err(Error::with(
                ErrorKind::ToolFailed,
                format!("the server did not answer `{verb}` within {} s; stopped", GATE_TIMEOUT.as_secs()),
            ));
        }
        if !out.status.success() {
            return Err(gate_error(verb, out.status.code(), &String::from_utf8_lossy(&out.stderr)));
        }
        Ok(out.stdout_text().trim().to_string())
    }

    /// `Err`: the gate cannot be reached (offline). Otherwise ready or committer down.
    pub fn ping(&self) -> Result<ServerStatus> {
        self.hello().map(|h| h.status)
    }

    /// [`Transport::ping`], with the server's clock.
    ///
    /// # Errors
    /// The server cannot be reached, or something else answers.
    pub fn hello(&self) -> Result<Hello> {
        let out = match self.call("ping") {
            Ok(o) => o,
            Err(e) => {
                self.issue(Level::Warn, &format!("cannot reach the server: {}", first_line(e.msg())));
                return Err(e);
            }
        };
        let mut lines = out.lines();
        if !lines.next().unwrap_or("").starts_with("magvault-gate ok") {
            crate::bail!("unexpected answer from the server: {}", esc(&out));
        }
        let st = parse_serve(lines.next().unwrap_or(""));
        let clock = lines.next().and_then(|l| l.strip_prefix("time ")).and_then(crate::time::parse_iso);
        let clock_off = clock.map(|t| t - crate::time::now_secs());
        if let ServerStatus::CommitterDown(why) = &st {
            self.issue(Level::Warn, &format!("{COMMITTER_DOWN} ({why})"));
        }
        if let Some(q) = &self.issues {
            q.flush(self);
        }
        Ok(Hello { status: st, clock_off })
    }

    /// Ready, or wait up to `wait` seconds for a committer that is down. `what` names the
    /// waiting step for the messages ("ingest", "sync").
    pub fn wait_ready(&self, wait: u64, what: &str, ui: &dyn Ui) -> Result<()> {
        let start = Instant::now();
        let mut said = false;
        loop {
            match self.ping()? {
                ServerStatus::Ready => {
                    if said {
                        ui.say("server committer is back; continuing");
                    }
                    return Ok(());
                }
                ServerStatus::CommitterDown(why) => {
                    if !said {
                        ui.say(&format!("WARNING: {COMMITTER_DOWN} ({why}); {what} waits up to {wait} s"));
                        self.issue(Level::Warn, &format!("{COMMITTER_DOWN}; {what} waiting"));
                        said = true;
                    }
                    if start.elapsed() >= Duration::from_secs(wait) {
                        let msg = format!(
                            "{COMMITTER_DOWN} for {wait} s ({why}); {what} stopped waiting, the mag stays pending here (run `magvault sync` once `magvault serve` runs on the server)"
                        );
                        self.issue(
                            Level::Error,
                            &format!("timeout: {COMMITTER_DOWN} for {wait} s; {what} gave up, mag pending"),
                        );
                        return Err(Error::with(ErrorKind::CommitterDown, msg));
                    }
                }
            }
            sleep_checked(Duration::from_secs(wait.clamp(1, 5)))?;
        }
    }

    /// Open projects on the server.
    pub fn projects(&self) -> Result<Vec<ProjectRow>> {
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
        // reason, so it is printed once.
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
            Err(e) if e.kind() == ErrorKind::Refused => return Ok(None),
            Err(e) => return Err(e),
        };
        let v = parse_cameras(&out);
        Ok((!v.is_empty()).then_some(v))
    }

    /// The server's locations (PLAN.md D37), as published.
    pub fn locations(&self) -> Result<Option<Vec<crate::lists::Location>>> {
        self.picker_list("locations", crate::lists::parse_locations)
    }

    /// The server's people list (PLAN.md D39), as published.
    pub fn people(&self) -> Result<Option<Vec<crate::lists::Person>>> {
        self.picker_list("people", crate::lists::people::parse_people)
    }

    /// A list pickers offer: `None` when the server does not publish it yet (an older gate,
    /// or serve has not run since the update). A list that cannot be read is an error, never
    /// an empty list: a client would then offer nothing.
    fn picker_list<T>(&self, verb: &str, parse: ParseList<T>) -> Result<Option<Vec<T>>> {
        let out = match self.call(verb) {
            Ok(o) => o,
            Err(e) if e.kind() == ErrorKind::Refused => return Ok(None),
            Err(e) => return Err(e),
        };
        if out.is_empty() {
            return Ok(None);
        }
        parse(&out).map(Some).map_err(|e| Error::new(format!("the server's {verb}: {e}")))
    }

    /// rsync `rels` (relative to `src_root`) into the spool folder `<folder>/` on the server.
    pub fn upload(&self, src_root: &Path, rels: &[&str], folder: &str, list_file: &Path, ui: &dyn Ui) -> Result<()> {
        match &self.link {
            ServerLink::Ssh { user, host, key } => {
                let e = rsync_shell(key, &self.control)?;
                ingest::rsync_to(src_root, rels, &format!("{user}@{host}:{folder}/"), list_file, &["-e".into(), e], ui)
            }
            ServerLink::Local { spool, label, .. } => {
                let dest = spool.join(label).join(folder);
                std::fs::create_dir_all(&dest).ctx(format!("cannot create {}", dest.display()))?;
                ingest::rsync_copy(src_root, rels, &dest, list_file, ui)
            }
        }
    }

    /// Bring this client's copy of the server's catalogue up to date (PLAN.md D41): only what
    /// changed is sent, and the copy is replaced whole.
    ///
    /// # Errors
    /// The server cannot be reached, or publishes no catalogue; the copy stays as it was.
    pub fn catalogue(&self, copy: &Path) -> Result<()> {
        let file = crate::catalogue::build::FILE;
        let rsync = Cmd::new("rsync").args(["-tz", "--timeout=60"]).timeout(FETCH_TIMEOUT);
        let rsync = match &self.link {
            ServerLink::Ssh { user, host, key } => {
                rsync.arg("-e").arg(rsync_shell(key, &self.control)?).arg(format!("{user}@{host}:{file}"))
            }
            ServerLink::Local { results, .. } => rsync.arg(results.join(file)),
        };
        let o = rsync.arg(copy).output()?;
        if !o.status.success() {
            let why = o.first_error_line().unwrap_or_else(|| "rsync failed".into());
            crate::bail!("the server's catalogue could not be fetched: {why}");
        }
        Ok(())
    }

    /// Bring these proxies (their paths below the server's `proxies/`, all `db/…`) up to date
    /// under `into`, each replaced whole. `None`: they are here; or why one is not, the
    /// others being here.
    ///
    /// # Errors
    /// The server cannot be reached, or `into` cannot be written.
    pub fn proxies(&self, rels: &[String], into: &Path, how: How) -> Result<Option<String>> {
        let db = into.join("db");
        // The names go to rsync on its stdin: whatever a camera called a file, it is a name.
        let names: String = rels.iter().filter_map(|r| r.strip_prefix("db/")).map(|r| format!("{r}\0")).collect();
        let rsync = Cmd::new("rsync").args(["-t", "--timeout=60", "--from0", "--files-from=-"]);
        let rsync = if how == How::Whole { rsync.arg("--ignore-times") } else { rsync };
        let rsync = match &self.link {
            ServerLink::Ssh { user, host, key } => {
                rsync.arg("-e").arg(rsync_shell(key, &self.control)?).arg(format!("{user}@{host}:./"))
            }
            ServerLink::Local { config: Some(c), .. } => {
                rsync.arg(format!("{}/", crate::config::load(c)?.paths.proxies.join("db").display()))
            }
            ServerLink::Local { config: None, .. } => crate::bail!("this test client has no local_config"),
        };
        let o =
            rsync.arg(format!("{}/", db.display())).stdin_bytes(names).c_locale().timeout(FETCH_TIMEOUT).output()?;
        let why = || o.first_error_line().unwrap_or_else(|| "rsync failed".into());
        match o.status.code() {
            Some(0) => Ok(None),
            // Some files were not there, or went while it ran.
            Some(23 | 24) => Ok(Some(why())),
            _ => crate::bail!("the proxies could not be fetched: {}", why()),
        }
    }

    pub fn commit(&self, folder: &str) -> Result<()> {
        let out = self.call(&format!("commit {folder}"))?;
        if out != crate::gate::CommitAnswer::Queued.as_str() {
            crate::bail!("server did not queue {folder}: {}", esc(&out));
        }
        Ok(())
    }

    /// How the commit of `folder` stands.
    pub fn status(&self, folder: &str) -> Result<Commit> {
        let out = self.call(&format!("status {folder}"))?;
        let mut lines = out.lines();
        let st = lines.next().unwrap_or("").trim().to_string();
        let serve = parse_serve(lines.next().unwrap_or(""));
        Ok(Commit { state: st, serve, read: lines.next().and_then(parse_read) })
    }

    /// Wait until the server has verified and committed `folder`. Ctrl+C stops waiting (the
    /// mag stays pending and is picked up by the next sync). A committer that stays down
    /// for `wait` seconds ends the wait with a clear message.
    pub fn wait_committed(&self, folder: &str, wait: u64, ui: &dyn Ui) -> Result<()> {
        let start = Instant::now();
        let mut last_note = Instant::now();
        let mut down_since: Option<Instant> = None;
        loop {
            interrupt::check()?;
            let Commit { state: st, serve, read } = self.status(folder)?;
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
                        ui.say(&format!(
                            "WARNING: {COMMITTER_DOWN} ({why}); waiting up to {wait} s for the commit of {folder}"
                        ));
                        self.issue(Level::Warn, &format!("{COMMITTER_DOWN}; commit of {folder} waiting"));
                        Instant::now()
                    });
                    if since.elapsed() >= Duration::from_secs(wait) {
                        self.issue(
                            Level::Error,
                            &format!("timeout: {COMMITTER_DOWN} for {wait} s; {folder} uploaded but not committed"),
                        );
                        return Err(Error::with(
                            ErrorKind::CommitterDown,
                            format!(
                                "{COMMITTER_DOWN} for {wait} s ({why}); {folder} is uploaded and queued on the server but not committed; it stays pending here (run `magvault sync` once `magvault serve` runs)"
                            ),
                        ));
                    }
                }
            }
            if start.elapsed() > Duration::from_secs(6 * 3600) {
                crate::bail!("no answer from the server for {folder} after 6 hours; it stays pending");
            }
            if last_note.elapsed() > Duration::from_secs(30) {
                let how_far = read.map_or(st.clone(), |(done, all)| format!("{} of {}", human(done), human(all)));
                ui.say(&format!("waiting for the server to verify {folder} ({how_far}) …"));
                last_note = Instant::now();
            }
            let (done, total) = read.unwrap_or_default();
            crate::out::send(crate::out::Msg::Progress { label: format!("server {st}"), done, total });
            sleep_checked(Duration::from_secs(2))?;
        }
    }
}

/// The Library (PLAN.md "Library module", client): browsing, export requests and the proxy
/// pull, through the gate.
impl Transport {
    /// Every project on the server, open and closed.
    pub fn library_projects(&self) -> Result<Vec<lib::LibProject>> {
        Ok(lib::parse_projects(&self.call(LibraryVerb::Projects.as_str())?))
    }

    /// A project's mags with their state (online / cold / …) and whether each is on the
    /// server, newest folder first.
    pub fn library_mags(&self, project: &str) -> Result<Vec<lib::LibMag>> {
        Ok(lib::parse_mags(&self.call(&format!("{} {project}", LibraryVerb::Mags))?))
    }

    /// A mag's clips with the state of their 320p proxy on the server.
    pub fn library_clips(&self, mag: &str) -> Result<Vec<lib::LibClip>> {
        Ok(lib::parse_clips(&self.call(&format!("{} {mag}", LibraryVerb::Clips))?))
    }

    /// An export as the server has it; `None` when it has none by that id.
    pub fn library_export(&self, export: &str) -> Result<Option<crate::library::ExportView>> {
        Ok(lib::parse_export(&self.call(&format!("{} {export}", LibraryVerb::Export))?))
    }

    /// Every export's name and project.
    pub fn library_exports(&self) -> Result<Vec<crate::library::ExportName>> {
        Ok(lib::parse_exports(&self.call(LibraryVerb::Exports.as_str())?))
    }
}

/// Logging (PLAN.md D41): claims, and the outbox's requests with serve's answers.
impl Transport {
    /// Claim a mag for this key, or renew its claim.
    pub fn log_claim(&self, folder: &str) -> Result<logs::Asked> {
        logs::parse_claim(folder, &self.call(&format!("{} {folder}", LogVerb::Claim))?)
    }

    /// Queue Logging requests for serve; one the server has already is not queued twice.
    pub fn log_send(&self, requests: &str) -> Result<()> {
        self.call_input(LogVerb::Send.as_str(), Some(requests)).map(drop)
    }

    /// How requests stand, by their ids.
    pub fn log_answers(&self, ids: &[&str]) -> Result<Vec<(String, logs::Standing)>> {
        logs::parse_answers(&self.call(&format!("{} {}", LogVerb::Answers, ids.join(" ")))?)
    }
}

/// The `-e` command rsync runs: ssh with the client's options and key, as one string that
/// rsync splits at spaces. The key path is quoted, so a path with a space still works; the
/// upload and the proxy pull built this twice, unquoted (maintainability audit 2026-12-19,
/// B13).
///
/// # Errors
/// A key path with both kinds of quote, which rsync cannot be given.
fn rsync_shell(key: &Option<PathBuf>, control: &Option<PathBuf>) -> Result<String> {
    let mut e = String::from("ssh");
    for a in ssh_args(key, control) {
        e.push(' ');
        e.push_str(&shell_word(&a)?);
    }
    Ok(e)
}

/// One word of rsync's `-e` string: rsync splits it at spaces and honours quotes.
fn shell_word(a: &str) -> Result<String> {
    if !a.contains([' ', '\'', '"']) {
        return Ok(a.to_string());
    }
    Ok(match (a.contains('\''), a.contains('"')) {
        (false, _) => format!("'{a}'"),
        (true, false) => format!("\"{a}\""),
        (true, true) => crate::bail!("the path in {a:?} has both kinds of quote; rsync cannot be given it"),
    })
}

/// A gate call that failed. The gate's own refusal (an unknown verb, a command this key may
/// not use) is [`ErrorKind::Refused`]: the gate says so with its exit status
/// ([`crate::gate::REFUSED_EXIT`], passed on by ssh). A gate older than that status exits 1
/// for a refusal too, which reads as a failure. 255 is ssh's own: the gate was not reached.
fn gate_error(verb: &str, status: Option<i32>, stderr: &str) -> Error {
    if status == Some(255) {
        return Error::new(format!("no connection: {}", esc(stderr.trim())));
    }
    let refused = status == Some(i32::from(crate::gate::REFUSED_EXIT));
    let kind = if refused { ErrorKind::Refused } else { ErrorKind::Other };
    Error::with(kind, format!("server gate refused `{verb}`: {}", esc(stderr.trim())))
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

/// The gate's committer line ([`ServeState`]); an old gate without the line counts as
/// down: nobody vouches for the committer.
///
/// [`ServeState`]: crate::gate::ServeState
pub fn parse_serve(line: &str) -> ServerStatus {
    use crate::gate::ServeState;
    match ServeState::parse(line) {
        Some(ServeState::Alive) => ServerStatus::Ready,
        Some(ServeState::Down(why)) => ServerStatus::CommitterDown(why),
        Some(ServeState::Unknown(why)) => ServerStatus::CommitterDown(format!("its state is unknown: {why}")),
        None => ServerStatus::CommitterDown("the server does not report its committer".into()),
    }
}

/// `<bytes read> <bytes in all>`, the third line of the gate's `status`.
fn parse_read(line: &str) -> Option<(u64, u64)> {
    let (done, all) = line.trim().split_once(' ')?;
    Some((done.parse().ok()?, all.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rsync_shell_quotes_the_key_path() {
        let opts = SSH_OPTS.join(" ");
        assert_eq!(rsync_shell(&None, &None).unwrap(), format!("ssh {opts}"));
        let e = rsync_shell(&Some(PathBuf::from("/home/dit/my keys/id_ed25519")), &None).unwrap();
        assert_eq!(e, format!("ssh {opts} -i '/home/dit/my keys/id_ed25519'"));
        let e = rsync_shell(&Some(PathBuf::from("/home/dit/o'neil/key")), &None).unwrap();
        assert!(e.ends_with(" -i \"/home/dit/o'neil/key\""), "{e}");
        assert!(rsync_shell(&Some(PathBuf::from("/k'\"x")), &None).is_err());
    }

    #[test]
    fn every_ssh_shares_one_connection_through_the_socket_in_the_client_folder() {
        let control = Some(PathBuf::from("/home/dit/my config/ssh-%C"));
        let args = ssh_args(&None, &control);
        let shared =
            ["-o", "ControlMaster=auto", "-o", "ControlPath=/home/dit/my config/ssh-%C", "-o", "ControlPersist=60"];
        assert!(args.windows(shared.len()).any(|w| w == shared), "{args:?}");
        let e = rsync_shell(&None, &control).unwrap();
        assert!(
            e.contains(" -o ControlMaster=auto -o 'ControlPath=/home/dit/my config/ssh-%C' -o ControlPersist=60"),
            "{e}"
        );
        assert!(!ssh_args(&None, &None).iter().any(|a| a.starts_with("Control")), "no socket: no sharing");
    }

    #[test]
    fn the_gates_refusal_is_read_from_its_exit_status_with_the_same_message() {
        let refused = format!("error: {}\n", crate::gate::REFUSED);
        let e = gate_error("cameras", Some(3), &refused);
        assert_eq!(e.kind(), ErrorKind::Refused);
        assert_eq!(e.msg(), format!("server gate refused `cameras`: error: {}", crate::gate::REFUSED));
        let e = gate_error("ping", Some(255), "ssh: connect to host archive port 22: Connection refused\n");
        assert_eq!(e.kind(), ErrorKind::Other, "ssh failing is not the gate refusing");
        assert_eq!(gate_error("commit x", Some(1), "error: x has not been uploaded").kind(), ErrorKind::Other);
        assert_eq!(gate_error("cameras", None, "").kind(), ErrorKind::Other, "killed by a signal");
    }

    #[test]
    fn committer_line_decides_ready() {
        assert_eq!(parse_serve("serve alive"), ServerStatus::Ready);
        assert_eq!((parse_read("5 20"), parse_read(""), parse_read("5")), (Some((5, 20)), None, None));
        assert_eq!(
            parse_serve("serve down: no heartbeat for 40 s"),
            ServerStatus::CommitterDown("no heartbeat for 40 s".into())
        );
        assert_eq!(
            parse_serve("serve state unknown: cannot read .results/serve.alive: denied"),
            ServerStatus::CommitterDown("its state is unknown: cannot read .results/serve.alive: denied".into())
        );
        // An answer without the committer line is never "ready".
        assert!(matches!(parse_serve(""), ServerStatus::CommitterDown(_)));
    }
}
