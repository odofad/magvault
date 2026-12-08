//! Drawing the Library screen (docs/mockups/library.md): Projects, Mags, Clips, and the
//! Player above the export list (the export card), with the status strip under them.

use super::{ExportView, Library, Pane};
use crate::library::store::PullStatus;
use crate::mag::store::MagStatus;
use crate::tui::input::{text_box, Focus};
use crate::tui::server::App;
use crate::tui::widgets::{dim, good, pane, popup_frame, sel, warn};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw(f: &mut Frame, area: Rect, app: &App) {
    let l = &app.lib;
    let wide = area.width >= 150;
    let [body, strip] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let [projects, mags, clips, right] = Layout::horizontal([
        Constraint::Length(if wide { 26 } else { 24 }),
        Constraint::Length(if wide { 30 } else { 28 }),
        Constraint::Fill(1),
        Constraint::Length(if wide { 50 } else { 38 }),
    ])
    .areas(body);
    projects_pane(f, projects, l);
    mags_pane(f, mags, l);
    clips_pane(f, clips, l);
    export_pane(f, right, app);
    let (warm, cold, pulling) = l.strip();
    let text = format!(" Status   warm {warm}   cold {cold}   pulling {pulling}");
    f.render_widget(Paragraph::new(Line::raw(text)), strip);
    if let Some(t) = &l.naming {
        naming(f, area, l, &t.with_cursor(44));
    }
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
        lines.push(Line::styled(format!("  {}", p.status().as_str()), dim()));
    }
    let lines = with_legend(lines, &["open + closed shown"], area);
    f.render_widget(Paragraph::new(lines).block(pane("1 Projects", l.pane() == Pane::Projects)), area);
}

fn mags_pane(f: &mut Frame, area: Rect, l: &Library) {
    let w = area.width.saturating_sub(4) as usize;
    let rows = area.height.saturating_sub(5) as usize;
    let mut lines = vec![Line::raw("")];
    for i in window(l.mags.len(), l.msel, rows) {
        let m = &l.mags[i];
        let (word, style) = state_word(m.status);
        let name = cut(&m.folder, w.saturating_sub(word.len() + 3));
        let pad = w.saturating_sub(word.len() + 3);
        lines.push(Line::from(vec![
            ratatui::text::Span::raw(format!("{}{name:<pad$} ", sel(i == l.msel))),
            ratatui::text::Span::styled(word, style),
        ]));
    }
    if l.mags.is_empty() {
        lines.push(Line::styled("  no mags", dim()));
    }
    let lines = with_legend(lines, &["warm = online on server", "cold = on a zmag only"], area);
    f.render_widget(Paragraph::new(lines).block(pane("2 Mags", l.pane() == Pane::Mags)), area);
}

fn clips_pane(f: &mut Frame, area: Rect, l: &Library) {
    let w = area.width.saturating_sub(5) as usize;
    let rows = area.height.saturating_sub(5) as usize;
    let mut lines = vec![Line::raw("")];
    for i in window(l.clips.len(), l.csel, rows) {
        let c = &l.clips[i];
        let mark = if l.listed(&c.id) { "+" } else { " " };
        lines.push(Line::raw(format!("{}{mark}{}", sel(i == l.csel), cut(&c.rel, w))));
    }
    if l.clips.is_empty() {
        lines.push(Line::styled("  no clips", dim()));
    }
    let lines = with_legend(lines, &["+ on the export list", "a add to list"], area);
    f.render_widget(Paragraph::new(lines).block(pane("3 Clips", l.pane() == Pane::Clips)), area);
}

/// The Player (playback comes later), then the export list, grouped by mag.
fn export_pane(f: &mut Frame, area: Rect, app: &App) {
    let l = &app.lib;
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::raw("")];
    for t in ["Playback comes in a later pass", "(mpv on the 320p proxy)"] {
        lines.push(Line::styled(format!("{t:^w$}"), dim()));
    }
    lines.push(Line::raw(""));
    if let Some(c) = l.clip() {
        lines.push(Line::raw(cut(&format!(" ▶  {}", c.rel), w)));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(format!(" {}", "─".repeat(w.saturating_sub(2))), dim()));
    lines.push(Line::raw(" Export list (exportcard.txt)"));
    match &l.export {
        None => lines.push(Line::styled(" no export yet: a asks for its name", dim())),
        Some(e) => {
            if app.show_tech {
                lines.push(Line::styled(cut(&format!(" export {}", e.id), w), dim()));
            }
            export_lines(&mut lines, e, w);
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

fn export_lines(lines: &mut Vec<Line<'static>>, e: &ExportView, w: usize) {
    lines.push(Line::raw(cut(&format!(" name  {}", e.name), w)));
    lines.push(Line::styled(format!(" {:<pad$}in     out", "mag / clip", pad = w.saturating_sub(14)), dim()));
    let mut last = "";
    for c in &e.clips {
        if c.mag_folder != last {
            last = &c.mag_folder;
            let (word, style) = state_word(c.mag_status);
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
    lines.push(Line::raw(""));
    if e.started.is_empty() {
        for t in ["e starts the export.", "Cold clips create a cold-pull", "request for the Zmag manager."] {
            lines.push(Line::styled(format!(" {t}"), dim()));
        }
    } else {
        lines.push(Line::raw(cut(&format!(" started {}", e.started), w)));
        lines.push(Line::styled(" the media copy comes in a later pass", dim()));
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
        Line::raw(format!("  A new export of {project}: its folder name in the bins")),
        Line::styled("  letters, digits, - _ . (the card goes in bins/<name>/)", dim()),
    ];
    lines.extend(text_box(typed, "name", 50, Focus::On).map(|line| {
        let mut spans = vec![ratatui::text::Span::raw("  ")];
        spans.extend(line.spans);
        Line::from(spans).style(line.style)
    }));
    if let Some(n) = &l.note {
        lines.push(Line::styled(format!("  {n}"), warn()));
    }
    lines.push(Line::styled("  Enter create and add the clip · Esc cancel", dim()));
    popup_frame(f, area, "New export", lines, 60);
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn the_four_panes_and_the_strip_at_both_sizes() {
        let mut a = library();
        with_export(&mut a);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in [
                "1 Projects",
                "2 Mags",
                "3 Clips",
                "4 Player and export list",
                "▶ Bamba_Cutaways",
                "closed",
                "20250517_0cd8e1",
                "warm",
                "cold",
                " +A001_C002.mov",
                "Export list (exportcard.txt)",
                "name  Bamba-Cutaways",
                "B002_C010.mov",
                "e starts the export.",
                "Status   warm 1   cold 1   pulling 0",
                "a add to list · e export",
            ] {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
        }
    }

    #[test]
    fn a_started_export_shows_its_cold_pull_and_the_name_prompt_its_rules() {
        let mut a = library();
        assert!(screen(&a, 120, 36).contains("no export yet: a asks for its name"));
        with_export(&mut a);
        started(&mut a);
        let s = screen(&a, 120, 36);
        assert!(s.contains("started 2026-12-08T21:00:00Z"), "{s}");
        assert!(s.contains("pull requested: 20250412_55d0aa"), "{s}");
        let mut a = library();
        a.lib.add();
        let s = screen(&a, 120, 36);
        assert!(s.contains("A new export of Bamba_Cutaways") && s.contains("Enter create and add the clip"), "{s}");
        assert_eq!(state_word(MagStatus::Pulling).0, "pulling");
    }
}
