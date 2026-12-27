//! Drawing the Export bins browser (docs/mockups/export-bins.md): 1 Exports on the left,
//! 2 Export card above 3 On disk on the right.

use super::{Bins, Pane};
use crate::library::bins::{Bin, BinStatus};
use crate::mag::shown;
use crate::tui::library::view::Detail;
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::{cut, dim, good, key_words, next_keys, pane, sel, show_keys, warn};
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
    exports_pane(f, left, b, if wide { (18, 18) } else { (15, 12) });
    let detail = if app.show_tech { Detail::Tech } else { Detail::Plain };
    card_pane(f, card, b, detail);
    disk_pane(f, disk, b);
}

fn status_style(s: BinStatus) -> Style {
    match s {
        BinStatus::Done => good(),
        BinStatus::Cold | BinStatus::Copying | BinStatus::Failed | BinStatus::Changed => warn(),
        BinStatus::Removed => dim(),
        BinStatus::Waiting => Style::default(),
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
        vec![Line::raw(""), Line::styled(format!("   {:<nw$}{:<pw$}{:<13}STATUS", "NAME", "PROJECT", "DATE"), dim())];
    for (i, x) in b.list.iter().enumerate() {
        let project = x.card.as_ref().map(|c| c.project_name.as_str()).unwrap_or("—");
        let day = crate::time::day_text(x.date());
        let head = format!(" {}{:<nw$}{:<pw$}{:<13}", sel(i == b.sel), cut(&x.name, nw - 1), cut(project, pw - 1), day);
        let (word, style) = match x.status() {
            Some(s) => (s.as_str(), status_style(s)),
            None => ("no card", dim()),
        };
        // Being built: dim, as it is not on the share yet.
        let row = if x.building {
            vec![Span::styled(head, dim()), Span::styled(word, dim())]
        } else {
            vec![Span::raw(head), Span::styled(word, style)]
        };
        lines.push(Line::from(row));
    }
    if b.list.is_empty() {
        lines.push(Line::styled("   no exports in bins/ yet (the Library makes them)", dim()));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(" status: waiting · cold · copying · done · failed", dim()));
    lines.push(Line::styled(" changed / removed: by people, in the bins", dim()));
    lines.push(Line::styled(" dim: not whole yet, hidden from the share", dim()));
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
        Some(x) if x.building && x.status() == Some(BinStatus::Failed) => {
            format!("2 Export card · {} (failed, hidden)", x.name)
        }
        Some(x) if x.building => format!("2 Export card · {} (hidden: being built)", x.name),
        Some(x) => format!("2 Export card · {}", x.name),
        None => "2 Export card".to_string(),
    };
    let mut lines = vec![Line::raw("")];
    match b.selected() {
        None => {}
        Some(x) => match &x.card {
            None => {
                // Wrapped: the reason is the whole content of the pane.
                let why = Line::styled(format!(" {}", x.problem.as_deref().unwrap_or("no export card")), warn());
                lines.extend(crate::tui::widgets::wrap_line(&why, w));
            }
            Some(_) => card_lines(&mut lines, x, w, detail),
        },
    }
    f.render_widget(Paragraph::new(lines).block(pane(&title, b.pane == Pane::Card)), area);
}

/// A time as an export card has it (local, `2026-11-22T14:30:00`), to the minute.
fn card_when(at: &str) -> String {
    match (at.get(..10), at.get(11..16)) {
        (Some(day), Some(clock)) => format!("{} {clock}", crate::time::day_text(day)),
        _ => at.to_string(),
    }
}

fn card_lines(lines: &mut Vec<Line<'static>>, x: &Bin, w: usize, detail: Detail) {
    let Some(c) = &x.card else { return };
    let field = |k: &str, v: String| Line::raw(cut(&format!(" {k:<14}{v}"), w));
    lines.push(field("name", c.name.clone()));
    lines.push(field("project_name", c.project_name.clone()));
    lines.push(field("created", format!("{} by {}", card_when(&c.created), c.created_by)));
    lines.push(field("updated", card_when(&c.updated)));
    lines.push(field("notes", c.notes.clone()));
    if detail == Detail::Tech {
        lines.push(Line::styled(
            cut(&format!(" {:<14}{}", "export", x.export_id.as_deref().unwrap_or("not in the database")), w),
            dim(),
        ));
        lines.push(Line::styled(cut(&format!(" {:<14}{}", "folder", x.dir.display()), w), dim()));
    }
    lines.push(Line::raw(""));
    lines.push(Line::raw(" Mags (whole, as ingested)"));
    let pad = w.saturating_sub(11);
    lines.push(Line::styled(
        format!("   {:<pad$}STATUS", shown::heads(pad.saturating_sub(4)), pad = pad.saturating_sub(2)),
        dim(),
    ));
    for m in &x.mags {
        // d: the folder it is copied under; else its name in the export's project.
        let room = pad.saturating_sub(4);
        let mag = if detail == Detail::Tech { cut(&m.folder, room) } else { shown::columns(&m.name, room) };
        let head = format!("   {mag:<pad$}", pad = pad.saturating_sub(2));
        lines.push(Line::from(vec![Span::raw(head), Span::styled(m.status.as_str(), status_style(m.status))]));
    }
    if let Some(s) = x.status() {
        lines.push(Line::from(vec![Span::raw(" Export status: "), Span::styled(s.as_str(), status_style(s))]));
    }
    if let Some(why) = x.why() {
        lines.extend(crate::tui::widgets::wrap_line(&Line::styled(format!("   {why}"), warn()), w));
    }
    if x.to_check > 0 {
        lines.push(Line::styled(format!(" full check: {} mag(s) to go", x.to_check), warn()));
    }
    let counts: Vec<String> = x.counts().iter().filter(|(_, n)| *n > 0).map(|(s, n)| format!("{n} {s}")).collect();
    let counts = if counts.is_empty() { "no mags on the card yet".to_string() } else { counts.join(" · ") };
    lines.push(Line::raw(format!(" mags: {counts}")));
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
    foot.push(key_words(" Enter  its project in the Library · v full check"));
    let lines = with_foot(lines, foot, area);
    f.render_widget(Paragraph::new(lines).block(pane("3 On disk", b.pane == Pane::Disk)), area);
}

/// The Export bins browser with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Export bins", app);
    draw(f, body, app);
    let now: &[&str] = match app.bins.selected() {
        Some(_) => &["Enter its project in the Library", "v full check", "Tab pane"],
        None => &["r refresh"],
    };
    show_keys(f, keys, &next_keys(now, "Esc dashboard"));
    footer(f, foot, app);
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Every export folder under bins/, found by reading its exportcard.txt",
        "  (the folders are the record). Read-only: no editing and no delete here.",
        "",
        "  Tab / Shift+Tab  pane · ↑↓ export · Enter its project in the",
        "      Library, where mags are exported",
        "  Status: done = every mag copied and checked · copying = some are",
        "          cold = a mag is on a zmag only (its cold pull comes first)",
        "          failed = a mag's copy failed (export it again from the Library); its",
        "          folder stays, hidden (.exporting-<name>), until then",
        "          waiting = nothing copied yet",
        "          changed = a copied mag is missing, or a file has another size or date",
        "          removed = its folder was deleted; the same name brings it back",
        "  serve looks every 10 minutes at names, sizes and dates. v reads every file and",
        "  checks its hash (asks first). d details · r read again",
        "",
    ];
    ("Help · Export bins".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 82)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::browser;
    use crate::library::bins::BinStatus;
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
                "22 Nov 2026  cold",
                "18 Nov 2026  done",
                "no card",
                "status: waiting · cold · copying · done",
                "project_name  Bamba_Cutaways",
                "created       22 Nov 2026 14:30 by odofad",
                "notes         rough cut cutaways",
                "Mags (whole, as ingested)",
                "18 Nov 2025 Bamba Cutaways",
                "Export status: cold",
                "mags: 1 done · 1 copying · 1 cold",
                "bins/Bamba-Cutaways/",
                "20261121_9c0d11/  (copying)",
                "20261120_f4e219/  (no files yet)",
                "Read-only. No editing and no delete here.",
                "Enter  its project in the Library",
                "Enter its project in the Library   v full check   Tab pane   F1 all keys   Esc dashboard",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
    }

    #[test]
    fn an_export_being_built_is_marked_hidden() {
        let mut a = browser();
        a.bins.list[0].building = true;
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            assert!(s.contains("(hidden: being built)") && s.contains("dim: not whole yet, hidden"), "{w}x{h}\n{s}");
        }
        // One that failed is not being built: the card says why, and what to do.
        a.bins.list[0].mags[0].status = BinStatus::Failed;
        a.bins.list[0].mags[0].error = "the bins are full: every file is copied".into();
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in ["(failed, hidden)", "the bins are full: every file is", "add the mag again"] {
                assert!(s.contains(want), "{w}x{h} {want}\n{s}");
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
        // A long reason wraps whole at the minimum size.
        a.bins.list[2].problem =
            Some("an old clip-list card (magvault-exportcard/1, before D35): not an export".into());
        let s = screen(&a, 120, 36);
        assert!(s.contains("before D35): not │") && s.contains("│ an export "), "wrapped, nothing cut\n{s}");
        assert!(screen(&a, 150, 42).contains("before D35): not an export"), "whole on one row");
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
        assert!(s.contains("Help · Export bins") && s.contains("cold = a mag is on a zmag only"), "{s}");
        let s = screen(&app(), 120, 36);
        assert!(s.contains("e  Export bins"), "{s}");
        let mut a = browser();
        a.status = Some(Note::good("refreshed · 3 export(s)".into()));
        assert!(screen(&a, 120, 36).contains(" refreshed · 3 export(s)"), "the status area under the keys");
    }
}
