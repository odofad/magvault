//! Drawing the Library screen (docs/mockups/library.md): Projects, Mags (two lines each:
//! the name and state, then frame rates and the logged count), Clips (read-only) and the
//! selected mag's Details, with the project's strip under them.

use super::{Library, Pane};
use crate::cliplog::Kind;
use crate::library::source::MagDetail;
use crate::library::store::{ExportState, Since};
use crate::mag::store::MagStatus;
use crate::tui::input::{text_box, Focus};
use crate::tui::look::DONE;
use crate::tui::widgets::{
    accent, bad, cut, cut_left, dim, good, key_words, needs_look, needs_look_rows, pane, popup_frame, sel, wrap,
    wrap_line,
};
use crate::util::number;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// How much the screen shows (the `d` key): technical details are ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Plain,
    Tech,
}

/// Who looks: the admin's keys (export, sort) are shown to the admin only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    Admin,
    Producer,
}

pub fn draw(f: &mut Frame, area: Rect, l: &Library, (detail, viewer): (Detail, Viewer)) {
    let wide = area.width >= 150;
    let [body, strip] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let [projects, mags, clips, right] = Layout::horizontal([
        Constraint::Length(if wide { 28 } else { 24 }),
        Constraint::Fill(1),
        Constraint::Length(if wide { 34 } else { 24 }),
        Constraint::Length(if wide { 48 } else { 38 }),
    ])
    .areas(body);
    projects_pane(f, projects, l);
    match &l.search {
        Some(s) => search_pane(f, mags, l, s),
        None => mags_pane(f, mags, l, detail),
    }
    clips_pane(f, clips, l);
    details_pane(f, right, l, detail, viewer);
    let [warm, cold, pulling, missing] = l.strip();
    let project = l.project().map(project_name).unwrap_or_default();
    let text = format!(
        " {project}: {}   warm {warm}   cold {cold}   coming back {pulling}",
        crate::util::count(l.mags.len(), "mag")
    );
    let mut spans = vec![Span::raw(text)];
    if missing > 0 {
        spans.push(Span::raw("   "));
        spans.extend(needs_look(format!("missing {missing}")).spans);
    }
    let marked = l.marks().len();
    if marked > 0 {
        let s = if marked == 1 { "" } else { "s" };
        spans.push(Span::styled(format!("   {marked} mag{s} selected"), good()));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), strip);
    if let Some(n) = &l.naming {
        naming(f, area, l, &n.what, &n.input.with_cursor(44));
    }
    if let Some(p) = &l.picker {
        picker(f, area, l, p);
    }
}

/// `m` / `c`: the projects the mag may go to, filtered as typed.
fn picker(f: &mut Frame, area: Rect, l: &Library, p: &super::Picker) {
    let verb = match p.sort {
        super::Sort::Move => "Move",
        super::Sort::Copy => "Copy",
    };
    let mut lines = vec![Line::raw(""), Line::raw(format!("  {verb} {} to:", cut(&p.name, 46)))];
    lines.extend(text_box(&p.filter.with_cursor(40), "filter", 50, Focus::On).map(|line| {
        let mut spans = vec![Span::raw("  ")];
        spans.extend(line.spans);
        Line::from(spans).style(line.style)
    }));
    let targets = l.targets();
    for i in window(targets.len(), p.sel, 10) {
        lines.push(Line::raw(format!("  {}{}", sel(i == p.sel), cut(&project_name(targets[i]), 50))));
    }
    if targets.is_empty() {
        lines.push(Line::styled("  no open project matches", dim()));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled("  Open projects. One from the field is answered first,", dim()));
    lines.push(Line::styled("  on the Projects screen.", dim()));
    lines.push(key_words("  type to filter · ↑↓ pick · Enter ask · Esc cancel"));
    popup_frame(f, area, "Project", lines, 60);
}

/// A mag's word on this screen: `warm & cold` for a cold mag still on the server, `missing`
/// for one that should be there and is not (`magvault reconcile` says more).
fn mag_word(l: &Library, id: &str, s: MagStatus) -> (&'static str, Style) {
    if s == MagStatus::Cold && l.hot.contains(id) {
        return ("warm & cold", dim());
    }
    if s == MagStatus::Online && l.missing.contains(id) {
        return ("missing", bad());
    }
    state_word(s)
}

/// `warm` / `cold` / `pulling` (other states as stored).
pub fn state_word(s: MagStatus) -> (&'static str, Style) {
    match s {
        MagStatus::Online => ("warm", dim()),
        MagStatus::Cold => ("cold", dim()),
        MagStatus::Pulling => ("coming back", accent()),
        other => (other.as_str(), dim()),
    }
}

/// The rows of a list that fit `rows`, scrolled so `at` is shown.
fn window(len: usize, at: usize, rows: usize) -> std::ops::Range<usize> {
    let start = at.saturating_sub(rows.saturating_sub(1));
    start..(start + rows).min(len)
}

/// The lines of a pane, padded so its last lines (the legend) sit at the bottom.
fn with_legend(mut lines: Vec<Line<'static>>, legend: &[&str], area: Rect) -> Vec<Line<'static>> {
    let room = area.height.saturating_sub(2) as usize;
    while lines.len() + legend.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(legend.iter().map(|t| key_words(&format!(" {t}"))));
    lines
}

fn projects_pane(f: &mut Frame, area: Rect, l: &Library) {
    let row = |p: &crate::library::rows::LibProject| crate::tui::projects::Row {
        name: project_name(p),
        kind: p.kind,
        status: p.status,
        mags: l.counts.get(&p.id).copied().unwrap_or(0),
        asks: String::new(),
    };
    let rows: Vec<_> = l.projects.iter().map(row).collect();
    let focus = l.pane() == Pane::Projects && l.search.is_none();
    crate::tui::projects::draw(f, area, pane("Projects", focus), &rows, l.psel, "no projects");
}

fn project_name(p: &crate::library::rows::LibProject) -> String {
    crate::tui::projects::on_screen(&p.id, &p.name)
}

/// A mag folder name without its UUID (`<day>_<location>_<camera>_<kind>`); an old
/// `<day>_<uuid>` name, or one that is not a mag folder's, as it is.
fn folder_head(folder: &str) -> String {
    match crate::shared::rules::mag_folder(folder) {
        Some(f) if f.location.is_some() => folder[..folder.len() - f.uuid.len() - 1].to_string(),
        _ => folder.to_string(),
    }
}

/// A folder name in rows of at most `w`, broken after a `_` where it can be, then after a
/// `-` (a UUID wider than the pane), then anywhere.
fn folder_rows(folder: &str, w: usize) -> Vec<String> {
    let w = w.max(1);
    let mut rows: Vec<String> = vec![String::new()];
    let fits = |s: &str| s.chars().count() <= w;
    for part in folder.split_inclusive('_') {
        let pieces: Vec<&str> = if fits(part) { vec![part] } else { part.split_inclusive('-').collect() };
        // A part broken in pieces starts its own row, so a UUID reads in two halves.
        if pieces.len() > 1 && rows.last().is_some_and(|r| !r.is_empty()) {
            rows.push(String::new());
        }
        for piece in pieces {
            let last = rows.last_mut().expect("never empty");
            if !last.is_empty() && last.chars().count() + piece.chars().count() > w {
                rows.push(String::new());
            }
            for ch in piece.chars() {
                if rows.last().is_some_and(|r| r.chars().count() >= w) {
                    rows.push(String::new());
                }
                rows.last_mut().expect("never empty").push(ch);
            }
        }
    }
    rows
}

/// A mag's frame rates and logged count: `25, 50 fps · 2/3 logged`; a photo has no rate.
fn facts_line(l: &Library, id: &str) -> String {
    let Some(f) = l.facts.get(id) else { return String::new() };
    if f.held().kind() == Kind::Photo {
        return format!("photos · {}/{} logged", number(f.logged), number(f.clips));
    }
    let fps = crate::cliplog::view::rate_labels(f.fps.iter().map(String::as_str));
    let fps = if fps.is_empty() { "fps ?".to_string() } else { format!("{} fps", fps.join(", ")) };
    format!("{fps} · {}/{} logged", f.logged, f.clips)
}

fn mags_pane(f: &mut Frame, area: Rect, l: &Library, detail: Detail) {
    let w = area.width.saturating_sub(4) as usize;
    let rows = (area.height.saturating_sub(7) / 2) as usize;
    let mut lines = vec![Line::raw("")];
    for i in window(l.mags.len(), l.msel, rows) {
        let m = &l.mags[i];
        let (word, style) = mag_word(l, &m.id, m.status);
        // A longer word goes nearly up to the border, so that the name keeps its camera.
        let w = if word.len() > "warm".len() { w + 1 } else { w };
        // d: the folder name, fixed for good, without its UUID and cut at its end (the
        // Details pane shows it whole); else the display name without the project, cut in its
        // middle, keeping the mag number.
        let room = w.saturating_sub(word.len() + 3);
        let name = match (detail, l.names.get(&m.id)) {
            (Detail::Tech, _) | (_, None) => cut(&folder_head(&m.folder), room),
            (Detail::Plain, Some(n)) => crate::mag::shown::in_project(n, room),
        };
        let pad = w.saturating_sub(word.len() + 3);
        // Marked (Space): a star beside the cursor.
        let head = match (l.marked.contains(&m.id), i == l.msel) {
            (true, true) => format!("{}*", crate::tui::look::SELECTED),
            (true, false) => " *".into(),
            (false, at) => sel(at).into(),
        };
        lines.push(Line::from(vec![Span::raw(format!("{head}{name:<pad$} ")), Span::styled(word, style)]));
        let (under, style) =
            l.coming(&m.id).map_or_else(|| (facts_line(l, &m.id), dim()), |s| (shorter(s, w - 2), accent()));
        lines.push(Line::styled(format!("  {}", cut(&under, w.saturating_sub(2))), style));
    }
    if l.mags.is_empty() {
        lines.push(Line::styled("  no mags", dim()));
    }
    let legend = ["warm = on the server", "cold = on a zmag only", "warm & cold = both"];
    let lines = with_legend(lines, &legend, area);
    f.render_widget(Paragraph::new(lines).block(pane("Mags", l.pane() == Pane::Mags)), area);
}

/// `○ coming back · dock zmag-03 or zmag-07` in a narrow list: what to do is kept, whole.
fn shorter(coming: String, w: usize) -> String {
    if coming.chars().count() <= w {
        return coming;
    }
    coming.replace("coming back · ", "")
}

/// `/`: the words, then the mags found, two lines each: name and state, then the project and
/// how many clips matched.
fn search_pane(f: &mut Frame, area: Rect, l: &Library, s: &super::Search) {
    let w = area.width.saturating_sub(4) as usize;
    let mut lines = vec![Line::raw("")];
    let typed = if s.typing { s.input.with_cursor(w.saturating_sub(6)) } else { s.input.text().to_string() };
    let focus = if s.typing { Focus::On } else { Focus::Off };
    lines.extend(text_box(&typed, "words", w.saturating_sub(2).min(60), focus).map(|line| {
        let mut spans = vec![Span::raw(" ")];
        spans.extend(line.spans);
        Line::from(spans).style(line.style)
    }));
    if s.typing {
        lines.push(key_words("  Enter search · Esc close"));
    } else {
        lines.push(Line::styled(format!("  {mags} found", mags = crate::util::count(s.hits.len(), "mag")), dim()));
        let rows = (area.height.saturating_sub(12) / 2) as usize;
        for i in window(s.hits.len(), s.sel, rows) {
            let h = &s.hits[i];
            let (word, style) = state_word(h.status);
            let room = w.saturating_sub(word.len() + 3);
            let name = crate::mag::shown::in_project(&h.name, room);
            lines.push(Line::from(vec![
                Span::raw(format!("{}{name:<room$} ", sel(i == s.sel))),
                Span::styled(word, style),
            ]));
            let project = l.projects.iter().find(|p| p.id == h.project_id).map(project_name).unwrap_or_default();
            let what = format!("{project} · {}/{} {}", h.matched, h.held.all(), h.held.name());
            lines.push(Line::styled(format!("  {}", cut(&what, w.saturating_sub(2))), dim()));
        }
        if s.hits.is_empty() {
            lines.push(Line::styled("  no match for every word", dim()));
        }
    }
    let legend = ["words ANDed: logging, mag names,", "camera, place, project", "Enter open · / words · Esc close"];
    let lines = with_legend(lines, &legend, area);
    f.render_widget(Paragraph::new(lines).block(pane("Search", true)), area);
}

fn clips_pane(f: &mut Frame, area: Rect, l: &Library) {
    let w = area.width.saturating_sub(5) as usize;
    let rows = area.height.saturating_sub(5) as usize;
    let mut lines = vec![Line::raw("")];
    for i in window(l.clips.len(), l.csel, rows) {
        let c = &l.clips[i];
        // A deep path keeps its file name: `…STREAM/00000.MTS`.
        lines.push(Line::raw(format!("{} {}", sel(i == l.csel), cut_left(&c.rel, w))));
    }
    if l.clips.is_empty() {
        lines.push(Line::styled("  no clips", dim()));
    }
    let lines = with_legend(lines, &["read-only: mags are", "exported whole"], area);
    let of = l.mag().and_then(|m| l.facts.get(&m.id)).map(|f| f.held()).unwrap_or_default();
    let title = if of.kind() == Kind::Photo { "Photos" } else { "Clips" };
    f.render_widget(Paragraph::new(lines).block(pane(title, l.pane() == Pane::Clips)), area);
}

/// `label  value`, the value cut to the pane.
fn field(label: &str, value: &str, w: usize) -> Line<'static> {
    Line::from(vec![Span::styled(format!(" {label:<10}"), dim()), Span::raw(cut(value, w.saturating_sub(12)))])
}

/// The selected mag: its state, camera, day, place, frame rates, clips, size, the exports it
/// is on and its folder; then the selected clip.
fn details_pane(f: &mut Frame, area: Rect, l: &Library, detail: Detail, viewer: Viewer) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::raw("")];
    match l.shown() {
        Some((m, name)) => {
            lines.push(Line::raw(format!(" {}", crate::mag::shown::fitted(&name, w.saturating_sub(1)))));
            lines.push(Line::raw(""));
            let (word, style) = mag_word(l, &m.id, m.status);
            lines.push(Line::from(vec![Span::styled(format!(" {:<10}", "state"), dim()), Span::styled(word, style)]));
            if let Some(d) = l.detail.as_ref().filter(|d| d.mag.id == m.id) {
                record_lines(&mut lines, l, d, w);
                taken_in_lines(&mut lines, &d.mag, detail, w);
            }
            lines.push(Line::raw(""));
            lines.push(Line::styled(" mag folder", dim()));
            // With the margin of the other lines: a UUID wider than that breaks after a `-`.
            let rows = folder_rows(&m.folder, w.saturating_sub(1)).into_iter();
            lines.extend(rows.map(|r| Line::raw(format!(" {r}"))));
            if detail == Detail::Tech {
                // Whole: broken after a `-` where the pane is narrower than the id.
                lines.push(Line::styled(" mag id", dim()));
                let rows = folder_rows(&m.id, w.saturating_sub(1)).into_iter();
                lines.extend(rows.map(|r| Line::styled(format!(" {r}"), dim())));
            }
            if let Some(c) = l.clip() {
                lines.push(Line::raw(""));
                lines.push(Line::raw(format!(" clip  {}", cut_left(&c.rel, w.saturating_sub(7)))));
            }
        }
        None => lines.push(Line::styled(" no mag selected", dim())),
    }
    if let Some(n) = &l.note {
        lines.push(Line::raw(""));
        lines.push(needs_look(cut(&format!(" {n}"), w.saturating_sub(2))));
    }
    if let Some(e) = &l.error {
        lines.push(needs_look(cut(&format!(" {e}"), w.saturating_sub(2))));
    }
    let legend: &[&str] = match viewer {
        Viewer::Admin => &[],
        Viewer::Producer => &["exports and sorting: admin only"],
    };
    let lines = with_legend(lines, legend, area);
    f.render_widget(Paragraph::new(lines).block(pane("Details", l.pane() == Pane::Details)), area);
}

/// Who took the mag in; under the technical details, what its computer said of itself.
fn taken_in_lines(lines: &mut Vec<Line<'static>>, m: &crate::mag::store::Mag, detail: Detail, w: usize) {
    if m.came.is_known() {
        let said = wrap(&m.came.taken_in(), w.saturating_sub(1)).into_iter();
        lines.extend(said.map(|l| Line::raw(format!(" {l}"))));
    }
    if detail == Detail::Tech {
        lines.push(Line::styled(cut(&format!(" copied by {}", m.ingested_by), w), dim()));
    }
}

/// The mag's record: camera, day, place, frame rates, clips, size and the exports it is on.
fn record_lines(lines: &mut Vec<Line<'static>>, l: &Library, d: &MagDetail, w: usize) {
    let camera =
        if d.mag.mixed_cameras { "mixed".to_string() } else { d.mag.camera_profile_id.clone().unwrap_or_default() };
    lines.push(field("camera", &camera, w));
    // One row each: a mag copied with `c` is in several.
    for (i, (p, n)) in d.projects.iter().enumerate() {
        let label = if i > 0 {
            ""
        } else if d.projects.len() > 1 {
            "projects"
        } else {
            "project"
        };
        lines.push(field(label, &format!("{} (Mag {n:02})", crate::tui::words::on_screen(p)), w));
    }
    lines.push(field("shoot day", &crate::time::day_text(&d.mag.shoot_date), w));
    for (label, v) in [("place", &d.mag.facts.location), ("kind", &d.mag.facts.kind)] {
        if !v.is_empty() {
            lines.push(field(label, v, w));
        }
    }
    if let Some(f) = l.facts.get(&d.mag.id) {
        let fps = crate::cliplog::view::rate_labels(f.fps.iter().map(String::as_str));
        if f.held().kind() == Kind::Video {
            lines.push(field("fps", &fps.join(", "), w));
        }
        lines.push(field("holds", &format!("{} ({} logged)", f.held().text(), number(f.logged)), w));
    }
    lines.push(field("size", &format!("{} in {} files", crate::util::human(d.bytes), d.files), w));
    back_lines(lines, l, d, w);
    if d.exports.is_empty() {
        lines.push(field("exports", "none", w));
    }
    for (i, x) in d.exports.iter().enumerate() {
        let (name, word) = (&x.name, x.word());
        let style = match x.state {
            _ if x.since == Since::Changed => bad(),
            _ if x.since == Since::Removed => dim(),
            ExportState::Done => good(),
            ExportState::Failed => bad(),
            ExportState::Pulling => accent(),
            ExportState::Queued | ExportState::Checking | ExportState::Copying => dim(),
        };
        let label = if i == 0 { "exports" } else { "" };
        let pad = w.saturating_sub(12 + word.len() + 1);
        lines.push(Line::from(vec![
            Span::styled(format!(" {label:<10}"), dim()),
            Span::raw(format!("{} ", cut(name, pad))),
            Span::styled(word, style),
        ]));
        if !x.error.is_empty() {
            lines.extend(needs_look_rows(format!("            {}", x.error), w));
        }
    }
}

/// A mag's copies on zmags; for one that is cold, how it comes back, and why it did not the
/// last time.
fn back_lines(lines: &mut Vec<Line<'static>>, l: &Library, d: &MagDetail, w: usize) {
    for (i, (zmag, role, checked)) in d.copies.iter().enumerate() {
        let day = checked.get(..10).map(crate::time::day_text).unwrap_or_default();
        let whole = format!("{zmag} {role} · checked {day}");
        let text = if whole.chars().count() + 12 <= w { whole } else { format!("{DONE} {zmag} · {day}") };
        lines.push(field(if i == 0 { "copies" } else { "" }, &text, w));
    }
    if d.mag.status != MagStatus::Cold {
        return;
    }
    match l.coming(&d.mag.id) {
        Some(coming) => lines.extend(wrap_line(&Line::styled(format!(" {coming}"), accent()), w)),
        None if !d.not_back.is_empty() => {
            lines.extend(needs_look_rows(format!(" not brought back: {}", d.not_back), w));
        }
        None => {}
    }
}

/// `e` / `E`: the export's name.
fn naming(f: &mut Frame, area: Rect, l: &Library, what: &str, typed: &str) {
    let mut lines = vec![
        Line::raw(""),
        Line::raw(format!("  Export {}", cut(what, 48))),
        Line::raw("  whole, as ingested, into a folder in the bins:"),
        Line::styled("  letters, digits, - _ . only", dim()),
    ];
    lines.extend(text_box(typed, "name", 50, Focus::On).map(|line| {
        let mut spans = vec![Span::raw("  ")];
        spans.extend(line.spans);
        Line::from(spans).style(line.style)
    }));
    let open = l.project_exports();
    if !open.is_empty() {
        lines.push(Line::raw("  This project's exports (a name of one adds to it):"));
        let names: Vec<String> =
            open.iter().map(|e| if e.removed { format!("{} (removed)", e.name) } else { e.name.clone() }).collect();
        lines.push(Line::raw(format!("  {}", cut(&names.join(", "), 54))));
    }
    if let Some(n) = &l.note {
        lines.push(needs_look(format!("  {}", cut(n, 52))));
    }
    lines.push(Line::styled("  A cold mag is pulled back from its zmag first.", dim()));
    lines.push(key_words("  Enter export · Esc cancel"));
    popup_frame(f, area, "Export name", lines, 60);
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn screen(l: &Library, w: u16, h: u16) -> String {
        screen_as(l, w, h, Detail::Plain)
    }

    fn screen_as(l: &Library, w: u16, h: u16, detail: Detail) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, f.area(), l, (detail, Viewer::Admin))).unwrap();
        let buf = t.backend().buffer();
        (0..h)
            .map(|y| (0..w).map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" ")).collect::<String>() + "\n")
            .collect()
    }

    #[test]
    fn a_mag_shows_its_day_camera_and_number_and_d_its_folder() {
        let mut l = Library::default();
        fill(&mut l);
        l.names.insert(WARM.into(), "2026_11_27_FieldTests_A7III_Mag13".into());
        l.mags[1].folder = "20261127_Serengeti_CX350_video_0633749d-d09d-4155-b3f4-80f23f86eaa5".into();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&l, w, h);
            assert!(
                s.contains(if w < 150 { "27 Nov 2026 A7III 13" } else { "27 Nov 2026 · A7III · Mag 13" }),
                "{w}x{h}: the camera whole\n{s}"
            );
            let t = screen_as(&l, w, h, Detail::Tech);
            assert!(t.contains("20261127_Serengeti_"), "{w}x{h}: a folder keeps its day and location\n{t}");
        }
        // A long location: the list cuts it, the Player pane has the folder whole (d).
        l.mags[1].folder = "20150101_Ngorongoro-Crater_FX6_video_0633749d-d09d-4155-b3f4-80f23f86eaa5".into();
        l.msel = 1;
        for (w, h) in [(120, 36), (150, 42)] {
            let t = screen_as(&l, w, h, Detail::Tech);
            assert!(t.contains("20150101_Ngorongoro"), "{w}x{h}\n{t}");
            assert!(
                t.contains("20150101_Ngorongoro-Crater_FX6_")
                    && t.contains("0633749d-d09d-4155-b3f4-")
                    && t.contains("80f23f86eaa5"),
                "{w}x{h}: whole\n{t}"
            );
            assert!(!t.contains("│0633749d") && !t.contains("│80f23f86"), "{w}x{h}: the margin kept\n{t}");
        }
        l.names.insert(WARM.into(), "2025_05_17_FieldTests_FX6_Mag03".into());
        l.mags[1].folder = "20250412_55d0aa".into();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&l, w, h);
            assert!(
                s.contains(if w < 150 { "17 May 2025 FX6 Mag 03" } else { "17 May 2025 · FX6 · Mag 03" }),
                "{w}x{h}\n{s}"
            );
            assert!(screen_as(&l, w, h, Detail::Tech).contains("20250517_0cd8e1"), "{w}x{h}: d shows the folder");
        }
    }

    #[test]
    fn a_marked_mag_has_a_star_and_the_strip_counts_them() {
        let mut l = Library::default();
        fill(&mut l);
        assert!(!screen(&l, 120, 36).contains("selected"));
        l.marked = [WARM.to_string(), COLD.to_string()].into();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&l, w, h);
            assert!(s.contains("▶*20250517_0cd8e1") && s.contains(" *20250412_55d0aa"), "{w}x{h}\n{s}");
            assert!(s.contains("coming back 0   2 mags selected"), "{w}x{h}\n{s}");
        }
    }

    #[test]
    fn a_folder_name_loses_its_uuid_in_the_list_and_wraps_after_its_underscores() {
        let f = "20150101_Ngorongoro-Crater_FX6_video_0633749d-d09d-4155-b3f4-80f23f86eaa5";
        assert_eq!(folder_head(f), "20150101_Ngorongoro-Crater_FX6_video");
        assert_eq!(folder_head("20250412_0633749d-d09d-4155-b3f4-80f23f86eaa5").len(), 45, "old names whole");
        assert_eq!(
            folder_rows(f, 36),
            ["20150101_Ngorongoro-Crater_FX6_", "video_", "0633749d-d09d-4155-b3f4-80f23f86eaa5"]
        );
        assert_eq!(
            folder_rows(f, 35),
            ["20150101_Ngorongoro-Crater_FX6_", "video_", "0633749d-d09d-4155-b3f4-", "80f23f86eaa5"],
            "a UUID wider than the pane breaks after a hyphen"
        );
        assert_eq!(folder_rows("abcdefgh", 3), ["abc", "def", "gh"], "a long part is broken");
    }

    #[test]
    fn a_cold_mag_still_on_the_server_is_hot_and_cold() {
        let mut l = Library::default();
        fill(&mut l);
        let s = screen(&l, 120, 36);
        assert!(!s.contains("Proxies") && !s.contains("p pull") && !s.contains("Player"), "no playback (D35)\n{s}");
        assert_eq!(state_word(MagStatus::Pulling).0, "coming back");
        assert_eq!(screen(&l, 150, 42).matches("warm & cold").count(), 1, "only the legend");
        l.hot.insert(COLD.into());
        let s = screen(&l, 150, 42);
        assert_eq!(s.matches("warm & cold").count(), 2, "the mag and the legend\n{s}");
        assert!(!s.contains("missing"));
        let warm = l.mags.iter().find(|m| m.status == MagStatus::Online).unwrap().id.clone();
        l.missing.insert(warm);
        assert_eq!(screen(&l, 150, 42).matches("missing").count(), 3, "the list, the details and the count");
    }
}
