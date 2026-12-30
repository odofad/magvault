//! The helper's verbs that bring an older server up to date (PLAN.md D68; issue 34, journey
//! 3): one that was set up by hand, before the packages. Its mags, its proxies and its
//! database stay where they are.
//!
//!   upgrade-look        can it be done? (as the archive's account; nothing is changed)
//!   upgrade-database    the database copied, and the update tried on a copy (the same)
//!   upgrade-settings    the old service stopped, what this version needs otherwise, and the
//!                       event folder for a server from before it
//!   upgrade-move        the settings to the place a new server keeps them, a dataset of its own
//!   upgrade-snapshots   the nightly and the hourly snapshots
//!   upgrade-start       the package's program and service in the place of the old ones
//!   upgrade-letting-in  sshd's lines for the accounts that are let in, as on a new server, and
//!                       what still keeps a computer from being let in
//!   upgrade-proxies     old proxies made again (the account)
//!
//! What the package replaces is moved to `/var/backups/magvault`, never removed.

use super::cmd::Cmd;
use super::lists;
use super::readers::{archives_folder, uid_of};
use super::setup::{as_account, SERVICE};
use super::setup_rules::{
    can_move, config_dir, settings_of, shut_above, user_of, ACCOUNT, DATASETS, HAND_UNIT, HOME, MOVING, NEEDS_LIST,
    NO_EVENTS, POINTER, PROGRAM,
};
use super::snapshots::{database_of, keep, media_of, write};
use super::sshd::open_door;
use super::zmag::capture;
use super::zmag_rules::{SAFE_PROPS, STEP};
use super::{die, empty_or_absent, mounts, run, sys, tool, TOOL_PATH};
use std::path::Path;

const ASIDE: &str = "/var/backups/magvault";
const OLD_PROGRAM: &str = "/usr/local/bin/magvault";
const SUDOERS: &str = "/etc/sudoers.d";
const HELPER: &str = "/usr/lib/magvault/magvault-helper";

/// What a file of the system says; `None` when it is not there.
pub(super) fn text(path: &str) -> Option<String> {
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

/// Whether the update leaves the settings where they are, and what to say of it then: they
/// are in the new place, or in a folder that is a drive's own or somebody else's.
fn stays(config: &str) -> Option<String> {
    let new = config_dir();
    if std::fs::canonicalize(config).is_ok_and(|c| c == Path::new(&new)) {
        return Some("they are there already".into());
    }
    let mounted = |p: &Path| mounts().iter().any(|(_, at)| Path::new(at) == p);
    if can_move(Path::new(config), mounted, |uid| uid_of(ACCOUNT) == Some(uid)) {
        return None;
    }
    let shut = shut_above(Path::new(config));
    let shut = shut.map(|by| format!("; {} is closed, so nobody who is let in can log", by.display()));
    Some(format!("they stay in {config}{}", shut.unwrap_or_default()))
}

/// Before anything is changed: is there room for them?
fn look() {
    let new = config_dir();
    if stays(&config()).is_none() && !(empty_or_absent(Path::new(&new)) || Path::new(&new).join(MOVING).exists()) {
        die(&format!("{new} holds something already, and the settings are to go there; nothing was changed"));
    }
    step("look");
    let kept = kept();
    if stays(&config()).is_none() {
        room_for(CONFIG, &kept).unwrap_or_else(|why| die(&why));
    }
    if lacks_events(&kept) {
        let at = place_of(EVENTS);
        let made = room_for(EVENTS, &kept).unwrap_or_else(|why| die(&why));
        if made.is_some() && !empty_or_absent(Path::new(&at)) {
            die(&format!("{at} holds something already, and the event folder is to go there; nothing was changed"));
        }
    }
    let lists = lists::of(&need_lists(&kept)).unwrap_or_else(|why| die(&format!("{why}; nothing was changed")));
    try_lists(&lists.ready);
}

/// The folders that need an ACL, the settings with them when these stay where they are.
fn need_lists(kept: &[(String, String)]) -> Vec<String> {
    let config = config();
    let said = kept.iter().filter(|(name, _)| name == NEEDS_LIST).map(|(_, at)| at.clone());
    let real = || match std::fs::canonicalize(&config) {
        Ok(real) => real.display().to_string(),
        Err(e) => die(&format!("cannot open {config}: {e}")),
    };
    said.chain(stays(&config).map(|_| real())).collect()
}

/// The account tries each of these folders out.
fn try_lists(folders: &[String]) {
    let config = config();
    let mut args = vec![PROGRAM, "--config", &config, "upgrade", "lists"];
    args.extend(folders.iter().map(String::as_str));
    as_account(&args);
}

/// Before the service stops, so that a server where it does not work goes on as it was.
fn lists_on(kept: &[(String, String)]) {
    let folders = need_lists(kept);
    lists::switch_on(&lists::of(&folders).unwrap_or_else(|why| die(&why)).off);
    try_lists(&folders);
}

/// The two datasets of a new server that an older one may lack, as [`DATASETS`] names them.
const CONFIG: &str = "magvault/config";
const EVENTS: &str = "magvault/event_folder";

/// Where a new server has it.
fn place_of(name: &str) -> String {
    format!("/srv/{name}")
}

/// The account's look says so of a server from before the event folder (D42).
fn lacks_events(kept: &[(String, String)]) -> bool {
    kept.iter().any(|(name, at)| name == NO_EVENTS && at.is_empty())
}

fn move_settings() {
    let (config, new) = (config(), config_dir());
    if let Some(why) = stays(&config) {
        // Moved by a run that ended before it could say so.
        if Path::new(&config) != Path::new(&new) && std::fs::canonicalize(&config).is_ok_and(|c| c == Path::new(&new)) {
            write(POINTER, &format!("{new}\n"));
        }
        println!("{why}");
        return;
    }
    new_place(CONFIG);
    run("systemctl", &["stop", SERVICE]);
    as_account(&[PROGRAM, "--config", &config, "upgrade", "move", &new]);
    write(POINTER, &format!("{new}\n"));
}

/// The dataset still to be made for `name`, beside the mags; `None` when it is in its place.
/// Else why it cannot be made.
fn room_for(name: &str, kept: &[(String, String)]) -> Result<Option<String>, String> {
    let at = place_of(name);
    if mounts().iter().any(|(_, m)| *m == at) {
        return Ok(None);
    }
    let mags = kept.iter().find(|(n, _)| n == "mags").map(|(_, p)| media_of(p, archives_folder));
    let mags = mags.ok_or("the mags are not a dataset of their own; nothing was changed")?;
    let home = mounts().into_iter().find(|(_, at)| at == HOME).map(|(source, _)| source);
    let above = home.or_else(|| mags.rsplit_once('/').map(|(above, _)| above.to_string())).unwrap_or(mags);
    let dataset = format!("{above}/{}", name.trim_start_matches("magvault/"));
    if capture("zfs", &["list", "-H", "-o", "name", &dataset]).0 == Some(0) {
        return Err(format!("the dataset {dataset} is there already and is not at {at}; nothing was changed"));
    }
    Ok(Some(dataset))
}

/// The dataset `name` as a new server has it: beside the mags, the account's, with its mode.
fn new_place(name: &str) {
    let at = place_of(name);
    let Some(d) = DATASETS.iter().find(|d| d.name == name) else { die(&format!("no new server has {name}")) };
    if let Some(dataset) = room_for(name, &kept()).unwrap_or_else(|why| die(&why)) {
        let props = d.props.iter().chain(SAFE_PROPS.iter()).map(|(k, v)| format!("{k}={v}"));
        let props: Vec<String> = props.chain([format!("mountpoint={at}")]).collect();
        let mut args: Vec<&str> = "create -o canmount=on".split(' ').collect();
        args.extend(props.iter().flat_map(|p| ["-o", p.as_str()]));
        args.push(&dataset);
        run("zfs", &args);
        println!("{STEP}the dataset {dataset} made");
    }
    // A mount point in a folder of root's: nobody can put a link in its place.
    run("chown", &[&format!("{ACCOUNT}:{ACCOUNT}"), &at]);
    run("chmod", &[&format!("{:o}", d.mode.unwrap_or(0o755)), &at]);
}

fn snapshots() {
    let kept = kept();
    let at = |name: &str| kept.iter().find(|(n, _)| n == name).map(|(_, p)| p.as_str());
    let (Some(mags), Some(proxies)) = (at("mags"), at("proxies")) else {
        println!("none: the mags and the proxies are not datasets of their own");
        return;
    };
    let db = at("db").map(|p| database_of(p, archives_folder));
    keep(&[media_of(mags, archives_folder), media_of(proxies, archives_folder)], db.as_deref());
    println!("every night, seven are kept{}", if db.is_some() { "; the database every hour" } else { "" });
}

/// Stopped while its settings change, and from here on: the update of the database is the new
/// program's.
fn settings() {
    let kept = kept();
    lists_on(&kept);
    if Path::new(HAND_UNIT).exists() {
        run("systemctl", &["stop", SERVICE]);
        println!("{STEP}the old service is stopped");
    }
    step("settings");
    if lacks_events(&kept) {
        new_place(EVENTS);
        as_account(&[PROGRAM, "--config", &config(), "upgrade", "events", &place_of(EVENTS)]);
    }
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

/// Like the door of a new server: what sshd says to Magvault's accounts is asked now, and not
/// when somebody waits with a code. A reason goes where the screens read it (`DOOR_SHUT`).
fn letting_in() {
    if let Err(why) = open_door() {
        println!("{STEP}{why}");
    }
    step("letting-in");
}

/// Run an upgrade verb. Returns false when it is not one.
pub fn dispatch(verb: &str, args: &[String]) -> bool {
    let run: fn() = match verb {
        "upgrade-look" => look,
        "upgrade-database" => || step("database"),
        "upgrade-settings" => settings,
        "upgrade-move" => move_settings,
        "upgrade-snapshots" => snapshots,
        "upgrade-start" => start,
        "upgrade-letting-in" => letting_in,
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
    fn what_an_older_server_may_lack_is_a_new_servers_dataset() {
        for name in [CONFIG, EVENTS] {
            assert!(DATASETS.iter().any(|d| d.name == name && d.mode.is_some()), "{name}");
        }
        assert_eq!((place_of(CONFIG), place_of(EVENTS)), (config_dir(), format!("{HOME}/event_folder")));
        let of = |name: &str, at: &str| lacks_events(&[(name.to_string(), at.to_string())]);
        assert!(of(NO_EVENTS, "") && !of("mags", "/srv/magvault/mags"));
    }

    #[test]
    fn only_a_file_with_nothing_but_the_helpers_rules_is_moved_away() {
        let old = "# Magvault\nDefaults!/usr/lib/magvault/magvault-helper timestamp_timeout=0\nmagvault ALL=(root) /usr/lib/magvault/magvault-helper\n";
        assert!(only_for_the_helper(old));
        assert!(!only_for_the_helper(&format!("{old}anna ALL=(ALL) ALL\n")), "somebody's own rule");
        assert!(!only_for_the_helper("# nothing\n"));
    }
}
