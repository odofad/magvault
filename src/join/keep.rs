//! What a new computer writes down once it was let in: its own key, the server's key, and the
//! three lines of its settings that lead there.

use super::ask::Joined;
use crate::config::{load_client, SERVER_HOST, SERVER_KEY, SERVER_KNOWN, SERVER_USER};
use crate::error::{Context, Result};
use crate::keys::handover;
use crate::textfile::{atomic_write, set_keys};
use std::path::Path;

const KNOWN: &str = "server-known-hosts";

/// Into the client's settings folder `dir`; an earlier server's lines are replaced.
///
/// # Errors
/// A file cannot be written. The settings are changed last, so the ones of before still work.
pub fn keep(dir: &Path, host: &str, j: &Joined) -> Result<()> {
    // Named after the account: until the settings change they still lead to the key of before.
    let key = format!("{}-{}", j.account, handover::KEY_FILE);
    let new = dir.join(format!("{key}.new"));
    match std::fs::remove_file(&new) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(e).ctx(format!("cannot write {}", new.display()))
        }
        _ => {}
    }
    handover::write_private(&j.key, &new)?;
    std::fs::rename(&new, dir.join(&key)).ctx("cannot keep this computer's key")?;
    atomic_write(&dir.join(KNOWN), format!("{}\n", j.known).as_bytes())?;
    let file = dir.join("path.conf");
    let text = std::fs::read_to_string(&file).ctx(format!("cannot read {}", file.display()))?;
    let lines =
        [(SERVER_HOST, host), (SERVER_USER, j.account.as_str()), (SERVER_KEY, key.as_str()), (SERVER_KNOWN, KNOWN)];
    let lines = lines.map(|(k, v)| (k.to_string(), v.to_string()));
    atomic_write(&file, set_keys(&text, &lines).as_bytes())?;
    load_client(dir).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ServerLink, SshKeys};
    use crate::keys::handover::PrivateKey;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_computer_that_was_let_in_goes_to_that_server_with_its_own_key() {
        let home = crate::testkit::scratch("join-keep");
        let dir = home.join("config");
        crate::init::run_client(&dir, Some(&home), None, false).unwrap();
        let joined = |account: &str| Joined {
            account: account.into(),
            label: "ws".into(),
            key: PrivateKey::for_tests(&format!("key of {account}\n")),
            known: format!("archive {}", crate::keys::fixtures::ED_B),
        };
        for account in ["mg_thabo", "mg_thabo", "mg_sipho"] {
            keep(&dir, "archive", &joined(account)).unwrap();
            let Some(ServerLink::Ssh { user, host, keys: SshKeys { own: Some(own), known: Some(known) } }) =
                load_client(&dir).unwrap().server
            else {
                panic!("it has a server")
            };
            assert_eq!((user.as_str(), host.as_str()), (account, "archive"));
            assert_eq!(std::fs::read_to_string(&own).unwrap(), format!("key of {account}\n"));
            assert_eq!(std::fs::metadata(&own).unwrap().permissions().mode() & 0o777, 0o600);
            assert!(std::fs::read_to_string(known).unwrap().starts_with("archive ssh-ed25519 "));
        }
        let _ = std::fs::remove_dir_all(&home);
    }
}
