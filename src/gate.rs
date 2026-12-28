//! `magvault gate` — the forced command for client SSH keys (PLAN.md Implementation
//! defaults: "forced-command gate", "per-client incoming spool via rrsync -wo", "clients
//! never write directly to mags/"). Runs as `magvaultclient` on the server. The key line,
//! served by `magvault authorized-keys` from `client-keys.txt` (docs/sop/client-gate.md; the
//! server config is added with `--config`):
//!
//!   restrict,command="/usr/bin/magvault gate --spool /magvault/mags/.incoming/.clients \
//!     --results /magvault/event_folder/answers --client dit-a" ssh-ed25519 AAAA… dit-a
//!
//! Allowed commands (`SSH_ORIGINAL_COMMAND`), nothing else:
//!   rsync --server …   an upload, into this client's spool (exec `rrsync -wo <spool>/<client>`)
//!   rsync --server --sender …
//!                      a download of 320p proxies, read-only (exec `rrsync -ro <proxies>/db`;
//!                      needs the server config, below)
//!                      … or of the published catalogue, that one file, from the results
//!                      folder (PLAN.md D41: clients log from their copy of it)
//!   commit <folder>    ask the server to verify and commit an uploaded mag
//!   status <folder>    queued | verifying | committed | error: … | unknown, then the
//!                      committer line (see ping), then `<bytes> <bytes in all>` while
//!                      serve reads the upload for its check
//!   projects           open projects as `uuid | name | kind` lines (kind real / temp)
//!   requirements       requirements of open projects as `uuid | fps=25 res=HD` lines
//!   role               `admin`, `producer` or `operator`: what this key may do
//!   server             the server's own screens, on a terminal: an administrator's own key
//!                      only (PLAN.md D72); Magvault asks their password there
//!   jobcard <project-uuid> fps=25 [res=HD] [gop=intra]
//!                      producer keys only: change an open project's requirements; serve
//!                      applies it (logged with this key's label) and the answer is printed
//!   assignments        `mag_uuid | project_uuid | project_name | kind` for every mag (the
//!                      client rewrites its cards after a producer merge or approve)
//!   cameras            the server's camera profiles as `id | formats | gammas | gamuts |
//!                      short_name` lines (the client checks a mag against them before
//!                      uploading, and names mags with the server's short names)
//!   locations          the shoot locations (`magvault-locations/1`, PLAN.md D37)
//!   people             the people list (`magvault-people/1`, PLAN.md D39)
//!   ping               `magvault-gate ok <client>`, then `serve alive` or `serve down: …`
//!                      (the heartbeat `magvault serve` writes while it accepts commits),
//!                      then `time <UTC>`, the server's clock
//!   log                client issue / debug lines on stdin (`LEVEL message`), queued for
//!                      the server log (PLAN.md "Client issues on the server log")
//!   log-claim <mag folder>, log-send, log-answers <id> …
//!                      Logging from a client (PLAN.md D41): `cliplog::gate`
//!   export-…           refused: exports are the server admin's (PLAN.md D35); the refusal
//!                      is queued for the server log
//!
//! The gate never opens the database: what a client may know is in the published catalogue and
//! lists (measure `gate_opens_the_database`). `log-claim` and the proxy download need the
//! server's folders, so the gate loads the server config named on the key's command line
//! (`magvault --config <dir> gate …`; never looked up, so a key without it gets a refusal
//! naming the option). The gate's user needs read access to the config's `path.conf` and
//! `magvault.conf`, and to `proxies/db/`: the list and the grants are in
//! `docs/sop/client-gate.md`. The other verbs need no config.
//!
//! Results are written by `magvault serve` (as `magvault`) into a folder the client can read
//! but not write, so a client cannot forge "committed".
//!
//! A key of a program on another machine runs `gate --reader …` instead: `keys::reader_gate`.
//!
//! Every answer goes to stdout through `reply` (the protocol). Exit status: 0 answered,
//! 1 failed (`error: …` on stderr), 3 refused ([`REFUSED_EXIT`], with [`REFUSED`] on stderr).

use crate::cmd::Cmd;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::ingest::is_mag_folder;

crate::text_enum! {
    /// The state of a commit request, as the gate answers `commit` and `status` (first line)
    /// and as serve writes it into `<results>/<client>/<folder>.result`. A refusal is a line
    /// `error: <reason>` instead.
    pub enum CommitAnswer {
        /// Waiting for serve (the `.ready` marker is in the client's spool folder).
        Queued = "queued",
        /// serve is verifying the upload.
        Verifying = "verifying",
        Committed = "committed",
        /// No request and no result for this folder.
        Unknown = "unknown",
    }
}
use crate::layout::{List, ALIVE_FILE, CLIENT_LOG};
use crate::log::Level;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

// The heartbeat (`layout::ALIVE_FILE`) says `alive <unix> <pid> <state>` every 2 s while
// `magvault serve` runs, `stopped <unix>` when it stops.
/// A heartbeat older than this means the committer is down.
pub const ALIVE_MAX_AGE: u64 = 10;
/// What the gate says on stderr when it refuses a command: an unknown verb or one this key
/// may not use.
pub const REFUSED: &str = "command refused by the Magvault gate";

/// The gate's exit status for a refused command ([`ErrorKind::Refused`]), so the client
/// tells a refusal from a failure without reading the words (1: failed; 2: usage).
pub const REFUSED_EXIT: u8 = 3;
const CLIENT_LOG_MAX: u64 = 256 * 1024;
const LOG_INPUT_MAX: u64 = 64 * 1024;
const LINE_MAX: usize = 300;

/// serve's state, read from its heartbeat. On the wire (the gate's `ping` and `status`
/// lines, which clients parse) it is `serve alive`, `serve down: <why>` or
/// `serve state unknown: <why>`. Those words are a contract (rulebook §8): [`Display`]
/// writes them and [`ServeState::parse`] reads them; nothing else compares the text.
///
/// [`Display`]: std::fmt::Display
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServeState {
    Alive,
    /// It said when it stopped (epoch seconds). Over the wire it is one of [`Self::Down`].
    Stopped(i64),
    /// Not running, or a heartbeat too old to trust.
    Down(String),
    /// The heartbeat is there but cannot be read (an account outside its group: "down"
    /// would be a wrong answer, Phase 5 hardware test, finding 4).
    Unknown(String),
}

const ALIVE_WORDS: &str = "serve alive";
const DOWN_WORDS: &str = "serve down: ";
const UNKNOWN_WORDS: &str = "serve state unknown: ";

impl ServeState {
    pub fn is_alive(&self) -> bool {
        *self == ServeState::Alive
    }

    /// A gate's serve line; `None` when the line is not one (an old gate sends none).
    pub fn parse(line: &str) -> Option<ServeState> {
        let l = line.trim();
        if l == ALIVE_WORDS {
            Some(ServeState::Alive)
        } else if let Some(why) = l.strip_prefix(DOWN_WORDS) {
            Some(ServeState::Down(why.to_string()))
        } else {
            l.strip_prefix(UNKNOWN_WORDS).map(|why| ServeState::Unknown(why.to_string()))
        }
    }

    /// `Ok` when serve runs, else its state as the error text, for a refusal that says why.
    pub fn alive(self) -> std::result::Result<(), String> {
        if self.is_alive() {
            Ok(())
        } else {
            Err(self.to_string())
        }
    }
}

impl std::fmt::Display for ServeState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServeState::Alive => f.write_str(ALIVE_WORDS),
            ServeState::Stopped(at) => write!(f, "{DOWN_WORDS}stopped at {}", crate::time::iso_utc(*at)),
            ServeState::Down(why) => write!(f, "{DOWN_WORDS}{why}"),
            ServeState::Unknown(why) => write!(f, "{UNKNOWN_WORDS}{why}"),
        }
    }
}

/// serve's state from the heartbeat in `results`.
pub fn serve_state(results: &Path) -> ServeState {
    let now = crate::time::now_secs().max(0) as u64;
    let text = match std::fs::read_to_string(results.join(ALIVE_FILE)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            let dir = results.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            return ServeState::Unknown(format!("cannot read {dir}/{ALIVE_FILE}: {e}"));
        }
    };
    let w: Vec<&str> = text.split_whitespace().collect();
    let ts = |s: &&str| s.parse::<u64>().ok();
    let down = |why: String| ServeState::Down(why);
    match w.as_slice() {
        ["alive", t, ..] => match ts(t) {
            Some(t) if now.saturating_sub(t) <= ALIVE_MAX_AGE => ServeState::Alive,
            Some(t) => down(format!("no heartbeat for {} s", now.saturating_sub(t))),
            None => down("unreadable heartbeat".into()),
        },
        ["stopped", t, ..] => match ts(t) {
            Some(t) => ServeState::Stopped(t as i64),
            None => down("stopped".into()),
        },
        _ => down("not running".into()),
    }
}

/// When serve last wrote its heartbeat into `results`; `None` when it never did.
///
/// # Errors
/// The heartbeat is there and cannot be read.
pub fn last_beat(results: &Path) -> crate::error::Result<Option<i64>> {
    let path = results.join(ALIVE_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).ctx(format!("cannot read {}", path.display())),
    };
    Ok(text.split_whitespace().nth(1).and_then(|t| t.parse().ok()))
}

/// One client line, made safe for the server log: printable, one line, bounded.
pub fn clean_line(s: &str) -> String {
    let mut t: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if t.chars().count() > LINE_MAX {
        t = t.chars().take(LINE_MAX).collect::<String>() + "…";
    }
    t.trim().to_string()
}

/// Append lines to the client's queue for the server log (bounded; drops when full).
pub(crate) fn queue_lines(mine: &Path, lines: &[(Level, String)]) -> usize {
    let path = mine.join(CLIENT_LOG);
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size >= CLIENT_LOG_MAX || lines.is_empty() {
        return 0;
    }
    let now = crate::time::now_secs();
    let text: String = lines.iter().map(|(l, m)| format!("{now} {} {}\n", l.as_str(), clean_line(m))).collect();
    let ok = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .is_ok();
    if ok {
        lines.len()
    } else {
        0
    }
}

pub fn valid_client(l: &str) -> bool {
    let b = l.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// A label the gate and serve take as a client's: valid, and not a role's name (its folder
/// in the inbox and the answers is another sender's, PLAN.md D42).
pub fn client_label(l: &str) -> bool {
    valid_client(l) && !crate::layout::ROLES.contains(&l)
}

/// `config`: the server's config folder (`--config`), for `log-claim` and the proxy
/// download; `None` refuses them.
pub fn run(spool: &Path, results: &Path, client: &str, rrsync: &Path, config: Option<&str>) -> Result<()> {
    if !client_label(client) {
        crate::bail!("invalid client label");
    }
    let cmd =
        std::env::var("SSH_ORIGINAL_COMMAND").map_err(|_| Error::new("this key only runs the Magvault gate".into()))?;
    // Files a client uploads stay group-readable/writable for the server user.
    crate::sys::set_umask(0o007);
    let mine = spool.join(client);
    if !mine.exists() {
        std::fs::create_dir_all(&mine).ctx("cannot create the client spool")?;
        // The group's setgid default applies when this fails; serve still reads the folder.
        let _ = std::fs::set_permissions(&mine, std::fs::Permissions::from_mode(crate::layout::CLIENT_FOLDER_MODE));
    }
    let words: Vec<&str> = cmd.split_whitespace().collect();
    let verb = debug_label(&words);
    if verb != "log" {
        queue_lines(&mine, &[(Level::Debug, format!("gate {verb}"))]);
    }
    // Named on the key's command line only: the gate never guesses a config.
    let server_cfg = || match config {
        Some(dir) => crate::config::load(Path::new(dir)),
        None => {
            crate::bail!("this needs the server config: add --config <server config dir> to this key's gate command")
        }
    };
    if let Some(no) = crate::library::gate::refusal(&words) {
        // As a Job card refusal: one that never reached serve goes to the server log here.
        queue_lines(&mine, &[(Level::Warn, format!("{} by client key {client} refused: {}", words[0], no.msg()))]);
        return Err(no);
    }
    let key = crate::cliplog::gate::Key { label: client, spool, results };
    if let Some(answer) = crate::cliplog::gate::gate_verb(&key, &words, &server_cfg) {
        return reply(&answer?);
    }
    match words.as_slice() {
        ["rsync", "--server", rest @ ..] => {
            // A 320p proxy download: read-only, and only `proxies/db`. The client's proxy
            // cache (D41) fetches with it. The
            // catalogue a client logs from is beside the published lists, and is the one file
            // it may copy from there. Otherwise an upload into this client's spool.
            let (mode, root) = if is_catalogue(rest) {
                ("-ro", results.to_path_buf())
            } else if rest.contains(&"--sender") {
                ("-ro", server_cfg()?.paths.proxies.join("db"))
            } else {
                ("-wo", mine.clone())
            };
            become_rrsync(rrsync, mode, &root)
        }
        ["ping"] => {
            reply_line(&format!("magvault-gate ok {client}"))?;
            reply_line(&serve_state(results).to_string())?;
            // The client compares its clock with it.
            reply_line(&format!("time {}", crate::time::iso_utc(crate::time::now_secs())))?;
            Ok(())
        }
        ["log"] => log_lines(&mine),
        ["projects"] => reply(&published(results, List::Projects.file_name())?),
        // §14 allowed: the gate verb `requirements` (a list), not a request action.
        ["requirements"] => reply(&published(results, List::Requirements.file_name())?),
        // PLAN.md "Producer key": the gate checks the key label. `role` says whether this
        // key may change the Job card; `jobcard` queues the change for serve (which checks
        // again and applies it) and prints serve's answer.
        ["role"] => reply_line(role(results, client)?.word()),
        ["server"] => screens(),
        ["jobcard", project, req @ ..] => jobcard((spool, results), &mine, client, project, req),
        ["assignments"] => reply(&published(results, List::Assignments.file_name())?),
        // PLAN.md D34: the health file, or why it cannot be trusted (read-only). Always the
        // fixed path: the gate never takes a path from its environment, which an SSH client
        // may be allowed to set (AcceptEnv).
        ["health"] => {
            let file = Path::new(crate::health::DEFAULT_PATH);
            reply(&crate::health::gate_text(file, crate::time::now_secs()))
        }
        ["cameras"] => reply(&published(results, List::Cameras.file_name())?),
        // PLAN.md D37: the locations list, which a client keeps for offline ingest.
        ["locations"] => reply(&published(results, List::Locations.file_name())?),
        ["people"] => reply(&published(results, List::People.file_name())?),
        ["commit", folder] => {
            check_folder(folder)?;
            let dir = mine.join(folder);
            if !std::fs::symlink_metadata(&dir).map(|m| m.is_dir()).unwrap_or(false) {
                crate::bail!("{folder} has not been uploaded");
            }
            std::fs::write(mine.join(format!(".{folder}.ready")), b"").ctx("cannot queue the commit")?;
            reply_line(CommitAnswer::Queued.as_str())?;
            Ok(())
        }
        ["status", folder] => status(results, &mine, client, folder),
        // Hardware test 2026-12-03: an encoder command from a client key (producer or not) was
        // refused without a line anywhere. Queue it for the server log, as Job card refusals.
        ["encoder", ..] | ["magvault", "encoder", ..] => encoder_refused(results, &mine, client, &words),
        _ => Err(Error::with(ErrorKind::Refused, REFUSED)),
    }
}

/// A gate command as the server's DEBUG log names it (written by serve only when its debug
/// is on).
fn debug_label(words: &[&str]) -> String {
    match words {
        ["rsync", "--server", rest @ ..] if is_catalogue(rest) => "rsync catalogue".to_string(),
        ["rsync", "--server", ..] if words.contains(&"--sender") => "rsync proxy download".to_string(),
        ["rsync", "--server", ..] => "rsync upload".to_string(),
        [v, a] if *v == "commit" || *v == "status" => format!("{v} {}", clean_line(a)),
        ["log-answers", ..] => "log-answers".to_string(),
        ["log-claim", a] => format!("log-claim {}", clean_line(a)),
        [v, ..] if v.starts_with("export-") => clean_line(v),
        ["jobcard", a, ..] => format!("jobcard {}", clean_line(a)),
        [v] => clean_line(v),
        _ => "refused command".to_string(),
    }
}

/// A copy of the published catalogue (PLAN.md D41): that one file, named alone and by no
/// list, so nothing else in its folder can be asked for.
fn is_catalogue(rsync: &[&str]) -> bool {
    let named = matches!(rsync, ["--sender", options @ .., ".", file]
        if *file == crate::catalogue::build::FILE && options.iter().all(|o| o.starts_with('-')));
    named && !rsync.iter().any(|o| o.starts_with("--files-from"))
}

/// The rsync is rrsync's from here: the gate becomes it (same stdin and stdout, the SSH
/// channel), `-wo` (write only) or `-ro` (read only) on `root`. Returns only when it cannot.
fn become_rrsync(rrsync: &Path, mode: &str, root: &Path) -> Result<()> {
    let err = Cmd::new(rrsync).arg(mode).arg(root).exec();
    Err(Error::new(format!("cannot run {}: {err}", rrsync.display())))
}

/// `log`: client issue / debug lines on stdin, queued for the server log.
fn log_lines(mine: &Path) -> Result<()> {
    let mut input = String::new();
    std::io::stdin().take(LOG_INPUT_MAX).read_to_string(&mut input).ctx("cannot read log lines")?;
    let lines: Vec<(Level, String)> = input
        .lines()
        .filter_map(|l| {
            let (lv, msg) = l.split_once(' ')?;
            Some((Level::parse(lv)?, msg.to_string()))
        })
        .collect();
    let n = queue_lines(mine, &lines);
    if n == lines.len() {
        reply_line(&format!("logged {n}"))?;
    } else {
        reply_line(&format!("log full; {} dropped", lines.len() - n))?;
    }
    Ok(())
}

/// `jobcard <project> fps=… …`: a producer key's Job card change, queued for serve, whose
/// answer is the reply. A refusal never reaches serve and is queued for the server log.
fn jobcard((spool, results): (&Path, &Path), mine: &Path, client: &str, project: &str, req: &[&str]) -> Result<()> {
    // A refusal here (normal key, no frame rate, serve down) never reaches serve:
    // queue it for the server log with the key label, as serve logs its own
    // refusals.
    let refuse = |why: String| -> Result<()> {
        let name = std::fs::read_to_string(results.join(List::Projects.file_name()))
            .ok()
            .and_then(|t| crate::published::parse_projects(&t).into_iter().find(|p| p.id == project))
            .map(|p| p.name)
            .map(|n| format!(" (project {})", clean_line(&n)))
            .unwrap_or_else(|| format!(" (project {})", clean_line(project)));
        queue_lines(mine, &[(Level::Warn, format!("Job card by client key {client} refused: {why}{name}"))]);
        Err(Error::new(why))
    };
    if !crate::util::uuid_ok(project) {
        return refuse("not a project UUID".into());
    }
    if !is_producer(results, client)? {
        return refuse(format!("the key {client} is not a producer key; the Job card is read-only for it"));
    }
    let req = crate::cardinfo::Requirements::parse(&req.join(" "));
    if req.fps.is_none() {
        return refuse(format!("a frame rate is required (fps={})", crate::cardinfo::fps_choices()));
    }
    if let Err(st) = serve_state(results).alive() {
        return refuse(format!("{st}; nothing was sent"));
    }
    let requests = crate::layout::ClientRequests::beside(spool, results)?;
    let wait = std::time::Duration::from_secs(30);
    let o = crate::projects::gate_jobcard(&requests, results, client, project, req, wait)?.into_result()?;
    reply_line(&format!("ok {}", o.message))?;
    Ok(())
}

/// `status <folder>`: the commit state of an upload, then the committer line, then how much
/// of it serve has read while it checks it.
fn status(results: &Path, mine: &Path, client: &str, folder: &str) -> Result<()> {
    check_folder(folder)?;
    if mine.join(format!(".{folder}.ready")).exists() {
        reply_line(CommitAnswer::Queued.as_str())?;
    } else if let Ok(r) = std::fs::read_to_string(results.join(client).join(format!("{folder}.result"))) {
        reply_line(&commit_result(&r))?;
    } else {
        reply_line(CommitAnswer::Unknown.as_str())?;
    }
    reply_line(&serve_state(results).to_string())?;
    // Read by newer clients only: how much of it is checked, in bytes.
    if let Some((done, total)) = crate::heartbeat::reading(results, folder) {
        reply_line(&format!("{done} {total}"))?;
    }
    Ok(())
}

/// The version line (rulebook §17) of a commit result, `<results>/<client>/<folder>.result`:
/// the line, then the answer (a [`CommitAnswer`] or `error: <reason>`). A result without
/// the line (written by an older build) is read too.
pub const COMMIT_RESULT_FORMAT: &str = "magvault-commit-result/1";

/// The answer line of a commit result; a result in another format version is an error line.
fn commit_result(text: &str) -> String {
    match crate::textfile::versioned(text, COMMIT_RESULT_FORMAT) {
        Ok(t) => t.trim().to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// An encoder command from a client key (producer or not): refused, and queued for the
/// server log.
fn encoder_refused(results: &Path, mine: &Path, client: &str, words: &[&str]) -> Result<()> {
    let what = clean_line(&words.iter().skip_while(|w| **w == "magvault").cloned().collect::<Vec<_>>().join(" "));
    // Only the words of a log line: a list that cannot be read says "key".
    let role = if is_producer(results, client).unwrap_or(false) { "producer key" } else { "key" };
    queue_lines(
        mine,
        &[(
            Level::Warn,
            format!("Encoder by client {role} {client} refused: {} (command: {what})", crate::encoder::NOT_CLIENT),
        )],
    );
    Err(Error::with(ErrorKind::Refused, format!("{REFUSED}: {}", crate::encoder::NOT_CLIENT)))
}

/// What the gate answers on stdout: its protocol to the client (decision Q5: the gate is
/// a CLI surface, and every answer goes through here). A client that hung up is an error.
pub(crate) fn reply(text: &str) -> Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_all(text.as_bytes()).and_then(|()| out.flush()).ctx("cannot answer the client")
}

/// One line of the answer.
fn reply_line(line: &str) -> Result<()> {
    reply(&format!("{line}\n"))
}

/// What the holder of a client key may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Dumps cards and logs, as everybody.
    Operator,
    Producer,
    /// Runs the server, and may do all that a producer may.
    Admin,
}

impl Role {
    pub fn word(self) -> &'static str {
        match self {
            Role::Operator => "operator",
            Role::Producer => "producer",
            Role::Admin => "admin",
        }
    }

    pub fn parse(word: &str) -> Option<Role> {
        [Role::Operator, Role::Producer, Role::Admin].into_iter().find(|r| r.word() == word)
    }

    /// May they change the Job card?
    pub fn manages_projects(self) -> bool {
        self != Role::Operator
    }
}

fn role(results: &Path, client: &str) -> Result<Role> {
    Ok(match runs_the_server() {
        true => Role::Admin,
        false if is_producer(results, client)? => Role::Producer,
        false => Role::Operator,
    })
}

/// The account this runs as is an administrator's own (PLAN.md D72).
fn runs_the_server() -> bool {
    let who = crate::projects::own_uid().map(crate::projects::user_name).unwrap_or_default();
    crate::access::is_admin(&who)
}

/// The server's own screens, on the terminal of an administrator's computer: this program is
/// replaced by Magvault as they would start it on the server, where it asks their password.
/// No word of the client's reaches it.
fn screens() -> Result<()> {
    if !runs_the_server() {
        return Err(Error::with(ErrorKind::Refused, "only an administrator opens the server's screens"));
    }
    if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        crate::bail!("the server's screens need a terminal");
    }
    let exe = std::env::current_exe().ctx("cannot find the magvault binary")?;
    let term = std::env::var("TERM").unwrap_or_default();
    let clean = Cmd::new(exe).clear_env().env("PATH", "/usr/bin:/bin").env("TERM", term).env("LANG", "C.UTF-8");
    Err(clean.exec()).ctx("cannot open the server's screens")
}

/// Is this key label listed as a producer key (`<results>/producers.txt`, written by serve)?
///
/// # Errors
/// The list is there but cannot be read: never "operator" (maintainability audit
/// 2026-12-19, B1).
fn is_producer(results: &Path, client: &str) -> Result<bool> {
    let t = published(results, crate::layout::List::Producers.file_name())?;
    Ok(crate::published::parse_producers(&t).iter().any(|l| l == client))
}

/// A list serve publishes in the results folder: empty when a running serve has not written
/// it yet; a refusal when it is missing and serve is not running (this may not be the folder
/// serve writes to), or is there but cannot be read. An empty answer would
/// look like "no projects" to the client, which would then cache it and make a temp
/// project of a real project's name.
fn published(results: &Path, name: &str) -> Result<String> {
    match std::fs::read_to_string(results.join(name)) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match serve_state(results).alive() {
            Ok(()) => Ok(String::new()),
            Err(st) => crate::bail!("the server has no {name} to send: {st}"),
        },
        Err(e) => crate::bail!("cannot read the server's {name}: {e}"),
    }
}

fn check_folder(f: &str) -> Result<()> {
    if !is_mag_folder(f) {
        crate::bail!("not a mag folder name");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_published_list_that_cannot_be_read_is_refused_not_empty() {
        let d = crate::testkit::scratch("gate-published");
        let e = published(&d, "projects.txt").unwrap_err().to_string();
        assert_eq!(e, "the server has no projects.txt to send: serve down: not running", "a client keeps its copy");
        std::fs::write(d.join(ALIVE_FILE), format!("alive {} 1 idle\n", crate::time::now_secs())).unwrap();
        assert_eq!(published(&d, "projects.txt").unwrap(), "", "not written yet: empty");
        assert!(!is_producer(&d, "dit-a").unwrap(), "no list yet: not a producer");
        std::fs::write(d.join("cameras.txt"), "format: magvault-cameras/1\n").unwrap();
        assert_eq!(published(&d, "cameras.txt").unwrap(), "format: magvault-cameras/1\n");
        std::fs::write(d.join(crate::layout::List::Producers.file_name()), "dit-a\n").unwrap();
        assert!(is_producer(&d, "dit-a").unwrap());
        // There but unreadable (a folder in its place stands in for a missing permission).
        for name in ["projects.txt", "requirements.txt", "assignments.txt"] {
            std::fs::create_dir(d.join(name)).unwrap();
            let e = published(&d, name).unwrap_err().to_string();
            assert!(e.starts_with(&format!("cannot read the server's {name}: ")), "{e}");
        }
        std::fs::remove_file(d.join(crate::layout::List::Producers.file_name())).unwrap();
        std::fs::create_dir(d.join(crate::layout::List::Producers.file_name())).unwrap();
        assert!(is_producer(&d, "dit-a").is_err(), "never \"operator\" on a read error");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_the_catalogue_itself_is_copied_from_the_results_folder() {
        let asked = |cmd: &str| is_catalogue(&cmd.split(' ').skip(2).collect::<Vec<_>>());
        assert!(asked("rsync --server --sender -tze.LsfxCIvu . catalogue-1.sqlite"));
        for cmd in [
            "rsync --server -tze.LsfxCIvu . catalogue-1.sqlite",
            "rsync --server --sender -te.L . producers.txt",
            "rsync --server --sender -te.L . producers.txt catalogue-1.sqlite",
            "rsync --server --sender -te.L . dit-b/x.result . catalogue-1.sqlite",
            "rsync --server --sender -te.L --files-from=- . catalogue-1.sqlite",
            "rsync --server --sender -te.L . ../results/catalogue-1.sqlite",
        ] {
            assert!(!asked(cmd), "{cmd}");
        }
    }

    #[test]
    fn commit_result_read_with_or_without_a_version_line() {
        // What serve writes (the version line, then the answer), and the answer alone (before
        // Wave 6).
        for line in ["verifying", "committed", "error: manifest does not match"] {
            let now = format!("{line}\n");
            assert_eq!(commit_result(&now), line);
            assert_eq!(commit_result(&format!("format: {COMMIT_RESULT_FORMAT}\n{now}")), line);
        }
        assert!(commit_result("format: magvault-commit-result/2\ncommitted\n").starts_with("error: unknown format"));
    }

    #[test]
    fn commit_answers_are_the_words_clients_already_read() {
        // A wire format between gate, serve and older clients (rulebook §8): never renamed.
        let words: Vec<&str> = CommitAnswer::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(words, ["queued", "verifying", "committed", "unknown"]);
    }

    #[test]
    fn serve_states_are_the_words_clients_already_read() {
        // A wire format between the gate and older clients (rulebook §8): never renamed.
        for (st, words) in [
            (ServeState::Alive, "serve alive"),
            (ServeState::Down("not running".into()), "serve down: not running"),
            (ServeState::Unknown("cannot read x".into()), "serve state unknown: cannot read x"),
        ] {
            assert_eq!(st.to_string(), words);
            assert_eq!(ServeState::parse(&format!("{words}\n")), Some(st));
        }
        assert_eq!(ServeState::parse(""), None);
        assert_eq!(ServeState::parse("magvault-gate ok x"), None);
    }

    #[test]
    fn serve_state_from_heartbeat() {
        let d = std::env::temp_dir().join(format!("mv-alive-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let st = |d: &Path| serve_state(d).to_string();
        assert_eq!(serve_state(&d), ServeState::Down("not running".into()));
        let now = crate::time::now_secs();
        std::fs::write(d.join(ALIVE_FILE), format!("alive {now} 42 idle\n")).unwrap();
        assert!(serve_state(&d).is_alive());
        std::fs::write(d.join(ALIVE_FILE), format!("alive {} 42 idle\n", now - 60)).unwrap();
        assert!(st(&d).starts_with("serve down: no heartbeat for 6"), "{}", st(&d));
        std::fs::write(d.join(ALIVE_FILE), format!("stopped {now}\n")).unwrap();
        assert!(st(&d).starts_with("serve down: stopped at 20"));
        // A heartbeat that is there but cannot be read is not "down". A folder in its place
        // stands in for a missing permission (the tests may run as root).
        std::fs::remove_file(d.join(ALIVE_FILE)).unwrap();
        std::fs::create_dir(d.join(ALIVE_FILE)).unwrap();
        let name = d.file_name().unwrap().to_string_lossy().into_owned();
        let st = st(&d);
        assert!(st.starts_with(&format!("serve state unknown: cannot read {name}/{ALIVE_FILE}: ")), "{st}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn client_lines_are_one_bounded_printable_line() {
        assert_eq!(clean_line("a\nb\x1b[31mc\t"), "a b [31mc");
        let long = "x".repeat(1000);
        assert_eq!(clean_line(&long).chars().count(), LINE_MAX + 1);
    }
}
