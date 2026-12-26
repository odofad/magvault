//! Drawing the Logging screen (docs/mockups/logging.md): the mags above the clips on the
//! left; the mag's facts, the clip's fields (`form`) and the player's line on the right; the
//! lists to pick from and the questions over them.

use super::form::{self, stars};
use super::picker::{Choice, From};
use super::{import, player, Ask, ClipRow, Logbook, Pane, Pick, Place, Typing};
use crate::cliplog::TEXT_MAX;
use crate::time::DisplayStyle;
use crate::tui::input::{text_box, Focus};
use crate::tui::widgets::{dim, good, pane, popup_frame, sel, warn};
use crate::util::{cut, cut_name};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Padding, Paragraph};
use ratatui::Frame;

/// The rows a list shows at most.
const PICK_ROWS: usize = 8;

pub fn draw(f: &mut Frame, area: Rect, l: &Logbook) {
    let wide = area.width >= 150;
    let [left, right] =
        Layout::horizontal([Constraint::Length(if wide { 54 } else { 46 }), Constraint::Fill(1)]).areas(area);
    let [mags, clips] =
        Layout::vertical([Constraint::Length(if wide { 12 } else { 10 }), Constraint::Fill(1)]).areas(left);
    let [facts, clip, deck] =
        Layout::vertical([Constraint::Length(5), Constraint::Fill(1), Constraint::Length(player::height(l.place))])
            .areas(right);
    mags_pane(f, mags, l);
    clips_pane(f, clips, l);
    mag_pane(f, facts, l);
    form::draw(f, clip, l);
    player::draw(f, deck, l.place, &l.deck);
    if l.picker.is_some() {
        picker(f, clip, l);
    }
    import::draw(f, area, l);
    questions(f, area, l);
}

fn mags_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::styled(format!("  {:<pad$}logged ", "mag", pad = w.saturating_sub(9)), dim())];
    if l.data.mags.is_empty() {
        lines.push(Line::styled("  No online mag with clips.", dim()));
    }
    if let Some(e) = &l.data.error {
        lines.push(Line::raw(cut(&format!("  {e}"), w)));
    }
    // Inside the border: the heading, the rows, the hint. The rows scroll with the selection.
    let room = area.height.saturating_sub(2) as usize;
    let rows = room.saturating_sub(2 + usize::from(l.import_line().is_some())).max(1);
    let start = l.msel.saturating_sub(rows - 1);
    for (i, m) in l.data.mags.iter().enumerate().skip(start).take(rows) {
        let (mark, style) = match (m.mag.complete, m.mag.edited) {
            (true, true) => ("!", warn()),
            (true, false) => ("✓", good()),
            (false, _) => (" ", Style::default()),
        };
        let count = format!("{}/{}{mark}", m.mag.logged, m.mag.clips);
        let pad = w.saturating_sub(count.chars().count() + 3);
        let taken = if m.claim.is_some() { "◉" } else { " " };
        let row = format!("{}{:<pad$}{taken}{count}", sel(i == l.msel), cut_name(&m.name, pad));
        lines.push(Line::styled(row, style));
    }
    while lines.len() + 1 < room {
        lines.push(Line::raw(""));
    }
    let hint = match l.mag().map(|m| (&m.claim, m.mag.complete, m.mag.edited)) {
        Some((Some(c), ..)) => match l.is_mine(c) {
            Some(true) => "  ◉ being logged by you · u lets it go".to_string(),
            _ => format!("  ◉ being logged by {}", c.holder.name),
        },
        Some((None, true, true)) => "  ! edited after · c complete · v open again".to_string(),
        Some((None, true, false)) => "  Enter open · x note · v open again".to_string(),
        _ => "  Enter open · x note · c complete".to_string(),
    };
    let offered = l.import_line();
    if offered.is_some() && lines.len() + 1 >= room {
        lines.pop();
    }
    lines.extend(offered.map(|t| Line::styled(cut(&t, w), good())));
    lines.push(Line::styled(cut(&hint, w), dim()));
    f.render_widget(Paragraph::new(lines).block(pane("Mags", l.pane == Pane::Mags)), area);
}

/// One row of the clip list: the cursor, marked, logged or not, the name, stars, slow motion.
fn clip_row(c: &ClipRow, l: &Logbook, on: Focus, w: usize) -> Line<'static> {
    let mark = if l.marked.contains(&c.id) { "◆" } else { " " };
    let done = if c.saved.is_logged() { "✓" } else { "○" };
    let tail = format!("  {} {}", stars(c.saved.rating), if c.is_slow() { "SM" } else { "  " });
    let room = w.saturating_sub(tail.chars().count() + 5);
    let name = l.mag().map(|m| c.name(&m.mag, &l.data.lists)).unwrap_or_default();
    let cursor = if on == Focus::On { "▶" } else { " " };
    let text = format!("{cursor}{mark}{done} {:<room$}{tail}", cut_name(&name, room));
    match (l.marked.contains(&c.id), c.saved.is_logged()) {
        (true, _) => Line::styled(text, good()),
        (false, true) => Line::raw(text),
        (false, false) => Line::styled(text, dim()),
    }
}

fn clips_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(2) as usize;
    let rows = area.height.saturating_sub(4) as usize;
    let start = l.csel.saturating_sub(rows.saturating_sub(1));
    let focus = |i: usize| if i == l.csel { Focus::On } else { Focus::Off };
    let clips = l.open.clips.iter().enumerate().skip(start).take(rows);
    let mut lines: Vec<Line> = clips.map(|(i, c)| clip_row(c, l, focus(i), w)).collect();
    if l.open.clips.is_empty() {
        lines.push(Line::styled("  No clips.", dim()));
    }
    while lines.len() < rows {
        lines.push(Line::raw(""));
    }
    let marked = if l.marked.is_empty() { String::new() } else { format!(" · {} marked", l.marked.len()) };
    lines.push(Line::raw(format!(" {} of {} logged{marked}", l.logged(), l.open.clips.len())));
    lines.push(Line::styled(" n next unlogged · m mark · Shift+↓ run", dim()));
    f.render_widget(Paragraph::new(lines).block(pane("Clips", l.pane == Pane::Clips)), area);
}

/// What every clip inherits from its mag, and the mag's own notes.
fn mag_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(4) as usize;
    let mut lines = Vec::new();
    if let Some(m) = l.mag() {
        let or_none = |s: &str| if s.is_empty() { "—".to_string() } else { s.to_string() };
        let date = DisplayStyle::default().iso_date(&m.mag.shoot_date);
        lines.push(Line::raw(cut(
            &format!(
                "{date} · {} · {} · project {}",
                or_none(&m.mag.location),
                or_none(&m.camera),
                or_none(&m.primary)
            ),
            w,
        )));
        let operator = l.data.lists.person(&m.mag.camera_operator).unwrap_or("—");
        let (hint, style) = if m.mag.edited {
            ("Complete, edited after · c signs it off again", warn())
        } else if l.pane == Pane::Mag {
            ("Enter corrects it", dim())
        } else {
            ("Tab here to correct it", dim())
        };
        lines.push(Line::from(vec![
            Span::raw(format!("Camera operator {operator}")),
            Span::styled(format!(" · {hint}"), style),
        ]));
        lines.push(match l.open.notes.last() {
            Some(n) => {
                let more = l.open.notes.len() - 1;
                let more = if more > 0 { format!("  (+{more})") } else { String::new() };
                Line::raw(format!("{}{more}", cut(&form::note_text(n), w.saturating_sub(more.len()))))
            }
            None if m.mag.notes.is_empty() => Line::styled("No notes on this mag · x here adds one", dim()),
            None => Line::raw(cut(&format!("At ingest: {}", m.mag.notes), w)),
        });
    }
    let block = pane("Mag", l.pane == Pane::Mag).padding(Padding::horizontal(1));
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// One line of a list: the cursor, `●` when the clip has it, the names.
fn choice_line(c: &Choice, digit: Option<usize>, on: Focus, w: usize) -> Line<'static> {
    let has = if c.on { "●" } else { " " };
    let digit = digit.map(|d| format!("{d} ")).unwrap_or_default();
    let (scientific, others) = &c.more;
    let name = format!("{}{has} {digit}{:<28}", sel(on == Focus::On), cut(&c.name, 28));
    let rest = cut(&format!("{scientific:<24}{others}"), w.saturating_sub(name.chars().count() + 1));
    let style = if on == Focus::On { Style::default().add_modifier(Modifier::REVERSED) } else { Style::default() };
    Line::from(vec![Span::styled(name, style), Span::raw(" "), Span::styled(rest, dim())])
}

/// The list being picked from, over the clip's pane.
fn picker(f: &mut Frame, area: Rect, l: &Logbook) {
    let Some(p) = &l.picker else { return };
    let choices = l.choices();
    let w = area.width.saturating_sub(8).min(84);
    let inner = w.saturating_sub(4) as usize;
    let mut lines = Vec::new();
    if p.what.types() {
        lines.extend(text_box(&p.query.with_cursor(inner - 4), "", inner, Focus::On));
    }
    let start = p.sel.saturating_sub(PICK_ROWS - 1);
    let project = l.mag().map(|m| m.project.clone()).unwrap_or_default();
    let mut section = None;
    for (i, c) in choices.iter().enumerate().skip(start).take(PICK_ROWS) {
        if p.what == Pick::Animals && section != Some(c.from) {
            section = Some(c.from);
            let head = match c.from {
                From::Recent => "Last picked here".to_string(),
                From::Short => format!("Used in {project}"),
                From::List => "Catalogue".to_string(),
                From::Near => "Nothing has that name; near it:".to_string(),
            };
            lines.push(Line::styled(head, dim()));
        }
        let on = if p.chosen && i == p.sel { Focus::On } else { Focus::Off };
        lines.push(choice_line(c, (!p.what.types()).then_some(i + 1), on, inner));
    }
    if choices.is_empty() {
        lines.push(Line::styled("Not on the list: put the name in a note (x)", dim()));
    } else if choices.len() > PICK_ROWS {
        lines.push(Line::styled(format!("{} in all", choices.len()), dim()));
    }
    if p.what == Pick::Animals {
        lines.push(Line::styled("Not sure? Pick a broader one, like Bird or Mongoose_Family", dim()));
    }
    lines.push(Line::styled(
        match p.what {
            Pick::Movements => "1-6 or Enter on and off · Esc done",
            _ if !p.chosen => "Type a name, or ↓ to choose · Enter or Esc closes",
            Pick::People | Pick::Animals => "Enter picks, Enter again is done · Backspace last off · Esc",
            Pick::Location | Pick::Operator => "↑↓ move · Enter picks · Esc",
        },
        dim(),
    ));
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + 4, y: area.y + (area.height - h) / 2, width: w, height: h };
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).block(pane(p.what.title(), true).padding(Padding::horizontal(1))), r);
}

/// A note being typed, a changed text to keep or not, and the Complete offer.
fn questions(f: &mut Frame, area: Rect, l: &Logbook) {
    if let Some(e) = l.edit.as_ref().filter(|e| e.what != Typing::Description) {
        let title = if e.what == Typing::MagNote { "Note on the mag" } else { "Note on the clip" };
        let mut lines = Vec::from(text_box(&e.input.with_cursor(72), "", 76, Focus::On));
        lines.push(Line::styled(
            format!("Enter adds it · Esc · at most {TEXT_MAX} characters; notes are only added"),
            dim(),
        ));
        popup_frame(f, area, title, lines, 80);
    }
    match (l.ask, &l.edit) {
        (Ask::Discard, Some(e)) => {
            let lines = vec![
                Line::raw(""),
                Line::raw(format!("  Keep the {} you typed?", e.what.label())),
                Line::raw(""),
                Line::styled("  s / Enter keep · x discard · Esc go on typing", dim()),
            ];
            popup_frame(f, area, "Not saved yet", lines, 60);
        }
        (Ask::Complete, _) => {
            let lines = vec![
                Line::raw(format!("All {} clips are logged.", l.open.clips.len())),
                Line::raw("Mark this mag complete? It is a manual sign-off."),
                Line::raw(""),
                Line::raw("Enter complete · Esc not yet"),
                Line::styled("Later: c completes, v opens it again.", dim()),
            ];
            popup_frame(f, area, "Complete", lines, 54);
        }
        _ => {}
    }
}

/// The screen's title: the mag it is on.
pub fn title(l: &Logbook) -> String {
    match l.mag() {
        Some(m) => format!("Logging  ·  {}", m.name),
        None => "Logging".to_string(),
    }
}

/// The keys, for the line above the footer.
pub fn keys_line(width: u16) -> &'static str {
    if width >= 150 {
        " Tab pane · ↑↓ · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · x note · m mark · n next · c complete · F1 · Esc"
    } else {
        " Tab · Enter accept · ipwbeot type · 1-5 size · sahg pick · d text · r rate · m mark · n next · c complete · F1 · Esc"
    }
}

/// F1: the title, the lines and the width.
pub fn help(place: Place) -> (String, Vec<Line<'static>>, u16) {
    let here = [
        "  On a client: what you set is kept here first and sent when the server answers,",
        "  so this works without a server too. What the server refuses is not lost:",
        "  `magvault logging outbox` lists it, to send again or drop.",
        "",
        "  Space plays and pauses · j k l back, stop, forward; again is faster",
        "  ← → a frame · [ ] 5 seconds · . sound: both channels, CH1, CH2",
        "  The player shows the selected clip. These keys work in its window too.",
        "",
    ];
    let lines = [
        "",
        "  Enter on a mag opens its clips. Each value is saved as you set it; the mag",
        "  card gets the logging when you leave the clip, the mag or the screen.",
        "  A clip is logged with its type, a size, and a person (Interview, Presenter)",
        "  or an animal (Wildlife). Then it has its name.",
        "",
        "  i p w b e o t  type · 1-5 size, extreme wide to extreme close",
        "  s movements · a animals · h people · g location · d description",
        "  y  take the animals an outside tool saw in the clip (named beside Animals)",
        "  r then 1-5 rating (0 clears) · x a note, on the clip or in the Mags pane",
        "  Enter  keep the values suggested from the clip before (in brackets), then",
        "         on to the next unlogged",
        "  n next unlogged, in the next mag too · m mark · Shift+↓ mark a run",
        "     (the next value goes to every marked clip)",
        "  Ctrl+Z  the last change goes back, on every clip it was made on",
        "  c  mark the mag complete, once every clip is logged · v open it again",
        "  !  a complete mag was edited after: c signs it off again",
        "  ◉  somebody is logging the mag. It is reserved for them from the first value",
        "     on: u lets it go. Notes can always be added",
        "  Tab  pane. Mag: Enter picks the camera operator. Clip: ↓ goes down its lines;",
        "       on Slow motion, Enter turns it on, off or automatic",
        "  Esc  takes the marks away, then to the mag list, then to the dashboard",
        "",
        "  A name that is not on a list goes into a note: the admin adds it later.",
        "",
    ];
    let server = [
        "  i  in the Mags pane: look through what an outside tool offers for the whole mag,",
        "     and take it. Animals are only added, never replaced",
        "",
    ];
    let more = if place == Place::Client { &here[..] } else { &server[..] };
    ("Help · Logging".into(), lines.iter().chain(more).map(|s| Line::raw(s.to_string())).collect(), 82)
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;

    #[test]
    fn the_mag_list_scrolls_and_the_panes_are_all_there() {
        let mut a = logging();
        for s in both(&a) {
            for want in ["Mags", "Clips", " Mag ", " Clip ", " Player ", "01/12/2026 · Mana-Pools · FX6 · project ACME"]
            {
                assert!(s.contains(want), "{want}\n{s}");
            }
            for want in ["★★★★☆", "Wildlife_Lion_Wide_001", "Shot *", "Pan", "short free text", "saved ✓", "1/4"]
            {
                assert!(s.contains(want), "{want}\n{s}");
            }
        }
        a.log
            .data
            .mags
            .extend((3..25).map(|n| mag_row(&format!("m{n}"), &format!("2026_11_30_ACME_FX6_Mag{n:02}"), 1)));
        a.log.pane = Pane::Mags;
        a.log.msel = 23;
        for s in both(&a) {
            assert!(s.contains("▶ 2026_11_30_ACME_FX6_Mag24") && !s.contains("Mag03"), "{s}");
        }
    }
}
