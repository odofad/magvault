//! Drawing a program's key in the Access screen's right pane (docs/mockups/access.md): the
//! selected one, or the step of adding one, writing its private key or revoking.

use super::program::{self, Row};
use super::{Field, Flow, KeyScreen};
use crate::keys::Whose;
use crate::tui::input::{text_box, Focus};
use crate::tui::widgets::{bold, cut, dim, good, key_words, needs_look, needs_look_rows, sel, wrap};
use ratatui::text::Line;

/// The keys line under the screen, for where it is.
pub(in crate::tui::server) fn keys_line(k: &KeyScreen) -> &'static str {
    match &k.flow {
        Flow::List => "",
        Flow::Program(p) if matches!(p.row, Row::Folders | Row::Pulls) => {
            " Tab field · ↑↓ move · Space tick · F1 · Enter done · Esc cancel"
        }
        Flow::Program(_) => " Tab field · F1 · Enter done · Esc cancel",
        Flow::Shown => {
            " w write to file · u write to USB drive · Esc cancel (private key discarded, public key revoked)"
        }
        Flow::ToFile(_) => " Enter write · Esc back",
        Flow::ToUsb { .. } => " ↑↓ drive · Tab field · r look again · Enter write · Esc back",
        Flow::Done(..) => " Enter done",
        Flow::Revoke => " Enter revoke · Esc cancel",
    }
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

/// The step at hand: its title and lines.
pub(in crate::tui::server) fn right_pane(k: &KeyScreen, w: usize) -> (String, Vec<Line<'static>>) {
    let mut l = vec![Line::raw("")];
    let whom = |h: &super::Hand| Whom { whose: h.whose, label: h.label.clone(), fingerprint: h.fingerprint.clone() };
    let hand = k.hand.as_ref().map(whom).unwrap_or_default();
    let title = match &k.flow {
        Flow::List => "",
        Flow::Program(p) => {
            // No blank line first: the form is as tall as the pane at 120×36.
            l = p.lines(w);
            p.title()
        }
        Flow::Shown => {
            shown(&mut l, k, &hand, w);
            "New key"
        }
        Flow::ToFile(path) => {
            to_file(&mut l, &hand, path, w);
            "New key · write to file"
        }
        Flow::ToUsb { drives, sel: at, name, field } => {
            to_usb(&mut l, &hand, (drives, *at), name, *field, w);
            "New key · write to USB"
        }
        Flow::Done(path, privacy) => {
            done(&mut l, k, path, *privacy, w);
            "New key · done"
        }
        Flow::Revoke => {
            revoke(&mut l, k, w);
            "Revoke key"
        }
    };
    (title.to_string(), l)
}

fn revoke(l: &mut Vec<Line<'static>>, k: &KeyScreen, w: usize) {
    if let Some(key) = k.selected() {
        who(l, &Whom::of(key), w);
    }
    l.push(Line::raw(""));
    l.push(Line::styled(" Revoke this key?", bold()));
    l.push(Line::raw(" It cannot log in again."));
    if k.selected().is_some_and(|x| x.reads.is_some()) {
        l.push(Line::raw(" A copy that runs now goes on to its end."));
    }
    l.push(key_words("  Enter  Revoke    Esc  Cancel"));
}

fn to_file(l: &mut Vec<Line<'static>>, hand: &Whom, path: &crate::tui::input::TextInput, w: usize) {
    l.push(Line::raw(" Write the private key to a file"));
    who(l, hand, w);
    l.push(Line::raw(""));
    l.extend(text_box(&path.with_cursor(w.saturating_sub(6)), "a full path", w, Focus::On));
    l.push(key_words("  Enter  Write    Esc  Back"));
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
        l.push(needs_look("   no mounted USB drive: plug one in, then r"));
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" file name"));
    let focus = if field == Field::Second { Focus::On } else { Focus::Off };
    let text = if field == Field::Second { name.with_cursor(w.saturating_sub(6)) } else { name.text().to_string() };
    l.extend(text_box(&text, &hand.whose.key_file(&hand.label), w, focus));
    l.push(key_words("  Enter  Write    Esc  Back"));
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
        l.extend(needs_look_rows(format!(" {warn_text}"), w));
        l.push(Line::raw(""));
    }
    let kept = "It is not kept on the server: only the public key and the label stay.";
    l.extend(wrap(kept, w.saturating_sub(2)).into_iter().map(|t| Line::raw(format!(" {t}"))));
    l.push(key_words("  Enter  Done"));
}

/// A key of the list: a program's, or a client's of before.
pub(in crate::tui::server) fn selected(key: &crate::keys::Key, w: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    who(&mut l, &Whom::of(key), w);
    l.push(Line::raw(""));
    if let Some(r) = &key.reads {
        l.extend(program::selected(r, w));
        l.push(Line::raw(""));
        l.push(key_words(" e  change what it may read"));
    } else {
        let before = "This computer logs in with a key of before, which is nobody's. Let it in again with a \
                      code, for its person or as a shared computer; then take this key away.";
        l.extend(wrap(before, w.saturating_sub(2)).into_iter().map(|t| Line::raw(format!(" {t}"))));
        l.push(Line::raw(""));
    }
    l.push(key_words(" x  revoke this key"));
    l
}

fn shown(l: &mut Vec<Line<'static>>, k: &KeyScreen, hand: &Whom, w: usize) {
    l.push(Line::raw(" Step 2 of 2  ·  write the private key out now"));
    who(l, hand, w);
    l.push(Line::raw(""));
    if let Some(added) = k.list.iter().find(|x| x.label == hand.label) {
        l.push(Line::styled(format!(" ✓ public key added to {}", KeyScreen::file_of(added)), good()));
    } else {
        l.push(Line::styled(" the key is being added …", dim()));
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
    l.extend(needs_look_rows(format!(" {esc}"), w));
    l.push(Line::raw(""));
    l.push(Line::raw(" Hand over"));
    l.push(Line::raw("   w  Write to a chosen file"));
    l.push(Line::raw("   u  Write to a mounted USB drive"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_fingerprint_is_shown_whole_on_more_lines() {
        let mut l = Vec::new();
        print_of(&mut l, crate::keys::fixtures::ED_A_FP, 23);
        assert!(l.len() > 2 && l.iter().all(|x| x.width() <= 23));
        let all: String = l.iter().skip(1).map(|x| x.to_string().trim().to_string()).collect();
        assert_eq!(all, crate::keys::fixtures::ED_A_FP);
    }

    #[test]
    fn a_key_of_before_says_how_it_becomes_somebodys() {
        let (kind, blob) = crate::keys::parse_public(crate::keys::fixtures::ED_A).unwrap();
        let key = crate::keys::Key { label: "dit-cart-a".into(), kind, blob, reads: None, account: None };
        let text = selected(&key, 48).iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
        assert!(text.contains("dit-cart-a") && text.contains("Let it in again with a"));
    }
}
