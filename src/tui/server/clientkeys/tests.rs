//! Handing over the key of a program: written to a file or a stick, and never kept.

use super::*;
use crate::keys::handover::Drive;
use crate::projects::RequestAction;
use crate::tui::server::access::tests::screen_on;
use crate::tui::server::tests::{ch, key, press, screen};
use std::os::unix::fs::PermissionsExt;

fn has(t: &str, want: &[&str]) {
    for w in want {
        assert!(t.contains(w), "{w}\n{t}");
    }
}

/// The one loop action a key gives.
fn one_act(a: &mut App, k: KeyEvent) -> KeyAct {
    match press(a, &[k]).as_slice() {
        [Action::Keys(act)] => act.clone(),
        other => panic!("{other:?}"),
    }
}

/// `n`, `m`, a label, Enter: the loop generates the pair; serve's add is played here.
fn generated(s: &crate::testkit::Server, a: &mut App, label: &str) -> Request {
    press(a, &[ch('n'), key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Enter)]);
    press(a, &label.chars().map(ch).collect::<Vec<_>>());
    let act = one_act(a, key(KeyCode::Enter));
    let reqs = perform(&s.cfg, a, act).unwrap();
    let b = reqs[0].keys().unwrap();
    assert_eq!((reqs[0].action, b.label.as_str()), (RequestAction::ReaderKeyAdd, label));
    assert!(b.public_key.starts_with("ssh-ed25519 ") && !b.public_key.contains("PRIVATE"));
    keys::reader::add(&s.cfg.dir, label, &b.public_key, b.reads.as_ref().unwrap()).unwrap();
    load(&s.cfg, &mut a.clientkeys);
    reqs[0].clone()
}

#[test]
fn a_generated_key_is_written_to_a_file_and_then_not_kept() {
    let (s, mut a) = screen_on("tui-keys-file");
    generated(&s, &mut a, "wrangler-tablet");
    assert!(matches!(a.clientkeys.flow, Flow::Shown));
    let private = a.clientkeys.hand.as_ref().unwrap().private.text();
    assert_eq!(a.clientkeys.selected().unwrap().label, "wrangler-tablet");
    press(&mut a, &[ch('w')]);
    let Flow::ToFile(p) = &a.clientkeys.flow else { panic!() };
    assert_eq!(p.text(), s.root.join("wrangler-tablet.key").display().to_string());
    let acts = press(&mut a, &[key(KeyCode::Enter)]);
    let [Action::Keys(act)] = acts.as_slice() else { panic!("{acts:?}") };
    assert!(perform(&s.cfg, &mut a, act.clone()).is_none());
    let file = s.root.join("wrangler-tablet.key");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), private);
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(a.clientkeys.hand.is_none(), "not kept after it is written");
    assert!(matches!(&a.clientkeys.flow, Flow::Done(p, Privacy::Kept) if p.ends_with("wrangler-tablet.key")));
    let text = std::fs::read_to_string(keys::path(&s.cfg.dir)).unwrap();
    assert!(!text.contains("PRIVATE"), "the server keeps the public key only");
    assert!(matches!(press(&mut a, &[key(KeyCode::Enter)]).as_slice(), [Action::Keys(KeyAct::Load)]));
    assert!(matches!(a.clientkeys.flow, Flow::List));
    // A second write never goes over the first file.
    generated(&s, &mut a, "edit-suite-02");
    std::fs::write(s.root.join("edit-suite-02.key"), "there").unwrap();
    press(&mut a, &[ch('w')]);
    let act = one_act(&mut a, key(KeyCode::Enter));
    perform(&s.cfg, &mut a, act);
    assert!(a.clientkeys.note.as_ref().unwrap().text.contains("exists already"));
    assert!(a.clientkeys.hand.is_some() && matches!(a.clientkeys.flow, Flow::ToFile(_)), "still there to try again");
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_generated_key_is_written_to_a_usb_drive() {
    let (s, mut a) = screen_on("tui-keys-usb");
    generated(&s, &mut a, "wrangler-tablet");
    assert!(matches!(press(&mut a, &[ch('u')]).as_slice(), [Action::Keys(KeyAct::Drives)]));
    perform(&s.cfg, &mut a, KeyAct::Drives);
    let stick = s.root.join("media/KEYSTICK");
    std::fs::create_dir_all(&stick).unwrap();
    let Flow::ToUsb { drives, name, .. } = &mut a.clientkeys.flow else { panic!() };
    assert_eq!(name.text(), "wrangler-tablet.key");
    drives.clear();
    assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
    assert!(a.clientkeys.note.as_ref().unwrap().text.contains("no mounted USB drive"));
    let Flow::ToUsb { drives, .. } = &mut a.clientkeys.flow else { panic!() };
    drives.push(Drive { label: "KEYSTICK".into(), device: "/dev/sdh1".into(), mount: stick.clone() });
    let act = one_act(&mut a, key(KeyCode::Enter));
    assert_eq!(act, KeyAct::Write(stick.join("wrangler-tablet.key")));
    perform(&s.cfg, &mut a, act);
    assert!(stick.join("wrangler-tablet.key").is_file() && a.clientkeys.hand.is_none());
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn leaving_without_writing_discards_the_private_key_and_revokes_its_public_key() {
    let (s, mut a) = screen_on("tui-keys-discard");
    generated(&s, &mut a, "wrangler-tablet");
    press(&mut a, &[ch('w'), key(KeyCode::Esc)]);
    assert!(
        matches!(a.clientkeys.flow, Flow::Shown) && a.clientkeys.hand.is_some(),
        "Esc from the file step goes back"
    );
    let acts = press(&mut a, &[key(KeyCode::Esc)]);
    let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
    assert_eq!((reqs[0].action, reqs[0].keys().unwrap().label.as_str()), (RequestAction::KeyRevoke, "wrangler-tablet"));
    assert!(a.clientkeys.hand.is_none() && matches!(a.clientkeys.flow, Flow::List));
    assert!(a.clientkeys.note.as_ref().unwrap().text.contains("discarded"));
    // serve did not add it (refused): the key at hand is discarded when the list is read.
    generated(&s, &mut a, "edit-suite-02");
    keys::revoke(&s.cfg.dir, "edit-suite-02").unwrap();
    load(&s.cfg, &mut a.clientkeys);
    assert!(a.clientkeys.hand.is_none() && a.clientkeys.note.as_ref().unwrap().text.contains("the server did not add"));
    let _ = std::fs::remove_dir_all(&s.root);
}

/// A private key laid out as OpenSSH writes one: 70-character lines.
fn real_looking_key() -> String {
    let body: String =
        (0..5).map(|i| format!("{}\n", std::iter::repeat_n(char::from(b'A' + i), 70).collect::<String>())).collect();
    format!("-----BEGIN OPENSSH PRIVATE KEY-----\n{body}-----END OPENSSH PRIVATE KEY-----\n")
}

#[test]
fn a_shown_private_key_has_its_lines_whole_at_both_sizes() {
    let (s, mut a) = screen_on("tui-keys-view-wide");
    a.clientkeys.hand = Some(Hand {
        whose: crate::keys::Whose::Client,
        label: "dit-cart-a".into(),
        fingerprint: crate::keys::fixtures::ED_A_FP.into(),
        private: crate::keys::handover::PrivateKey::for_tests(&real_looking_key()),
    });
    a.clientkeys.flow = Flow::Shown;
    for size in [(120, 36), (150, 42)] {
        let t = screen(&a, size.0, size.1);
        for c in b'A'..b'F' {
            let line: String = std::iter::repeat_n(char::from(c), 70).collect();
            assert!(
                t.contains(&format!(" {line} ")) || t.contains(&format!(" {line}║")),
                "{}x{}: a whole line\n{t}",
                size.0,
                size.1
            );
        }
        has(
            &t,
            &["dit-cart-a", "Private key (shown once, to check it)", "a key copied off the screen can lose or break"],
        );
        assert!(!t.contains("copy the private key now"), "no longer says to copy it");
    }
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_key_written_where_it_cannot_be_private_says_so() {
    let (s, mut a) = screen_on("tui-keys-view-fat");
    a.clientkeys.flow = Flow::Done("/mnt/keystick/magvault-client.key".into(), Privacy::Open);
    for size in [(120, 36), (150, 42)] {
        let t = screen(&a, size.0, size.1);
        has(&t, &["Private key written", "/mnt/keystick/magvault-client.key", "this drive cannot keep the key"]);
    }
    a.clientkeys.flow = Flow::Done("/home/magvault/magvault-client.key".into(), Privacy::Kept);
    let t = screen(&a, 120, 36);
    assert!(!t.contains("cannot keep the key"));
    // Wrapped to the pane (the hardware check saw "only the publ" cut at 120 columns).
    has(&t, &["It is not kept on the server: only the public", "key and the label stay."]);
    a.clientkeys.flow = Flow::ToFile(crate::tui::input::TextInput::new("/home/magvault/k", 100));
    has(&screen(&a, 120, 36), &["A new file only, readable by its owner", "(0600)."]);
    let _ = std::fs::remove_dir_all(&s.root);
}
