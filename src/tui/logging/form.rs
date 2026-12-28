//! The Logging screen's clip pane: the selected clip's fields, or what the marked clips have
//! in common, with an earlier clip's values in grey where they are suggested.

use super::{ClipRow, Edit, Logbook, Pane, SaveState, Typing};
use crate::cliplog::{clip_name, ClipLog, Field, Kind, Movement, Note, Size, SlowMotion, Value};
use crate::tui::input::{text_box, Focus};
use crate::tui::look;
use crate::tui::widgets::{bold, chosen, dim, good, needs_look, needs_look_rows, pane, wrap};
use crate::util::cut;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// The labels' column.
const LABEL: usize = 14;
const DIFFERS: &str = "(differs per clip)";

/// The pane's two shapes: the 120 columns of the smallest screen, or more.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Wide,
    Narrow,
}

impl Shape {
    fn of(self, wide: &str, narrow: &str) -> String {
        if self == Shape::Wide { wide } else { narrow }.to_string()
    }
}

/// `★★★★☆`, or five empty stars.
pub fn stars(r: Option<u8>) -> String {
    (1..=5).map(|i| if r.is_some_and(|r| i <= r) { look::STAR } else { look::NO_STAR }).collect()
}

/// Draw the pane; returns the row its lists open under.
pub(super) fn draw(f: &mut Frame, area: Rect, l: &Logbook) {
    let w = area.width.saturating_sub(4) as usize;
    let room = area.height.saturating_sub(2) as usize;
    let shape = if w >= 90 { Shape::Wide } else { Shape::Narrow };
    let saved = save_state(l, w);
    let mut lines = Vec::new();
    if l.clip().is_none() {
        lines.push(Line::styled("Pick a mag, then a clip.", dim()));
    } else {
        let c = Clip::of(l);
        heading(&mut lines, l, &c, w, LABEL);
        shot(&mut lines, l, &c, shape);
        gap(&mut lines, shape);
        subjects(&mut lines, l, &c, shape);
        description(&mut lines, l, w);
        extras(&mut lines, l, &c, shape);
        gap(&mut lines, shape);
        // The rest is the notes', above the message and the save state.
        let left = room.saturating_sub(lines.len() + 1 + saved.len());
        notes(&mut lines, l, w, left);
    }
    while lines.len() + 1 + saved.len() < room {
        lines.push(Line::raw(""));
    }
    lines.push(message(l));
    lines.extend(saved);
    let block = pane("Clip", l.pane == Pane::Form).padding(ratatui::widgets::Padding::horizontal(1));
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// The save state at the pane's foot: one line, or the whole reason of a failure.
pub(super) fn save_state(l: &Logbook, w: usize) -> Vec<Line<'static>> {
    let (text, style) = match &l.save {
        SaveState::Saved => ("saved ✓ as you go · Ctrl+Z undoes the last change", good()),
        SaveState::Saving if l.leaving => ("saving … then back to the dashboard", dim()),
        SaveState::Saving => ("saving …", dim()),
        SaveState::Kept => ("kept on this client · sent when the server answers", Style::default()),
        SaveState::Failed(e) => return needs_look_rows(e, w),
    };
    wrap(text, w).into_iter().map(|t| Line::styled(t, style)).collect()
}

/// What the pane shows: the logging, and what an earlier clip suggests for it.
pub(super) struct Clip {
    pub(super) log: ClipLog,
    pub(super) suggested: Vec<Value>,
}

impl Clip {
    pub(super) fn of(l: &Logbook) -> Clip {
        Clip { log: l.shown(), suggested: l.suggested().map(|(_, v)| v).unwrap_or_default() }
    }

    /// The logging with what is suggested taken.
    fn accepted(&self) -> ClipLog {
        let mut log = self.log.clone();
        self.suggested.iter().for_each(|v| log.set(v.clone()));
        log
    }

    /// A field's value to show, and whether it is only suggested.
    pub(super) fn value(&self, f: Field) -> (Value, Style) {
        match self.suggested.iter().find(|v| v.field() == f) {
            Some(v) => (v.clone(), dim().add_modifier(Modifier::ITALIC)),
            None => (self.log.value(f), bold()),
        }
    }
}

fn gap(lines: &mut Vec<Line<'static>>, shape: Shape) {
    if shape == Shape::Wide {
        lines.push(Line::raw(""));
    }
}

/// A field's label, marked when it is the selected one.
fn label(l: &Logbook, f: Field, text: &str) -> Span<'static> {
    let on = l.pane == Pane::Form && l.field == f;
    let style = if on { chosen() } else { Style::default() };
    Span::styled(format!("{text:<LABEL$}"), style)
}

/// The value's text. One that is only suggested is in brackets: `(Wide?)` is not saved.
pub(super) fn shown(c: &Clip, f: Field, text: String) -> String {
    match c.suggested.iter().any(|v| v.field() == f) {
        _ if text.is_empty() => "—".to_string(),
        true => format!("({text}?)"),
        false => text,
    }
}

/// A field's line: its label, its value, a hint.
fn row(l: &Logbook, f: Field, text: &str, (value, style): (String, Style), hint: String) -> Line<'static> {
    let hint = hint_for(l, hint);
    let shown = if l.differs(f) { Span::styled(DIFFERS, dim()) } else { Span::styled(value, style) };
    Line::from(vec![label(l, f, text), shown, Span::styled(format!("   {hint}"), dim())])
}

/// A key hint, or nothing while another logger has the mag: a change would be refused.
pub(super) fn hint_for(l: &Logbook, hint: String) -> String {
    if l.taken().is_some() {
        return String::new();
    }
    hint
}

/// What is shown and its name, or what is marked and their names.
pub(super) fn heading(lines: &mut Vec<Line<'static>>, l: &Logbook, c: &Clip, w: usize, label: usize) {
    let of = l.targets();
    let logged = |c: &ClipRow| c.saved.is_logged();
    let (left, right, style) = match (of.first(), of.last(), l.clip()) {
        (Some(a), Some(b), _) if !l.marked.is_empty() => {
            let marked = crate::util::count(of.len(), l.kind().word());
            // "001 to 006" only for a run without gaps.
            let which = match (of.len(), b.number - a.number + 1 == of.len() as i64) {
                (1, _) => format!(" · {:03}", a.number),
                (2, _) => format!(" · {:03} and {:03}", a.number, b.number),
                (_, true) => format!(" · {:03} to {:03}", a.number, b.number),
                _ => String::new(),
            };
            (format!("{marked} marked{which}"), "◆ marked", good())
        }
        (.., Some(now)) => {
            let left = match now.kind() {
                Kind::Photo => l.photo_heading(),
                Kind::Video => {
                    let file = now.rel.rsplit('/').next().unwrap_or(&now.rel);
                    format!("Clip {:03} · {file} · {}", now.number, now.info)
                }
            };
            // Of a closed burst: all of it.
            match if of.is_empty() { logged(now) } else { of.iter().all(|c| logged(c)) } {
                true => (left, "✓ logged", good()),
                false => (left, "○ not logged", dim()),
            }
        }
        _ => return,
    };
    let room = w.saturating_sub(right.chars().count() + 1);
    let left = cut(&left, room);
    lines.push(Line::from(vec![Span::raw(format!("{left:<room$} ")), Span::styled(right, style)]));
    lines.push(Line::raw(cut(&format!("{:<label$}{}", "Name", name_text(l, c)), w)));
}

/// The name now, and the one it gets: `Clip_014  → Wildlife_Lion_Wide_014 when accepted`.
pub(super) fn name_text(l: &Logbook, c: &Clip) -> String {
    let of = l.targets();
    let (Some(first), Some(last)) = (of.first().copied().or(l.clip()), of.last().copied().or(l.clip())) else {
        return String::new();
    };
    let mag = l.mag().map(|m| m.mag.clone()).unwrap_or_default();
    let lists = &l.data.lists;
    let now = first.name(&mag, lists);
    if of.len() > 1 && (c.suggested.is_empty() || !l.marked.is_empty()) {
        return format!("{now} … {}", last.name(&mag, lists));
    }
    let then = c.accepted();
    match then.missing() {
        Some(what) => format!("{now} · needs {what}"),
        None if c.log.is_logged() => now,
        None => {
            format!("{now}  → {} when accepted", clip_name(&then, first.kind(), first.number, &mag.location, lists))
        }
    }
}

/// The type and the shot, with their keys.
fn shot(lines: &mut Vec<Line<'static>>, l: &Logbook, c: &Clip, shape: Shape) {
    gap(lines, shape);
    let one = |f: Field| {
        let (v, style) = c.value(f);
        (shown(c, f, l.data.lists.shown(&v).join(" + ")), style)
    };
    lines.push(row(l, Field::Type, "Type *", one(Field::Type), String::new()));
    let keys: Vec<String> = l.kind().types().iter().map(|t| format!("{} {}", t.key(), t.label())).collect();
    let rows = if shape == Shape::Wide { vec![&keys[..]] } else { vec![&keys[..4], &keys[4..]] };
    lines.extend(rows.into_iter().map(|r| Line::styled(hint_for(l, r.join(" · ")), dim())));
    // The size and the movements are one field to the eye, `Tight + Zoom`, and two to set.
    let on = l.pane == Pane::Form && l.field == Field::Movements;
    let moves: Vec<&str> = Movement::ALL.iter().map(|m| m.label()).collect();
    let mut line = row(l, Field::Size, "Shot *", one(Field::Size), String::new());
    line.spans.pop();
    if l.differs(Field::Movements) {
        line.spans.push(Span::styled(" + (movements differ)", dim()));
    } else if !c.value(Field::Movements).0.words().is_empty() {
        let (text, style) = one(Field::Movements);
        line.spans.push(Span::styled(format!(" + {text}"), style));
    }
    let hint = shape.of(&format!("s movements: {}", moves.join(" ")), "s movements");
    let style = if on { chosen() } else { dim() };
    line.spans.extend([Span::raw("   "), Span::styled(hint_for(l, hint), style)]);
    lines.push(line);
    let sizes: Vec<String> = Size::ALL.iter().enumerate().map(|(i, s)| format!("{} {}", i + 1, s.label())).collect();
    lines.push(Line::styled(hint_for(l, sizes.join(" · ")), dim()));
}

/// People, animals and the location.
fn subjects(lines: &mut Vec<Line<'static>>, l: &Logbook, c: &Clip, shape: Shape) {
    let chips = |f: Field| {
        let (v, style) = c.value(f);
        (shown(c, f, l.data.lists.shown(&v).join(", ")), style)
    };
    let hint = shape.of("h picks · needed for Interview and Presenter", "h · for Interview, Presenter");
    lines.push(row(l, Field::People, "People", chips(Field::People), hint));
    lines.push(row(
        l,
        Field::Animals,
        "Animals",
        chips(Field::Animals),
        l.offered_line().unwrap_or_else(|| shape.of("a picks · needed for Wildlife", "a · for Wildlife")),
    ));
    let of_mag = l.mag().map(|m| m.mag.location.clone()).unwrap_or_default();
    let (value, hint) = if c.log.location.is_empty() {
        let place = if of_mag.is_empty() { "—".to_string() } else { of_mag };
        ((place, Style::default()), "the mag's · g picks another")
    } else {
        ((c.log.location.clone(), bold()), "g picks another")
    };
    lines.push(row(l, Field::Location, "Location", value, hint.to_string()));
}

/// The description's box: what is typed, or what the clip has.
fn description(lines: &mut Vec<Line<'static>>, l: &Logbook, w: usize) {
    let bw = w.saturating_sub(LABEL);
    let boxed = match &l.edit {
        Some(Edit { what: Typing::Description, input, .. }) => {
            text_box(&input.with_cursor(bw.saturating_sub(4)), "", bw, Focus::On)
        }
        _ if l.differs(Field::Description) => text_box("", DIFFERS, bw, Focus::Off),
        _ => text_box(&l.shown().description, &hint_for(l, "short free text · d".into()), bw, Focus::Off),
    };
    for (i, line) in boxed.into_iter().enumerate() {
        let head = if i == 0 { label(l, Field::Description, "Description") } else { Span::raw(" ".repeat(LABEL)) };
        let mut spans = vec![head];
        spans.extend(line.spans.into_iter().map(|s| s.patch_style(line.style)));
        lines.push(Line::from(spans));
    }
}

/// The rating and the slow motion.
fn extras(lines: &mut Vec<Line<'static>>, l: &Logbook, c: &Clip, shape: Shape) {
    let value = (stars(c.log.rating), Style::default());
    lines.push(row(l, Field::Rating, "Rating", value, "r then 1-5".into()));
    let Some(first) = l.targets().first().copied() else { return };
    let tick = if first.is_slow() { "[x]" } else { "[ ]" };
    let how = match (first.saved.slow_motion, &first.rates) {
        (SlowMotion::Auto, (Some(rec), Some(play))) => shape.of(
            &format!("automatic · recorded {rec} fps, playback {play} fps"),
            &format!("automatic · {rec} fps at {play}"),
        ),
        (SlowMotion::Auto, _) => shape.of("automatic · recorded frame rate not known", "recorded rate not known"),
        _ => "set by the logger".to_string(),
    };
    let value = (format!("{tick} {how}"), Style::default());
    lines.push(row(l, Field::SlowMotion, "Slow motion", value, shape.of("z on, off or automatic", "z changes it")));
}

/// The clip's notes, the latest ones that fit.
fn notes(lines: &mut Vec<Line<'static>>, l: &Logbook, w: usize, room: usize) {
    let all: Vec<&Note> = l.targets().iter().flat_map(|c| &c.notes).collect();
    let empty = all.is_empty().then(|| Line::styled("none · x adds one", dim()));
    let start = all.len().saturating_sub(room.max(1));
    let texts = all[start..].iter().map(|n| Line::raw(cut(&note_text(n), w.saturating_sub(LABEL))));
    for (i, line) in empty.into_iter().chain(texts).enumerate() {
        let head = if i == 0 { "Notes" } else { "" };
        let mut spans = vec![Span::raw(format!("{head:<LABEL$}"))];
        spans.extend(line.spans.into_iter().map(|s| s.patch_style(line.style)));
        lines.push(Line::from(spans));
    }
}

/// `27 Nov 2026 18:02  field-1  Ranger is not on the people list`.
pub(super) fn note_text(n: &Note) -> String {
    let at = crate::time::stored_when(&n.at);
    format!("{at}  {}  {}", n.by, n.text)
}

/// The line above the save state: what the last key said, the marks, or the suggestion.
pub(super) fn message(l: &Logbook) -> Line<'static> {
    if let Some(n) = &l.note {
        return needs_look(n.clone());
    }
    if l.edit.is_some() {
        return Line::styled("Enter saves it · Esc stops", good());
    }
    if !l.marked.is_empty() {
        return Line::styled(marks(l), good());
    }
    match l.suggested() {
        _ if l.taken().is_some() => Line::styled("You can read the logging and add a note (x)", dim()),
        Some((n, _)) => {
            Line::styled(format!("In brackets: from {} {n:03}, not saved · Enter keeps them", l.kind().word()), dim())
        }
        None if l.clip().is_some_and(|c| c.saved.is_logged()) && l.logged() < l.open.clips.len() => {
            let keys = if l.pane == Pane::Clips { "Enter or n" } else { "n" };
            Line::styled(format!("Logged · {keys} goes to the next unlogged {}", l.kind().word()), dim())
        }
        None => Line::raw(""),
    }
}

/// What the next value goes to while something is marked: only the kind under the cursor.
fn marks(l: &Logbook) -> String {
    let marked = |k: Kind| l.open.clips.iter().filter(|c| c.kind() == k && l.marked.contains(&c.id)).count();
    let other = if l.kind() == Kind::Photo { Kind::Video } else { Kind::Photo };
    let say = |k: Kind| crate::util::count(marked(k), k.word());
    match (marked(l.kind()), marked(other)) {
        (n, 0) => format!("The next value goes to all {n} marked {}s · Esc unmarks", l.kind().word()),
        (0, _) => format!("{} marked: go to one of them to set a value · Esc unmarks", say(other)),
        _ => format!("{} marked; {} left as they are · Esc unmarks", say(l.kind()), say(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn a_note_goes_to_the_clip_or_from_the_mags_pane_to_the_mag() {
        let mut a = logging();
        a.log.open.clips[0].notes = vec![Note { at: "x".into(), by: "field-1".into(), text: "wind".into() }];
        assert!(both(&a)[0].contains("x  field-1  wind"), "{}", both(&a)[0]);
        press(&mut a, &[ch('x')]);
        press(&mut a, &typed("who is this?"));
        let r = sent(&press(&mut a, &[key(KeyCode::Enter)]));
        let b = r[0].logging().unwrap();
        assert_eq!(
            (r[0].action, b.items.clone(), b.text.as_str()),
            (RequestAction::NoteAdd, vec![clip_id(1)], "who is this?")
        );
        a.log.pane = Pane::Mags;
        press(&mut a, &[ch('x')]);
        press(&mut a, &typed("rain"));
        let r = sent(&press(&mut a, &[key(KeyCode::Enter)]));
        assert_eq!((r[0].logging().unwrap().mag.as_str(), r[0].logging().unwrap().items.len()), (MAG, 0));
        assert!(press(&mut a, &[ch('x'), key(KeyCode::Enter)]).is_empty(), "an empty note is none");
    }
}
