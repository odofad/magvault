//! Drawing the damaged mag: its files on the left; on the right its copies, and what Enter
//! does, or what to do when no copy is good.

use super::*;
use crate::tui::look::{DONE, FAILED, LOOK, NOT_YET, NOW, PARTLY};
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::widgets::{bad, bold, dim, good, look_mark, next_keys, pane, progress, sel, show_keys, wrap};
use crate::zmag::mend::store::{Kind, What};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Damaged mag", app);
    let [left, right] = Layout::horizontal([Constraint::Percentage(36), Constraint::Fill(1)]).areas(body);
    if let Some(m) = app.damaged_mag() {
        let block = pane("Files", false);
        f.render_widget(Paragraph::new(file_lines(m, inner(&block, left))).block(block), left);
        let block = pane("Copies of this mag", true);
        f.render_widget(Paragraph::new(copy_lines(app, m, inner(&block, right).0)).block(block), right);
    }
    let can = !app.producer && app.damaged_mag().is_some_and(Damaged::can_mend);
    let looked = app.damaged_mag().is_some_and(|m| m.damage.step == Step::Looked);
    let now = [
        match app.damaged_mag() {
            Some(m) if can && m.only_records() => "Enter put the record right",
            _ if can => "Enter put the files back",
            _ => "",
        },
        if looked && !app.producer { "v check the copies again" } else { "" },
        if app.data.damaged.mags.len() > 1 { "Tab next mag" } else { "" },
    ];
    show_keys(f, keys, &next_keys(&now, "Esc dashboard"));
    footer(f, foot, app);
}

fn inner(block: &Block, area: Rect) -> (usize, usize) {
    let r = block.inner(area);
    (usize::from(r.width), usize::from(r.height))
}

/// Text in the pane, wrapped under itself.
fn text(s: &str, w: usize, style: Style) -> Vec<Line<'static>> {
    wrap(s, w.saturating_sub(4)).into_iter().map(|t| Line::styled(format!("  {t}"), style)).collect()
}

/// A mark and what it says, wrapped under itself.
fn marked(mark: &str, style: Style, s: &str, w: usize) -> Vec<Line<'static>> {
    let lines = wrap(s, w.saturating_sub(7)).into_iter().enumerate();
    lines
        .map(|(i, t)| {
            let m = if i == 0 { mark.to_string() } else { " ".into() };
            Line::from(vec![Span::styled(format!("  {m}  "), style), Span::raw(t)])
        })
        .collect()
}

fn file_lines(m: &Damaged, (w, h): (usize, usize)) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    l.extend(text(&m.name, w, bold()));
    l.push(Line::raw(""));
    // Two rows a file; what follows needs about nine.
    let shown = (h.saturating_sub(l.len() + 9) / 2).max(1);
    for f in m.files.iter().take(shown) {
        let (mark, says) = match f.what {
            What::CatalogueWrong if m.is_mended() => ((DONE, good()), "its record was put right"),
            what if what.damaged() => ((FAILED, bad()), what.says()),
            what => ((LOOK, look_mark()), what.says()),
        };
        let name = crate::util::cut_left(&f.name(), w.saturating_sub(6));
        l.push(Line::from(vec![Span::styled(format!("  {} ", mark.0), mark.1), Span::raw(name)]));
        l.push(Line::styled(format!("      {}", crate::util::cut(says, w.saturating_sub(7))), dim()));
    }
    if m.files.len() > shown {
        l.push(Line::styled(format!("      and {} more", m.files.len() - shown), dim()));
    }
    let wrong = m.files.iter().filter(|f| f.what != What::NotFromCard && f.rel != crate::mhl::DIR).count();
    if matches!(m.damage.step, Step::Looked | Step::Mended) && m.damage.error.is_empty() && m.all > wrong {
        let other = if wrong == 0 { "All" } else { "" };
        let says = format!("{other} {} {} match", m.all - wrong, if wrong == 0 { "files" } else { "other files" });
        l.push(Line::from(vec![Span::styled(format!("  {DONE} "), good()), Span::raw(says.trim().to_string())]));
    }
    l.push(Line::raw(""));
    l.extend(text(&format!("Found {}.", crate::time::stored_when(&m.damage.found_at)), w, dim()));
    if m.damaged() > 0 {
        let held = "Until it is mended this mag is not exported, not copied to a zmag, and not taken off the server. It can still be logged.";
        l.extend(text(held, w, dim()));
    }
    l
}

fn copy_lines(app: &App, m: &Damaged, w: usize) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    if let Some(why) = &app.data.damaged.drives {
        let what = format!("{why} Mend the mag from a zmag, and replace the drive.");
        l.extend(marked(LOOK, bad(), &what, w));
        l.push(Line::raw(""));
    }
    match m.damage.step {
        Step::Look => {
            l.extend(text(
                "Every file of this mag is read and compared with its card's list; then its copies.",
                w,
                dim(),
            ));
            l.push(Line::raw(""));
            l.push(progress(m.damage.percent, 30, ""));
            return l;
        }
        Step::Put => {
            let from =
                m.copies.iter().find(|c| c.source == m.damage.source).map_or(m.damage.source.clone(), copy_in_text);
            let what = match m.damaged() {
                0 => "The server's record is being put right. No file is touched.".to_string(),
                _ => format!("The good files are being put back from {from}."),
            };
            l.extend(marked(NOW, good(), &what, w));
            l.push(Line::raw(""));
            l.push(progress(m.damage.percent, 30, ""));
            l.push(Line::raw(""));
            l.extend(text("Then the whole mag is checked. You can leave this screen.", w, dim()));
            return l;
        }
        Step::Mended => return mended_lines(m, w),
        Step::Looked => {}
    }
    if !m.damage.error.is_empty() {
        l.extend(marked(LOOK, look_mark(), &crate::util::esc(&m.damage.error), w));
        l.push(Line::raw(""));
    }
    if m.damaged() == 0 {
        l.extend(only_a_list(m, w));
    }
    if m.to_mend() == 0 {
        return l;
    }
    l.extend(list(app, m));
    l.push(Line::raw(""));
    l.extend(what_to_do(app, m, w));
    l
}

/// The server's own files, then each copy.
fn list(app: &App, m: &Damaged) -> Vec<Line<'static>> {
    let at = app.damaged_copy().map(|c| c.source.clone());
    let row = |on: bool, name: &str, mark: &str, style: Style, says: String| {
        let name = crate::util::cut(name, 27);
        Line::from(vec![
            Span::raw(format!("  {}{name:<28}", sel(on))),
            Span::styled(format!("{mark} "), style),
            Span::raw(says),
        ])
    };
    let mut l = vec![if m.only_records() {
        row(false, "On this server", LOOK, look_mark(), format!("the record of {} is wrong", n_files(m.records())))
    } else {
        row(false, "On this server", FAILED, bad(), format!("{} damaged", n_files(m.damaged())))
    }];
    for c in &m.copies {
        let (mark, style) = match c.state {
            State::Good => (DONE, good()),
            State::Partly => (PARTLY, look_mark()),
            State::Bad => (FAILED, bad()),
            State::Away => (NOT_YET, dim()),
        };
        l.push(row(at.as_ref() == Some(&c.source), &c.name(), mark, style, m.copy_says(c)));
    }
    l
}

/// Under the copies: what Enter does, or which zmag to dock.
fn what_to_do(app: &App, m: &Damaged, w: usize) -> Vec<Line<'static>> {
    if m.only_records() {
        return record_to_do(app, m, w);
    }
    let mut l = Vec::new();
    if !m.can_mend() {
        let dock = m.to_dock();
        if dock.is_empty() {
            l.extend(text("Every copy that Magvault knows of is damaged in these files.", w, bold()));
            l.push(Line::raw(""));
            let rest = "The rest of the mag is good. Delete nothing: the card, a field drive or an old backup may still have these files.";
            l.extend(text(rest, w, dim()));
        } else {
            l.extend(text(&format!("No good copy is here. Dock {dock}."), w, bold()));
            l.push(Line::raw(""));
            let then = "Magvault compares it and puts the good files back by itself. Until then, delete nothing.";
            l.extend(text(then, w, dim()));
        }
        return l;
    }
    let Some(c) = app.damaged_copy().filter(|c| c.good > 0) else { return l };
    let n = usize::try_from(c.good).unwrap_or_default();
    let what = format!("Enter puts {} back from {}, then checks the whole mag.", n_files(n), copy_in_text(c));
    l.extend(text(&what, w, Style::default()));
    l.push(Line::raw(""));
    let kept =
        "Nothing else is changed. The damaged files are kept aside, outside the mag, until the check has passed.";
    l.extend(text(kept, w, dim()));
    if c.kind == Kind::Snapshot {
        l.push(Line::raw(""));
        let same = "A snapshot is on the same drives as the mag. It mends a file that was changed or deleted. If a drive is failing, use a zmag.";
        l.extend(text(same, w, dim()));
    }
    l
}

/// The same for a mag whose files are good and whose record is wrong.
fn record_to_do(app: &App, m: &Damaged, w: usize) -> Vec<Line<'static>> {
    let dock = m.to_dock();
    let (head, rest) = match app.damaged_copy().filter(|c| c.good > 0) {
        Some(c) => (
            format!(
                "Enter puts the record of {} right, from the card's own list; {} holds the same.",
                n_files(usize::try_from(c.good).unwrap_or_default()),
                c.name()
            ),
            "No file is touched. Then the whole mag is checked.",
        ),
        None if dock.is_empty() => (
            "No zmag holds a copy that agrees, so the record stays as it is.".into(),
            "The record is changed only when a second copy says the same as the card's list.",
        ),
        None => (
            format!("Dock {dock}."),
            "Magvault compares its copy. The record is changed only when a second copy says the same as the card's list.",
        ),
    };
    let mut l = text(&head, w, Style::default());
    l.push(Line::raw(""));
    l.extend(text(rest, w, dim()));
    l
}

/// The files are not damaged: a list is wrong, or a file is not from the card.
fn only_a_list(m: &Damaged, w: usize) -> Vec<Line<'static>> {
    let any = |what| m.files.iter().any(|f| f.what == what);
    let mut l = Vec::new();
    let mut say = |head: &str, rest: &str| {
        l.extend(text(head, w, bold()));
        l.push(Line::raw(""));
        l.extend(text(rest, w, dim()));
        l.push(Line::raw(""));
    };
    if any(What::CatalogueWrong) {
        say("The files match the card.", "The server's record of this mag is what is wrong. Nothing is lost.");
    }
    if any(What::ListWrong) {
        say(
            "The files match the server's record.",
            "The card's own list in the mag is what is wrong. Nothing in the mag is touched, and nothing is lost.",
        );
    }
    if any(What::NotFromCard) {
        say(
            "Something was added to this mag.",
            "The files named did not come from its card. They stay where they are; whoever put them there moves them.",
        );
    }
    if m.files.is_empty() && m.damage.error.is_empty() {
        say("Every file matches the card.", "Nothing is damaged. The dashboard's Health line goes by itself.");
    }
    l
}

fn mended_lines(m: &Damaged, w: usize) -> Vec<Line<'static>> {
    let from = m.copies.iter().find(|c| c.source == m.damage.source).map_or(m.damage.source.clone(), copy_in_text);
    let n = usize::try_from(m.damage.put_back).unwrap_or_default();
    let mut l = vec![Line::raw("")];
    l.extend(text(&format!("Mended {}", crate::time::stored_when(&m.damage.mended_at)), w, bold()));
    l.push(Line::raw(""));
    if n > 0 {
        l.extend(marked(DONE, good(), &format!("{} put back from {from}", n_files(n)), w));
    }
    if m.records() > 0 {
        let right = format!("The record of {} put right, from the card's own list", n_files(m.records()));
        l.extend(marked(DONE, good(), &right, w));
    }
    l.extend(marked(DONE, good(), &format!("All {} files match the card", m.all), w));
    for z in &m.to_check {
        l.extend(marked(NOT_YET, dim(), &format!("The copy on {z} is still to be checked, when that is docked"), w));
    }
    if !m.to_check.is_empty() {
        l.push(Line::raw(""));
        l.extend(text("The dashboard keeps this line until it is done.", w, dim()));
    }
    l
}

/// The dashboard's lines: each damaged mag, and a mended one while a zmag is still to be
/// checked.
pub(in crate::tui::server) fn dashboard_lines(app: &App, w: usize) -> Vec<Line<'static>> {
    let mags = app.data.damaged.mags.iter().filter(|m| !m.is_mended() || !m.to_check.is_empty());
    let mut l = Vec::new();
    for (i, m) in mags.enumerate() {
        let (mark, style) = if m.is_mended() { (NOT_YET, dim()) } else { (FAILED, bad()) };
        let label = if i == 0 { "Damaged" } else { "" };
        for (j, t) in wrap(&format!("{} {}", m.name, m.says()), w.saturating_sub(18)).into_iter().enumerate() {
            let (label, mark) = if j == 0 { (label, mark) } else { ("", " ") };
            l.push(Line::from(vec![
                Span::raw(format!("  {label:<13}")),
                Span::styled(format!("{mark} "), style),
                Span::raw(t),
            ]));
        }
    }
    if !l.is_empty() {
        l.push(Line::styled(format!("  {:<15}h shows its copies", ""), dim()));
    }
    l
}

/// F1.
pub(in crate::tui::server) fn help() -> Panel {
    let l = [
        "",
        "  Magvault read every file of this mag and compared it with the two lists made when",
        "  the card was first read: the server's record and the list in the mag itself. A copy",
        "  is good only when it matches both.",
        "",
        "  ↑↓ choose a copy · Enter put the good files back from it (admin; it asks first)",
        "  v compare the mag and its copies again · Tab the next damaged mag",
        "",
        "  Only the damaged files are changed. They are kept aside until the whole mag has",
        "  checked out, so a second failure loses nothing. When no good copy is here, dock a",
        "  zmag that has one: the files are then put back by themselves.",
        "",
        "  When a file matches the card and only the server's record is wrong, Enter puts the",
        "  record right, as long as a docked zmag holds the same file.",
        "",
        "  r read again · Esc dashboard",
        "",
    ];
    ("Help · Damaged mag".into(), l.into_iter().map(Line::raw).collect(), 90)
}

#[cfg(test)]
mod tests {
    use super::super::tests::with;
    use super::*;
    use crate::tui::server::tests::{ch, key, press, screen};
    use crate::zmag::mend::fixtures;

    #[test]
    fn without_a_good_copy_it_says_which_zmag_to_dock() {
        let mut m = fixtures::damaged();
        m.copies.retain(|c| c.state != State::Good);
        let mut a = with(m.clone());
        let s = screen(&a, 120, 36);
        assert!(s.contains("No good copy is here.") && s.contains("Dock zmag-07."), "{s}");
        assert!(!s.contains("Enter put"), "{s}");
        press(&mut a, &[key(KeyCode::Home), key(KeyCode::Enter)]);
        assert!(a.popup.is_none() && a.status.as_ref().unwrap().text.contains("dock zmag-07"));
        m.copies.retain(|c| c.state != State::Away);
        let s = screen(&with(m), 120, 36);
        assert!(s.contains("Every copy that Magvault knows of is damaged"), "{s}");
    }

    #[test]
    fn a_wrong_record_is_put_right_only_with_a_zmag_that_agrees() {
        use crate::zmag::mend::store::What;
        let mut m = fixtures::damaged();
        m.copies.retain(|c| c.source == "zmag-03");
        m.copies[0].good = 1;
        m.files.truncate(1);
        m.files[0].what = What::CatalogueWrong;
        let mut a = with(m.clone());
        let s = screen(&a, 120, 36);
        for want in ["The files match the card.", "the record of 1 file is wrong", "docked · holds the same file"] {
            assert!(s.contains(want), "misses {want:?}\n{s}");
        }
        assert!(s.contains("Enter put the record right") && s.contains("No file is touched."), "{s}");
        press(&mut a, &[key(KeyCode::Enter)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Put the server's record of 1 file right?") && s.contains("Enter put it right"), "{s}");
        assert!(matches!(press(&mut a, &[key(KeyCode::Enter)]).as_slice(), [Action::Submit(_)]));
        // It is done.
        let mut done = m.clone();
        (done.damage.step, done.damage.source) = (Step::Mended, "zmag-03".into());
        let s = screen(&with(done), 120, 36);
        assert!(s.contains("The record of 1 file put right") && s.contains("its record was put right"), "{s}");
        assert!(!s.contains("0 files"), "{s}");
        // Without a second copy nothing is offered.
        m.copies.clear();
        let mut a = with(m);
        assert!(screen(&a, 120, 36).contains("the record stays as it is"));
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(a.popup.is_none() && a.status.as_ref().unwrap().text.contains("no zmag holds a copy that agrees"));
    }

    #[test]
    fn a_mended_mag_says_what_was_done_and_what_is_still_to_be_checked() {
        let mut m = fixtures::damaged();
        m.files.clear();
        (m.damage.step, m.damage.put_back, m.damage.source) = (Step::Mended, 2, "auto-1225".into());
        m.to_check = vec!["zmag-07".into()];
        let mut a = with(m.clone());
        let s = screen(&a, 120, 36);
        for want in [
            "2 files put back from the snapshot of 25 Dec 2026",
            "All 22 files match the card",
            "The copy on zmag-07 is still to be checked",
        ] {
            assert!(s.contains(want), "misses {want:?}\n{s}");
        }
        assert!(press(&mut a, &[ch('v')]).is_empty() && a.status.as_ref().unwrap().text.contains("mended"));
        press(&mut a, &[key(KeyCode::Esc)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("is mended; its copy on") && s.contains("h shows its copies"), "the promise stays\n{s}");
        a.data.damaged.mags[0].to_check.clear();
        assert!(!screen(&a, 120, 36).contains("is mended"), "until it is kept");
    }
}
