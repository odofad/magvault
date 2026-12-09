//! Drawing the Key module (docs/mockups/key-module.md): 1 Client keys on the left; on the
//! right the selected key, or the step of adding one, writing its private key or revoking.

use super::{AddMode, Field, Flow, KeyScreen};
use crate::tui::input::{text_box, Focus};
use crate::tui::widgets::{cut, dim, good, pane, sel, warn, wrap};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw(f: &mut Frame, area: Rect, k: &KeyScreen) {
    let wide = area.width >= 150;
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(if wide { 60 } else { 46 })]).areas(area);
    let list_focus = matches!(k.flow, Flow::List | Flow::Revoke);
    list_pane(f, left, k, if list_focus { Focus::On } else { Focus::Off });
    let (title, lines) = right_pane(k, right.width.saturating_sub(2) as usize);
    f.render_widget(Paragraph::new(lines).block(pane(&title, !list_focus)), right);
}

/// The keys line under the screen, for where it is.
pub fn keys_line(k: &KeyScreen) -> &'static str {
    match &k.flow {
        Flow::List => {
            " Tab pane · ↑↓ move · n new key · g generate · p paste public key · x revoke (asks) · Esc dashboard"
        }
        Flow::Choose => " g generate on server · p paste a public key · Esc back",
        Flow::Add { mode: AddMode::Generate, .. } => " Enter generate · Esc cancel (back to list)",
        Flow::Add { .. } => " Tab field · Enter add key · Esc cancel (back to list)",
        Flow::Shown => {
            " w write to file · u write to USB drive · Esc cancel (private key discarded, public key revoked)"
        }
        Flow::ToFile(_) => " Enter write · Esc back",
        Flow::ToUsb { .. } => " ↑↓ drive · Tab field · r look again · Enter write · Esc back",
        Flow::Done(_) => " Enter done",
        Flow::Revoke => " Enter revoke · Esc cancel",
    }
}

fn list_pane(f: &mut Frame, area: Rect, k: &KeyScreen, focus: Focus) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::raw(""), Line::styled(format!("   {:<20}fingerprint", "label (client)"), dim())];
    for (i, key) in k.list.iter().enumerate() {
        let fp = cut(&key.fingerprint(), w.saturating_sub(24));
        lines.push(Line::raw(format!(" {}{:<20}{fp}", sel(i == k.sel), key.label)));
    }
    lines.push(Line::raw(""));
    let n = k.list.len();
    lines.push(Line::raw(format!(" {n} key{} in {}", if n == 1 { "" } else { "s" }, crate::keys::FILE)));
    if let Some(e) = &k.error {
        lines.push(Line::styled(cut(&format!(" {e}"), w), warn()));
    }
    if let Some((ok, n)) = &k.note {
        lines.push(Line::raw(""));
        lines.extend(
            wrap(n, w.saturating_sub(2))
                .into_iter()
                .map(|t| Line::styled(format!(" {t}"), if *ok { good() } else { warn() })),
        );
    }
    let foot = [
        Line::styled(" Public keys and labels only. Server-generated private", dim()),
        Line::styled(" keys are never kept after they have been shown.", dim()),
    ];
    let room = area.height.saturating_sub(2) as usize;
    while lines.len() + foot.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(foot);
    f.render_widget(Paragraph::new(lines).block(pane("1 Client keys", focus == Focus::On)), area);
}

/// The label and fingerprint lines of the key at hand (`width` for a long fingerprint).
fn who(lines: &mut Vec<Line<'static>>, label: &str, fp: &str, width: usize) {
    lines.push(Line::raw(format!(" label (client)  {label}")));
    lines.push(Line::raw(" fingerprint"));
    let fp: Vec<char> = fp.chars().collect();
    for chunk in fp.chunks(width.saturating_sub(3).max(10)) {
        lines.push(Line::raw(format!("   {}", chunk.iter().collect::<String>())));
    }
}

fn right_pane(k: &KeyScreen, w: usize) -> (String, Vec<Line<'static>>) {
    let mut l = vec![Line::raw("")];
    let hand = k.hand.as_ref().map(|h| (h.label.clone(), h.fingerprint.clone())).unwrap_or_default();
    let title = match &k.flow {
        Flow::List => {
            selected(&mut l, k, w);
            "2 Selected key"
        }
        Flow::Choose => {
            l.extend(
                [
                    "Add a client key",
                    "",
                    "  g  Generate on the server",
                    "     (the private key is shown once)",
                    "",
                    "  p  Paste the client's public key",
                ]
                .map(|t| Line::raw(format!(" {t}"))),
            );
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
        Flow::Done(path) => {
            done(&mut l, k, path, w);
            "2 New key · done"
        }
        Flow::Revoke => {
            if let Some(key) = k.selected() {
                who(&mut l, &key.label, &key.fingerprint(), w);
            }
            l.push(Line::raw(""));
            l.push(Line::styled(" Revoke this key?", warn()));
            l.push(Line::raw(" The client cannot log in with it again."));
            l.push(Line::styled("  Enter  Revoke    Esc  Cancel", dim()));
            "2 Revoke key"
        }
    };
    (title.to_string(), l)
}

fn to_file(l: &mut Vec<Line<'static>>, hand: &(String, String), path: &crate::tui::input::TextInput, w: usize) {
    l.push(Line::raw(" Write the private key to a file"));
    who(l, &hand.0, &hand.1, w);
    l.push(Line::raw(""));
    l.extend(text_box(&path.with_cursor(w.saturating_sub(6)), "a full path", w, Focus::On));
    l.push(Line::styled("  Enter  Write    Esc  Back", dim()));
    l.push(Line::styled("  A new file only, readable by its owner (0600).", dim()));
}

/// `(drives, the selected one)`.
fn to_usb(
    l: &mut Vec<Line<'static>>,
    hand: &(String, String),
    (drives, at): (&[crate::keys::handover::Drive], usize),
    name: &crate::tui::input::TextInput,
    field: Field,
    w: usize,
) {
    l.push(Line::raw(" Write the private key to a USB drive"));
    who(l, &hand.0, &hand.1, w);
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
    l.extend(text_box(&text, "magvault-client.key", w, focus));
    l.push(Line::styled("  Enter  Write    Esc  Back", dim()));
}

fn done(l: &mut Vec<Line<'static>>, k: &KeyScreen, path: &str, w: usize) {
    l.push(Line::styled(" Private key written", good()));
    if let Some(key) = k.selected() {
        who(l, &key.label, &key.fingerprint(), w);
    }
    l.push(Line::raw(""));
    l.extend(wrap(path, w.saturating_sub(3)).into_iter().map(|t| Line::raw(format!("   {t}"))));
    l.push(Line::raw(""));
    l.push(Line::raw(" It is not kept on the server: only the public"));
    l.push(Line::raw(" key and the label stay."));
    l.push(Line::styled("  Enter  Done", dim()));
}

fn selected(l: &mut Vec<Line<'static>>, k: &KeyScreen, w: usize) {
    match k.selected() {
        Some(key) => {
            who(l, &key.label, &key.fingerprint(), w);
            l.push(Line::raw(""));
            l.push(Line::raw(" Actions"));
            l.push(Line::raw("   x  Revoke this key (asks first)"));
            l.push(Line::styled(format!("      removes it from {}", crate::keys::FILE), dim()));
        }
        None => l.push(Line::styled(" no client keys yet", dim())),
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" Add a client key"));
    l.push(Line::raw("   n  New key   g  Generate   p  Paste"));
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

fn shown(l: &mut Vec<Line<'static>>, k: &KeyScreen, hand: &(String, String), w: usize) {
    l.push(Line::raw(" Step 2 of 2  ·  copy the private key now"));
    who(l, &hand.0, &hand.1, w);
    l.push(Line::raw(""));
    if k.list.iter().any(|x| x.label == hand.0) {
        l.push(Line::styled(format!(" ✓ public key added to {}", crate::keys::FILE), good()));
    } else {
        l.push(Line::styled(" public key sent to serve …", dim()));
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" Private key (shown once)"));
    if let Some(h) = &k.hand {
        for line in h.private.text().lines() {
            l.push(Line::raw(format!("  {}", cut(line, w.saturating_sub(3)))));
        }
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" Hand it to the client: write it out now. It is not"));
    l.push(Line::raw(" stored after that."));
    let esc = "Esc instead: the private key is discarded and its public key revoked: nobody holds it.";
    l.extend(wrap(esc, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), warn())));
    l.push(Line::raw(""));
    l.push(Line::raw(" Hand over"));
    l.push(Line::raw("   w  Write to a chosen file"));
    l.push(Line::raw("   u  Write to a mounted USB drive"));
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
                "1 Client keys",
                "label (client)      fingerprint",
                "▶ dit-cart-a          SHA256:Vq/4Hc7",
                "  edit-suite-02       SHA256:a6x2kub",
                "2 keys in client-keys.txt",
                "2 Selected key",
                "label (client)  dit-cart-a",
                "x  Revoke this key (asks first)",
                "n  New key   g  Generate   p  Paste",
                "Public keys and labels only. Server-generated private",
                "Tab pane · ↑↓ move · n new key · g generate · p paste public key · x revoke (asks) · Esc dashboard",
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
                    "Step 2 of 2  ·  copy the private key now",
                    "label (client)  wrangler-tablet",
                    "public key sent to serve",
                    "Private key (shown once)",
                    "-----BEGIN OPENSSH PRIVATE KEY-----",
                    "w  Write to a chosen file",
                    "u  Write to a mounted USB drive",
                    "w write to file · u write to USB drive · Esc cancel (private key discarded, public key revoked)",
                    "Esc instead: the private key is discarded",
                ],
                size,
            );
        }
        crate::keys::add(&s.cfg.dir, "wrangler-tablet", &reqs[0].public_key).unwrap();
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
}
