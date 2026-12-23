//! Client keys through serve's spool (PLAN.md "Key module"): the admin's `key-add` and
//! `key-revoke` write the managed keys file, logged; sshd reads it through
//! `magvault authorized-keys`, the gate as each key's forced command.

#![allow(clippy::unwrap_used)]

mod common;
use common::*;
use magvault::projects::RequestAction as A;

const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn someone@host";

fn authorized(s: &Server, user: &str) -> String {
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_magvault"))
        .arg("--config")
        .arg(&s.cfg.dir)
        .args(["authorized-keys", user])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn a_key_added_through_serve_is_what_sshd_gets_until_it_is_revoked() {
    let s = server("keys-spool");
    assert_eq!(authorized(&s, "magvaultclient"), "", "no keys yet");
    let o = apply(
        &s,
        &request(A::KeyAdd, |r| (r.keys_mut().label, r.keys_mut().public_key) = ("dit-cart-a".into(), KEY.into())),
    );
    assert!(
        o.ok() && o.message == "client key dit-cart-a added (SHA256:Vq/4Hc7+qp9rq9snLzarnWW5t4Et4gLDfS3a2xxt23A)",
        "{o:?}"
    );
    let lines = authorized(&s, "magvaultclient");
    assert!(lines.starts_with("restrict,command=\""), "{lines}");
    assert!(lines.contains(&format!("--config {} gate --spool ", s.cfg.dir.display())), "{lines}");
    assert!(lines.ends_with(" --client dit-cart-a\" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIhsRwcY8+2oRZpGhP3swNvgr+R1ZhOQlX0KsHazwtEn magvault:dit-cart-a\n"), "{lines}");
    assert_eq!(authorized(&s, "root"), "", "only the client user");
    let again = apply(
        &s,
        &request(A::KeyAdd, |r| (r.keys_mut().label, r.keys_mut().public_key) = ("dit-cart-b".into(), KEY.into())),
    );
    assert!(!again.ok() && again.message.contains("dit-cart-a's already"), "{again:?}");
    let o = apply(&s, &request(A::KeyRevoke, |r| r.keys_mut().label = "dit-cart-a".into()));
    assert!(o.ok() && o.message.contains("revoked"), "{o:?}");
    assert_eq!(authorized(&s, "magvaultclient"), "", "revoked: sshd gets nothing");
    let info = log_lines(&s, "INFO", "keys");
    assert_eq!(info.len(), 2, "{info:?}");
    assert!(info[0].contains("key-add by ") && info[1].contains("key-revoke by "), "{info:?}");
    assert_eq!(log_lines(&s, "WARN", "keys").len(), 1, "the refused add");
}

/// What sshd gets for the reader keys once their account has read access: whether this
/// machine has the account is not the test's to say.
fn reader_lines(s: &Server) -> String {
    magvault::keys::authorized_lines(&s.cfg, std::path::Path::new("/usr/local/bin/magvault"), "magvaultreader").unwrap()
}

#[test]
fn a_reader_key_has_its_folders_on_its_line_and_never_the_clients_account() {
    let s = server("keys-reader-spool");
    let reads = |f: &str, n: &str| magvault::keys::reader::Reads::parse(f, n).ok();
    let o = apply(
        &s,
        &request(A::ReaderKeyAdd, |r| {
            let b = r.keys_mut();
            (b.label, b.public_key, b.reads) = ("cuda".into(), KEY.into(), reads("mags,proxies", "5000"));
        }),
    );
    let fp = "SHA256:Vq/4Hc7+qp9rq9snLzarnWW5t4Et4gLDfS3a2xxt23A";
    assert_eq!(o.message, format!("reader key cuda added ({fp}); it may read mags, proxies, at most 5000 KiB/s"));
    assert_eq!(authorized(&s, "magvaultclient"), "", "no upload with a reader key");
    let line = reader_lines(&s);
    let mags = s.cfg.paths.mags.display();
    assert!(line.starts_with("restrict,command=\"") && line.contains(" gate --reader cuda --mailbox "), "{line}");
    assert!(line.contains(&format!(" --read mags={mags},proxies=")) && line.contains(" --kbps 5000\" ssh-"), "{line}");
    let o = apply(
        &s,
        &request(A::ReaderKeySet, |r| {
            (r.keys_mut().label, r.keys_mut().reads) = ("cuda".into(), reads("exports", ""));
        }),
    );
    assert_eq!(o.message, "reader key cuda may read exports");
    let line = reader_lines(&s);
    assert!(line.contains(" --read exports=") && !line.contains("--kbps") && !line.contains("mags="), "{line}");
    let o = apply(&s, &request(A::KeyRevoke, |r| r.keys_mut().label = "cuda".into()));
    assert_eq!(o.message, format!("reader key cuda revoked ({fp}); it can no longer log in"));
    assert_eq!(reader_lines(&s), "");
    assert_eq!(log_lines(&s, "INFO", "keys").len(), 3);
}
