//! A photo on the Logging screen (docs/mockups/logging-photos.md): its picture over its
//! fields, and the picture on the whole screen (`Space`). It has fewer fields than a clip, so
//! the picture gets the room.

use super::form::{self, stars, Clip};
use super::player::Proxy;
use super::{Edit, Logbook, Pane, SaveState, Typing};
use crate::cliplog::{Field, Kind, Size, Subject, Value};
use crate::mag::store::ProxyStatus;
use crate::tui::input::text_box;
use crate::tui::picture::Drawn;
use crate::tui::widgets::{centered, chosen, dim, needs_look_rows, pane};
use crate::util::{count, cut};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Padding, Paragraph};
use ratatui::Frame;

/// The labels' column, and the value's before its keys.
const LABEL: usize = 12;
const VALUE: usize = 11;
/// The fields' rows, with the message and the save state: on the wide screen and the smallest.
const ROWS: [u16; 2] = [10, 11];

/// The right side of the screen under the mag's facts.
pub(super) fn draw(f: &mut Frame, area: Rect, l: &Logbook) {
    let wide = area.width >= 94;
    let rows = ROWS[usize::from(!wide)] + 2;
    let [picture, fields] = Layout::vertical([Constraint::Fill(1), Constraint::Length(rows)]).areas(area);
    picture_pane(f, picture, l);
    fields_pane(f, fields, l);
}

/// The picture, or why there is none.
fn draw_picture(f: &mut Frame, area: Rect, l: &Logbook) {
    let none = match (l.picture.is_here(), &l.deck.proxy) {
        (true, _) if l.picture.draw(f, area) != Drawn::Cannot => return,
        (true, _) => "no preview: its file cannot be read".to_string(),
        (false, Proxy::Coming | Proxy::Here) => "fetching the preview …".into(),
        (false, Proxy::Stuck(why)) => format!("the preview is not here: {why}"),
        (false, Proxy::None) => match l.clip().map(|c| c.proxy) {
            Some(ProxyStatus::Pending) => "the preview is being made".into(),
            Some(ProxyStatus::Failed) => "no preview: it could not be made".into(),
            _ => "no preview".into(),
        },
    };
    let text = Line::styled(cut(&none, area.width as usize), dim()).centered();
    f.render_widget(Paragraph::new(text), centered(area, area.width, 1));
}

fn picture_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let block = pane("Picture", false).padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [picture, foot] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    draw_picture(f, picture, l);
    let Some(c) = l.clip() else { return };
    let w = inner.width as usize;
    let hint = if w >= 90 { "Space  the whole screen" } else { "Space  larger" };
    let room = w.saturating_sub(hint.chars().count() + 1);
    let facts = cut(&format!("{} · {}", file_name(&c.rel), c.info), room);
    f.render_widget(Line::styled(format!("{facts:<room$} {hint}"), dim()), foot);
}

/// `DSC_0142`: the RAW and the JPEG of a pair have the same.
fn file_name(rel: &str) -> &str {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// The photo on the whole screen, with its name and the last message under it.
pub(super) fn closer(f: &mut Frame, area: Rect, l: &Logbook) {
    let (Some(c), burst) = (l.clip(), l.burst()) else { return };
    let of_burst = (!burst.is_empty()).then(|| l.burst_name(&burst));
    let title = of_burst.clone().unwrap_or_else(|| "Photo".into());
    let block = pane(&title, true).padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [picture, foot] = Layout::vertical([Constraint::Fill(1), Constraint::Length(2)]).areas(inner);
    draw_picture(f, picture, l);
    let w = inner.width as usize;
    let mut facts = vec![form::name_text(l, &Clip::of(l))];
    if let (Some(name), Some(at)) = (of_burst, burst.iter().position(|i| *i == l.csel)) {
        facts.push(format!("photo {} of {} in {}", at + 1, burst.len(), name.to_lowercase()));
    }
    facts.push(stars(c.saved.rating));
    // The first line already says what Enter keeps.
    let suggests = l.note.is_none() && l.marked.is_empty() && l.taken().is_none() && l.suggested().is_some();
    let says = match &l.save {
        SaveState::Failed(e) => needs_look_rows(e, w).into_iter().next(),
        _ => Some(form::message(l)).filter(|_| !suggests),
    };
    let lines: Vec<Line> = std::iter::once(Line::raw(cut(&facts.join("  ·  "), w))).chain(says).collect();
    f.render_widget(Paragraph::new(lines), foot);
}

impl Logbook {
    /// `Burst 015-032`.
    pub(super) fn burst_name(&self, photos: &[usize]) -> String {
        let number = |i: Option<&usize>| i.map_or(0, |i| self.open.clips[*i].number);
        format!("Burst {:03}-{:03}", number(photos.first()), number(photos.last()))
    }

    /// The heading of the pane for what is not marked: `Photo 014 · 27 Nov 2026 06:41:12`, or
    /// the closed burst.
    pub(super) fn photo_heading(&self) -> String {
        let on = self.under_cursor();
        let Some(c) = on.first().map(|i| &self.open.clips[*i]) else { return String::new() };
        let mut parts = match on.len() {
            1 => vec![format!("Photo {:03}", c.number)],
            n => vec![self.burst_name(&on), count(n, "photo")],
        };
        let taken = c.photo.as_ref().map(|p| crate::time::camera_when(&p.taken_at)).unwrap_or_default();
        parts.extend(Some(taken).filter(|t| !t.is_empty()));
        parts.join(" · ")
    }
}

/// One field: its label, its value and its keys, in `w` characters.
struct Cell {
    field: Field,
    label: &'static str,
    value: (String, Style),
    hint: String,
}

impl Cell {
    fn of(l: &Logbook, c: &Clip, field: Field, label: &'static str, hint: String) -> Cell {
        let (v, style) = c.value(field);
        Cell { field, label, value: (form::shown(c, field, l.data.lists.shown(&v).join(", ")), style), hint }
    }

    fn spans(self, l: &Logbook, w: usize, value_width: usize) -> Vec<Span<'static>> {
        let on = l.pane == Pane::Form && l.field == self.field;
        let label = Span::styled(format!("{:<LABEL$}", self.label), if on { chosen() } else { Style::default() });
        let room = w.saturating_sub(LABEL + 1);
        let (text, style) = if l.differs(self.field) { ("(differs)".into(), dim()) } else { self.value };
        let value = format!("{:<value_width$}", cut(&text, room));
        let left = room.saturating_sub(value.chars().count());
        let hint = format!("{:<left$} ", cut(&form::hint_for(l, format!("  {}", self.hint)), left));
        vec![label, Span::styled(value, style), Span::styled(hint, dim())]
    }
}

/// The type and the size with the keys they have, over two rows where one is too short.
fn choices(l: &Logbook, c: &Clip, w: usize) -> Vec<Line<'static>> {
    let types: Vec<String> = Kind::Photo.types().iter().map(|t| format!("{} {}", t.key(), t.label())).collect();
    let sizes: Vec<String> = Size::ALL.iter().enumerate().map(|(i, s)| format!("{} {}", i + 1, s.label())).collect();
    let mut lines = Vec::new();
    for (field, label, keys, first) in [(Field::Type, "Type *", types, 3), (Field::Size, "Size *", sizes, 4)] {
        let first = if w >= 90 { keys.len() } else { first };
        lines.push(Line::from(Cell::of(l, c, field, label, keys[..first].join(" · ")).spans(l, w, VALUE)));
        if first < keys.len() {
            let more = form::hint_for(l, keys[first..].join(" · "));
            lines.push(Line::styled(format!("{:<1$}{more}", "", LABEL + VALUE + 2), dim()));
        }
    }
    lines
}

fn location(l: &Logbook, c: &Clip, hint: &str) -> Cell {
    if !c.log.location.is_empty() {
        return Cell::of(l, c, Field::Location, "Location", "g another".into());
    }
    let place = l.mag().map(|m| m.mag.location.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| "—".into());
    let value = (place, Style::default());
    Cell { field: Field::Location, label: "Location", value, hint: hint.into() }
}

/// The description, or the text being typed.
fn description(l: &Logbook, c: &Clip, w: usize) -> Line<'static> {
    if let Some(Edit { what: Typing::Description, input, .. }) = &l.edit {
        // The box's own middle row: this pane has no room for its border.
        let [_, typed, _] =
            text_box(&input.with_cursor(w.saturating_sub(LABEL + 4)), "", w - LABEL, crate::tui::input::Focus::On);
        let mut spans = vec![Span::raw(format!("{:<LABEL$}", "Description"))];
        spans.extend(typed.spans);
        return Line::from(spans);
    }
    Line::from(Cell::of(l, c, Field::Description, "Description", "d".into()).spans(l, w, 0))
}

fn note(l: &Logbook, w: usize) -> Vec<Span<'static>> {
    let last = l.targets().iter().flat_map(|c| &c.notes).last().map(form::note_text);
    let text = match last {
        Some(n) => Span::raw(cut(&n, w.saturating_sub(LABEL))),
        None => Span::styled(form::hint_for(l, "—  x adds one".into()), dim()),
    };
    vec![Span::raw(format!("{:<LABEL$}", "Notes")), text]
}

fn fields_pane(f: &mut Frame, area: Rect, l: &Logbook) {
    let block = pane("Photo", l.pane == Pane::Form).padding(Padding::horizontal(1));
    let (w, room) = (block.inner(area).width as usize, block.inner(area).height as usize);
    let c = Clip::of(l);
    let wide = w >= 90;
    let mut lines = Vec::new();
    form::heading(&mut lines, l, &c, w, LABEL);
    lines.extend(choices(l, &c, w));
    let left = w * 11 / 20;
    let two = |a: Cell, b: Vec<Span<'static>>| Line::from([a.spans(l, left - 1, 0), vec![Span::raw(" ")], b].concat());
    let animals =
        l.offered_line().unwrap_or_else(|| if wide { "a · needed for Wildlife" } else { "a · Wildlife" }.into());
    lines.push(two(
        Cell::of(l, &c, Field::Animals, "Animals", animals),
        Cell::of(l, &c, Field::People, "People", if wide { "h · for Portrait" } else { "h · Portrait" }.into()).spans(
            l,
            w - left,
            0,
        ),
    ));
    let rating = (stars(c.log.rating), Style::default());
    let rating = Cell { field: Field::Rating, label: "Rating", value: rating, hint: "r then 1-5".into() };
    lines.push(two(location(l, &c, if wide { "g · the mag's" } else { "g · mag's" }), rating.spans(l, w - left, 0)));
    if wide || l.edit.is_some() {
        lines.push(description(l, &c, w));
    } else {
        lines.push(two(Cell::of(l, &c, Field::Description, "Description", "d".into()), note(l, w - left)));
    }
    if wide {
        lines.push(Line::from(note(l, w)));
    }
    let saved = form::save_state(l, w);
    lines.truncate(room.saturating_sub(1 + saved.len()));
    lines.push(form::message(l));
    lines.extend(saved);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

/// The keys' line on a photo: what it, a burst or the marked ones still need, then what there
/// is besides.
pub(super) fn keys(l: &Logbook) -> String {
    let of = l.targets();
    let log = of.iter().map(|c| &c.saved).find(|s| !s.is_logged()).cloned().unwrap_or_else(|| l.shown());
    let suggested = l.suggested().map(|(_, v)| v).unwrap_or_default();
    let mut taken = log.clone();
    suggested.iter().for_each(|v| taken.set(v.clone()));
    let types = || Kind::Photo.types().iter().map(|t| t.key().to_string()).collect::<Vec<_>>().join(" ");
    let words = |v: &Value| l.data.lists.shown(v);
    let first = if !suggested.is_empty() && taken.is_logged() {
        let all: Vec<String> = suggested.iter().flat_map(words).collect();
        format!("Enter keeps {} · or a type: {}", all.join(", "), types())
    } else if log.kind.is_none() {
        format!("Type: {}", types())
    } else if log.size.is_none() {
        "Size: 1 extreme wide to 5 extreme close".into()
    } else if log.missing().is_some() {
        if log.people.is_empty() && log.kind.is_some_and(|k| k.subject() == Subject::Person) {
            "h who is in it"
        } else {
            "a which animal"
        }
        .into()
    } else if l.marked.is_empty() {
        "Enter next photo · r rating".into()
    } else {
        "r rating · m mark · Esc takes the marks away".into()
    };
    let burst = if !l.burst().is_empty() && !l.inside { " · → opens the burst" } else { "" };
    match l.closer {
        true => format!("{first} · ← → the photo before, after · Space back"),
        false => format!("{first}{burst} · Space look closer"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn a_photo_shows_its_fields_and_why_there_is_no_picture() {
        let mut a = photos();
        for (proxy, says) in [
            (Proxy::Coming, "fetching the preview"),
            (Proxy::Stuck("the server does not answer".into()), "the preview is not here: the server does not"),
            (Proxy::None, "no preview"),
        ] {
            a.log.deck.proxy = proxy;
            for s in both(&a) {
                assert!(s.contains(says) && s.contains(" Picture ") && s.contains("RAW + JPEG"), "{s}");
                assert!(s.contains("Photo 002 · 27 Nov 2026") && s.contains(" h · ") && s.contains("mag's  "), "{s}");
                assert!(!s.contains("Slow motion") && !s.contains("Movements"), "{s}");
            }
        }
    }
}
