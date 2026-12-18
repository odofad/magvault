//! `magvault keys …` on the server (PLAN.md "Key module"; parity gap G12), admin only: the
//! client keys by label and fingerprint; a key generated here or a public key pasted, sent
//! to serve as `key-add`; a key revoked (`key-revoke`). The checks, the answers and the log
//! lines are the Key module's.
//!
//! A generated private key is printed once, or written with `--out` to a new file only its
//! owner can read, and never kept on the server. Not written and not confirmed as saved, it
//! is discarded and its public key revoked, as when the screen is left.
//!
//! Phase 10 (D32) builds on this: a key becomes a system user (the sudo step, `--producer`
//! and `--admin` as groups, revoke locks the account). The USB export of the screen is not
//! here: Phase 10 removes it (D22, D27); `--out` writes to a mounted stick as to any path.

use super::args::{confirmed, Cli};
use crate::error::{Error, Result};
use crate::keys::{self, handover};
use crate::projects::{Request, RequestAction};
use crate::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Server `magvault keys …`.
pub(super) fn server_keys(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let out = cli.take("--out").map(PathBuf::from);
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    let uid = projects::own_uid().unwrap_or(u32::MAX);
    if !projects::is_admin(uid, projects::serve_uid(cfg)) {
        bail!("{}", projects::NOT_ADMIN_KEYS);
    }
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let args = &pos[pos.len().min(1)..];
    if out.is_some() && sub != "generate" {
        bail!("--out is for `keys generate`");
    }
    let list = keys::read(&cfg.dir)?;
    match (sub, args) {
        ("list", []) => {
            for l in list_lines(&list) {
                println!("{l}");
            }
            Ok(())
        }
        ("add", [label, rest @ ..]) if !rest.is_empty() => {
            let public = if rest == ["-"] { stdin_line()? } else { rest.join(" ") };
            let r = add_request(&list, label, &public)?;
            send(cfg, &r, wait)
        }
        ("generate", [label]) => generate(cfg, &list, label, out.as_deref(), wait),
        ("revoke", [label]) => {
            if !list.iter().any(|k| k.label == *label) {
                bail!("there is no key labelled {:?} (see `magvault keys`)", util::esc(label));
            }
            confirmed(yes, &format!("revoke {label}: that client can no longer log in"))?;
            send(cfg, &revoke_request(label)?, wait)
        }
        ("list" | "add" | "generate" | "revoke", _) => {
            bail!("keys {sub}: wrong arguments (see `magvault keys --help`)")
        }
        (other, _) => bail!("unknown keys action {other:?} (list, add, generate, revoke)"),
    }
}

/// One line per key: label, type, fingerprint.
fn list_lines(list: &[keys::ClientKey]) -> Vec<String> {
    let mut out = vec![format!("{:<34}{:<22}fingerprint", "label", "type")];
    out.extend(list.iter().map(|k| format!("{:<34}{:<22}{}", k.label, k.kind, k.fingerprint())));
    if list.is_empty() {
        out.push("no client keys yet (`magvault keys add` or `keys generate`)".into());
    }
    out
}

/// `add`: a new label and a public key Magvault accepts; the fingerprint is said first.
fn add_request(list: &[keys::ClientKey], label: &str, public: &str) -> Result<Request> {
    keys::check_new_label(list, label)?;
    let (_, blob) = keys::parse_public(public)?;
    if let Some(k) = list.iter().find(|k| k.blob == blob) {
        bail!("this key is {}'s already", k.label);
    }
    eprintln!("adding {label} ({})", keys::fingerprint(&blob));
    let mut r = Request::new(RequestAction::KeyAdd)?;
    (r.name, r.public_key) = (label.to_string(), public.trim().to_string());
    Ok(r)
}

/// `add <label> -`: the public key line on stdin (`< client.pub`).
fn stdin_line() -> Result<String> {
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::stdin().lock(), &mut line)?;
    Ok(line.trim().to_string())
}

fn revoke_request(label: &str) -> Result<Request> {
    let mut r = Request::new(RequestAction::KeyRevoke)?;
    r.name = label.to_string();
    Ok(r)
}

fn send(cfg: &config::Config, r: &Request, wait: Duration) -> Result<()> {
    let o = projects::run(cfg, r, wait)?;
    println!("{}", util::esc(&o.message));
    Ok(())
}

/// Where `--out` may write: a full path to a file that does not exist yet, in a folder that
/// does. Checked before a key is made, so a bad path makes nothing.
fn check_out(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        bail!("--out: write the key to a full path (starting with /)");
    }
    if path.exists() {
        bail!("{} exists already: choose another name", path.display());
    }
    if !path.parent().is_some_and(Path::is_dir) {
        bail!("--out: {} is not in an existing folder", path.display());
    }
    Ok(())
}

/// `generate`: make the pair, have serve add the public key, then hand the private key over
/// (written to `--out`, or printed once). Not handed over: discarded and revoked.
fn generate(
    cfg: &config::Config,
    list: &[keys::ClientKey],
    label: &str,
    out: Option<&Path>,
    wait: Duration,
) -> Result<()> {
    keys::check_new_label(list, label)?;
    if let Some(p) = out {
        check_out(p)?;
    }
    let g = handover::generate(label).map_err(|e| Error::new(format!("no key generated: {}", e.msg())))?;
    let mut r = Request::new(RequestAction::KeyAdd)?;
    (r.name, r.public_key) = (label.to_string(), g.public.clone());
    // serve did not add it: the private key is no use to anyone and is dropped (wiped).
    // Its answer goes to stderr: stdout carries the private key alone when it is printed
    // (`keys generate x | ssh client 'cat > key'`).
    let o = projects::run(cfg, &r, wait)?;
    eprintln!("{}", util::esc(&o.message));
    let handed = match out {
        Some(p) => write(cfg, label, &g.private, p),
        None => print_once(&g.private),
    };
    if let Err(e) = handed {
        eprintln!("{}", handover::discarded_note(label));
        let revoked = projects::run(cfg, &revoke_request(label)?, wait);
        return Err(match revoked {
            Ok(_) => e,
            Err(r) => Error::new(format!("{}; revoking it failed too: {}", e.msg(), r.msg())),
        });
    }
    Ok(())
}

/// Write the private key as the screen's `w` does, and log it under `keys`.
fn write(cfg: &config::Config, label: &str, key: &handover::PrivateKey, path: &Path) -> Result<()> {
    let mode = handover::write_private(key, path)?;
    let (kept, line) = handover::written_note(label, path, mode);
    let level = if kept { log::Level::Info } else { log::Level::Warn };
    if let Err(e) = log::Log::new(&cfg.paths.logs).try_write(level, "keys", &line, &[]) {
        eprintln!("WARNING: not logged: {e}");
    }
    println!("{line}");
    Ok(())
}

/// Write the key to `out` (stdout), flushed; a failed write is an error.
fn hand_over(out: &mut impl std::io::Write, key: &handover::PrivateKey) -> Result<()> {
    out.write_all(key.bytes())
        .and_then(|()| out.flush())
        .map_err(|e| Error::new(format!("the private key was not handed over: {e}")))
}

/// Print the private key once on stdout. On a terminal the admin says it is saved; a no
/// (or no answer) discards it. Piped (a script keeps it), it is handed over as printed.
fn print_once(key: &handover::PrivateKey) -> Result<()> {
    use std::io::IsTerminal;
    // Written as bytes (no copy left in memory), and a failed write (a pipe whose reader
    // went away: `| ssh client …` that could not connect) is an error, which discards the
    // key and revokes it, never a panic that leaves the public key added.
    // `run` gives SIGPIPE its default action (a closed pipe ends the program quietly):
    // here that would leave the public key added. Ignored for this write, a closed pipe is
    // an error instead, which discards the key and revokes it.
    crate::interrupt::ignore_sigpipe();
    let handed = hand_over(&mut std::io::stdout().lock(), key);
    crate::interrupt::default_sigpipe();
    handed?;
    if !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() {
        return Ok(());
    }
    eprintln!("The private key above is shown once and not kept on the server. Copy it to the client now.");
    if !out::confirm("Is it saved on the client?")? {
        bail!("not saved");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_checked_before_anything_is_sent() {
        let k = keys::ClientKey {
            label: "dit-cart-a".into(),
            kind: "ssh-ed25519".into(),
            blob: keys::parse_public(keys::fixtures::ED_A).unwrap().1,
        };
        let list = vec![k];
        assert!(list_lines(&list)[1].starts_with("dit-cart-a") && list_lines(&list)[1].contains("SHA256:"));
        assert!(list_lines(&[])[1].starts_with("no client keys yet"));
        assert!(add_request(&list, "dit-cart-a", keys::fixtures::ED_A).unwrap_err().msg().contains("already"));
        assert!(add_request(&list, "Cart B", keys::fixtures::ED_A).unwrap_err().msg().contains("lower-case"));
        assert!(add_request(&list, "cart-b", keys::fixtures::ED_A).unwrap_err().msg().contains("dit-cart-a's already"));
        assert!(add_request(&list, "cart-b", "not a key").is_err());
        let r = revoke_request("dit-cart-a").unwrap();
        assert_eq!((r.action, r.name.as_str()), (RequestAction::KeyRevoke, "dit-cart-a"));
    }

    #[test]
    fn a_key_that_cannot_be_written_out_is_an_error_not_a_panic() {
        struct Closed;
        impl std::io::Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let key = handover::PrivateKey::for_tests("-----BEGIN OPENSSH PRIVATE KEY-----\n");
        assert!(hand_over(&mut Closed, &key).unwrap_err().msg().contains("not handed over"));
        let mut got = Vec::new();
        hand_over(&mut got, &key).unwrap();
        assert_eq!(got, key.bytes());
    }

    #[test]
    fn out_must_be_a_new_file_in_an_existing_folder() {
        let dir = crate::testkit::scratch("cli-keys-out");
        assert!(check_out(Path::new("key")).unwrap_err().msg().contains("full path"));
        assert!(check_out(&dir.join("no/such/k")).unwrap_err().msg().contains("existing folder"));
        std::fs::write(dir.join("k"), b"x").unwrap();
        assert!(check_out(&dir.join("k")).unwrap_err().msg().contains("exists already"));
        assert!(check_out(&dir.join("new.key")).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_written_key_is_logged_and_kept_private() {
        let s = crate::testkit::server("cli-keys-write");
        let g = handover::generate("cart-b").unwrap();
        let p = s.root.join("cart-b.key");
        write(&s.cfg, "cart-b", &g.private, &p).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), g.private.text());
        let log = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(log.contains("INFO   keys      private key for cart-b written to "), "{log}");
        assert!(write(&s.cfg, "cart-b", &g.private, &p).is_err(), "never over a file");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
