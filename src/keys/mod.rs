//! The SSH keys Magvault manages (PLAN.md "Key module", "Security"): the client keys, here,
//! and the reader keys of programs on other machines ([`reader`]). A label or a key is in one
//! of the two files only. The client keys: the public key and label of every client, in a Magvault-managed file that sshd reads through `AuthorizedKeysCommand`
//! (`magvault authorized-keys`). Nothing here edits `authorized_keys`. Only public keys and
//! labels are kept; a key the server generates is handed over (`handover`) and never stored.
//!
//! The file, `<config>/client-keys.txt`: a version line, then `<label> <type> <base64>`
//! per key. serve writes it (`key-add`, `key-revoke` requests from the admin's Key module).

use crate::error::{Error, Result};
use crate::textfile::{atomic_write_mode, version_line, versioned};
use std::path::{Path, PathBuf};

pub mod handover;
pub mod reader;
pub mod reader_gate;

pub const FILE: &str = "client-keys.txt";
pub const FORMAT: &str = "magvault-client-keys/1";
/// The account every client key logs in as (PLAN.md "User model").
pub const CLIENT_USER: &str = "magvaultclient";

/// Public key types a client may use.
const TYPES: &[&str] = &[
    "ssh-ed25519",
    "sk-ssh-ed25519@openssh.com",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
    "sk-ecdsa-sha2-nistp256@openssh.com",
    "ssh-rsa",
];

/// A key: its label (the gate's `--client` or `--reader`) and public key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub label: String,
    pub kind: String,
    /// The key blob, base64 as in an OpenSSH public key line.
    pub blob: String,
    /// What a reader key may read; `None` for a client key.
    pub reads: Option<reader::Reads>,
}

impl Key {
    /// `SHA256:…`, as `ssh-keygen -l` shows it.
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.blob)
    }

    /// `<type> <base64>`.
    pub fn public(&self) -> String {
        format!("{} {}", self.kind, self.blob)
    }
}

/// The managed file in the server's config folder.
pub fn path(config: &Path) -> PathBuf {
    config.join(FILE)
}

/// A pasted public key line, `<type> <base64> [comment]`: the type is one clients may use,
/// and the blob decodes and names the same type. Options (`restrict,…`) are refused: the
/// gate's own are added when sshd asks.
pub fn parse_public(text: &str) -> Result<(String, String)> {
    let mut f = text.split_whitespace();
    let (Some(kind), Some(b64)) = (f.next(), f.next()) else {
        crate::bail!("not a public key: expected `<type> <base64> [comment]`");
    };
    if !TYPES.contains(&kind) {
        crate::bail!(
            "{:?} is not a public key type Magvault accepts (ssh-ed25519 is the usual one)",
            crate::util::esc(kind)
        );
    }
    let blob = b64_decode(b64).ok_or_else(|| Error::new("the key is not valid base64".to_string()))?;
    let named = blob.get(4..).zip(blob.get(..4)).and_then(|(rest, len)| {
        let n = u32::from_be_bytes([len[0], len[1], len[2], len[3]]) as usize;
        rest.get(..n)
    });
    if named != Some(kind.as_bytes()) {
        crate::bail!("the key data is not a {kind} key");
    }
    Ok((kind.into(), b64.into()))
}

/// `SHA256:<base64 without padding>` of the decoded blob.
pub fn fingerprint(b64: &str) -> String {
    let mut h = crate::hash::Sha256::new();
    h.update(&b64_decode(b64).unwrap_or_default());
    format!("SHA256:{}", b64_encode(&h.finalize()).trim_end_matches('='))
}

/// Whose key it is: the words for it, and the name its private key gets in a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Whose {
    #[default]
    Client,
    /// A program on another machine (a reader key).
    Program,
}

impl Whose {
    pub fn of(reads: Option<&reader::Reads>) -> Whose {
        if reads.is_some() {
            Whose::Program
        } else {
            Whose::Client
        }
    }

    /// `label (client)`.
    pub fn word(self) -> &'static str {
        match self {
            Whose::Client => "client",
            Whose::Program => "program",
        }
    }

    /// Where the private key goes.
    pub fn machine(self) -> &'static str {
        match self {
            Whose::Client => "the client",
            Whose::Program => "the program's machine",
        }
    }

    pub fn key_file(self, label: &str) -> String {
        match self {
            Whose::Client => handover::KEY_FILE.into(),
            Whose::Program => format!("{label}.key"),
        }
    }
}

/// A keys file's text; `None` when it does not exist yet.
fn text_of(p: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(p) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => crate::bail!("cannot read {}: {e}", p.display()),
    }
}

/// Every key: the client keys, then the reader keys.
///
/// # Errors
/// As [`read`].
pub fn all(config: &Path) -> Result<Vec<Key>> {
    let mut keys = read(config)?;
    keys.extend(reader::read(config)?);
    Ok(keys)
}

/// The client keys in the managed file (none when it does not exist yet).
///
/// # Errors
/// The file cannot be read, or has another version.
pub fn read(config: &Path) -> Result<Vec<Key>> {
    let p = path(config);
    let Some(text) = text_of(&p)? else { return Ok(Vec::new()) };
    let body = versioned(&text, FORMAT).map_err(|e| Error::new(format!("{}: {e}", p.display())))?;
    Ok(body
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (label, kind, blob) = (f.next()?, f.next()?, f.next()?);
            crate::gate::valid_client(label).then(|| Key {
                label: label.into(),
                kind: kind.into(),
                blob: blob.into(),
                reads: None,
            })
        })
        .collect())
}

fn write(config: &Path, keys: &[Key]) -> Result<()> {
    let text: String = std::iter::once(version_line(FORMAT))
        .chain(keys.iter().map(|k| format!("{} {} {}\n", k.label, k.kind, k.blob)))
        .collect();
    let p = path(config);
    // Read by sshd's AuthorizedKeysCommand user (the admin's group).
    atomic_write_mode(&p, text.as_bytes(), crate::layout::SHARED_FILE)
}

/// A label for a new key: a gate label no key has yet (the Key module and `magvault keys`
/// check it before anything is made; serve checks it again).
///
/// # Errors
/// Not a client label, or taken.
pub fn check_new_label(keys: &[Key], label: &str) -> Result<()> {
    if !crate::gate::valid_client(label) {
        crate::bail!("a label is lower-case letters, digits and -, at most 32");
    }
    if crate::layout::ROLES.contains(&label) {
        crate::bail!("{label} is a role on the server, not a client; pick another label");
    }
    if keys.iter().any(|k| k.label == label) {
        crate::bail!("there is a key labelled {label} already");
    }
    Ok(())
}

/// A key that can be added: the label is a gate label, and neither it nor the key is another
/// key's, client or reader.
fn new_key(config: &Path, label: &str, public: &str) -> Result<Key> {
    if !crate::gate::valid_client(label) {
        crate::bail!("{label:?} is not a client label (lower-case letters, digits and -, at most 32)");
    }
    let (kind, blob) = parse_public(public)?;
    let keys = all(config)?;
    check_new_label(&keys, label)?;
    if let Some(k) = keys.iter().find(|k| k.blob == blob) {
        crate::bail!("this key is {}'s already", k.label);
    }
    Ok(Key { label: label.into(), kind, blob, reads: None })
}

/// serve: add a client key ([`new_key`]'s rules). Returns the fingerprint.
///
/// # Errors
/// A bad or taken label, a bad key, a key already in use, or the file cannot be written.
pub fn add(config: &Path, label: &str, public: &str) -> Result<String> {
    let k = new_key(config, label, public)?;
    let fp = k.fingerprint();
    let mut keys = read(config)?;
    keys.push(k);
    write(config, &keys)?;
    Ok(fp)
}

/// serve: revoke (remove) a key, a client's or a reader's. Returns its fingerprint.
///
/// # Errors
/// No key with that label, or the file cannot be written.
pub fn revoke(config: &Path, label: &str) -> Result<String> {
    let take = |keys: &mut Vec<Key>| keys.iter().position(|k| k.label == label).map(|at| keys.remove(at));
    let mut clients = read(config)?;
    if let Some(k) = take(&mut clients) {
        write(config, &clients)?;
        return Ok(k.fingerprint());
    }
    let mut readers = reader::read(config)?;
    let Some(k) = take(&mut readers) else {
        crate::bail!("there is no key labelled {label:?}");
    };
    reader::write(config, &readers)?;
    Ok(k.fingerprint())
}

/// A path as it goes inside a forced command.
fn in_command(p: &Path) -> Result<String> {
    let s = p.display().to_string();
    if s.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '\\')) {
        crate::bail!("{s:?} cannot go in a forced command (whitespace or quotes)");
    }
    Ok(s)
}

/// What `magvault authorized-keys <user>` prints for sshd: for [`CLIENT_USER`], one line
/// per key, `restrict` and the gate as its forced command (with this server's config,
/// spool and results); for [`reader::READER_USER`] the reader keys' lines; for any other
/// user, nothing.
///
/// # Errors
/// A path that cannot go inside the forced command (whitespace, quotes, backslashes).
pub fn authorized_lines(cfg: &crate::config::Config, exe: &Path, user: &str) -> Result<String> {
    if user == reader::READER_USER {
        return reader::authorized_lines(cfg, exe);
    }
    if user != CLIENT_USER {
        return Ok(String::new());
    }
    let (exe, config) = (in_command(exe)?, in_command(&cfg.dir)?);
    let spool = in_command(&crate::layout::CLIENT_SPOOL.at(cfg))?;
    let results = in_command(&crate::layout::client_answers_now(cfg))?;
    // Only lines that are public keys Magvault accepts go to sshd: a hand-edited file cannot
    // put anything else into a key line.
    Ok(read(&cfg.dir)?
        .iter()
        .filter(|k| parse_public(&k.public()).is_ok())
        .map(|k| {
            format!(
                "restrict,command=\"{exe} --config {config} gate --spool {spool} --results {results} --client {}\" {} magvault:{}\n",
                k.label,
                k.public(),
                k.label
            )
        })
        .collect())
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for c in data.chunks(3) {
        let n =
            (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Standard base64, padding optional; `None` for anything else.
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = B64.iter().position(|&b| b == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    (s.len() % 4 != 1).then_some(out)
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! Two ed25519 public keys and their fingerprints, made independently of this code
    //! (Python's hashlib and base64: the blob is `string "ssh-ed25519", string <32 bytes>`;
    //! the fingerprint is base64 of its SHA-256 without padding, as `ssh-keygen -l`).
    pub const ED_A: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn someone@host";
    pub const ED_A_FP: &str = "SHA256:Vq/4Hc7+qp9rq9snLzarnWW5t4Et4gLDfS3a2xxt23A";
    pub const ED_B: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKWl4vXVRGxLhPaCj0nJgjQIwdHYWJ9oFsOXpc7KjLMm";
    pub const ED_B_FP: &str = "SHA256:a6x2kub/OqCM+kcog1WhezS3F9/db2N74aKMlXMlFhI";
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn base64_round_trips_and_refuses_junk() {
        for data in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"] {
            assert_eq!(b64_decode(&b64_encode(data)).as_deref(), Some(data));
        }
        assert_eq!(b64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(b64_encode(b"fo"), "Zm8=");
        assert_eq!(b64_decode("Zm8"), Some(b"fo".to_vec()), "without padding");
        assert_eq!(b64_decode("Zm9v!"), None);
    }

    #[test]
    fn a_public_key_is_checked_and_its_fingerprint_is_ssh_keygens() {
        let (kind, blob) = parse_public(ED_A).unwrap();
        assert_eq!(kind, "ssh-ed25519");
        assert_eq!(fingerprint(&blob), ED_A_FP);
        for (bad, why) in [
            ("", "not a public key"),
            ("ssh-ed25519", "not a public key"),
            ("ssh-dss AAAAB3NzaC1kc3MAAACBAP", "not a public key type"),
            ("ssh-ed25519 not*base64", "not valid base64"),
            ("ssh-rsa AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn", "not a ssh-rsa key"),
            ("restrict ssh-ed25519 AAAA", "not a public key type"),
        ] {
            assert!(
                parse_public(bad).unwrap_err().msg().contains(why),
                "{bad}: {}",
                parse_public(bad).unwrap_err().msg()
            );
        }
    }

    #[test]
    fn keys_are_added_once_and_revoked_and_the_file_has_only_public_keys() {
        let s = crate::testkit::server("keys-file");
        let c = &s.cfg.dir;
        assert!(read(c).unwrap().is_empty(), "no file yet");
        assert_eq!(add(c, "dit-cart-a", ED_A).unwrap(), ED_A_FP);
        assert_eq!(add(c, "edit-suite-02", ED_B).unwrap(), ED_B_FP);
        assert!(add(c, "dit-cart-a", ED_B).unwrap_err().msg().contains("labelled dit-cart-a already"));
        assert!(add(c, "other", ED_A).unwrap_err().msg().contains("dit-cart-a's already"));
        for role in ["admin", "producer"] {
            assert!(add(c, role, ED_B).unwrap_err().msg().contains("is a role on the server"), "{role}");
        }
        assert!(add(c, "Bad Label", ED_A).unwrap_err().msg().contains("not a client label"));
        let text = std::fs::read_to_string(path(c)).unwrap();
        assert!(text.starts_with("format: magvault-client-keys/1\ndit-cart-a ssh-ed25519 AAAAC3"), "{text}");
        assert!(!text.contains("someone@host"), "the pasted comment is not kept");
        assert_eq!(
            read(c).unwrap().iter().map(|k| k.label.as_str()).collect::<Vec<_>>(),
            ["dit-cart-a", "edit-suite-02"]
        );
        assert_eq!(revoke(c, "dit-cart-a").unwrap(), ED_A_FP);
        assert!(revoke(c, "dit-cart-a").unwrap_err().msg().contains("no key labelled"));
        assert_eq!(read(c).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn sshd_gets_each_key_with_restrict_and_the_gate_for_the_client_user_only() {
        let s = crate::testkit::server("keys-authorized");
        add(&s.cfg.dir, "dit-cart-a", ED_A).unwrap();
        let exe = Path::new("/usr/local/bin/magvault");
        let out = authorized_lines(&s.cfg, exe, CLIENT_USER).unwrap();
        let want = format!(
            "restrict,command=\"/usr/local/bin/magvault --config {} gate --spool {} --results {} --client dit-cart-a\" {} magvault:dit-cart-a\n",
            s.cfg.dir.display(),
            crate::layout::CLIENT_SPOOL.at(&s.cfg).display(),
            crate::layout::CLIENT_ANSWERS.at(&s.cfg).display(),
            ED_A.rsplit_once(' ').unwrap().0,
        );
        assert_eq!(out, want);
        assert_eq!(authorized_lines(&s.cfg, exe, "root").unwrap(), "", "another user: nothing");
        assert!(authorized_lines(&s.cfg, Path::new("/opt/my tools/magvault"), CLIENT_USER).is_err());
        // An event folder saved but not yet used by serve: clients stay with the old folder.
        let (old, new) = (s.cfg.paths.incoming.join(".results"), crate::layout::CLIENT_ANSWERS.at(&s.cfg));
        std::fs::create_dir_all(&old).unwrap();
        let named = |dir: &Path| {
            authorized_lines(&s.cfg, exe, CLIENT_USER).unwrap().contains(&format!("--results {} ", dir.display()))
        };
        assert!(named(&old));
        std::fs::write(new.join(crate::layout::ALIVE_FILE), "alive 1 1 idle\n").unwrap();
        assert!(named(&new), "serve has started with it");
        // A hand-edited line that is not a public key never reaches sshd.
        let p = path(&s.cfg.dir);
        let text = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, format!("{text}cart-x restrict,command=\"sh\" AAAA\n")).unwrap();
        assert_eq!(authorized_lines(&s.cfg, exe, CLIENT_USER).unwrap(), want);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
