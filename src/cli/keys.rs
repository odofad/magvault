//! `magvault keys …` on the server (PLAN.md "Key module"; parity gap G12), admin only: the
//! keys by label and fingerprint; a key generated here or a public key pasted, sent to serve
//! as `key-add`; a key revoked (`key-revoke`). With `--folders` the key is a reader key, for
//! a program on another machine (D36): `reader-key-add`, `reader-key-set`. The checks, the answers and the log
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
use crate::keys::reader::Reads;
use crate::keys::{self, handover};
use crate::projects::Request;
use crate::{config, log, out, projects, util};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `magvault keys --help`.
pub(super) const HELP: &str = "\
magvault keys — the client keys and the reader keys (server, admin)

The keys sshd serves through `magvault authorized-keys`. Each change is a request that serve
applies and logs; nothing edits authorized_keys. A label is lower-case letters, digits and
-, at most 32. With --folders the key is a reader key: a program on another machine copies
those folders with rsync over SSH, and can do nothing else (docs/sop/reader-keys.md).

USAGE
  magvault keys [list]                    label, type and fingerprint of each key, and what
                                          a reader key may read
  magvault keys add <label> <public key>  a key made elsewhere (the whole .pub line, or -
                                          to read it from stdin)
  magvault keys generate <label> [--out <file>]
                                          a new pair; the private key is printed once (on a
                                          terminal you say it is saved) or written to a new
                                          file only its owner can read. Never kept on the
                                          server: not handed over, it is discarded and its
                                          public key revoked
  magvault keys set <label> [--folders <a,b>] [--kbps <n>] [--pulls yes|no]
                                          change what a reader key may read, its limit, or
                                          whether it may ask for cold mags
  magvault keys revoke <label> [--yes]    that key can no longer log in (asks first)
  --folders <a,b>       (add, generate) makes it a reader key for these: catalogue,
                        catalogue-people (with the names of people), mags, proxies,
                        exports, events
  --kbps <n>            at most n KiB per second for a reader key (0: no limit)
  --pulls yes|no        may a reader key ask for a cold mag to be brought back (default no)
  --wait <seconds>      how long to wait for serve's answer (default 30)

EXAMPLE
  magvault keys generate dit-cart-b --out /media/magvault/KEYSTICK/magvault-client.key
  magvault keys add cuda \"ssh-ed25519 AAAA…\" --folders catalogue,mags,proxies --kbps 50000
";

/// Server `magvault keys …`.
pub(super) fn server_keys(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let out = cli.take("--out").map(PathBuf::from);
    let asked = Asked { folders: cli.take("--folders"), kbps: cli.take("--kbps"), pulls: cli.take("--pulls") };
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    super::common::require_admin(cfg, projects::NOT_ADMIN_KEYS)?;
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let args = &pos[pos.len().min(1)..];
    for (given, fits, says) in [
        (out.is_some(), &["generate"][..], "--out is for `keys generate`"),
        (asked != Asked::default(), &["add", "generate", "set"], "--folders, --kbps and --pulls: not here"),
    ] {
        if given && !fits.contains(&sub) {
            bail!("{says} (see `magvault keys --help`)");
        }
    }
    let list = keys::all(&cfg.dir)?;
    match (sub, args) {
        ("list", []) => {
            for l in list_lines(&list) {
                println!("{l}");
            }
            if let Some(p) = crate::readers::keys_problem(&crate::readers::access(cfg)) {
                println!("WARNING: {p}");
            }
            Ok(())
        }
        ("add", [label, rest @ ..]) if !rest.is_empty() => {
            let public = if rest == ["-"] { stdin_line()? } else { rest.join(" ") };
            let r = add_request(&list, label, &public, asked.reads()?)?;
            send(cfg, &r, wait)
        }
        ("generate", [label]) => {
            keys::check_new_label(&list, label)?;
            generate(cfg, label, asked.reads()?, out.as_deref(), wait)
        }
        ("set", [label]) => send(cfg, &set_request(&list, label, asked)?, wait),
        ("revoke", [label]) => {
            if !list.iter().any(|k| k.label == *label) {
                bail!("there is no key labelled {:?} (see `magvault keys`)", util::esc(label));
            }
            confirmed(yes, &format!("revoke {label}: it can no longer log in"))?;
            send(cfg, &revoke_request(label)?, wait)
        }
        ("list" | "add" | "generate" | "set" | "revoke", _) => {
            bail!("keys {sub}: wrong arguments (see `magvault keys --help`)")
        }
        (other, _) => bail!("unknown keys action {other:?} (list, add, generate, set, revoke)"),
    }
}

/// What was said of a reader key on the command line.
#[derive(Debug, Clone, Default, PartialEq)]
struct Asked {
    folders: Option<String>,
    kbps: Option<String>,
    pulls: Option<String>,
}

impl Asked {
    /// What a new key may do; `None` without `--folders`: the key is a client's.
    fn reads(self) -> Result<Option<Reads>> {
        let Some(folders) = &self.folders else {
            if self != Asked::default() {
                bail!("--kbps and --pulls go with --folders: only a reader key has them");
            }
            return Ok(None);
        };
        let reads = Reads::parse(folders, &self.kbps.unwrap_or_default())?;
        reads.with_pulls(&self.pulls.unwrap_or_default()).map(Some)
    }
}

/// `set`: what a reader key may do; what is not given stays.
fn set_request(list: &[keys::Key], label: &str, asked: Asked) -> Result<Request> {
    let Some(now) = list.iter().find(|k| k.label == label).and_then(|k| k.reads.as_ref()) else {
        return Err(keys::reader::not_a_reader(list, label));
    };
    if asked == Asked::default() {
        bail!("say what changes: --folders, --kbps or --pulls");
    }
    let folders = asked.folders.unwrap_or_else(|| now.folders());
    let r = Reads::parse(&folders, &asked.kbps.unwrap_or_else(|| now.limit()))?;
    Request::reader_key_set(label, r.with_pulls(&asked.pulls.unwrap_or_else(|| now.pulls_word()))?)
}

/// One line per key: label, type, fingerprint; under a reader key what it may read.
fn list_lines(list: &[keys::Key]) -> Vec<String> {
    let mut out = vec![format!("{:<34}{:<22}fingerprint", "label", "type")];
    for k in list {
        out.push(format!("{:<34}{:<22}{}", k.label, k.kind, k.fingerprint()));
        out.extend(k.reads.as_ref().map(|r| format!("  a program's key, reads: {r}")));
    }
    if list.is_empty() {
        out.push("no keys yet (`magvault keys add` or `keys generate`)".into());
    }
    out
}

/// `add`: a new label and a public key Magvault accepts; the fingerprint is said first.
fn add_request(list: &[keys::Key], label: &str, public: &str, reads: Option<Reads>) -> Result<Request> {
    keys::check_new_label(list, label)?;
    let (_, blob) = keys::parse_public(public)?;
    if let Some(k) = list.iter().find(|k| k.blob == blob) {
        bail!("this key is {}'s already", k.label);
    }
    eprintln!("adding {label} ({})", keys::fingerprint(&blob));
    Request::new_key(label, public.trim(), reads)
}

/// `add <label> -`: the public key line on stdin (`< client.pub`).
fn stdin_line() -> Result<String> {
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::stdin().lock(), &mut line)?;
    Ok(line.trim().to_string())
}

fn revoke_request(label: &str) -> Result<Request> {
    Request::key_revoke(label)
}

fn send(cfg: &config::Config, r: &Request, wait: Duration) -> Result<()> {
    super::common::send_all(cfg, std::slice::from_ref(r), wait)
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
fn generate(cfg: &config::Config, label: &str, reads: Option<Reads>, out: Option<&Path>, wait: Duration) -> Result<()> {
    if let Some(p) = out {
        check_out(p)?;
    }
    let g = handover::generate(label).map_err(|e| Error::new(format!("no key generated: {}", e.msg())))?;
    let whose = keys::Whose::of(reads.as_ref());
    let r = Request::new_key(label, &g.public, reads)?;
    // serve did not add it: the private key is no use to anyone and is dropped (wiped).
    // Its answer goes to stderr: stdout carries the private key alone when it is printed
    // (`keys generate x | ssh client 'cat > key'`).
    let o = projects::run(cfg, &r, wait)?;
    eprintln!("{}", util::esc(&o.message));
    let handed = match out {
        Some(p) => write(cfg, label, &g.private, p),
        None => print_once(&g.private, whose),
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
fn print_once(key: &handover::PrivateKey, whose: keys::Whose) -> Result<()> {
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
    let to = whose.machine();
    eprintln!("The private key above is shown once and not kept on the server. Copy it to {to} now.");
    if !out::confirm(&format!("Is it saved on {to}?"))? {
        bail!("not saved");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::RequestAction;

    #[test]
    fn a_key_is_checked_before_anything_is_sent() {
        let k = keys::Key {
            label: "dit-cart-a".into(),
            kind: "ssh-ed25519".into(),
            blob: keys::parse_public(keys::fixtures::ED_A).unwrap().1,
            reads: None,
        };
        let list = vec![k.clone()];
        assert!(list_lines(&list)[1].starts_with("dit-cart-a") && list_lines(&list)[1].contains("SHA256:"));
        assert!(list_lines(&[])[1].starts_with("no keys yet"));
        assert!(add_request(&list, "dit-cart-a", keys::fixtures::ED_A, None).unwrap_err().msg().contains("already"));
        assert!(add_request(&list, "Cart B", keys::fixtures::ED_A, None).unwrap_err().msg().contains("lower-case"));
        assert!(add_request(&list, "cart-b", keys::fixtures::ED_A, None)
            .unwrap_err()
            .msg()
            .contains("dit-cart-a's already"));
        assert!(add_request(&list, "cart-b", "not a key", None).is_err());
        let asked = |f: Option<&str>, k: Option<&str>, p: Option<&str>| {
            let own = |w: Option<&str>| w.map(String::from);
            Asked { folders: own(f), kbps: own(k), pulls: own(p) }
        };
        let mags = asked(Some("mags"), None, None).reads().unwrap();
        let list = [k.clone(), keys::Key { label: "cuda".into(), reads: mags, ..k }];
        assert_eq!(list_lines(&list)[3], "  a program's key, reads: mags");
        let set = |label: &str, f: Option<&str>, k: Option<&str>| set_request(&list, label, asked(f, k, None));
        let r = set("cuda", None, Some("900")).unwrap();
        assert_eq!(r.keys().unwrap().reads.as_ref().unwrap().to_string(), "mags, at most 900 KiB/s", "folders stay");
        assert!(set("cuda", None, None).unwrap_err().msg().contains("say what changes"));
        assert!(set("dit-cart-a", Some("mags"), None).unwrap_err().msg().contains("is a client key"));
        assert!(asked(Some("mags"), None, Some("yes")).reads().unwrap().unwrap().pulls);
        assert!(asked(Some("mags"), None, Some("maybe")).reads().is_err());
        assert!(asked(None, Some("9"), None).reads().unwrap_err().msg().contains("go with --folders"));
        let r = revoke_request("dit-cart-a").unwrap();
        assert_eq!((r.action, r.keys().unwrap().label.as_str()), (RequestAction::KeyRevoke, "dit-cart-a"));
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
