//! **Compiled into the root helper too** (`src/bin/magvault-helper/main.rs`, `#[path]`): a
//! change here changes the binary that runs as root.
//!
//! The one way to run an external tool (rulebook §10): no shell, the arguments passed as
//! a list, `LC_ALL=C` when the output is parsed, its own process group so a timeout or a
//! cancel stops everything it started, a timeout, and the tool's own error in the error.
//!
//! Five ways to run one: [`Cmd::output`] / [`Cmd::run`] to its end with what it wrote,
//! [`Cmd::spawn`] for a long-running tool whose output is read as it comes (rsync, ffmpeg),
//! [`Cmd::converse`] for one that is also written to (the player),
//! [`Cmd::status`] with the terminal's stdin, stdout and stderr (the root helper's tools),
//! and [`Cmd::exec`] to become the tool (the gate hands the upload to rrsync).
//!
//! A tool in its own process group does not receive the terminal's Ctrl+C. The caller
//! stops it instead (it already watches for the signal, `interrupt.rs`), or opts out with
//! [`Cmd::same_group`] when the tool must see the terminal's signals itself.

use crate::error::{Error, ErrorKind, Result};
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// The timeout of a tool that answers at once (lsblk, df, id, `-version`): one that hangs
/// (a dead mount, a stuck device) is stopped instead of hanging Magvault.
pub const QUICK: Duration = Duration::from_secs(30);

/// How often a running tool is checked for exit or timeout.
const POLL: Duration = Duration::from_millis(20);

/// An external tool to run.
#[derive(Debug, Clone)]
pub struct Cmd {
    program: OsString,
    args: Vec<OsString>,
    envs: Vec<(OsString, OsString)>,
    c_locale: bool,
    own_group: bool,
    terminal: bool,
    clear_env: bool,
    keep_stdin: bool,
    timeout: Option<Duration>,
    stdin: Option<Stdin>,
}

/// Bytes for a tool's stdin. They can be a password (sudo -S), so a debug print shows only
/// how many there are (security review 2026-12-12, S11), and they are wiped when dropped.
#[derive(Clone)]
struct Stdin(Vec<u8>);

impl std::fmt::Debug for Stdin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{} bytes>", self.0.len())
    }
}

impl Drop for Stdin {
    fn drop(&mut self) {
        self.0.iter_mut().for_each(|b| *b = 0);
        std::hint::black_box(&self.0);
    }
}

/// Where the tool's stdin, stdout and stderr go.
#[derive(Clone, Copy)]
enum Streams {
    /// stdin from [`Cmd::stdin_bytes`] (or empty), stdout and stderr collected
    /// (stdin and stderr on the terminal with [`Cmd::terminal`]).
    Collect,
    /// stdout and stderr piped to the caller; stdin empty (the terminal's with
    /// [`Cmd::keep_stdin`]).
    Piped,
    /// stdin and stdout piped to the caller, stderr dropped.
    Talk,
    /// All three on the terminal.
    Inherit,
}

/// What a finished (or stopped) tool left.
#[derive(Debug)]
pub struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// The timeout ran out and the tool's process group was killed.
    pub timed_out: bool,
}

impl Output {
    pub fn stdout_text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// The first non-empty line the tool wrote to stderr.
    pub fn first_error_line(&self) -> Option<String> {
        String::from_utf8_lossy(&self.stderr).lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string)
    }
}

impl Cmd {
    pub fn new(program: impl AsRef<OsStr>) -> Cmd {
        Cmd {
            program: program.as_ref().to_os_string(),
            args: Vec::new(),
            envs: Vec::new(),
            c_locale: false,
            terminal: false,
            clear_env: false,
            keep_stdin: false,
            own_group: true,
            timeout: None,
            stdin: None,
        }
    }

    pub fn arg(mut self, a: impl AsRef<OsStr>) -> Cmd {
        self.args.push(a.as_ref().to_os_string());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Cmd
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args.extend(args.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    pub fn env(mut self, k: impl AsRef<OsStr>, v: impl AsRef<OsStr>) -> Cmd {
        self.envs.push((k.as_ref().to_os_string(), v.as_ref().to_os_string()));
        self
    }

    /// Start from an empty environment (then [`Cmd::env`] adds what the tool may see): the
    /// root helper runs its tools with a fixed PATH only.
    pub fn clear_env(mut self) -> Cmd {
        self.clear_env = true;
        self
    }

    /// [`Cmd::spawn`]: the tool keeps Magvault's stdin instead of an empty one.
    pub fn keep_stdin(mut self) -> Cmd {
        self.keep_stdin = true;
        self
    }

    /// Run with `LC_ALL=C`: required whenever Magvault parses the tool's output.
    pub fn c_locale(mut self) -> Cmd {
        self.c_locale = true;
        self
    }

    /// Stay in Magvault's process group (receive the terminal's signals).
    pub fn same_group(mut self) -> Cmd {
        self.own_group = false;
        self
    }

    /// Leave stdin and stderr on the terminal: the tool can prompt there (sudo's password)
    /// and its messages show as they come. Stays in Magvault's process group, since a tool
    /// that reads the terminal from another group is stopped.
    pub fn terminal(mut self) -> Cmd {
        self.terminal = true;
        self.own_group = false;
        self
    }

    /// Kill the tool's process group when it runs longer than `d`.
    pub fn timeout(mut self, d: Duration) -> Cmd {
        self.timeout = Some(d);
        self
    }

    /// Bytes written to the tool's stdin (otherwise stdin is empty).
    pub fn stdin_bytes(mut self, data: impl Into<Vec<u8>>) -> Cmd {
        self.stdin = Some(Stdin(data.into()));
        self
    }

    fn name(&self) -> String {
        self.program.to_string_lossy().into_owned()
    }

    /// Run the tool to its end (or its timeout) and collect what it wrote.
    ///
    /// # Errors
    /// [`ErrorKind::ToolMissing`] if the program cannot be found, [`ErrorKind::ToolFailed`]
    /// if it cannot be started or waited for. A tool that runs and fails is not an error
    /// here: see [`Output::status`], or use [`Cmd::run`].
    pub fn output(self) -> Result<Output> {
        let name = self.name();
        let mut child = self.command(Streams::Collect).spawn().map_err(|e| start_error(&name, &e))?;
        let writer = feed(child.stdin.take(), self.stdin.as_ref().map(|s| s.0.clone()).unwrap_or_default());
        let read_out = drain(child.stdout.take());
        let read_err = drain(child.stderr.take());
        let waited = self.wait(&mut child);
        // The threads end once their pipes close; a panicked reader means no output.
        let _ = writer.join();
        let stdout = read_out.join().unwrap_or_default();
        let stderr = read_err.join().unwrap_or_default();
        let (status, timed_out) = waited?;
        Ok(Output { status, stdout, stderr, timed_out })
    }

    /// Start a long-running tool whose output the caller reads as it comes: stdout and
    /// stderr are piped, stdin is empty (or Magvault's, [`Cmd::keep_stdin`]). The caller
    /// waits for it and stops it; no timeout applies.
    ///
    /// # Errors
    /// As [`Cmd::output`] when the tool cannot be started.
    pub fn spawn(self) -> Result<Child> {
        self.command(Streams::Piped).spawn().map_err(|e| start_error(&self.name(), &e))
    }

    /// Start a tool the caller talks to: its stdin and stdout are piped, its stderr is
    /// dropped (it keeps a log of its own). It ends when the caller drops its stdin.
    ///
    /// # Errors
    /// As [`Cmd::output`] when the tool cannot be started.
    pub fn converse(self) -> Result<Child> {
        self.command(Streams::Talk).spawn().map_err(|e| start_error(&self.name(), &e))
    }

    /// Run the tool with the terminal's stdin, stdout and stderr, to its end (or its
    /// timeout, which kills it and is an error).
    ///
    /// # Errors
    /// As [`Cmd::output`]; and [`ErrorKind::ToolFailed`] past the timeout.
    pub fn status(self) -> Result<ExitStatus> {
        let name = self.name();
        let mut child = self.command(Streams::Inherit).spawn().map_err(|e| start_error(&name, &e))?;
        let (status, timed_out) = self.wait(&mut child)?;
        if timed_out {
            let secs = self.timeout.map(|t| t.as_secs_f64()).unwrap_or_default();
            return Err(Error::with(ErrorKind::ToolFailed, format!("{name} did not finish within {secs} s; stopped")));
        }
        Ok(status)
    }

    /// Become the tool (exec): Magvault's process is replaced, with its stdin, stdout,
    /// stderr and process group. Returns only when the tool cannot be started.
    pub fn exec(self) -> std::io::Error {
        let mut c = Command::new(&self.program);
        c.args(&self.args);
        self.set_env(&mut c);
        c.exec()
    }

    fn set_env(&self, c: &mut Command) {
        if self.clear_env {
            c.env_clear();
        }
        for (k, v) in &self.envs {
            c.env(k, v);
        }
        if self.c_locale {
            c.env("LC_ALL", "C");
        }
    }

    fn command(&self, streams: Streams) -> Command {
        let mut c = Command::new(&self.program);
        c.args(&self.args);
        match streams {
            Streams::Collect if self.terminal => {
                c.stdin(Stdio::inherit()).stdout(Stdio::piped()).stderr(Stdio::inherit())
            }
            Streams::Collect => c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()),
            Streams::Piped => c
                .stdin(if self.keep_stdin { Stdio::inherit() } else { Stdio::null() })
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
            Streams::Talk => c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()),
            Streams::Inherit => c.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit()),
        };
        self.set_env(&mut c);
        if self.own_group {
            c.process_group(0);
        }
        c
    }

    /// Wait for the tool; past the timeout, kill its process group. (status, timed out)
    fn wait(&self, child: &mut Child) -> Result<(ExitStatus, bool)> {
        let failed = |e: std::io::Error| Error::with(ErrorKind::ToolFailed, format!("{}: {e}", self.name()));
        let start = Instant::now();
        loop {
            if let Some(st) = child.try_wait().map_err(failed)? {
                return Ok((st, false));
            }
            if self.timeout.is_some_and(|t| start.elapsed() >= t) {
                if self.own_group {
                    crate::sys::signal_group(child.id(), crate::sys::SIGKILL);
                }
                // Already gone if the group kill reached it; reaped just below.
                let _ = child.kill();
                return Ok((child.wait().map_err(failed)?, true));
            }
            std::thread::sleep(POLL);
        }
    }

    /// Run the tool and return its stdout when it succeeds.
    ///
    /// # Errors
    /// As [`Cmd::output`]; and [`ErrorKind::ToolFailed`] when the tool exits with an error
    /// (its first stderr line in the message) or runs past its timeout.
    pub fn run(self) -> Result<String> {
        let name = self.name();
        let timeout = self.timeout;
        let o = self.output()?;
        if o.timed_out {
            let secs = timeout.map(|t| t.as_secs_f64()).unwrap_or_default();
            return Err(Error::with(ErrorKind::ToolFailed, format!("{name} did not finish within {secs} s; stopped")));
        }
        if !o.status.success() {
            let code = o.status.code().map_or_else(|| "killed".to_string(), |c| format!("exit {c}"));
            let why = o.first_error_line().unwrap_or_else(|| "no error output".into());
            return Err(Error::with(ErrorKind::ToolFailed, format!("{name} failed ({code}): {why}")));
        }
        Ok(o.stdout_text())
    }
}

/// The error when a tool cannot be started: not found, or another reason.
fn start_error(name: &str, e: &std::io::Error) -> Error {
    match e.kind() {
        std::io::ErrorKind::NotFound => Error::with(ErrorKind::ToolMissing, format!("{name} not found")),
        _ => Error::with(ErrorKind::ToolFailed, format!("cannot run {name}: {e}")),
    }
}

/// Write `input` to the tool's stdin on a thread, then close it (end of input).
fn feed(stdin: Option<ChildStdin>, input: Vec<u8>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        if let Some(mut s) = stdin {
            crate::sys::block_signal_here(crate::sys::SIGPIPE);
            // A tool that exits without reading its input is not an error here.
            let _ = s.write_all(&input);
        }
    })
}

/// Read a pipe to its end on a thread (stdout or stderr).
fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(mut p) = pipe {
            // A read error leaves what was read so far; the exit status says the rest.
            let _ = p.read_to_end(&mut b);
        }
        b
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stdout_and_stdin_are_passed_through() {
        let out = Cmd::new("cat").stdin_bytes("card\n").run().expect("cat runs");
        assert_eq!(out, "card\n");
    }

    #[test]
    fn c_locale_sets_lc_all() {
        let out = Cmd::new("env").c_locale().run().expect("env runs");
        assert!(out.lines().any(|l| l == "LC_ALL=C"), "{out}");
    }

    #[test]
    fn terminal_mode_leaves_stderr_on_the_terminal() {
        let o = Cmd::new("ls").c_locale().arg("/magvault-no-such-path").terminal().output().expect("ls runs");
        assert!(!o.status.success() && o.stderr.is_empty(), "stderr went to the terminal, not into the output");
    }

    #[test]
    fn missing_tool_is_kind_tool_missing() {
        let e = Cmd::new("magvault-no-such-tool").run().unwrap_err();
        assert_eq!(e.kind(), ErrorKind::ToolMissing);
    }

    #[test]
    fn failing_tool_reports_exit_code_and_first_stderr_line() {
        let e = Cmd::new("ls").c_locale().arg("/magvault-no-such-path").run().unwrap_err();
        assert_eq!(e.kind(), ErrorKind::ToolFailed);
        assert!(e.msg().starts_with("ls failed (exit 2): "), "{}", e.msg());
        assert!(e.msg().contains("No such file or directory"), "{}", e.msg());
    }

    #[test]
    fn timeout_stops_the_tool_and_its_children() {
        let t0 = Instant::now();
        let o = Cmd::new("sleep").arg("30").timeout(Duration::from_millis(200)).output().expect("sleep runs");
        assert!(o.timed_out && !o.status.success());
        assert!(t0.elapsed() < Duration::from_secs(5), "stopped at once, not after 30 s");
        let e = Cmd::new("sleep").arg("30").timeout(Duration::from_millis(100)).run().unwrap_err();
        assert_eq!(e.kind(), ErrorKind::ToolFailed);
        assert!(e.msg().contains("did not finish within 0.1 s"), "{}", e.msg());
    }

    #[test]
    fn a_spawned_tool_is_read_as_it_runs_with_an_empty_stdin() {
        let mut child = Cmd::new("sh").args(["-c", "cat; echo done; echo note >&2"]).spawn().expect("sh starts");
        let mut out = String::new();
        child.stdout.take().expect("piped").read_to_string(&mut out).expect("stdout");
        let mut err = String::new();
        child.stderr.take().expect("piped").read_to_string(&mut err).expect("stderr");
        assert!(child.wait().expect("waited").success());
        assert_eq!((out.as_str(), err.as_str()), ("done\n", "note\n"), "cat read an empty stdin");
        assert_eq!(Cmd::new("magvault-no-such-tool").spawn().unwrap_err().kind(), ErrorKind::ToolMissing);
    }

    #[test]
    fn status_runs_with_the_terminals_streams_and_its_timeout() {
        assert!(Cmd::new("true").status().expect("true runs").success());
        assert_eq!(Cmd::new("false").status().expect("false runs").code(), Some(1));
        let e = Cmd::new("sleep").arg("30").timeout(Duration::from_millis(100)).status().unwrap_err();
        assert!(e.msg().contains("did not finish within 0.1 s"), "{}", e.msg());
    }

    #[test]
    fn a_cleared_environment_has_only_what_is_given() {
        let out = Cmd::new("/usr/bin/env").clear_env().env("PATH", "/usr/bin:/bin").c_locale().run().expect("env runs");
        let mut lines: Vec<&str> = out.lines().collect();
        lines.sort_unstable();
        assert_eq!(lines, ["LC_ALL=C", "PATH=/usr/bin:/bin"]);
    }

    #[test]
    fn exec_returns_only_when_the_tool_cannot_start() {
        let e = Cmd::new("/magvault-no-such-tool").exec();
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound);
    }
}
