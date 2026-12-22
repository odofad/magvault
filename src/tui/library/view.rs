//! Drawing the Library screen (docs/mockups/library.md): Projects, Mags, Clips, and the
//! Player above the export list (the export card), with the status strip under them. The
//! client's Clips pane shows where each clip's proxy is, and its strip counts them.

use super::{ClipProxy, Library, Pane, Side};
use crate::library::store::PullStatus;
use crate::library::ExportView;
use crate::mag::store::MagStatus;
use crate::tui::input::{text_box, Focus};
use crate::tui::widgets::{cut, cut_left, dim, good, pane, popup_frame, sel, warn, wrap};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// How much the screen shows (the `d` key): technical details are ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Plain,
    Tech,
}

pub fn draw(f: &mut Frame, area: Rect, l: &Library, detail: Detail) {
    let wide = area.width >= 150;
    let [body, strip] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let [projects, mags, clips, right] = Layout::horizontal([
        Constraint::Length(if wide { 26 } else { 22 }),
        Constraint::Length(if wide { 36 } else { 33 }),
        Constraint::Fill(1),
        Constraint::Length(if wide { 50 } else { 38 }),
    ])
    .areas(body);
    projects_pane(f, projects, l);
    mags_pane(f, mags, l, detail);
    clips_pane(f, clips, l);
    export_pane(f, right, l, detail);
    let (warm, cold, pulling) = l.strip();
    // Counted over the export list's clips, so it says so (serval first run, finding 2).
    let mut text = format!(" Export list   warm {warm}   cold {cold}   pulling {pulling}");
    if let Some((here, missing, pulling)) = l.proxy_strip() {
        text.push_str(&format!("      Proxies   local {here}   missing {missing}   pulling {pulling}"));
    }
    f.render_widget(Paragraph::new(Line::raw(text)), strip);
    if let Some(t) = &l.naming {
        naming(f, area, l, &t.with_cursor(44));
    }
}

/// A mag's word on this screen: `hot & cold` for a cold mag still on the server.
fn mag_word(l: &Library, id: &str, s: MagStatus) -> (&'static str, Style) {
    if s == MagStatus::Cold && l.hot.contains(id) {
        return ("hot & cold", warn());
    }
    state_word(s)
}

/// `warm` / `cold` / `pulling` (other states as stored).
pub fn state_word(s: MagStatus) -> (&'static str, Style) {
    match s {
        MagStatus::Online => ("warm", good()),
        MagStatus::Cold => ("cold", warn()),
        MagStatus::Pulling => ("pulling", warn()),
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
    lines.extend(legend.iter().map(|t| Line::styled(format!(" {t}"), dim())));
    lines
}

fn projects_pane(f: &mut Frame, area: Rect, l: &Library) {
    let w = area.width.saturating_sub(4) as usize;
    let rows = (area.height.saturating_sub(4) / 2) as usize;
    let mut lines = vec![Line::raw("")];
    for i in window(l.projects.len(), l.psel, rows) {
        let p = &l.projects[i];
        lines.push(Line::raw(format!("{}{}", sel(i == l.psel), cut(&p.label(), w))));
        lines.push(Line::styled(format!("  {}", p.status.as_str()), dim()));
    }
    let lines = with_legend(lines, &["open + closed shown"], area);
    f.render_widget(Paragraph::new(lines).block(pane("1 Projects", l.pane() == Pane::Projects)), area);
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

fn mags_pane(f: &mut Frame, area: Rect, l: &Library, detail: Detail) {
    let w = area.width.saturating_sub(4) as usize;
    let rows = area.height.saturating_sub(5) as usize;
    let mut lines = vec![Line::raw("")];
    for i in window(l.mags.len(), l.msel, rows) {
        let m = &l.mags[i];
        let (word, style) = mag_word(l, &m.id, m.status);
        // d: the folder name, fixed for good, without its UUID and cut at its end (the
        // Player pane shows it whole); else the display name without the project, cut in its
        // middle, keeping the mag number.
        let room = w.saturating_sub(word.len() + 3);
        let name = match (detail, l.names.get(&m.id)) {
            (Detail::Tech, _) | (_, None) => cut(&folder_head(&m.folder), room),
            (Detail::Plain, Some(n)) => crate::util::cut_in_project(n, room),
        };
        let pad = w.saturating_sub(word.len() + 3);
        lines.push(Line::from(vec![
            ratatui::text::Span::raw(format!("{}{name:<pad$} ", sel(i == l.msel))),
            ratatui::text::Span::styled(word, style),
        ]));
    }
    if l.mags.is_empty() {
        lines.push(Line::styled("  no mags", dim()));
    }
    let legend = ["warm = online on server", "cold = on a zmag only", "hot & cold = both"];
    let lines = with_legend(lines, &legend, area);
    f.render_widget(Paragraph::new(lines).block(pane("2 Mags", l.pane() == Pane::Mags)), area);
}

fn clips_pane(f: &mut Frame, area: Rect, l: &Library) {
    let w = area.width.saturating_sub(5) as usize;
    let rows = area.height.saturating_sub(5) as usize;
    let mut lines = vec![Line::raw("")];
    for i in window(l.clips.len(), l.csel, rows) {
        let c = &l.clips[i];
        let mark = if l.listed(&c.id) { "+" } else { " " };
        let Some(p) = c.proxy else {
            lines.push(Line::raw(format!("{}{mark}{}", sel(i == l.csel), cut_left(&c.rel, w))));
            continue;
        };
        let style = match p {
            ClipProxy::Local => good(),
            ClipProxy::Missing | ClipProxy::Pulling => warn(),
            ClipProxy::NotMade => dim(),
        };
        let pad = w.saturating_sub(p.word().len() + 1);
        lines.push(Line::from(vec![
            // A deep path keeps its file name: `…STREAM/00000.MTS`.
            ratatui::text::Span::raw(format!("{}{mark}{:<pad$} ", sel(i == l.csel), cut_left(&c.rel, pad))),
            ratatui::text::Span::styled(p.word(), style),
        ]));
    }
    if l.loading {
        lines.push(Line::styled("  reading from the server …", dim()));
    } else if l.clips.is_empty() {
        lines.push(Line::styled("  no clips", dim()));
    }
    let legend: &[&str] = match l.side {
        Side::Server => &["+ on the export list", "a add to list"],
        Side::Client => &["+ on the export list", "p pull missing proxies"],
    };
    let lines = with_legend(lines, legend, area);
    f.render_widget(Paragraph::new(lines).block(pane("3 Clips", l.pane() == Pane::Clips)), area);
}

/// The Player (playback comes later), then the export list, grouped by mag.
fn export_pane(f: &mut Frame, area: Rect, l: &Library, detail: Detail) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::raw("")];
    let on = if l.side == Side::Client { "(mpv on the local 320p proxy)" } else { "(mpv on the 320p proxy)" };
    for t in ["Playback comes in a later pass", on] {
        lines.push(Line::styled(format!("{t:^w$}"), dim()));
    }
    lines.push(Line::raw(""));
    if let Some(c) = l.clip() {
        lines.push(Line::raw(format!(" ▶  {}", cut_left(&c.rel, w.saturating_sub(4)))));
    }
    if let (Detail::Tech, Some(m)) = (detail, l.mags.get(l.msel)) {
        lines.push(Line::styled(" mag folder", dim()));
        // With the margin of the other lines: a UUID wider than that breaks after a `-`.
        let rows = folder_rows(&m.folder, w.saturating_sub(1)).into_iter();
        lines.extend(rows.map(|r| Line::raw(format!(" {r}"))));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(format!(" {}", "─".repeat(w.saturating_sub(2))), dim()));
    lines.push(Line::raw(" Export list (exportcard.txt)"));
    match &l.export {
        None => {
            lines.push(Line::styled(" no export open: a asks for its name", dim()));
            match l.project_exports().len() {
                0 => {}
                n => lines.push(Line::styled(format!(" ({n} earlier: its name reopens it)"), dim())),
            }
        }
        Some(e) => {
            if detail == Detail::Tech {
                lines.push(Line::styled(cut(&format!(" export {}", e.id), w), dim()));
            }
            export_lines(&mut lines, l, e, w);
        }
    }
    if let Some(n) = &l.note {
        lines.push(Line::raw(""));
        lines.push(Line::styled(cut(&format!(" {n}"), w), warn()));
    }
    if let Some(e) = &l.error {
        lines.push(Line::styled(cut(&format!(" {e}"), w), warn()));
    }
    f.render_widget(Paragraph::new(lines).block(pane("4 Player and export list", l.pane() == Pane::Export)), area);
}

fn export_lines(lines: &mut Vec<Line<'static>>, l: &Library, e: &ExportView, w: usize) {
    let side = l.side;
    lines.push(Line::raw(cut(&format!(" name  {}", e.name), w)));
    lines.push(Line::styled(format!(" {:<pad$}in     out", "mag / clip", pad = w.saturating_sub(14)), dim()));
    let mut last = "";
    for c in &e.clips {
        if c.mag_folder != last {
            last = &c.mag_folder;
            let (word, style) = mag_word(l, &c.mag_id, c.mag_status);
            let name = cut(&c.mag_folder, w.saturating_sub(word.len() + 3));
            lines.push(Line::from(vec![
                ratatui::text::Span::raw(format!(" {name:<pad$} ", pad = w.saturating_sub(word.len() + 3))),
                ratatui::text::Span::styled(word, style),
            ]));
        }
        let points = format!("{:>5}  {:>5}", c.in_point, c.out_point);
        let name = cut(&c.original_filename, w.saturating_sub(18));
        lines.push(Line::raw(format!("   {name:<pad$}{points}", pad = w.saturating_sub(18))));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(" card updated on every add", dim()));
    lines.push(Line::styled(" previous version kept as .backup", dim()));
    if side == Side::Client {
        lines.push(Line::styled(" (on the server: serve writes it)", dim()));
    }
    lines.push(Line::raw(""));
    if e.started.is_empty() {
        for t in ["e starts the export.", "Cold clips create a cold-pull", "request for the Zmag manager."] {
            lines.push(Line::styled(format!(" {t}"), dim()));
        }
    } else {
        lines.push(Line::raw(cut(&format!(" started {}", e.started), w)));
        for t in wrap("the media copy comes in a later pass", w.saturating_sub(2)) {
            lines.push(Line::styled(format!(" {t}"), dim()));
        }
        if side == Side::Client && e.pulls.iter().any(|p| p.status.open()) {
            lines.push(Line::styled(" waiting for its cold mags", dim()));
        }
        for p in e.pulls.iter().filter(|p| p.status.open()) {
            let folder = e.clips.iter().find(|c| c.mag_id == p.mag_id).map(|c| c.mag_folder.as_str()).unwrap_or("");
            let word = if p.status == PullStatus::Pending { "requested" } else { p.status.as_str() };
            lines.push(Line::styled(cut(&format!(" pull {word}: {folder}"), w), warn()));
        }
    }
}

/// The first `a`: the export's name.
fn naming(f: &mut Frame, area: Rect, l: &Library, typed: &str) {
    let project = l.project().map(|p| p.label()).unwrap_or_default();
    let mut lines = vec![
        Line::raw(""),
        Line::raw(format!("  An export of {project}: its folder name in the bins")),
        Line::styled("  letters, digits, - _ . (the card goes in bins/<name>/)", dim()),
    ];
    lines.extend(text_box(typed, "name", 50, Focus::On).map(|line| {
        let mut spans = vec![ratatui::text::Span::raw("  ")];
        spans.extend(line.spans);
        Line::from(spans).style(line.style)
    }));
    let open = l.project_exports();
    if !open.is_empty() {
        lines.push(Line::raw("  Its exports (type one's name to add the clip to it):"));
        lines.push(Line::raw(format!("  {}", cut(&open.join(", "), 54))));
    }
    if let Some(n) = &l.note {
        lines.push(Line::styled(format!("  {}", cut(n, 54)), warn()));
    }
    lines.push(Line::styled("  Enter create or reopen, add the clip · Esc cancel", dim()));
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
        t.draw(|f| draw(f, f.area(), l, detail)).unwrap();
        let buf = t.backend().buffer();
        (0..h)
            .map(|y| (0..w).map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" ")).collect::<String>() + "\n")
            .collect()
    }

    #[test]
    fn the_clients_clips_show_their_proxy_and_the_strip_counts_them() {
        let mut l = Library { side: Side::Client, ..Library::default() };
        fill(&mut l);
        with_export(&mut l);
        for (c, p) in l.clips.iter_mut().zip([ClipProxy::Local, ClipProxy::Pulling, ClipProxy::NotMade]) {
            c.proxy = Some(p);
        }
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&l, w, h);
            for want in [
                "A001_C001.mov",
                "local",
                "pulling",
                "not made",
                "p pull missing proxies",
                "(mpv on the local 320p proxy)",
                "Export list   warm 1   cold 1   pulling 0      Proxies   local 1   missing 0   pulling 1",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
        started(&mut l);
        let s = screen(&l, 120, 36);
        assert!(s.contains("waiting for its cold mags"), "{s}");
        l.clips.clear();
        l.loading = true;
        assert!(screen(&l, 120, 36).contains("reading from the server"));
    }

    #[test]
    fn a_mag_shows_its_day_camera_and_number_and_d_its_folder() {
        let mut l = Library::default();
        fill(&mut l);
        l.names.insert(WARM.into(), "2026_11_27_ServalTest_A7III_Mag13".into());
        l.mags[1].folder = "20261127_Serengeti_CX350_video_0633749d-d09d-4155-b3f4-80f23f86eaa5".into();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&l, w, h);
            assert!(s.contains("2026_11_27 A7III Mag13"), "{w}x{h}: the camera whole\n{s}");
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
        l.names.insert(WARM.into(), "2025_05_17_ServalTest_FX6_Mag03".into());
        l.mags[1].folder = "20250412_55d0aa".into();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&l, w, h);
            assert!(s.contains("2025_05_17 FX6 Mag03"), "{w}x{h}\n{s}");
            assert!(screen_as(&l, w, h, Detail::Tech).contains("20250517_0cd8e1"), "{w}x{h}: d shows the folder");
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
    fn the_servers_screen_has_no_proxy_words() {
        let mut l = Library::default();
        fill(&mut l);
        let s = screen(&l, 120, 36);
        assert!(!s.contains("Proxies") && !s.contains("p pull") && s.contains("(mpv on the 320p proxy)"), "{s}");
        assert_eq!(state_word(MagStatus::Pulling).0, "pulling");
        // A cold mag still on the server is hot & cold, in the Mags pane and the export list.
        with_export(&mut l);
        assert!(!screen(&l, 150, 42).contains("hot & cold  "), "only the legend");
        l.hot.insert(COLD.into());
        let s = screen(&l, 150, 42);
        assert_eq!(s.matches("hot & cold").count(), 3, "mag, export list and legend\n{s}");
    }
}
