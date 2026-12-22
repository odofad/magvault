//! The privileged helper (`magvault-helper`): run directly as root, else through sudo (the
//! TUI's password on stdin, the CLI's sudo prompt on the terminal), in the C locale so that
//! sudo's refusal is told apart from the helper's own (E2).

use crate::cmd::Cmd;
use crate::error::{Error, Result};
use std::path::Path;

pub fn is_root() -> bool {
    crate::sys::is_root()
}

/// The sudo password on its way from the TUI's prompt to `sudo -S`; never printed.
#[derive(Clone)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// Wiped when dropped, so the password does not linger in memory (S11).
impl Drop for Secret {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.iter_mut().for_each(|b| *b = 0);
        std::hint::black_box(&bytes);
    }
}

/// How a helper call gets root when Magvault is not root (as root it runs directly).
#[derive(Debug)]
pub enum Sudo {
    /// The command line: sudo asks on the terminal, the helper's messages show there.
    Prompt,
    /// The TUI: the password it asked for (none when it runs as root) goes to `sudo -S`
    /// for this one call and is then dropped; the helper's messages come back as lines.
    Given(Option<Secret>),
}

/// How the helper is started: directly (already root), or through `sudo -k` (the password
/// asked every time), from the terminal or with the password the TUI asked for.
#[derive(Debug, Clone, Copy)]
enum Launch<'a> {
    Direct,
    Sudo,
    SudoWithPassword(&'a str),
}

/// Where the helper's stdin and stderr go: the terminal (sudo's prompt, live messages) or
/// back to Magvault (the TUI, which shows the messages as lines).
#[derive(Debug, Clone, Copy)]
enum Io {
    Terminal,
    Captured,
}

/// The helper's command. sudo runs with `LC_ALL=C` so that its refusals are the messages
/// [`sudo_refused`] knows on any locale (E2). With the TUI's password, sudo reads it from
/// stdin (`-S`, no prompt text).
fn helper_cmd(helper: &Path, args: &[&str], launch: Launch, io: Io) -> Cmd {
    let cmd = match launch {
        Launch::Direct => Cmd::new(helper),
        Launch::Sudo => Cmd::new(sudo()).c_locale().arg("-k").arg(helper),
        Launch::SudoWithPassword(pw) => {
            Cmd::new(sudo()).c_locale().args(["-k", "-S", "-p", ""]).arg(helper).stdin_bytes(format!("{pw}\n"))
        }
    }
    .args(args);
    match io {
        Io::Terminal => cmd.terminal(),
        Io::Captured => cmd.same_group(),
    }
}

/// A password asked for and answered with nothing (Enter alone, an empty stdin line).
fn empty_answer(password: Option<&Secret>) -> bool {
    password.is_some_and(|p| p.0.is_empty())
}

/// sudo by its absolute path, never found through PATH (security review 2026-12-12, S11).
fn sudo() -> &'static str {
    ["/usr/bin/sudo", "/bin/sudo"].into_iter().find(|p| Path::new(p).exists()).unwrap_or("/usr/bin/sudo")
}

/// sudo's own refusals of the password (with `LC_ALL=C`): classic sudo, then sudo-rs (Ubuntu
/// 25.10+; rafiki runs sudo-rs 0.2.14, Wave 2 hardware retest).
const SUDO_REFUSALS: &[&str] = &[
    "incorrect password",
    "Sorry, try again",
    "no password was provided",
    "Authentication failed",
    "Authentication required but not attempted",
];

/// sudo refused the password, as opposed to the helper refusing the request. Matched by
/// wording because sudo's exit code is the same for both (rulebook §4 exception, kept on
/// purpose).
fn sudo_refused(stderr: &str) -> bool {
    SUDO_REFUSALS.iter().any(|m| stderr.contains(m))
}

/// Run the root helper: directly when already root, else `sudo -k <helper> …` (sudo asks
/// for the password on the terminal; `-k` so it is asked every time, PLAN.md "Sudo helper").
/// Returns the helper's stdout; its messages (stderr) are said, one line each.
pub fn run_helper(helper: &Path, args: &[&str], sudo: Sudo) -> Result<String> {
    let (out, lines) = run_helper_lines(helper, args, sudo);
    for l in &lines {
        crate::say!("{l}");
    }
    out
}

/// [`run_helper`], with the helper's messages (stderr, blank lines left out) handed back
/// instead of said: for a caller that shows them itself (the Zmag manager).
pub fn run_helper_lines(helper: &Path, args: &[&str], sudo: Sudo) -> (Result<String>, Vec<String>) {
    match run_inner(helper, args, sudo) {
        Ok((out, lines)) => (out, lines),
        Err(e) => (Err(e), Vec::new()),
    }
}

/// The helper's result and its message lines; `Err` when it could not be started.
fn run_inner(helper: &Path, args: &[&str], sudo: Sudo) -> Result<(Result<String>, Vec<String>)> {
    // The helper arguments are device / label / mount paths: fine for the DEBUG log.
    crate::log::dbg(
        "helper",
        &format!("{} {}{}", helper.display(), args.join(" "), if is_root() { "" } else { " (via sudo)" }),
    );
    // TUI: no terminal to prompt on. sudo reads the password from stdin (-S, no prompt
    // text) and the helper's messages come back as lines.
    let tui = matches!(sudo, Sudo::Given(_));
    // Kept as a Secret to the end, so it is wiped when this call is done (S11).
    let password: Option<Secret> = match sudo {
        Sudo::Given(pw) if !is_root() => pw,
        _ => None,
    };
    if tui && !is_root() && password.is_none() {
        crate::bail!("sudo needs the password; nothing was run");
    }
    // An empty answer is not sent: sudo would count it as a failed login (it locks the
    // account after a few).
    if empty_answer(password.as_ref()) {
        crate::bail!("no password was given; nothing was run");
    }
    let launch = match (is_root(), password.as_ref().map(|s| s.0.as_str())) {
        (true, _) => Launch::Direct,
        (false, Some(pw)) => Launch::SudoWithPassword(pw),
        (false, None) => Launch::Sudo,
    };
    let out = helper_cmd(helper, args, launch, if tui { Io::Captured } else { Io::Terminal })
        .output()
        .map_err(|e| Error::new(format!("cannot run {}: {}", helper.display(), e.msg())))?;
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let lines: Vec<String> = stderr.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
    crate::log::dbg("helper", &format!("{} → {}", args.first().unwrap_or(&""), out.status));
    if !out.status.success() {
        return Ok((Err(helper_failure(&stderr, helper, args.first().unwrap_or(&""))), lines));
    }
    Ok((Ok(String::from_utf8_lossy(&out.stdout).trim().to_string()), lines))
}

/// The error of a helper call that failed: sudo's refusal of the password (kind `Refused`,
/// the short message the TUI shows and the caller logs), or the helper's own failure.
fn helper_failure(stderr: &str, helper: &Path, verb: &str) -> Error {
    if sudo_refused(stderr) {
        return Error::with(crate::error::ErrorKind::Refused, "sudo did not accept the password; nothing was run");
    }
    Error::new(format!(
        "{} {verb} did not run (sudo password not accepted, or the helper refused; see the message above)",
        helper.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_answer_is_not_sent_to_sudo() {
        assert!(empty_answer(Some(&Secret(String::new()))), "refused before sudo: no failed login");
        assert!(!empty_answer(Some(&Secret("pw".into()))));
        assert!(!empty_answer(None), "root, or sudo asks on the terminal itself");
    }

    #[test]
    fn sudo_runs_in_the_c_locale_and_its_refusals_are_told_apart() {
        // Regression (E2): sudo's refusal was recognised only from its English messages, and
        // sudo ran in the user's locale, so a non-English machine got the generic message.
        let h = Path::new("/usr/lib/magvault/magvault-helper");
        let tui =
            format!("{:?}", helper_cmd(h, &["usb-clean", "/m", "/s"], Launch::SudoWithPassword("pw"), Io::Captured));
        let cli = format!("{:?}", helper_cmd(h, &["usb-clean", "/m", "/s"], Launch::Sudo, Io::Terminal));
        for c in [&tui, &cli] {
            assert!(c.contains("program: \"/usr/bin/sudo\"") || c.contains("program: \"/bin/sudo\""), "{c}");
            assert!(c.contains("c_locale: true"), "{c}");
        }
        assert!(tui.contains("\"-S\"") && !cli.contains("\"-S\""), "{tui}\n{cli}");
        // The password on sudo's stdin never shows in a debug print (S11).
        assert!(tui.contains("stdin: Some(<3 bytes>)") && !tui.contains("112, 119"), "{tui}");
        assert!(cli.contains("terminal: true"), "the CLI prompts on the terminal: {cli}");
        let root = format!("{:?}", helper_cmd(h, &["usb-clean"], Launch::Direct, Io::Terminal));
        assert!(root.contains("program: \"/usr/lib/magvault/magvault-helper\""), "{root}");
        assert!(sudo_refused("Sorry, try again.\nsudo: 1 incorrect password attempt\n"));
        assert!(sudo_refused("sudo: no password was provided\n"));
        // sudo-rs 0.2.14: the TUI showed the long "did not
        // run" message. Each line on its own and together, as sudo-rs prints them.
        assert!(sudo_refused("sudo: Authentication failed, try again.\n"));
        assert!(sudo_refused("sudo: Authentication required but not attempted\n"));
        assert!(sudo_refused(
            "sudo: Authentication failed, try again.\nsudo: Authentication failed, try again.\nsudo: Authentication required but not attempted\n"
        ));
        assert!(!sudo_refused("magvault-helper: drive holds mags pending server sync; Prepare is blocked\n"));
        let rs = "sudo: Authentication failed, try again.\nsudo: Authentication failed, try again.\nsudo: Authentication required but not attempted\n";
        let e = helper_failure(rs, h, "usb-clean");
        assert_eq!(
            (e.kind(), e.msg()),
            (crate::error::ErrorKind::Refused, "sudo did not accept the password; nothing was run")
        );
        let e = helper_failure("magvault-helper: drive holds mags pending server sync\n", h, "usb-clean");
        assert_eq!(e.kind(), crate::error::ErrorKind::Other);
        assert!(e.msg().starts_with("/usr/lib/magvault/magvault-helper usb-clean did not run"), "{}", e.msg());
    }

    #[test]
    fn the_tuis_password_is_never_shown_and_without_it_nothing_runs() {
        let sudo = Sudo::Given(Some(Secret("hunter2".into())));
        assert_eq!(format!("{sudo:?}"), "Given(Some(Secret(***)))");
        if is_root() {
            return; // as root the helper runs without sudo
        }
        let e = run_helper(Path::new("/magvault-no-such-helper"), &["usb-clean"], Sudo::Given(None)).unwrap_err();
        assert_eq!(e.msg(), "sudo needs the password; nothing was run");
    }
}
