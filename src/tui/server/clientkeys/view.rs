//! Drawing the Key module (docs/mockups/key-module.md): 1 Keys on the left; on the
//! right the selected key, or the step of adding one, writing its private key or revoking.

use super::program::{self, Row};
use super::{AddMode, Field, Flow, KeyScreen};
use crate::keys::Whose;
use crate::tui::input::{text_box, Focus};
use crate::tui::server::view::{footer, header};
use crate::tui::server::App;
use crate::tui::widgets::{cut, dim, good, pane, sel, warn, wrap};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// The list pane's width while a generated private key is shown: a strip of labels, so
/// the key's 70-character lines fit whole beside it.
const STRIP: u16 = 24;

pub fn draw(f: &mut Frame, area: Rect, k: &KeyScreen) {
    let wide = area.width >= 150;
    let split = match k.flow {
        Flow::Shown => [Constraint::Length(STRIP), Constraint::Fill(1)],
        _ => [Constraint::Fill(1), Constraint::Length(if wide { 60 } else { 46 })],
    };
    let [left, right] = Layout::horizontal(split).areas(area);
    let list_focus = matches!(k.flow, Flow::List | Flow::Revoke);
    list_pane(f, left, k, if list_focus { Focus::On } else { Focus::Off });
    let (title, lines) = right_pane(k, right.width.saturating_sub(2) as usize);
    f.render_widget(Paragraph::new(lines).block(pane(&title, !list_focus)), right);
}

/// The keys line under the screen, for where it is.
pub fn keys_line(k: &KeyScreen) -> &'static str {
    match &k.flow {
        Flow::List if k.selected().is_some_and(|x| x.reads.is_some()) => {
            " Tab pane · ↑↓ move · n new key · g generate · p paste · m program · e change · x revoke (asks) · Esc dashboard"
        }
        Flow::List => {
            " Tab pane · ↑↓ move · n new key · g generate · p paste public key · m program · x revoke (asks) · Esc dashboard"
        }
        Flow::Choose => " g generate on server · p paste a public key · m a program on another machine · Esc back",
        Flow::Add { mode: AddMode::Generate, .. } => " Enter generate · Esc cancel (back to list)",
        Flow::Add { .. } => " Tab field · Enter add key · Esc cancel (back to list)",
        Flow::Program(p) if matches!(p.row, Row::Folders | Row::Pulls) => {
            " Tab field · ↑↓ move · Space tick · F1 · Enter done · Esc cancel (back to list)"
        }
        Flow::Program(_) => " Tab field · F1 · Enter done · Esc cancel (back to list)",
        Flow::Shown => {
            " w write to file · u write to USB drive · Esc cancel (private key discarded, public key revoked)"
        }
        Flow::ToFile(_) => " Enter write · Esc back",
        Flow::ToUsb { .. } => " ↑↓ drive · Tab field · r look again · Enter write · Esc back",
        Flow::Done(..) => " Enter done",
        Flow::Revoke => " Enter revoke · Esc cancel",
    }
}

/// F1 on the Key module: (title, lines, width).
pub fn help() -> (String, Vec<Line<'static>>, u16) {
    let lines = [
        "",
        "  The keys of the clients, which upload mags, and of programs on other machines,",
        "  which only copy (reader keys), each by its label. Admin only:",
        "  nobody else can grant access, and there is no self-service enrollment.",
        "",
        "  g  generate a key pair here: the public key goes to serve, the private key is",
        "     shown once (to check; hand it over with w or u, not by copying the screen);",
        "     w writes it to a new file, u to a mounted USB drive",
        "     (magvault-client.key, or <label>.key). Esc on the shown key (leaving without writing)",
        "     discards it and revokes its public key at once: a key nobody holds grants",
        "     nothing. A private key is never kept on the server.",
        "     A FAT stick cannot keep it private: move it to its machine, delete it from the stick.",
        "  p  paste a client's own public key (ssh-ed25519 …) with its label",
        "  m  a reader key: a program on another machine copies the folders you tick with",
        "     rsync, read-only, one copy at a time · e  change them on the selected key",
        "     With \"may ask for cold mags\" it may also ask for a mag that is only on a zmag;",
        "     the Zmag manager (u) then says what to dock. The list has \"may ask\" for such a key",
        "  x  revoke the selected key (asks first) · n new key (g, p or m)",
        "",
        "  Keys live in client-keys.txt and reader-keys.txt in the config folder; sshd reads",
        "  them through `magvault authorized-keys`. authorized_keys is not edited.",
        "",
    ];
    ("Help · Key module".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 86)
}

fn list_pane(f: &mut Frame, area: Rect, k: &KeyScreen, focus: Focus) {
    let w = area.width.saturating_sub(2) as usize;
    // A strip (a private key is shown beside it): labels only.
    let strip = w < 40;
    let head = if strip { "   clients".to_string() } else { format!("   {:<20}fingerprint", "clients") };
    let mut lines = vec![Line::raw(""), Line::styled(head, dim())];
    let clients = k.list.iter().filter(|key| key.reads.is_none()).count();
    for (i, key) in k.list.iter().enumerate() {
        if i == clients {
            lines.push(Line::raw(""));
            let head = if strip { "   programs" } else { "   programs on other machines, and what they read" };
            lines.push(Line::styled(head, dim()));
        }
        let what = key.reads.as_ref().map_or_else(|| key.fingerprint(), |r| r.short());
        let row = if strip {
            format!(" {}{}", sel(i == k.sel), key.label)
        } else {
            format!(" {}{:<20}{}", sel(i == k.sel), key.label, cut(&what, w.saturating_sub(24)))
        };
        lines.push(Line::raw(cut(&row, w)));
    }
    lines.push(Line::raw(""));
    lines.push(Line::raw(if strip { strip_count(k.list.len()) } else { count(k.list.len() - clients, clients) }));
    if let (Some(p), false) = (&k.problem, strip) {
        lines.extend(wrap(p, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), warn())));
    }
    if let Some(e) = &k.error {
        lines.push(Line::styled(cut(&format!(" {e}"), w), warn()));
    }
    if let Some(n) = &k.note {
        lines.push(Line::raw(""));
        lines.extend(wrap(&n.text, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), n.style())));
    }
    let foot: Vec<Line<'static>> = if strip {
        vec![Line::styled(" Public keys only.", dim())]
    } else {
        vec![
            Line::styled(" Public keys and labels only. Server-generated private", dim()),
            Line::styled(" keys are never kept after they have been shown.", dim()),
        ]
    };
    let room = area.height.saturating_sub(2) as usize;
    while lines.len() + foot.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(foot);
    f.render_widget(Paragraph::new(lines).block(pane("1 Keys", focus == Focus::On)), area);
}

/// ` 2 keys in client-keys.txt, 1 in reader-keys.txt`.
fn count(readers: usize, clients: usize) -> String {
    let more = if readers > 0 { format!(", {readers} in {}", crate::keys::reader::FILE) } else { String::new() };
    format!("{} in {}{more}", strip_count(clients), crate::keys::FILE)
}

fn strip_count(n: usize) -> String {
    format!(" {n} key{}", if n == 1 { "" } else { "s" })
}

/// Whose key is at hand, for the lines that say so.
#[derive(Default)]
struct Whom {
    whose: Whose,
    label: String,
    fingerprint: String,
}

impl Whom {
    fn of(key: &crate::keys::Key) -> Whom {
        Whom { whose: Whose::of(key.reads.as_ref()), label: key.label.clone(), fingerprint: key.fingerprint() }
    }
}

/// The label and fingerprint lines of the key at hand (`width` for a long fingerprint).
fn who(lines: &mut Vec<Line<'static>>, key: &Whom, width: usize) {
    lines.push(Line::raw(format!(" label ({})  {}", key.whose.word(), key.label)));
    print_of(lines, &key.fingerprint, width);
}

fn print_of(lines: &mut Vec<Line<'static>>, fp: &str, width: usize) {
    lines.push(Line::raw(" fingerprint"));
    let fp: Vec<char> = fp.chars().collect();
    for chunk in fp.chunks(width.saturating_sub(3).max(10)) {
        lines.push(Line::raw(format!("   {}", chunk.iter().collect::<String>())));
    }
}

/// `n`: whose key, and where it is made.
const CHOICES: [&str; 11] = [
    "Add a client key",
    "",
    "  g  Generate on the server",
    "     (the private key is shown once)",
    "",
    "  p  Paste the client's public key",
    "",
    "Add a key for a program on another machine",
    "",
    "  m  A reader key: it copies what you tick,",
    "     and changes nothing",
];

fn right_pane(k: &KeyScreen, w: usize) -> (String, Vec<Line<'static>>) {
    let mut l = vec![Line::raw("")];
    let whom = |h: &super::Hand| Whom { whose: h.whose, label: h.label.clone(), fingerprint: h.fingerprint.clone() };
    let hand = k.hand.as_ref().map(whom).unwrap_or_default();
    let title = match &k.flow {
        Flow::List => {
            selected(&mut l, k, w);
            "2 Selected key"
        }
        Flow::Choose => {
            l.extend(CHOICES.map(|t| Line::raw(format!(" {t}"))));
            "2 New key"
        }
        Flow::Add { mode, label, key, field } => {
            add(&mut l, *mode, label, key, *field, w);
            if *mode == AddMode::Generate {
                "2 New key · generate on server"
            } else {
                "2 New key · paste public key"
            }
        }
        Flow::Program(p) => {
            // No blank line first: the form is as tall as the pane at 120×36.
            l = p.lines(w);
            p.title()
        }
        Flow::Shown => {
            shown(&mut l, k, &hand, w);
            "2 New key · generate on server"
        }
        Flow::ToFile(path) => {
            to_file(&mut l, &hand, path, w);
            "2 New key · write to file"
        }
        Flow::ToUsb { drives, sel: at, name, field } => {
            to_usb(&mut l, &hand, (drives, *at), name, *field, w);
            "2 New key · write to USB"
        }
        Flow::Done(path, privacy) => {
            done(&mut l, k, path, *privacy, w);
            "2 New key · done"
        }
        Flow::Revoke => {
            revoke(&mut l, k, w);
            "2 Revoke key"
        }
    };
    (title.to_string(), l)
}

fn revoke(l: &mut Vec<Line<'static>>, k: &KeyScreen, w: usize) {
    if let Some(key) = k.selected() {
        who(l, &Whom::of(key), w);
    }
    l.push(Line::raw(""));
    l.push(Line::styled(" Revoke this key?", warn()));
    l.push(Line::raw(" It cannot log in again."));
    if k.selected().is_some_and(|x| x.reads.is_some()) {
        l.push(Line::raw(" A copy that runs now goes on to its end."));
    }
    l.push(Line::styled("  Enter  Revoke    Esc  Cancel", dim()));
}

fn to_file(l: &mut Vec<Line<'static>>, hand: &Whom, path: &crate::tui::input::TextInput, w: usize) {
    l.push(Line::raw(" Write the private key to a file"));
    who(l, hand, w);
    l.push(Line::raw(""));
    l.extend(text_box(&path.with_cursor(w.saturating_sub(6)), "a full path", w, Focus::On));
    l.push(Line::styled("  Enter  Write    Esc  Back", dim()));
    let new = "A new file only, readable by its owner (0600).";
    l.extend(wrap(new, w.saturating_sub(3)).into_iter().map(|t| Line::styled(format!("  {t}"), dim())));
}

/// `(drives, the selected one)`.
fn to_usb(
    l: &mut Vec<Line<'static>>,
    hand: &Whom,
    (drives, at): (&[crate::keys::handover::Drive], usize),
    name: &crate::tui::input::TextInput,
    field: Field,
    w: usize,
) {
    l.push(Line::raw(" Write the private key to a USB drive"));
    who(l, hand, w);
    l.push(Line::raw(""));
    for (i, d) in drives.iter().enumerate() {
        let line = format!(" {}{:<14}{}  {}", sel(i == at), cut(&d.label, 13), d.device, d.mount.display());
        l.push(Line::raw(cut(&line, w)));
    }
    if drives.is_empty() {
        l.push(Line::styled("   no mounted USB drive: plug one in, then r", warn()));
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" file name"));
    let focus = if field == Field::Second { Focus::On } else { Focus::Off };
    let text = if field == Field::Second { name.with_cursor(w.saturating_sub(6)) } else { name.text().to_string() };
    l.extend(text_box(&text, &hand.whose.key_file(&hand.label), w, focus));
    l.push(Line::styled("  Enter  Write    Esc  Back", dim()));
}

fn done(l: &mut Vec<Line<'static>>, k: &KeyScreen, path: &str, privacy: super::Privacy, w: usize) {
    l.push(Line::styled(" Private key written", good()));
    if let Some(key) = k.selected() {
        who(l, &Whom::of(key), w);
    }
    l.push(Line::raw(""));
    l.extend(wrap(path, w.saturating_sub(3)).into_iter().map(|t| Line::raw(format!("   {t}"))));
    l.push(Line::raw(""));
    if privacy == super::Privacy::Open {
        let warn_text = crate::keys::handover::NOT_PRIVATE;
        l.extend(wrap(warn_text, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), warn())));
        l.push(Line::raw(""));
    }
    let kept = "It is not kept on the server: only the public key and the label stay.";
    l.extend(wrap(kept, w.saturating_sub(2)).into_iter().map(|t| Line::raw(format!(" {t}"))));
    l.push(Line::styled("  Enter  Done", dim()));
}

fn selected(l: &mut Vec<Line<'static>>, k: &KeyScreen, w: usize) {
    match k.selected() {
        Some(key) => {
            who(l, &Whom::of(key), w);
            l.push(Line::raw(""));
            if let Some(r) = &key.reads {
                l.extend(program::selected(r, w));
                l.push(Line::raw(""));
            }
            l.push(Line::raw(" Actions"));
            if key.reads.is_some() {
                l.push(Line::raw("   e  Change what it may read"));
            }
            l.push(Line::raw("   x  Revoke this key (asks first)"));
            l.push(Line::styled(format!("      removes it from {}", KeyScreen::file_of(key)), dim()));
        }
        None => l.push(Line::styled(" no keys yet", dim())),
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" Add a key"));
    l.push(Line::raw("   n  New key   g  Generate   p  Paste"));
    l.push(Line::raw("   m  For a program on another machine"));
    l.push(Line::raw(""));
    l.push(Line::styled(" Only an admin (magvault) can grant access.", dim()));
    l.push(Line::styled(" No self-service enrollment.", dim()));
}

fn add(
    l: &mut Vec<Line<'static>>,
    mode: AddMode,
    label: &crate::tui::input::TextInput,
    key: &crate::tui::input::TextInput,
    field: Field,
    w: usize,
) {
    let step = if mode == AddMode::Generate {
        "Step 1 of 2  ·  name the client"
    } else {
        "Step 2 of 2  ·  paste the client public key"
    };
    l.push(Line::raw(cut(&format!(" {step}"), w)));
    l.push(Line::raw(""));
    l.push(Line::raw(" label (client name)"));
    let focus = |f: Field| if field == f { Focus::On } else { Focus::Off };
    // The cursor shows in the field being typed in; an empty other field shows its hint.
    let shown = |t: &crate::tui::input::TextInput, f: Field| {
        if field == f {
            t.with_cursor(w.saturating_sub(6))
        } else {
            cut(t.text(), w.saturating_sub(6))
        }
    };
    l.extend(text_box(&shown(label, Field::First), "wrangler-tablet", w, focus(Field::First)));
    if mode == AddMode::Paste {
        l.push(Line::raw(""));
        l.push(Line::raw(" public key (ssh-ed25519 AAAA…)"));
        l.extend(text_box(&shown(key, Field::Second), "ssh-ed25519 AAAA… (paste)", w, focus(Field::Second)));
        l.push(Line::styled("  Enter  Add key    Esc  Cancel", dim()));
    } else {
        l.push(Line::raw(""));
        l.push(Line::raw(" A new ed25519 key pair is made here; the"));
        l.push(Line::raw(" private key is shown once, then written out."));
        l.push(Line::styled("  Enter  Generate    Esc  Cancel", dim()));
    }
}

fn shown(l: &mut Vec<Line<'static>>, k: &KeyScreen, hand: &Whom, w: usize) {
    l.push(Line::raw(" Step 2 of 2  ·  write the private key out now"));
    who(l, hand, w);
    l.push(Line::raw(""));
    if let Some(added) = k.list.iter().find(|x| x.label == hand.label) {
        l.push(Line::styled(format!(" ✓ public key added to {}", KeyScreen::file_of(added)), good()));
    } else {
        l.push(Line::styled(" public key sent to serve …", dim()));
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" Private key (shown once, to check it)"));
    if let Some(h) = &k.hand {
        // Whole lines (70 characters): the pane is wide while the key is shown.
        for line in h.private.text().lines() {
            l.push(Line::raw(format!(" {}", cut(line, w.saturating_sub(1)))));
        }
    }
    l.push(Line::raw(""));
    let to = hand.whose.machine();
    let how = format!("Hand it to {to} with w or u: a key copied off the screen can lose or break characters. It is not stored after that.");
    l.extend(wrap(&how, w.saturating_sub(2)).into_iter().map(|t| Line::raw(format!(" {t}"))));
    let esc = "Esc instead: the private key is discarded and its public key revoked: nobody holds it.";
    l.extend(wrap(esc, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), warn())));
    l.push(Line::raw(""));
    l.push(Line::raw(" Hand over"));
    l.push(Line::raw("   w  Write to a chosen file"));
    l.push(Line::raw("   u  Write to a mounted USB drive"));
}

/// The Key module with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Key module  ·  server (admin)", app);
    draw(f, body, &app.clientkeys);
    f.render_widget(Paragraph::new(Line::styled(keys_line(&app.clientkeys), dim())), keys);
    footer(f, foot, app, "");
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::screen_on;
    use super::super::{perform, KeyAct};
    use crate::keys::handover::Drive;
    use crate::tui::server::tests::{ch, key, press, screen};
    use ratatui::crossterm::event::KeyCode;

    fn has(t: &str, want: &[&str], size: (u16, u16)) {
        for w in want {
            assert!(t.contains(w), "{}x{}: {w}\n{t}", size.0, size.1);
        }
    }

    #[test]
    fn the_list_the_shown_key_and_its_hand_over_at_both_sizes() {
        let (s, mut a) = screen_on("tui-keys-view");
        crate::keys::add(&s.cfg.dir, "edit-suite-02", crate::keys::fixtures::ED_B).unwrap();
        super::super::load(&s.cfg, &mut a.clientkeys);
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            has(&t, &[
                "Key module  ·  server (admin)",
                "1 Keys",
                "clients             fingerprint",
                "▶ dit-cart-a          SHA256:Vq/4Hc7",
                "  edit-suite-02       SHA256:a6x2kub",
                "2 keys in client-keys.txt",
                "2 Selected key",
                "label (client)  dit-cart-a",
                "x  Revoke this key (asks first)",
                "n  New key   g  Generate   p  Paste",
                "Public keys and labels only. Server-generated private",
                "Tab pane · ↑↓ move · n new key · g generate · p paste public key · m program · x revoke (asks) · Esc dashboard",
            ], size);
        }
        press(&mut a, &[ch('g')]);
        press(&mut a, &"wrangler-tablet".chars().map(ch).collect::<Vec<_>>());
        let t = screen(&a, 120, 36);
        has(&t, &["2 New key · generate on server", "Step 1 of 2  ·  name the client", "wrangler-tablet▏"], (120, 36));
        let act = match press(&mut a, &[key(KeyCode::Enter)]).as_slice() {
            [crate::tui::server::Action::Keys(act)] => act.clone(),
            other => panic!("{other:?}"),
        };
        let reqs = perform(&s.cfg, &mut a, act).unwrap();
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            has(
                &t,
                &[
                    "Step 2 of 2  ·  write the private key out now",
                    "label (client)  wrangler-tablet",
                    "public key sent to serve",
                    "Private key (shown once, to check it)",
                    "-----BEGIN OPENSSH PRIVATE KEY-----",
                    "w  Write to a chosen file",
                    "u  Write to a mounted USB drive",
                    "w write to file · u write to USB drive · Esc cancel (private key discarded, public key revoked)",
                    "Esc instead: the private key is discarded",
                ],
                size,
            );
        }
        crate::keys::add(&s.cfg.dir, "wrangler-tablet", &reqs[0].keys().unwrap().public_key).unwrap();
        super::super::load(&s.cfg, &mut a.clientkeys);
        has(&screen(&a, 150, 42), &["✓ public key added to client-keys.txt"], (150, 42));
        press(&mut a, &[ch('w')]);
        has(
            &screen(&a, 150, 42),
            &["2 New key · write to file", "magvault-client.key▏", "Enter write · Esc back"],
            (150, 42),
        );
        press(&mut a, &[key(KeyCode::Esc)]);
        perform(&s.cfg, &mut a, KeyAct::Drives);
        if let super::super::Flow::ToUsb { drives, .. } = &mut a.clientkeys.flow {
            drives.push(Drive {
                label: "KEYSTICK".into(),
                device: "/dev/sdh1".into(),
                mount: "/media/magvault/KEYSTICK".into(),
            });
        }
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            has(
                &t,
                &["2 New key · write to USB", "▶ KEYSTICK", "/dev/sdh1", "magvault-client.key", "↑↓ drive · Tab field"],
                size,
            );
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn paste_and_revoke_at_both_sizes() {
        let (s, mut a) = screen_on("tui-keys-view-paste");
        press(&mut a, &[ch('p')]);
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            has(
                &t,
                &[
                    "2 New key · paste public key",
                    "label (client name)",
                    "ssh-ed25519 AAAA… (paste)",
                    "Tab field · Enter add key · Esc cancel (back to list)",
                ],
                size,
            );
        }
        press(&mut a, &[key(KeyCode::Esc), ch('x')]);
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            has(&t, &["2 Revoke key", "Revoke this key?", "Enter revoke · Esc cancel"], size);
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    /// A private key laid out as OpenSSH writes one: 70-character lines.
    fn real_looking_key() -> String {
        let body: String = (0..5)
            .map(|i| format!("{}\n", std::iter::repeat_n(char::from(b'A' + i), 70).collect::<String>()))
            .collect();
        format!("-----BEGIN OPENSSH PRIVATE KEY-----\n{body}-----END OPENSSH PRIVATE KEY-----\n")
    }

    #[test]
    fn a_shown_private_key_has_its_lines_whole_at_both_sizes() {
        let (s, mut a) = screen_on("tui-keys-view-wide");
        a.clientkeys.hand = Some(super::super::Hand {
            whose: crate::keys::Whose::Client,
            label: "dit-cart-a".into(),
            fingerprint: crate::keys::fixtures::ED_A_FP.into(),
            private: crate::keys::handover::PrivateKey::for_tests(&real_looking_key()),
        });
        a.clientkeys.flow = super::super::Flow::Shown;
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
                &[
                    "▶ dit-cart-a",
                    "Public keys only.",
                    "Private key (shown once, to check it)",
                    "a key copied off the screen can lose or break",
                ],
                size,
            );
            assert!(!t.contains("copy the private key now"), "no longer says to copy it");
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_key_written_where_it_cannot_be_private_says_so() {
        let (s, mut a) = screen_on("tui-keys-view-fat");
        a.clientkeys.flow =
            super::super::Flow::Done("/mnt/keystick/magvault-client.key".into(), super::super::Privacy::Open);
        for size in [(120, 36), (150, 42)] {
            let t = screen(&a, size.0, size.1);
            has(
                &t,
                &["Private key written", "/mnt/keystick/magvault-client.key", "this drive cannot keep the key"],
                size,
            );
        }
        a.clientkeys.flow =
            super::super::Flow::Done("/home/magvault/magvault-client.key".into(), super::super::Privacy::Kept);
        let t = screen(&a, 120, 36);
        assert!(!t.contains("cannot keep the key"));
        // Wrapped to the pane (the hardware check saw "only the publ" cut at 120 columns).
        has(&t, &["It is not kept on the server: only the", "public key and the label stay."], (120, 36));
        a.clientkeys.flow = super::super::Flow::ToFile(crate::tui::input::TextInput::new("/home/magvault/k", 100));
        has(&screen(&a, 120, 36), &["A new file only, readable by its owner", "(0600)."], (120, 36));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
