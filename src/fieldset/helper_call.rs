//! The privileged helper (`magvault-helper`): run directly as root, else through sudo (the
//! TUI's password on stdin, the CLI's sudo prompt on the terminal), in the C locale so that
//! sudo's refusal is told apart from the helper's own (E2).

use crate::cmd::Cmd;
use crate::error::{Error, Result};
use crate::shared::access_rules::NEW_PASSWORD;
use std::path::Path;

pub fn is_root() -> bool {
    crate::sys::is_root()
}

/// The sudo password on its way from the TUI's prompt to `sudo -S`; never printed.
#[derive(Clone)]
pub struct Secret(pub String);

impl Secret {
    /// The password for sudo, and with it a new one, which the helper knows by its name
    /// ([`NEW_PASSWORD`]): whether sudo took the line before is not for Magvault to know
    /// (Forgejo issue 71). `own`: `None` as root, who needs none.
    pub fn with_new(own: Option<&Secret>, new: &Secret) -> Secret {
        Secret(format!("{}\n{NEW_PASSWORD}{}", own.map_or("", |s| &s.0), new.0))
    }

    /// What the helper reads of a [`Secret::with_new`].
    fn for_helper(&self) -> Option<&str> {
        self.0.split_once('\n').map(|(_, second)| second)
    }
}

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
    /// With the line that the helper reads, if it reads one.
    Direct(Option<&'a str>),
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
        Launch::Direct(None) => Cmd::new(helper),
        Launch::Direct(Some(line)) => Cmd::new(helper).stdin_bytes(format!("{line}\n")),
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

/// Ask sudo whether this is the person's password. sudo remembers a yes for this terminal,
/// so that the program that [`as_account`] starts can have the terminal to itself; the caller
/// has sudo [`forget`] it when that program ends.
///
/// # Errors
/// [`crate::error::ErrorKind::Refused`]: the password, or the account.
pub fn vouch(password: &Secret) -> Result<()> {
    if password.0.is_empty() {
        crate::bail!("no password was given; nothing was run");
    }
    forget();
    let asked = Cmd::new(sudo()).c_locale().args(["-S", "-p", "", "-v"]).stdin_bytes(format!("{}\n", password.0));
    let out = asked.same_group().output()?;
    match out.status.success() {
        true => Ok(()),
        false => Err(helper_failure(&String::from_utf8_lossy(&out.stderr), Path::new("sudo"), "")),
    }
}

/// sudo's memory of a password on this terminal ends now.
pub fn forget() {
    if let Err(e) = Cmd::new(sudo()).arg("-k").same_group().timeout(crate::cmd::QUICK).output() {
        crate::log::dbg("helper", &format!("sudo -k: {}", e.msg()));
    }
}

/// `program` as another account, through sudo's rule for it; no question is asked.
pub fn as_account(account: &str, program: &str) -> Cmd {
    Cmd::new(sudo()).args(["-n", "-u", account, program]).same_group()
}

/// A password asked for and answered with nothing (Enter alone, an empty stdin line).
fn empty_answer(password: Option<&Secret>) -> bool {
    password.is_some_and(|p| p.0.lines().next().is_none_or(str::is_empty))
}

/// sudo by its absolute path, never found through PATH (security review 2026-12-12, S11).
fn sudo() -> &'static str {
    ["/usr/bin/sudo", "/bin/sudo"].into_iter().find(|p| Path::new(p).exists()).unwrap_or("/usr/bin/sudo")
}

/// sudo's own refusals of the password (with `LC_ALL=C`): classic sudo, then sudo-rs (Ubuntu
/// 25.10+; sudo-rs 0.2.14 among them).
const SUDO_REFUSALS: &[&str] = &[
    "incorrect password",
    "Sorry, try again",
    "no password was provided",
    "Authentication failed",
    "Authentication required but not attempted",
];

/// What is said when sudo lets this account do nothing at all.
pub const MAY_NOT: &str = "this account may not administer this computer; nothing was run";

/// sudo's words for an account it lets do nothing: classic sudo, then sudo-rs.
const NOT_AN_ADMIN: &[&str] =
    &["is not in the sudoers file", "is not allowed to execute", "may not run sudo", "afraid I can't do that"];

/// Why sudo itself refused, the password or the account, as opposed to the helper refusing the
/// request. Matched by wording because sudo's exit code is the same for both (rulebook §4
/// exception, kept on purpose).
fn sudo_refused(stderr: &str) -> Option<&'static str> {
    let reasons = [(NOT_AN_ADMIN, MAY_NOT), (SUDO_REFUSALS, "that password was not right; nothing was done")];
    reasons.into_iter().find(|(words, _)| words.iter().any(|m| stderr.contains(m))).map(|(_, why)| why)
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
        Sudo::Given(pw) => pw,
        Sudo::Prompt => None,
    };
    if tui && !is_root() && password.is_none() {
        crate::bail!("a password is needed; nothing was done");
    }
    // An empty answer is not sent: sudo would count it as a failed login (it locks the
    // account after a few).
    if !is_root() && empty_answer(password.as_ref()) {
        crate::bail!("no password was given; nothing was run");
    }
    let launch = match (is_root(), password.as_ref()) {
        (true, pw) => Launch::Direct(pw.and_then(Secret::for_helper)),
        (false, Some(pw)) => Launch::SudoWithPassword(&pw.0),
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
    if let Some(why) = sudo_refused(stderr) {
        return Error::with(crate::error::ErrorKind::Refused, why);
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
        let new = Secret("new one".into());
        let both = Secret::with_new(Some(&Secret("pw".into())), &new);
        assert_eq!((both.0.as_str(), both.for_helper()), ("pw\nnew:new one", Some("new:new one")));
        let as_root = Secret::with_new(None, &new);
        assert!(empty_answer(Some(&as_root)) && as_root.for_helper() == Some("new:new one"));
        assert!(Secret("pw".into()).for_helper().is_none());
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
        let root = format!("{:?}", helper_cmd(h, &["usb-clean"], Launch::Direct(None), Io::Terminal));
        assert!(root.contains("program: \"/usr/lib/magvault/magvault-helper\""), "{root}");
        let refused = |said: &str| sudo_refused(said).is_some();
        assert!(refused("Sorry, try again.\nsudo: 1 incorrect password attempt\n"));
        assert!(refused("sudo: no password was provided\n"));
        // sudo-rs 0.2.14: the TUI showed the long "did not
        // run" message. Each line on its own and together, as sudo-rs prints them.
        assert!(refused("sudo: Authentication failed, try again.\n"));
        assert!(refused("sudo: Authentication required but not attempted\n"));
        assert!(refused(
            "sudo: Authentication failed, try again.\nsudo: Authentication failed, try again.\nsudo: Authentication required but not attempted\n"
        ));
        assert!(!refused("magvault-helper: drive holds mags pending server sync; Prepare is blocked\n"));
        let bob = helper_failure("sudo: I'm sorry bob. I'm afraid I can't do that\n", h, "setup-pool");
        assert!(bob.kind() == crate::error::ErrorKind::Refused && bob.msg().starts_with("this account may not"));
        let rs = "sudo: Authentication failed, try again.\nsudo: Authentication failed, try again.\nsudo: Authentication required but not attempted\n";
        let e = helper_failure(rs, h, "usb-clean");
        assert_eq!(
            (e.kind(), e.msg()),
            (crate::error::ErrorKind::Refused, "that password was not right; nothing was done")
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
        assert_eq!(e.msg(), "a password is needed; nothing was done");
    }
}
