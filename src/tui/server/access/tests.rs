//! The Access screen as an administrator uses it, at both sizes.

use super::*;
use crate::access::person;
use crate::keys::{self, fixtures::ED_A, fixtures::ED_C};
use crate::projects::RequestAction;
use crate::tui::server::clientkeys::KeyAct;
use crate::tui::server::readers::ReadAct;
use crate::tui::server::tests::{app, ch, key, press, screen};
use crate::zmag::helper::Op;
use letting::Stage;
use std::time::Instant;

const SIZES: [(u16, u16); 2] = [(120, 36), (150, 42)];

/// Thabo with a computer, a field cart, a key of before and a program.
pub(in crate::tui::server) fn screen_on(name: &str) -> (crate::testkit::Server, App) {
    let s = crate::testkit::server(name);
    let thabo = User { producer: true, name: "Thabo Nkosi".into(), ..person("mg_thabo_nkosi", 40_001) };
    let cart = User { kind: Kind::Shared, name: "Field cart".into(), ..person("mg_field_cart", 40_002) };
    let gone = User { gone: true, ..person("mg_john", 40_003) };
    for u in [&thabo, &cart, &gone] {
        access::keep(&s.cfg, u).unwrap();
    }
    keys::add_of(&s.cfg.dir, "mg_thabo_nkosi", "thabo-laptop", ED_A).unwrap();
    keys::add(&s.cfg.dir, "dit-cart-a", ED_C).unwrap();
    let mut a = app();
    a.producer = false;
    a.open_access();
    load(&s.cfg, &mut a);
    a.clientkeys.home = s.root.clone();
    a.clientkeys.readers = Default::default();
    (s, a)
}

fn typed(a: &mut App, text: &str) {
    press(a, &text.chars().map(ch).collect::<Vec<_>>());
}

fn has(a: &App, want: &[&str]) {
    for (w, h) in SIZES {
        let t = screen(a, w, h);
        for x in want {
            assert!(t.contains(x), "{w}x{h}: {x}\n{t}");
        }
    }
}

#[test]
fn the_administrator_opens_it_and_sees_who_has_access() {
    let (s, mut a) = screen_on("access-list");
    has(
        &a,
        &[
            "▶ Thabo Nkosi",
            "producer       1 computer",
            "Shared computers",
            "Field cart",
            "Joined the old way",
            "dit-cart-a",
            "manage projects (producer)",
            "Computers    thabo-laptop",
            "28 Dec 2026",
            "2 with access",
            "n let in   c computer   e change",
        ],
    );
    assert!(!screen(&a, 120, 36).contains("John"), "who has gone is not on the list");
    press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]);
    has(&a, &["▶ dit-cart-a", "joined the old way", "x revoke this key"]);
    assert!(press(&mut a, &[ch('e')]).is_empty(), "nothing to change on it");
    press(&mut a, &[ch('x')]);
    has(&a, &["Revoke this key?"]);
    let acts = press(&mut a, &[key(KeyCode::Enter)]);
    let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
    assert_eq!((r[0].action, r[0].keys().unwrap().label.as_str()), (RequestAction::KeyRevoke, "dit-cart-a"));
    assert!(matches!(press(&mut a, &[key(KeyCode::Esc)]).as_slice(), [Action::Refresh]));
    let mut p = app();
    p.producer = true;
    assert!(press(&mut p, &[ch('k')]).is_empty());
    assert!(matches!(&p.popup, Some(super::super::Popup::Notice(t, _)) if t == "Access"));
    let _ = std::fs::remove_dir_all(&s.root);
}

/// What the loop is asked to do, once the password (if one is needed) is typed.
fn wanted(a: &mut App, k: KeyEvent) -> Wanted {
    let mut acts = press(a, &[k]);
    if matches!(a.access.flow, Flow::Password(..)) {
        assert!(!screen(a, 120, 36).contains("test-only"));
        typed(a, "test-only");
        assert!(!screen(a, 120, 36).contains("test-only"), "dots");
        acts = press(a, &[key(KeyCode::Enter)]);
    }
    match acts.as_slice() {
        [Action::Access(AccessAct::Do(w, _))] => w.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn somebody_new_is_typed_ticked_and_gets_a_code() {
    let (s, mut a) = screen_on("access-new");
    press(&mut a, &[ch('n')]);
    has(
        &a,
        &[
            "Who comes?",
            "▶ A person",
            "A computer that several people use",
            "A program on another machine",
            "A program on this server",
        ],
    );
    press(&mut a, &[key(KeyCode::Enter), key(KeyCode::Enter)]);
    has(&a, &["a name is one line"]);
    typed(&mut a, "thabo nkosi");
    press(&mut a, &[key(KeyCode::Enter)]);
    has(&a, &["Thabo Nkosi has access already"]);
    for _ in 0.."thabo nkosi".len() {
        press(&mut a, &[key(KeyCode::Backspace)]);
    }
    typed(&mut a, "Sipho Ncube");
    press(&mut a, &[key(KeyCode::Tab), ch(' ')]);
    has(&a, &["Sipho Ncube", "▶ [x] manage projects (producer)", "[ ] run this server (admin)", "Enter make the code"]);
    let Wanted::Code(u) = wanted(&mut a, key(KeyCode::Enter)) else { panic!() };
    assert_eq!((u.account.as_str(), u.producer, u.admin), ("mg_sipho_ncube", true, false));
    press(&mut a, &[ch('n'), key(KeyCode::Down), key(KeyCode::Enter)]);
    has(&a, &["What is it called?", "It dumps cards and logs, and no more."]);
    typed(&mut a, "Second cart");
    let Wanted::Code(u) = wanted(&mut a, key(KeyCode::Enter)) else { panic!() };
    assert_eq!((u.kind, u.producer), (Kind::Shared, false));
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_new_administrator_types_a_password_of_their_own_twice() {
    let (s, mut a) = screen_on("access-own");
    assert!(press(&mut a, &[ch('p')]).is_empty() && matches!(a.access.flow, Flow::List), "a producer needs none");
    let thabo = User { admin: true, ..a.access.users.iter().find(|u| u.account == "mg_thabo_nkosi").unwrap().clone() };
    assert!(changed(&a.access.users, &thabo).ends_with("a password for it: p"));
    access::keep(&s.cfg, &thabo).unwrap();
    load(&s.cfg, &mut a);
    assert!(!changed(&a.access.users, &thabo).contains(": p"), "they were one already");
    has(&a, &["their password, to run this server"]);
    press(&mut a, &[ch('p')]);
    has(&a, &["Thabo Nkosi types a password here", "New password"]);
    typed(&mut a, "short");
    press(&mut a, &[key(KeyCode::Enter)]);
    has(&a, &["at least 8 letters"]);
    for second in ["not the same", "river-anvil"] {
        typed(&mut a, "river-anvil");
        press(&mut a, &[key(KeyCode::Enter)]);
        has(&a, &["The same again"]);
        typed(&mut a, second);
        assert!(!screen(&a, 120, 36).contains("river-anvil"));
        if second != "river-anvil" {
            press(&mut a, &[key(KeyCode::Enter)]);
            has(&a, &["were not the same"]);
        }
    }
    let Wanted::Password(u, new) = wanted(&mut a, key(KeyCode::Enter)) else { panic!() };
    assert_eq!((u.account.as_str(), new.0.as_str()), ("mg_thabo_nkosi", "river-anvil"));
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_code_its_words_and_the_end_are_read_at_both_sizes() {
    let (s, mut a) = screen_on("access-code");
    let who = person("mg_sipho", 40_009);
    let until = Instant::now() + std::time::Duration::from_secs(14 * 60 + 30);
    let show = |a: &mut App, stage| a.access.flow = Flow::Letting(Letting::at(who.clone(), stage));
    show(&mut a, Stage::Waiting { code: "KUDU RIVER 4821 MOPANE".into(), until });
    has(&a, &["Server", "Code      KUDU RIVER 4821 MOPANE", "15 more minutes", "Waiting for the computer of John"]);
    assert!(matches!(press(&mut a, &[key(KeyCode::Esc)]).as_slice(), [Action::Access(AccessAct::Load)]));
    assert!(matches!(a.access.flow, Flow::List) && a.access.note.as_ref().is_some_and(|n| !n.ok()));
    let guest = crate::join::door::Guest::for_tests("sipho-laptop", "river · anvil · sunbird");
    show(&mut a, Stage::Came { guest, at: Instant::now(), before: Some("sipho-laptop".into()) });
    has(
        &a,
        &[
            "sipho-laptop has come",
            "river · anvil · sunbird",
            "show the same three words?",
            "joined the old way before, as sipho-laptop",
            "Esc refuses it",
        ],
    );
    show(&mut a, Stage::In { label: "sipho-laptop".into() });
    has(&a, &["sipho-laptop is let in, for John"]);
    press(&mut a, &[key(KeyCode::Enter)]);
    assert!(a.access.note.as_ref().is_some_and(Note::ok));
    show(&mut a, Stage::Over("no computer came in 15 minutes; the code works no more".into()));
    has(&a, &["Nobody was let in: no computer came"]);
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_change_and_an_end_ask_first_and_are_never_ones_own() {
    let (s, mut a) = screen_on("access-change");
    press(&mut a, &[ch('e')]);
    has(&a, &["▶ [x] manage projects (producer)", "Enter change"]);
    press(&mut a, &[ch(' '), key(KeyCode::Down), ch(' ')]);
    let Wanted::Change(u) = wanted(&mut a, key(KeyCode::Enter)) else { panic!() };
    assert_eq!((u.producer, u.admin), (false, true));
    press(&mut a, &[ch('x')]);
    has(&a, &["Take their access away?", "thabo-laptop", "logging and notes stay", "Enter take it away"]);
    press(&mut a, &[key(KeyCode::Esc)]);
    assert!(matches!(a.access.flow, Flow::List));
    press(&mut a, &[ch('x')]);
    assert!(matches!(wanted(&mut a, key(KeyCode::Enter)), Wanted::End(u) if u.account == "mg_thabo_nkosi"));
    a.user = "mg_thabo_nkosi".into();
    press(&mut a, &[ch('x'), key(KeyCode::Enter)]);
    has(&a, &["another administrator has to take"]);
    press(&mut a, &[ch('e'), key(KeyCode::Enter)]);
    has(&a, &["another administrator has to take that from you"]);
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_program_is_added_from_here_and_comes_back_to_the_list() {
    let (s, mut a) = screen_on("access-program");
    press(&mut a, &[ch('n'), key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Enter)]);
    typed(&mut a, "cuda");
    has(&a, &["▶ Thabo Nkosi", "New reader key", "cuda▏"]);
    let acts = press(&mut a, &[key(KeyCode::Enter)]);
    let [Action::Keys(act)] = acts.as_slice() else { panic!("{acts:?}") };
    assert!(matches!(act, KeyAct::Generate(l, _) if l == "cuda"));
    let reqs = clientkeys::perform(&s.cfg, &mut a, act.clone()).unwrap();
    has(&a, &["shown once"]);
    let acts = press(&mut a, &[key(KeyCode::Esc)]);
    assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::KeyRevoke));
    has(&a, &["▶ Thabo Nkosi", "discarded"]);
    let b = reqs[0].keys().unwrap();
    keys::reader::add(&s.cfg.dir, "cuda", &b.public_key, b.reads.as_ref().unwrap()).unwrap();
    load(&s.cfg, &mut a);
    a.clientkeys.readers = Default::default();
    press(&mut a, &[key(KeyCode::End)]);
    has(&a, &["Programs that read", "▶ cuda", "catalogue", "e change what it may read"]);
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_program_on_this_server_is_on_the_list_and_what_is_wrong_is_set_right_with_s() {
    let (s, mut a) = screen_on("access-here");
    assert!(press(&mut a, &[ch('s')]).is_empty(), "nothing is wrong");
    let reader = Reader { account: "speciesnet".into(), people: false, pulls: true };
    a.clientkeys.readers = crate::readers::Access { readers: vec![reader], open: vec!["db"], ..Default::default() };
    has(&a, &["readers may still enter db; s sets it right"]);
    press(&mut a, &[key(KeyCode::End)]);
    has(
        &a,
        &[
            "Programs that read",
            "▶ speciesnet",
            "on this server",
            "It may ask for cold mags.",
            "e change what it may do",
        ],
    );
    let acts = press(&mut a, &[ch('s')]);
    assert!(matches!(acts.as_slice(), [Action::Readers(ReadAct::Check(Op::ReadersSetup(_)))]), "{acts:?}");
    a.popup = None;
    press(&mut a, &[ch('x')]);
    has(&a, &["Take read access from speciesnet?"]);
    a.popup = None;
    press(&mut a, &[ch('e')]);
    has(&a, &["no more asking for cold mags"]);
    let acts = press(&mut a, &[key(KeyCode::Esc)]);
    assert!(matches!(acts.as_slice(), [Action::Access(AccessAct::Load)]), "{acts:?}");
    press(&mut a, &[ch('n'), key(KeyCode::End), key(KeyCode::Enter)]);
    has(&a, &["Its account  ▏"]);
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn one_lost_computer_is_taken_away_and_the_others_stay() {
    let (s, mut a) = screen_on("access-one-computer");
    // Their only one: the same as taking their access away, asked once.
    press(&mut a, &[key(KeyCode::Tab), ch('x')]);
    has(&a, &["Take thabo-laptop of Thabo Nkosi away?", "their only computer"]);
    assert!(matches!(wanted(&mut a, key(KeyCode::Enter)), Wanted::End(u) if u.account == "mg_thabo_nkosi"));
    keys::add_of(&s.cfg.dir, "mg_thabo_nkosi", "thabo-desk", keys::fixtures::ED_B).unwrap();
    load(&s.cfg, &mut a);
    a.access.flow = Flow::List;
    has(&a, &["Tab one computer"]);
    press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Down)]);
    has(&a, &["▶ thabo-desk", "x take thabo-desk away"]);
    press(&mut a, &[ch('x')]);
    has(&a, &["Take thabo-desk of Thabo Nkosi away?", "They keep thabo-laptop."]);
    let one = wanted(&mut a, key(KeyCode::Enter));
    assert!(matches!(one, Wanted::Computer(_, l) if l == "thabo-desk"));
    a.access.flow = Flow::List;
    press(&mut a, &[key(KeyCode::Esc)]);
    assert!(a.access.computer.is_none() && a.screen == Screen::Access, "back in the list first");
    press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Tab)]);
    assert!(a.access.computer.is_none(), "a key of before has no computers");
    let _ = std::fs::remove_dir_all(&s.root);
}
