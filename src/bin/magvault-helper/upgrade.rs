//! The helper's verbs that bring an older server up to date (PLAN.md D68; issue 34, journey
//! 3): one that was set up by hand, before the packages. Its folders, its settings and its
//! database stay where they are.
//!
//!   upgrade-look        can it be done? (as the archive's account; nothing is changed)
//!   upgrade-database    the database copied, and the update tried on a copy (the same)
//!   upgrade-settings    the old service stopped, and what this version needs otherwise
//!   upgrade-snapshots   the nightly and the hourly snapshots
//!   upgrade-start       the package's program and service in the place of the old ones
//!   upgrade-proxies     old proxies made again (the account)
//!
//! What the package replaces is moved to `/var/backups/magvault`, never removed.

use super::cmd::Cmd;
use super::setup::{as_account, SERVICE};
use super::setup_rules::{settings_of, user_of, ACCOUNT, HAND_UNIT, POINTER, PROGRAM};
use super::snapshots::{database_of, keep, media_of, write};
use super::zmag::capture;
use super::zmag_rules::STEP;
use super::{die, run, sys, tool, TOOL_PATH};
use std::path::Path;

const ASIDE: &str = "/var/backups/magvault";
const OLD_PROGRAM: &str = "/usr/local/bin/magvault";
const SUDOERS: &str = "/etc/sudoers.d";
const HELPER: &str = "/usr/lib/magvault/magvault-helper";

fn text(path: &str) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => die(&format!("cannot read {path}: {e}")),
    }
}

/// The older server's config folder: what the pointer names, else what its service runs with.
fn config() -> String {
    let unit = text(HAND_UNIT);
    if let Some(user) = unit.as_deref().and_then(user_of).filter(|u| *u != ACCOUNT) {
        die(&format!("Magvault runs as {user:?} here, not as {ACCOUNT}; nothing was changed"));
    }
    let named = text(POINTER).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    match named.or_else(|| unit.as_deref().and_then(settings_of).map(str::to_string)) {
        Some(c) if Path::new(&c).is_absolute() => c,
        _ => die("cannot tell where this server's settings are; nothing was changed"),
    }
}

fn step(name: &str) {
    as_account(&[PROGRAM, "--config", &config(), "upgrade", name]);
}

/// The folders whose snapshots are taken, as the account's look says them.
fn kept() -> Vec<(String, String)> {
    let args = ["-u", ACCOUNT, "--", PROGRAM, "--config", &config(), "upgrade", "look"];
    let out = Cmd::new(tool("runuser")).args(args).clear_env().env("PATH", TOOL_PATH).output();
    let out = out.unwrap_or_else(|e| die(&format!("cannot run runuser: {}", e.msg())));
    if !out.status.success() {
        die("the folders of this server cannot be told");
    }
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    said.lines().filter_map(|l| l.split_once('\t')).map(|(n, p)| (n.to_string(), p.to_string())).collect()
}

fn snapshots() {
    let kept = kept();
    let at = |name: &str| kept.iter().find(|(n, _)| n == name).map(|(_, p)| p.as_str());
    let (Some(mags), Some(proxies)) = (at("mags"), at("proxies")) else {
        println!("none: the mags and the proxies are not datasets of their own");
        return;
    };
    let db = at("db").map(database_of);
    keep(&[media_of(mags), media_of(proxies)], db.as_deref());
    println!("every night, seven are kept{}", if db.is_some() { "; the database every hour" } else { "" });
}

/// Stopped while its settings change, and from here on: the update of the database is the new
/// program's.
fn settings() {
    if Path::new(HAND_UNIT).exists() {
        run("systemctl", &["stop", SERVICE]);
        println!("{STEP}the old service is stopped");
    }
    step("settings");
}

/// Move what the package replaces out of its way.
fn aside(path: &str) {
    use std::os::unix::fs::DirBuilderExt;
    if std::fs::symlink_metadata(path).is_err() {
        return;
    }
    if let Err(e) = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(ASIDE) {
        die(&format!("cannot make {ASIDE}: {e}"));
    }
    let name = path.trim_start_matches('/').replace('/', "_");
    let to = format!("{ASIDE}/{name}");
    // One that was put there before stays under its number.
    run("mv", &["--backup=numbered", "-T", path, &to]);
    println!("{STEP}{path} moved to {to}");
}

/// The sudoers files of before that are for this helper.
fn old_rules() -> Vec<String> {
    let files = std::fs::read_dir(SUDOERS).into_iter().flatten().flatten().map(|e| e.path().display().to_string());
    let packaged = format!("{SUDOERS}/magvault-helper");
    files.filter(|f| *f != packaged && only_for_the_helper(&text(f).unwrap_or_default())).collect()
}

/// Every rule of the file is for the helper: then the package's own file says the same.
fn only_for_the_helper(text: &str) -> bool {
    let mut rules = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).peekable();
    rules.peek().is_some() && rules.all(|l| l.contains(HELPER))
}

fn start() {
    let config = config();
    if text(POINTER).is_none_or(|t| t.trim().is_empty()) {
        write(POINTER, &format!("{config}\n"));
    }
    if Path::new(HAND_UNIT).exists() {
        run("systemctl", &["disable", "--now", "--quiet", SERVICE]);
        aside(HAND_UNIT);
        aside(&format!("{HAND_UNIT}.d"));
        run("systemctl", &["daemon-reload"]);
    }
    if Path::new(OLD_PROGRAM).symlink_metadata().is_ok_and(|m| m.is_file()) {
        aside(OLD_PROGRAM);
        // Key lines and scripts of before name it.
        run("ln", &["-s", PROGRAM, OLD_PROGRAM]);
    }
    old_rules().iter().for_each(|f| aside(f));
    if capture("visudo", &["-c", "-q"]).0 != Some(0) {
        die("sudo's rules do not read as they should; look at /etc/sudoers.d before anything else");
    }
    run("systemctl", &["enable", "--quiet", SERVICE]);
    run("systemctl", &["start", SERVICE]);
}

/// Run an upgrade verb. Returns false when it is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    let run: fn() = match verb {
        "upgrade-look" => || step("look"),
        "upgrade-database" => || step("database"),
        "upgrade-settings" => settings,
        "upgrade-snapshots" => snapshots,
        "upgrade-start" => start,
        "upgrade-proxies" => || step("proxies"),
        _ => return false,
    };
    if !args.is_empty() {
        die(&format!("{verb} takes no arguments"));
    }
    // A step is not left half done because its window was closed.
    for signal in [sys::SIGHUP, sys::SIGINT] {
        sys::set_signal_ignore(signal);
    }
    run();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_with_nothing_but_the_helpers_rules_is_moved_away() {
        let old = "# Magvault\nDefaults!/usr/lib/magvault/magvault-helper timestamp_timeout=0\nmagvault ALL=(root) /usr/lib/magvault/magvault-helper\n";
        assert!(only_for_the_helper(old));
        assert!(!only_for_the_helper(&format!("{old}anna ALL=(ALL) ALL\n")), "somebody's own rule");
        assert!(!only_for_the_helper("# nothing\n"));
    }
}
