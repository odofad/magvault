//! sshd's lines for the accounts of `access.rs`, and whether it lets them in with them: asked of
//! sshd each time, as other files of its own may say otherwise. Those are the admin's, and
//! stay as they are; what is in the way is said, also in [`DOOR_SHUT`] for the dashboard.

use super::access::{CLIENTS, JOIN};
use super::die;
use super::setup_rules::DOOR_SHUT;
use super::snapshots::write;
use super::zmag::capture;
use super::zmag_rules::STEP;

const FILE: &str = "/etc/ssh/sshd_config.d/61-magvault-accounts.conf";
const TEXT: &str = "# Written by Magvault: the people and computers it lets in. A key is asked of Magvault, and\n\
# of nothing else; no password is taken over the network.\n\
Match User mg_*\n    AuthorizedKeysFile none\n    \
AuthorizedKeysCommand /usr/bin/magvault authorized-keys %u\n    AuthorizedKeysCommandUser magvault\n    \
AuthenticationMethods publickey\n    PasswordAuthentication no\n    KbdInteractiveAuthentication no\n    \
DisableForwarding yes\n    PermitUserRC no\n\
# A computer that is being let in: only while its code waits is there a key to find.\n\
Match User magvault-join\n    AuthorizedKeysFile none\n    \
AuthorizedKeysCommand /usr/bin/cat /run/magvault/join/key\n    AuthorizedKeysCommandUser magvault-join\n    \
AuthenticationMethods publickey\n    PasswordAuthentication no\n    KbdInteractiveAuthentication no\n    \
DisableForwarding yes\n    PermitUserRC no\n    PermitTTY no\n";

/// What `sshd -T` says when [`TEXT`] holds.
const KEYS_ONLY: [&str; 5] = [
    "authorizedkeysfile none",
    "authenticationmethods publickey",
    "passwordauthentication no",
    "kbdinteractiveauthentication no",
    "disableforwarding yes",
];

/// Who has to be let in, and where sshd finds their keys.
struct Guest {
    /// One of them.
    user: &'static str,
    /// As an `AllowUsers` and an `AllowGroups` name them.
    users: &'static str,
    group: &'static str,
    asks: &'static str,
}

const GUESTS: [Guest; 2] = [
    Guest { user: "mg_somebody", users: "mg_*", group: CLIENTS, asks: "/usr/bin/magvault authorized-keys %u" },
    Guest { user: JOIN, users: JOIN, group: JOIN, asks: "/usr/bin/cat /run/magvault/join/key" },
];

/// sshd lets in the people, the shared computers and a computer with a code.
///
/// # Errors
/// What is in the way, and what to do about it.
pub(super) fn open_door() -> Result<(), String> {
    let open = lines_work();
    match &open {
        Ok(()) => match std::fs::remove_file(DOOR_SHUT) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => die(&format!("cannot remove {DOOR_SHUT}: {e}")),
            _ => println!("{STEP}sshd asks Magvault for the keys of its accounts"),
        },
        Err(why) => write(DOOR_SHUT, &format!("{why}\n")),
    }
    open
}

fn lines_work() -> Result<(), String> {
    let there = std::fs::read_to_string(FILE).is_ok_and(|t| t == TEXT);
    if !there {
        write(FILE, TEXT);
    }
    // As it will be for one of them, whatever the other files of sshd's say.
    let said = GUESTS.each_ref().map(|g| settings_for(g.user));
    if said.iter().any(|(code, _)| *code != Some(0)) {
        let why = format!("sshd does not take {FILE}");
        // Lines that sshd does not take would keep it from starting.
        return match if there { Ok(()) } else { std::fs::remove_file(FILE) } {
            Ok(()) => Err(why),
            Err(e) => Err(format!("{why}; and {FILE} could not be taken out again: {e}")),
        };
    }
    // Each time, and before the rest is looked at: the sshd that runs may not have read them,
    // and whoever it lets in meanwhile is under them (Forgejo issue 71).
    if capture("systemctl", &["try-reload-or-restart", "ssh.service"]).0 != Some(0) {
        return Err("sshd did not read its settings again; `systemctl status ssh` says why".into());
    }
    refusal(&said.map(|(_, text)| text), file_with)
}

/// sshd asks Magvault for the keys of this account, whichever file says so.
pub(super) fn asks_magvault(user: &str) -> bool {
    let (code, said) = settings_for(user);
    let asks = |l: &str| l.starts_with("authorizedkeyscommand ") && l.contains("/magvault authorized-keys");
    code == Some(0) && said.lines().any(asks)
}

/// sshd takes its own files as they are now.
pub(super) fn settings_hold() -> bool {
    run_folder();
    capture("sshd", &["-t"]).0 == Some(0)
}

/// sshd looks at nothing without this folder, which its service makes: on a computer that
/// nobody has logged in to yet since it started, it is not there.
fn run_folder() {
    use std::os::unix::fs::DirBuilderExt;
    match std::fs::DirBuilder::new().mode(0o755).create("/run/sshd") {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => die(&format!("cannot make /run/sshd: {e}")),
        _ => {}
    }
}

/// sshd's settings as they are for this account, whatever its files say.
fn settings_for(user: &str) -> (Option<i32>, String) {
    run_folder();
    capture("sshd", &["-T", "-C", &format!("user={user},host=localhost,addr=127.0.0.1")])
}

/// The door is open, and a password of `account`'s would be no way in over the network.
///
/// # Errors
/// What is in the way, as [`open_door`] says it.
pub(super) fn keys_only(account: &str) -> Result<(), String> {
    open_door()?;
    let [people, _] = GUESTS;
    match settings_for(account) {
        (Some(0), text) if keeps(&people, &text) => Ok(()),
        _ => Err(another_line()),
    }
}

/// sshd, which answers as in `said` on `sshd -T` for each of [`GUESTS`], takes their keys.
/// `file_of` finds the file that a setting is in.
///
/// # Errors
/// Why not. A list of names that lacks them: the file, and the whole line as it has to be.
fn refusal(said: &[String; 2], file_of: impl Fn(&str) -> String) -> Result<(), String> {
    type Name = fn(&Guest) -> &'static str;
    let lists: [(&str, Name); 2] = [("AllowUsers", |g| g.users), ("AllowGroups", |g| g.group)];
    let mut fix = Vec::new();
    for (list, of) in lists {
        let key = format!("{} ", list.to_lowercase());
        let missing: Vec<&str> =
            GUESTS.iter().zip(said).filter(|(g, text)| !named(text, &key, of(g))).map(|(g, _)| of(g)).collect();
        if !missing.is_empty() {
            let there = said[0].lines().filter_map(|l| l.strip_prefix(&key));
            let line: Vec<&str> = there.chain(missing).collect();
            fix.push(format!("In {} its line has to be: {list} {}", file_of(list), line.join(" ")));
        }
    }
    if !fix.is_empty() {
        return Err(format!("the SSH settings of this server let in only those they name. {}", fix.join(". ")));
    }
    match GUESTS.iter().zip(said).all(|(g, text)| keeps(g, text)) {
        true => Ok(()),
        false => Err(another_line()),
    }
}

/// The file of sshd's that has this setting; the folder when none of them could be read.
fn file_with(setting: &str) -> String {
    const MAIN: &str = "/etc/ssh/sshd_config";
    let own = std::fs::read_dir("/etc/ssh/sshd_config.d").into_iter().flatten().flatten().map(|e| e.path());
    let mut files: Vec<std::path::PathBuf> = own.filter(|p| p.extension().is_some_and(|e| e == "conf")).collect();
    files.sort();
    files.push(MAIN.into());
    let has = |p: &std::path::PathBuf| std::fs::read_to_string(p).is_ok_and(|text| sets(&text, setting));
    files.into_iter().find(has).map_or("/etc/ssh".into(), |p| p.display().to_string())
}

/// Does this file of sshd's have the setting? Its words are in any letter case.
fn sets(text: &str, setting: &str) -> bool {
    text.lines()
        .any(|l| l.split([' ', '\t', '=']).find(|w| !w.is_empty()).is_some_and(|w| w.eq_ignore_ascii_case(setting)))
}

/// Magvault's lines are the ones that count for this guest: its keys, and nothing beside them.
fn keeps(g: &Guest, text: &str) -> bool {
    let has = |line: &str| text.lines().any(|l| l == line);
    has(&format!("authorizedkeyscommand {}", g.asks)) && KEYS_ONLY.iter().all(|line| has(line))
}

fn another_line() -> String {
    format!("another line in the SSH settings stands before Magvault's ({FILE}) for its accounts")
}

/// Is `name` in this list of sshd's, one line for each? A list that is not there lets all in.
fn named(text: &str, key: &str, name: &str) -> bool {
    let mut all = text.lines().filter_map(|l| l.strip_prefix(key)).peekable();
    all.peek().is_none() || all.any(|n| n == name)
}

#[cfg(test)]
mod tests {
    use super::super::setup_rules::PROGRAM;
    use super::*;

    fn good() -> [String; 2] {
        GUESTS.map(|g| format!("port 22\n{}\nauthorizedkeyscommand {}\n", KEYS_ONLY.join("\n"), g.asks))
    }

    fn refusal(said: &[String; 2]) -> Result<(), String> {
        super::refusal(said, |list| format!("/etc/ssh/{list}.conf"))
    }

    #[test]
    fn sshd_that_would_not_ask_magvault_is_said() {
        assert_eq!(refusal(&good()), Ok(()));
        let mut other = good();
        other[1] = other[1].replace("file none", "file .ssh/authorized_keys");
        assert!(refusal(&other).unwrap_err().contains("another line"));
        assert!(GUESTS.iter().all(|g| TEXT.contains(&format!("AuthorizedKeysCommand {}\n", g.asks))));
        assert!(TEXT.contains(&format!("AuthorizedKeysCommand {PROGRAM} ")));
    }

    /// The update writes [`TEXT`] on a server that runs, with people and clients that log in.
    #[test]
    fn no_other_login_is_touched() {
        let lines = TEXT.lines().filter(|l| !l.starts_with(['#', ' ']));
        assert_eq!(lines.collect::<Vec<_>>(), ["Match User mg_*", "Match User magvault-join"], "nothing for everybody");
        let sshd = "/usr/sbin/sshd";
        if !std::path::Path::new(sshd).exists() {
            return;
        }
        // The real sshd, on settings of its own, before and after.
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/tmp/sshd-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("d")).unwrap();
        let at = |name: &str| dir.join(name).display().to_string();
        let key = ["-q", "-t", "ed25519", "-N", "", "-f", &at("key")];
        assert!(super::super::cmd::Cmd::new("ssh-keygen").args(key).output().unwrap().status.success());
        let old = "Match User magvaultclient\n    AuthorizedKeysFile none\n    AuthorizedKeysCommand /bin/old %u\n    AuthorizedKeysCommandUser magvault\n";
        std::fs::write(at("d/60-old.conf"), old).unwrap();
        // What stands after the files of the folder is for everybody, as in Ubuntu's own.
        let main = format!(
            "HostKey {}\nInclude {}\nPasswordAuthentication yes\nX11Forwarding yes\n",
            at("key"),
            at("d/*.conf")
        );
        std::fs::write(at("main"), main).unwrap();
        let of = |user: &str| {
            let who = format!("user={user},host=localhost,addr=127.0.0.1");
            let o = super::super::cmd::Cmd::new(sshd).args(["-T", "-f", &at("main"), "-C", &who]).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).into_owned()
        };
        let others = ["magvaultclient", "root", "somebody"];
        let before = others.map(of);
        assert!(
            before[0].contains("authorizedkeyscommand /bin/old %u") && before[2].contains("passwordauthentication yes")
        );
        std::fs::write(at("d/61-magvault-accounts.conf"), TEXT).unwrap();
        assert_eq!(others.map(of), before);
        assert_eq!(refusal(&GUESTS.map(|g| of(g.user))), Ok(()), "and the new accounts are let in");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn any_way_in_beside_the_key_is_seen() {
        let lines = TEXT.to_lowercase();
        for line in KEYS_ONLY {
            assert_eq!(lines.matches(&format!("    {line}\n")).count(), 2, "{line}, for both");
            let mut open = good();
            open[0] = open[0].replace(&format!("{line}\n"), "");
            assert!(refusal(&open).is_err(), "{line}");
        }
    }

    #[test]
    fn a_server_that_limits_who_may_log_in_has_to_name_both() {
        let with = |list: &str| refusal(&good().map(|text| format!("{text}{list}")));
        let why = with("allowusers anna\nallowusers bob\n").unwrap_err();
        let whole = "In /etc/ssh/AllowUsers.conf its line has to be: AllowUsers anna bob mg_* magvault-join";
        assert!(why.ends_with(whole), "{why}");
        let why = with("allowusers anna\nallowusers mg_*\n").unwrap_err();
        assert!(why.ends_with("AllowUsers anna mg_* magvault-join"), "{why}");
        assert_eq!(with("allowusers mg_*\nallowusers magvault-join\n"), Ok(()));
        let why = with("allowgroups staff\n").unwrap_err();
        assert!(why.ends_with("AllowGroups staff magvault-clients magvault-join"), "{why}");
        assert!(sets("Port 22\n  allowusers anna\n", "AllowUsers") && !sets("#AllowUsers anna\n", "AllowUsers"));
        assert_eq!(with("allowgroups magvault-clients\nallowgroups magvault-join\n"), Ok(()));
    }
}
