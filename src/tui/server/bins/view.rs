//! Drawing the Export bins browser (docs/mockups/export-bins.md): 1 Exports on the left,
//! 2 Export card above 3 On disk on the right.

use super::{Bins, Pane};
use crate::library::bins::{Bin, BinStatus};
use crate::tui::library::view::Detail;
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::{cut, dim, good, pane, sel, warn};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw(f: &mut Frame, area: Rect, app: &App) {
    let b = &app.bins;
    let wide = area.width >= 150;
    let [left, right] =
        Layout::horizontal([Constraint::Length(if wide { 68 } else { 54 }), Constraint::Fill(1)]).areas(area);
    let [card, disk] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(if wide { 16 } else { 11 })]).areas(right);
    exports_pane(f, left, b, if wide { (18, 20) } else { (17, 13) });
    let detail = if app.show_tech { Detail::Tech } else { Detail::Plain };
    card_pane(f, card, b, detail);
    disk_pane(f, disk, b);
}

fn status_style(s: BinStatus) -> Style {
    match s {
        BinStatus::Done => good(),
        BinStatus::Cold | BinStatus::Copying => warn(),
        BinStatus::Warm => Style::default(),
    }
}

/// The lines of a pane, padded so `bottom` sits at its foot.
fn with_foot(mut lines: Vec<Line<'static>>, bottom: Vec<Line<'static>>, area: Rect) -> Vec<Line<'static>> {
    let room = area.height.saturating_sub(2) as usize;
    while lines.len() + bottom.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(bottom);
    lines
}

/// `(nw, pw)`: the name and project columns' widths.
fn exports_pane(f: &mut Frame, area: Rect, b: &Bins, (nw, pw): (usize, usize)) {
    let mut lines =
        vec![Line::raw(""), Line::styled(format!("   {:<nw$}{:<pw$}{:<11}status", "name", "project", "date"), dim())];
    for (i, x) in b.list.iter().enumerate() {
        let project = x.card.as_ref().map(|c| c.project_name.as_str()).unwrap_or("—");
        let head =
            format!(" {}{:<nw$}{:<pw$}{:<11}", sel(i == b.sel), cut(&x.name, nw - 1), cut(project, pw - 1), x.date());
        let (word, style) = match x.status() {
            Some(s) => (s.as_str(), status_style(s)),
            None => ("no card", dim()),
        };
        lines.push(Line::from(vec![Span::raw(head), Span::styled(word, style)]));
    }
    if b.list.is_empty() {
        lines.push(Line::styled("   no exports in bins/ yet (the Library makes them)", dim()));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(" status: warm · cold · copying · done", dim()));
    if let Some(e) = &b.error {
        lines.push(Line::styled(format!(" {e}"), warn()));
    }
    let foot = [
        "Read-only. No editing and no delete here.",
        "Exports are found by walking bins/ and",
        "reading each exportcard.txt.",
        "",
    ];
    let foot = foot.iter().map(|t| Line::styled(format!(" {t}"), dim())).collect();
    let lines = with_foot(lines, foot, area);
    f.render_widget(Paragraph::new(lines).block(pane("1 Exports (bins/)", b.pane == Pane::Exports)), area);
}

fn card_pane(f: &mut Frame, area: Rect, b: &Bins, detail: Detail) {
    let w = area.width.saturating_sub(2) as usize;
    let title = match b.selected() {
        Some(x) => format!("2 Export card · {}", x.name),
        None => "2 Export card".to_string(),
    };
    let mut lines = vec![Line::raw("")];
    match b.selected() {
        None => {}
        Some(x) => match &x.card {
            None => lines.push(Line::styled(format!(" {}", x.problem.as_deref().unwrap_or("no export card")), warn())),
            Some(_) => card_lines(&mut lines, x, w, detail),
        },
    }
    f.render_widget(Paragraph::new(lines).block(pane(&title, b.pane == Pane::Card)), area);
}

fn card_lines(lines: &mut Vec<Line<'static>>, x: &Bin, w: usize, detail: Detail) {
    let Some(c) = &x.card else { return };
    let field = |k: &str, v: String| Line::raw(cut(&format!(" {k:<14}{v}"), w));
    lines.push(field("name", c.name.clone()));
    lines.push(field("project_name", c.project_name.clone()));
    lines.push(field("created", format!("{} by {}", c.created, c.created_by)));
    lines.push(field("updated", c.updated.clone()));
    lines.push(field("notes", c.notes.clone()));
    if detail == Detail::Tech {
        lines.push(Line::styled(
            cut(&format!(" {:<14}{}", "export", x.export_id.as_deref().unwrap_or("not in the database")), w),
            dim(),
        ));
        lines.push(Line::styled(cut(&format!(" {:<14}{}", "folder", x.dir.display()), w), dim()));
    }
    lines.push(Line::raw(""));
    lines.push(Line::raw(" Clips"));
    lines.push(Line::styled(format!("   {:<18}{:<10}{:<10}status", "original_filename", "in", "out"), dim()));
    let mut last = "";
    let dot = |s: &str| if s.is_empty() { "·".to_string() } else { s.to_string() };
    for k in &x.clips {
        if k.mag_folder != last {
            last = &k.mag_folder;
            lines.push(Line::raw(cut(&format!(" {}", k.mag_folder), w)));
        }
        let head = format!("   {:<18}{:<10}{:<10}", cut(&k.original_filename, 17), dot(&k.in_point), dot(&k.out_point));
        lines.push(Line::from(vec![Span::raw(head), Span::styled(k.status.as_str(), status_style(k.status))]));
    }
    if let Some(s) = x.status() {
        lines.push(Line::from(vec![Span::raw(" Export status: "), Span::styled(s.as_str(), status_style(s))]));
    }
    let counts: Vec<String> = x.counts().iter().filter(|(_, n)| *n > 0).map(|(s, n)| format!("{n} {s}")).collect();
    let counts = if counts.is_empty() { "no clips on the card yet".to_string() } else { counts.join(" · ") };
    lines.push(Line::raw(format!(" clips: {counts}")));
}

fn disk_pane(f: &mut Frame, area: Rect, b: &Bins) {
    let w = area.width.saturating_sub(2) as usize;
    let room = area.height.saturating_sub(4) as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();
    for l in b.disk.iter().take(room) {
        let note = match l.note.as_str() {
            "" => String::new(),
            n if l.name.ends_with('/') => format!("  ({n})"),
            n => format!(" ({n})"),
        };
        lines.push(Line::raw(cut(&format!(" {}{}{note}", "  ".repeat(l.depth), l.name), w)));
    }
    if b.disk.len() > room {
        lines.push(Line::styled(format!(" … {} more", b.disk.len() - room), dim()));
    }
    let mut foot = Vec::new();
    if let Some(n) = &b.note {
        foot.push(Line::styled(cut(&format!(" {n}"), w), warn()));
    }
    foot.push(Line::styled(" e / l  open in Library for editing", dim()));
    let lines = with_foot(lines, foot, area);
    f.render_widget(Paragraph::new(lines).block(pane("3 On disk", b.pane == Pane::Disk)), area);
}

/// The Export bins browser with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Export bins", app);
    draw(f, body, app);
    f.render_widget(
        Paragraph::new(Line::styled(
            " Tab pane · ↑↓ move · Enter open · e / l edit in Library · r refresh · F1 · Esc dashboard",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Every export folder under bins/, found by reading its exportcard.txt",
        "  (the folders are the record). Read-only: no editing and no delete here.",
        "",
        "  Tab / Shift+Tab  pane · ↑↓ export · Enter open its card",
        "  e / l  open the export in the Library, where its list is edited",
        "  Status: done = every clip copied · copying = some copied or being copied",
        "          cold = a clip's mag is on a zmag only (a cold pull is needed)",
        "          warm = every mag online, nothing copied yet",
        "  The media copy comes in a later pass. d details · r read again · Esc dashboard",
        "",
    ];
    ("Help · Export bins".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 82)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::browser;
    use crate::tui::server::tests::screen;
    use crate::tui::widgets::Note;

    #[test]
    fn the_screen_matches_the_mockup_at_both_sizes() {
        let a = browser();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in [
                "·  Export bins  ·",
                "1 Exports (bins/)",
                "2 Export card · Bamba-Cutaways",
                "3 On disk",
                "▶ Bamba-Cutaways",
                "2026-11-22 cold",
                "2026-11-18 done",
                "no card",
                "status: warm · cold · copying · done",
                "project_name  Bamba_Cutaways",
                "created       2026-11-22T14:30:00 by odofad",
                "notes         rough cut cutaways",
                "20261120_f4e219",
                "00:01:12  00:01:45  done",
                "Export status: cold",
                "clips: 2 done · 1 copying · 1 warm · 2 cold",
                "bins/Bamba-Cutaways/",
                "A001_C003.mov (copying)",
                "20261120_f4e219/  (no files yet)",
                "Read-only. No editing and no delete here.",
                "e / l  open in Library for editing",
                "Tab pane · ↑↓ move · Enter open · e / l edit in Library · r refresh · F1 · Esc dashboard",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
    }

    #[test]
    fn a_folder_without_a_card_says_why_and_an_empty_bins_says_so() {
        let mut a = browser();
        a.bins.sel = 2;
        a.bins.disk.clear();
        let s = screen(&a, 120, 36);
        assert!(s.contains("no exportcard.txt in this folder"), "{s}");
        a.bins.list.clear();
        let s = screen(&a, 120, 36);
        assert!(s.contains("no exports in bins/ yet"), "{s}");
    }

    #[test]
    fn f1_explains_the_status_and_the_dashboard_lists_the_browser() {
        use crate::tui::server::tests::{app, key, press};
        use ratatui::crossterm::event::KeyCode;
        let mut a = browser();
        press(&mut a, &[key(KeyCode::F(1))]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Help · Export bins") && s.contains("cold = a clip's mag is on a zmag only"), "{s}");
        let s = screen(&app(), 120, 36);
        assert!(s.contains("e  Export bins") && s.contains("e Export bins ·"), "{s}");
        let mut a = browser();
        a.status = Some(Note::good("refreshed · 3 export(s)".into()));
        assert!(screen(&a, 120, 36).contains(" refreshed · 3 export(s)"), "the status area under the keys");
    }
}
