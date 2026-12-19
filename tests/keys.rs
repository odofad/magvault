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
