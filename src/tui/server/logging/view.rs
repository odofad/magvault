//! Drawing the Logging screen (docs/mockups/logging.md): Mags and Clips on the left, the
//! Player in the middle (its proxy state; playback comes later), the clip's fields on the
//! right, and the type-ahead popup over them.

use super::{Added, Choice, ClipRow, Field, FieldKind, Logbook, Pane, SaveState};
use crate::mag::store::ProxyStatus;
use crate::tui::input::{text_box, Focus};
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::{dim, good, pane, popup_frame, sel, warn};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

/// The rows a popup list shows at most.
const POPUP_ROWS: usize = 6;

pub fn draw(f: &mut Frame, area: Rect, app: &App) {
    let l = &app.log;
    let wide = area.width >= 150;
    let [left, mid, right] = Layout::horizontal([
        Constraint::Length(if wide { 36 } else { 32 }),
        Constraint::Fill(1),
        Constraint::Length(if wide { 52 } else { 44 }),
    ])
    .areas(area);
    let mag_rows = (l.data.mags.len() as u16 + 5).clamp(7, 14);
    let [mags, clips] = Layout::vertical([Constraint::Length(mag_rows), Constraint::Fill(1)]).areas(left);
    mags_pane(f, mags, l);
    clips_pane(f, clips, l);
    player(f, mid, app);
    let anchors = form(f, right, l);
    if let Some(c) = &l.chooser {
        let at = anchors.iter().find(|(fld, _)| *fld == c.field).map_or(0, |(_, y)| *y);
        chooser(f, right, at, l);
    }
    if l.ask_discard {
        let what = l.field().label();
        popup_frame(
            f,
            area,
            "Unsaved change",
            vec![
                Line::raw(""),
                Line::raw(format!("  Keep the change to {what}?")),
                Line::raw(""),
                Line::styled("  s / Enter keep · d discard · Esc go on typing", dim()),
            ],
            60,
        );
    }
}

/// Row `i` of a list whose selected row is `sel`.
fn row_focus(i: usize, sel: usize) -> Focus {
    if i == sel {
        Focus::On
    } else {
        Focus::Off
    }
}

/// A string cut to `w` characters.
fn cut(s: &str, w: usize) -> String {
    if s.chars().count() <= w {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(w.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// `★★★★☆`, or five empty stars.
pub fn stars(r: Option<u8>) -> String {
    (1..=5).map(|i| if r.is_some_and(|r| i <= r) { '★' } else { '☆' }).collect()
}

fn mags_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(4) as usize;
    let mut lines = vec![Line::styled(format!("{:<w$}", "  mag                logged"), dim())];
    if l.data.mags.is_empty() {
        lines.push(Line::styled("  No online mag with clips.", dim()));
    }
    // Inside the border: the heading, the rows, the hint. The rows scroll with the selection.
    let room = area.height.saturating_sub(2) as usize;
    let rows = room.saturating_sub(2).max(1);
    let start = l.msel.saturating_sub(rows - 1);
    for (i, m) in l.data.mags.iter().enumerate().skip(start).take(rows) {
        let done = if m.mag.complete { " ✓ done" } else { "" };
        let count = format!("{}/{}{done}", m.mag.logged, m.mag.clips);
        let name = crate::tui::widgets::cut_name(&m.name, w.saturating_sub(count.chars().count() + 3));
        let row =
            format!("{}{name:<pad$} {count}", sel(i == l.msel), pad = w.saturating_sub(count.chars().count() + 3));
        lines.push(if m.mag.complete { Line::styled(row, good()) } else { Line::raw(row) });
    }
    let hint = if l.mag().is_some_and(|m| m.mag.complete) { "c  open logging again" } else { "c  mark mag complete" };
    while lines.len() + 1 < room {
        lines.push(Line::raw(""));
    }
    lines.push(Line::styled(format!("  {hint}"), dim()));
    f.render_widget(Paragraph::new(lines).block(pane("1 Mags", l.pane == Pane::Mags)), area);
}

/// One row of the clip list: the cursor, logged or not, the path, stars and slow motion.
fn clip_row(c: &ClipRow, on: Focus, w: usize) -> Line<'static> {
    let mark = if c.saved.is_logged() { "✓" } else { "○" };
    let tail = match (c.saved.rating, c.saved.slow_motion) {
        (None, false) => String::new(),
        (r, sm) => format!("  {}{}", if r.is_some() { stars(r) } else { String::new() }, if sm { "  SM" } else { "" }),
    };
    let room = w.saturating_sub(tail.chars().count() + 4);
    let name = cut(&c.rel, room);
    let text = format!("{}{mark} {name:<room$}{tail}", sel(on == Focus::On));
    if c.saved.is_logged() {
        Line::raw(text)
    } else {
        Line::styled(text, dim())
    }
}

fn clips_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(2) as usize;
    let rows = area.height.saturating_sub(4) as usize;
    let start = l.csel.saturating_sub(rows.saturating_sub(1));
    let mut lines: Vec<Line> =
        l.clips.iter().enumerate().skip(start).take(rows).map(|(i, c)| clip_row(c, row_focus(i, l.csel), w)).collect();
    if l.clips.is_empty() {
        lines.push(Line::styled("  No clips.", dim()));
    }
    while lines.len() < rows {
        lines.push(Line::raw(""));
    }
    let logged = l.clips.iter().filter(|c| c.saved.is_logged()).count();
    lines.push(Line::raw(format!("  {logged} of {} logged", l.clips.len())));
    lines.push(Line::styled("  ] next unlogged  [ previous", dim()));
    f.render_widget(Paragraph::new(lines).block(pane("2 Clips", l.pane == Pane::Clips)), area);
}

/// The proxy's state, as the Player's corner shows it.
fn proxy_mark(p: ProxyStatus) -> (String, Style) {
    match p {
        ProxyStatus::Ready => (format!("● proxy {p}"), good()),
        ProxyStatus::Pending => (format!("◐ proxy {p}"), warn()),
        ProxyStatus::Failed => (format!("✗ proxy {p}"), warn()),
        ProxyStatus::None => ("○ no proxy".to_string(), dim()),
    }
}

fn player(f: &mut Frame, area: Rect, app: &App) {
    let l = &app.log;
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = Vec::new();
    if let Some(c) = l.clip() {
        let (mark, style) = proxy_mark(c.proxy);
        lines.push(Line::styled(format!("{mark:>w$}"), style));
    }
    let body = area.height.saturating_sub(6) as usize;
    while lines.len() < body / 2 {
        lines.push(Line::raw(""));
    }
    for t in ["Playback comes in a later pass:", "mpv on the 320p proxy."] {
        lines.push(Line::styled(format!("{t:^w$}"), dim()));
    }
    while lines.len() < body {
        lines.push(Line::raw(""));
    }
    if let Some(c) = l.clip() {
        lines.push(Line::raw(cut(&format!(" {}", c.rel), w)));
        lines.push(Line::raw(cut(&format!(" {}", c.info), w)));
        if app.show_tech {
            lines.push(Line::styled(cut(&format!(" clip {}", c.id), w), dim()));
        }
    }
    f.render_widget(Paragraph::new(lines).block(pane("3 Player", false)), area);
}

/// A name list as chips: `[sunset ×] [crowd ×]`.
fn chips(names: &[String]) -> Line<'static> {
    if names.is_empty() {
        return Line::styled("  none · Enter to add", dim());
    }
    let mut spans = vec![Span::raw("  ")];
    for n in names {
        spans.push(Span::raw(format!("[{n} ×] ")));
    }
    Line::from(spans)
}

/// The field's label, marked when it is the one selected.
fn label(l: &Logbook, fld: Field, rest: &str) -> Line<'static> {
    let on = l.pane == Pane::Form && l.field() == fld;
    let style = if on { Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED) } else { Style::default() };
    Line::from(vec![
        Span::raw(sel(on).to_string()),
        Span::styled(fld.label().to_string(), style),
        Span::raw(rest.to_string()),
    ])
}

/// A text field's box, indented under its label: what is being typed (with the cursor), or
/// the field's text.
fn text_field(l: &Logbook, fld: Field, text: &str, placeholder: &str, w: usize) -> Vec<Line<'static>> {
    let on = l.pane == Pane::Form && l.field() == fld;
    let boxed = match &l.edit {
        Some(t) if on => text_box(&t.with_cursor(w.saturating_sub(4)), placeholder, w, Focus::On),
        _ => text_box(text, placeholder, w, if on { Focus::On } else { Focus::Off }),
    };
    boxed
        .into_iter()
        .map(|line| {
            let mut spans = vec![Span::raw("  ")];
            spans.extend(line.spans);
            Line::from(spans).style(line.style)
        })
        .collect()
}

fn shot_line(l: &Logbook) -> Line<'static> {
    let mut spans = vec![Span::raw("  ")];
    for t in crate::cliplog::ShotType::ALL {
        let style = if l.draft.shot_type == Some(*t) {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            dim()
        };
        spans.push(Span::styled(t.as_str().to_string(), style));
        spans.push(Span::raw("  "));
    }
    Line::from(spans)
}

/// The grey text of an empty text field.
fn placeholder(f: Field) -> &'static str {
    match f {
        Field::Note => "audio, focus, exposure…",
        _ => "what is happening",
    }
}

/// The form; returns where each field's lines end (for the popup under it).
fn form(f: &mut Frame, area: Rect, l: &Logbook) -> Vec<(Field, u16)> {
    let w = area.width.saturating_sub(4) as usize;
    let d = &l.draft;
    let mut lines: Vec<Line> = vec![Line::raw("")];
    let mut at = Vec::new();
    if l.clip().is_none() {
        lines.push(Line::styled("  Pick a mag, then a clip.", dim()));
    } else {
        for fld in Field::FORM {
            match fld.kind() {
                FieldKind::Text => {
                    lines.push(label(l, fld, ""));
                    let text = d.text(fld).unwrap_or_default();
                    lines.extend(text_field(l, fld, text, placeholder(fld), w - 1));
                }
                FieldKind::Names(_) => {
                    lines.push(label(l, fld, ""));
                    lines.push(chips(d.names(fld)));
                }
                FieldKind::Rating => {
                    lines.push(label(l, fld, &format!("    {}    1-5 sets · 0 clears", stars(d.rating))))
                }
                FieldKind::Toggle => {
                    let tick = if d.slow_motion { "[x]" } else { "[ ]" };
                    lines.push(label(l, fld, &format!("   {tick}   m")));
                }
                FieldKind::Choice => {
                    lines.push(label(l, fld, ""));
                    lines.push(shot_line(l));
                }
            }
            at.push((fld, lines.len() as u16));
        }
    }
    form_footer(&mut lines, l, area.height.saturating_sub(2) as usize);
    f.render_widget(Paragraph::new(lines).block(pane("4 Log clip", l.pane == Pane::Form)), area);
    at
}

/// The bottom of the form: why an edit was not taken, the keys, and the save state.
fn form_footer(lines: &mut Vec<Line<'static>>, l: &Logbook, room: usize) {
    let mut tail = Vec::new();
    if let Some(n) = &l.note {
        tail.push(Line::styled(format!("  {n}"), warn()));
    }
    tail.push(Line::styled("  Ctrl+Z undo · v revert from mag card", dim()));
    tail.push(match &l.save {
        SaveState::Saved => Line::styled("  saved ✓ on field exit", good()),
        SaveState::Saving if l.leaving => Line::styled("  saving … then back to the dashboard", warn()),
        SaveState::Saving => Line::styled("  saving …", warn()),
        SaveState::Failed(e) => Line::styled(format!("  {e}"), warn()),
    });
    while lines.len() + tail.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(tail);
}

/// One line of the popup.
fn choice_line(c: &Choice, on: Focus, shot: Option<crate::cliplog::ShotType>) -> Line<'static> {
    let text = match c {
        Choice::Name(n, Added::Yes) => format!("{n}  (added · Enter takes it off)"),
        Choice::Name(n, Added::No) => n.clone(),
        Choice::Create(q) => format!("[create \"{q}\"]"),
        Choice::Shot(None) => "(none)".to_string(),
        Choice::Shot(Some(t)) => format!("{t}{}", if shot == Some(*t) { "  ●" } else { "" }),
    };
    let style = if on == Focus::On { Style::default().add_modifier(Modifier::REVERSED) } else { Style::default() };
    Line::from(vec![Span::raw(sel(on == Focus::On).to_string()), Span::styled(text, style)])
}

/// The type-ahead popup under its field: what was typed, the matches, the keys.
fn chooser(f: &mut Frame, area: Rect, below: u16, l: &Logbook) {
    let Some(c) = &l.chooser else { return };
    let choices = l.choices();
    let w = area.width.saturating_sub(4);
    let mut lines = Vec::new();
    if c.names().is_some() {
        lines.extend(text_box(
            &c.query.with_cursor(w.saturating_sub(6) as usize),
            "type to find",
            w as usize - 2,
            Focus::On,
        ));
    }
    let start = c.sel.saturating_sub(POPUP_ROWS - 1);
    for (i, ch) in choices.iter().enumerate().skip(start).take(POPUP_ROWS) {
        lines.push(choice_line(ch, row_focus(i, c.sel), l.draft.shot_type));
    }
    if choices.is_empty() {
        lines.push(Line::styled("  type a name", dim()));
    }
    lines.push(Line::styled(" Enter picks · ↑↓ move · Esc done", dim()));
    if c.names().is_some() {
        lines.push(Line::styled(" Backspace (nothing typed): last off", dim()));
    }
    let h = (lines.len() as u16 + 2).min(area.height);
    let y = (area.y + 1 + below).min(area.y + area.height - h);
    let r = Rect { x: area.x + 2, y, width: w, height: h };
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).block(pane(c.field.label(), true)), r);
}

/// The Logging screen with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    let title = match app.log.mag() {
        Some(m) => format!("Logging  ·  {}", m.project),
        None => "Logging".to_string(),
    };
    header(f, head, &title, app);
    draw(f, body, app);
    f.render_widget(
        Paragraph::new(Line::styled(
            " Tab pane · ↑↓ · Enter edit · 1-5 rate · m slow-mo · t tags · ][ unlogged · c done · v revert · Ctrl+Z undo · Esc",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Pick a mag, then a clip, then log its fields. Each change is saved when",
        "  you leave the field (a request to serve); the mag card gets the logging",
        "  when you leave the clip, the mag or the screen. The database wins; the",
        "  card before is kept as the single backup.",
        "",
        "  Tab / ← →  pane · ↑↓ mag, clip or field · Enter edit the field",
        "  Description, Technical note: type; Enter keeps, Esc asks",
        "  Tags, Camera operator, Director: type, then Enter on a match;",
        "      [create \"…\"] when none matches; Enter on an added one takes it off",
        "  1-5 rating (0 clears) · m slow motion · t tags · Ctrl+Z the field as",
        "      it was when the clip was picked",
        "  ] [ next / previous unlogged clip · c mark the mag complete (or open)",
        "  v revert the mag to its card backup · r refresh · Esc dashboard",
        "",
    ];
    ("Help · Logging".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::super::*;
    use crate::tui::server::Screen;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn the_mag_list_scrolls_to_keep_the_selected_mag_in_view() {
        let mut a = logging();
        let first = a.log.data.mags[0].clone();
        for n in 1..20u8 {
            let mut m = first.clone();
            (m.mag.id, m.mag.folder) =
                (format!("cce28b9f-0000-4000-8000-0000000001{n:02}"), format!("20261130_m{n:02}"));
            m.name = format!("2026_11_30_ACME_FX6_Mag{n:02}");
            m.mag.complete = n == 19;
            a.log.data.mags.push(m);
        }
        a.log.pane = Pane::Mags;
        for _ in 0..19 {
            press(&mut a, &[key(KeyCode::Down)]);
        }
        assert_eq!(a.log.msel, 19);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            let row = s.lines().find(|l| l.contains("ACME_FX6_Mag19")).unwrap_or_default();
            assert!(row.contains("2/4 ✓ done"), "{w}x{h}\n{s}");
            assert!(!s.contains("ACME_FX6_Mag01"), "the first has scrolled off");
            assert!(s.contains("c  open logging again"), "the hint stays");
        }
        // Back to the top: the first row again.
        for _ in 0..19 {
            press(&mut a, &[key(KeyCode::Up)]);
        }
        assert!(screen(&a, 120, 36).contains("▶ ACME_FX6_Mag01"), "{}", screen(&a, 120, 36));
    }

    #[test]
    fn the_dashboard_opens_logging_and_reads_the_mags() {
        let mut a = app();
        assert!(screen(&a, 120, 36).contains("g  Logging"));
        assert_eq!(press(&mut a, &[ch('g')]), [Action::LogLoad]);
        assert_eq!(a.screen, Screen::Logging);
        let a = logging();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in ["Logging  ·  ACME", "1 Mags", "2 Clips", "3 Player", "4 Log clip", "Mag01", "2/4"] {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
            for want in ["★★★★☆", "SM", "● proxy ready", "2 of 4 logged", "what is happening", "saved ✓"]
            {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
        }
    }
}
