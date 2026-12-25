//! Drawing the Logs viewer (docs/mockups/logs.md): 1 Filter above 2 Log on the left, 3 Entry
//! on the right.

use super::{FilterRow, Logs, Pane, LEVELS};
use crate::log::Level;
use crate::logview::Entry;
use crate::tui::input::Focus;
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::{cut, dim, pane, sel, warn, wrap};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw(f: &mut Frame, area: Rect, l: &Logs) {
    let wide = area.width >= 150;
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(if wide { 52 } else { 40 })]).areas(area);
    let [filter, list] = Layout::vertical([Constraint::Length(4), Constraint::Fill(1)]).areas(left);
    filter_pane(f, filter, l);
    list_pane(f, list, l);
    entry_pane(f, right, l);
}

fn level_style(l: Level) -> Style {
    match l {
        Level::Error | Level::Warn => warn(),
        Level::Debug => dim(),
        Level::Info => Style::default(),
    }
}

/// A filter row: its label, then each choice; the chosen one stands out, and in the
/// focused row it is marked. A row wider than `w` starts later, so that the chosen one is on
/// the screen, and says with … where there are more.
fn choices(label: &str, items: &[String], at: usize, focus: Focus, w: usize) -> Line<'static> {
    let room = w.saturating_sub(9);
    // What a stretch takes: two spaces between choices, the brackets, a … where it is cut.
    let wide = |r: std::ops::Range<usize>| {
        let cut = 3 * (usize::from(r.start > 0) + usize::from(r.end < items.len()));
        let marks = if focus == Focus::On { 2 } else { 0 };
        items[r].iter().map(|i| i.chars().count() + 2).sum::<usize>().saturating_sub(2) + marks + cut
    };
    let start = (0..=at).find(|s| wide(*s..at + 1) <= room).unwrap_or(at);
    let end = (at + 1..=items.len()).rev().find(|e| wide(start..*e) <= room).unwrap_or(at + 1);
    let mut spans = vec![Span::raw(format!(" {label:<8}"))];
    if start > 0 {
        spans.push(Span::styled("…  ", dim()));
    }
    for (i, it) in items.iter().enumerate().take(end).skip(start) {
        let style = if i == at { Style::default().add_modifier(Modifier::REVERSED) } else { dim() };
        let text = if i == at && focus == Focus::On { format!("[{it}]") } else { it.clone() };
        spans.push(Span::styled(text, style));
        spans.push(Span::raw("  "));
    }
    if end < items.len() {
        spans.push(Span::styled("…", dim()));
    }
    Line::from(spans)
}

fn filter_pane(f: &mut Frame, area: Rect, l: &Logs) {
    let modules: Vec<String> = std::iter::once("all".to_string()).chain(l.modules.iter().cloned()).collect();
    let levels: Vec<String> = LEVELS.iter().map(|v| v.map_or("all", Level::as_str).to_string()).collect();
    let on = l.pane == Pane::Filter;
    let w = area.width.saturating_sub(2) as usize;
    let focus = |r: FilterRow| if on && l.row == r { Focus::On } else { Focus::Off };
    let lines = vec![
        choices("module", &modules, l.mi, focus(FilterRow::Module), w),
        choices("level", &levels, l.li, focus(FilterRow::Level), w),
    ];
    f.render_widget(Paragraph::new(lines).block(pane("1 Filter", on)), area);
}

/// A list row; `focus` marks the selected one.
fn row(e: &Entry, focus: Focus, w: usize) -> Line<'static> {
    let mw = w.saturating_sub(2 + 10 + 7 + 10 + 1);
    Line::from(vec![
        Span::raw(format!(" {}{}  ", sel(focus == Focus::On), e.clock())),
        Span::styled(format!("{:<7}", e.level.as_str()), level_style(e.level)),
        Span::raw(format!("{:<10}{}", cut(&e.module, 9), cut(&e.message, mw))),
    ])
}

fn list_pane(f: &mut Frame, area: Rect, l: &Logs) {
    let w = area.width.saturating_sub(2) as usize;
    let room = area.height.saturating_sub(3) as usize;
    let shown = l.shown();
    let mut lines = vec![Line::styled(format!(" {:<10}{:<7}{:<10}message", "time", "level", "module"), dim())];
    // The rows: a divider before each day file's first entry; the window keeps the
    // selection in view.
    let mut rows: Vec<(Option<usize>, Line<'static>)> = Vec::new();
    let mut file = "";
    for (i, e) in shown.iter().enumerate() {
        if e.file != file {
            file = &e.file;
            let head = format!(" ── logs/{file} ");
            let fill = "─".repeat(w.saturating_sub(head.chars().count() + 1));
            rows.push((None, Line::styled(format!("{head}{fill}"), dim())));
        }
        rows.push((Some(i), row(e, if i == l.sel { Focus::On } else { Focus::Off }, w)));
    }
    let at = rows.iter().position(|(i, _)| *i == Some(l.sel)).unwrap_or(0);
    let start = (at + 1).saturating_sub(room);
    lines.extend(rows.into_iter().skip(start).take(room).map(|(_, line)| line));
    if shown.is_empty() {
        let why = match &l.error {
            Some(e) => e.clone(),
            None if l.entries.is_empty() => "no log files yet".into(),
            None => "no entries match the filter".into(),
        };
        lines.push(Line::styled(cut(&format!("   {why}"), w), if l.error.is_some() { warn() } else { dim() }));
    }
    let title = if l.left_out > 0 {
        format!("2 Log (newest first · {} older entries not shown)", l.left_out)
    } else {
        "2 Log (newest first)".to_string()
    };
    f.render_widget(Paragraph::new(lines).block(pane(&title, l.pane == Pane::List)), area);
}

fn entry_pane(f: &mut Frame, area: Rect, l: &Logs) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::raw("")];
    if let Some(e) = l.selected() {
        let field = |k: &str, v: String| Line::raw(cut(&format!(" {k:<9}{v}"), w));
        lines.push(field("time", e.time.clone()));
        lines.push(Line::from(vec![
            Span::raw(format!(" {:<9}", "level")),
            Span::styled(e.level.as_str(), level_style(e.level)),
        ]));
        lines.push(field("module", e.module.clone()));
        lines.push(field("file", format!("logs/{}", e.file)));
        lines.push(Line::raw(""));
        lines.push(Line::raw(" Message"));
        lines.extend(wrap(&e.message, w.saturating_sub(3)).into_iter().map(|t| Line::raw(format!("   {t}"))));
        lines.push(Line::raw(""));
        lines.push(Line::raw(" Context (lines that follow)"));
        if e.context.is_empty() {
            lines.push(Line::styled("   (none)", dim()));
        }
        lines.extend(e.context.iter().map(|c| Line::raw(cut(&format!("    {c}"), w))));
    }
    let retention = if l.retention.is_empty() { "30 (default)".to_string() } else { l.retention.clone() };
    let foot = [
        Line::styled(" Reads logs/*.log files only,", dim()),
        Line::styled(" never the database.", dim()),
        Line::styled(" Old day files are removed per", dim()),
        Line::styled(format!(" log_retention_days: {retention}"), dim()),
    ];
    let room = area.height.saturating_sub(2) as usize;
    lines.truncate(room.saturating_sub(foot.len() + 1));
    while lines.len() + foot.len() + 1 < room {
        lines.push(Line::raw(""));
    }
    lines.extend(foot);
    f.render_widget(Paragraph::new(lines).block(pane("3 Entry", l.pane == Pane::Entry)), area);
}

/// The Logs viewer with its header (follow on or off), keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    let follow = if app.logs.follow == super::Follow::On { "ON" } else { "off" };
    header(f, head, &format!("Logs  ·  follow: {follow}"), app);
    draw(f, body, &app.logs);
    let text = " Tab pane · ↑↓ move · Enter select · f follow · m module · l level · r refresh · F1 · Esc dashboard";
    f.render_widget(Paragraph::new(Line::styled(text, dim())), keys);
    footer(f, foot, app, "");
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  The daily log files logs/YYYY-MM-DD.log, newest first (never the database).",
        "  A divider starts each day file. The entry pane shows the whole entry and the",
        "  context lines that follow it.",
        "",
        "  m module · l level (round, all first) · in the Filter pane ↑↓ row, ←→ choice",
        "  f follow: the newest entry stays selected as lines arrive; moving ends it",
        "  Tab / Shift+Tab pane · ↑↓ entry · Enter next pane · r read again · Esc dashboard",
        "  Old day files are removed per log_retention_days in magvault.conf (shown only;",
        "  changed in magvault.conf, not here).",
        "",
    ];
    ("Help · Logs".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 84)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::viewer;
    use super::super::Follow;
    use crate::tui::server::tests::{ch, key, press, screen};
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn the_screen_matches_the_mockup_at_both_sizes() {
        let (s, mut a) = viewer("tui-logs-view");
        a.logs.sel = 5;
        for (w, h) in [(120, 36), (150, 42)] {
            let t = screen(&a, w, h);
            for want in [
                "Logs  ·  follow: off",
                "1 Filter",
                "module  all  encoder  ingest  library  logging  settings  system  zmag",
                "level   all  DEBUG  INFO  WARN  ERROR",
                "2 Log (newest first)",
                "time      level  module    message",
                "── logs/2026-11-22.log ─",
                "── logs/2026-11-21.log ─",
                "  21:16:40  INFO   library   Export list updated: 3 clips",
                "▶ 21:15:05  ERROR  zmag      zmag-02 degraded: sdg faulted",
                "  22:31:30  INFO   ingest    Mag 20250520_b71e04 ingested (61 GB)",
                "3 Entry",
                "time     2026-11-22T21:15:05Z",
                "file     logs/2026-11-22.log",
                "Context (lines that follow)",
                "    sdg   FAULTED  too many errors",
                "Reads logs/*.log files only,",
                "log_retention_days: 30",
                "Tab pane · ↑↓ move · Enter select · f follow · m module · l level · r refresh · F1 · Esc dashboard",
            ] {
                assert!(crate::tui::testing::row_has(&t, want), "{w}x{h}: {want}\n{t}");
            }
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_module_filter_with_follow_on_and_the_empty_cases() {
        let (s, mut a) = viewer("tui-logs-view-follow");
        press(&mut a, &[ch('m'), ch('f')]);
        assert_eq!(a.logs.follow, Follow::On);
        for (w, h) in [(120, 36), (150, 42)] {
            let t = screen(&a, w, h);
            for want in ["Logs  ·  follow: ON", "▶ 21:15:40  INFO   encoder   Proxy done for A001_C004.mov", "(none)"]
            {
                assert!(crate::tui::testing::row_has(&t, want), "{w}x{h}: {want}\n{t}");
            }
            assert!(!t.contains("zmag-02 degraded"), "filtered out");
        }
        press(&mut a, &[key(KeyCode::BackTab), key(KeyCode::Down)]);
        assert!(screen(&a, 120, 36).contains("[all]"), "the focused row's choice is marked");
        press(&mut a, &[key(KeyCode::Right), key(KeyCode::Up), key(KeyCode::Right)]);
        assert!(screen(&a, 120, 36).contains("no entries match the filter"));
        a.logs.entries.clear();
        assert!(screen(&a, 120, 36).contains("no log files yet"));
        press(&mut a, &[key(KeyCode::F(1))]);
        assert!(screen(&a, 120, 36).contains("Help · Logs"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_filter_row_wider_than_the_pane_keeps_the_chosen_one_in_sight() {
        let items: Vec<String> = (0..12).map(|i| format!("module{i:02}")).collect();
        let row = |at| {
            let l = super::choices("module", &items, at, super::Focus::On, 60);
            l.spans.iter().map(|s| s.content.to_string()).collect::<String>()
        };
        for (at, chosen) in items.iter().enumerate() {
            let r = row(at);
            assert!(r.contains(&format!("[{chosen}]")) && r.trim_end().chars().count() <= 60, "{at}: {r}");
            assert_eq!(r.trim_end().ends_with('…'), !r.contains("module11"), "{r}");
            assert_eq!(r.contains("module   …") || r.contains("module  …"), !r.contains("module00"), "{r}");
        }
        let all = super::choices("level", &items[..3], 1, super::Focus::Off, 60);
        assert!(!all.spans.iter().any(|s| s.content.contains('…')), "a short row is whole");
    }
}
