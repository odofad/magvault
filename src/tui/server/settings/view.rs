//! Drawing the server's Settings screen (docs/mockups/settings.md): 1 path.conf roots on
//! the left, 2 Selected setting on the right, and "Discard changes?" over them when asked.

use super::{Discard, Row, Settings};
use crate::config::roots::RootCheck;
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::{cut, dim, good, pane, popup_frame, sel, warn};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw(f: &mut Frame, area: Rect, s: &Settings) {
    let wide = area.width >= 150;
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(if wide { 46 } else { 36 })]).areas(area);
    roots_pane(f, left, s);
    selected_pane(f, right, s);
    if let Some(d) = s.asking {
        let what = match d {
            Discard::Leave => "leave Settings",
            Discard::Reload => "read path.conf again",
        };
        let lines = vec![
            Line::raw(""),
            Line::raw(format!("  Discard changes and {what}?")),
            Line::styled("  The edited roots are not saved.", dim()),
            Line::raw(""),
            Line::styled("  y discard · n / Esc keep editing", dim()),
        ];
        popup_frame(f, area, "Discard changes?", lines, 56);
    }
}

/// `✓ exists`, `+ will be created`, `✖ <why>`.
pub fn check_text(c: &RootCheck) -> (String, Style) {
    match c {
        RootCheck::Exists => ("✓ exists".into(), good()),
        RootCheck::WillCreate => ("+ will be created".into(), Style::default()),
        RootCheck::NotSet => ("· not set".into(), dim()),
        RootCheck::Error(e) => (format!("✖ {e}"), warn()),
    }
}

fn roots_pane(f: &mut Frame, area: Rect, s: &Settings) {
    let w = area.width.saturating_sub(2) as usize;
    // The value column takes what the key and check columns leave.
    let vw = w.saturating_sub(20 + 26).max(20);
    let mut lines = vec![Line::raw(""), Line::styled(format!(" {:<18}value", "setting"), dim())];
    for (i, r) in s.rows.iter().enumerate() {
        lines.push(row_line(s, i, r, vw));
    }
    if let Some(e) = &s.error {
        lines.push(Line::styled(cut(&format!(" {e}"), w), warn()));
    }
    lines.extend([
        Line::raw(""),
        Line::styled(" ✓ exists   + can be created   ✖ error", dim()),
        Line::raw(""),
        Line::raw(" magvault.conf (non-path settings)"),
        Line::raw("   none defined"),
        Line::styled("   Future settings appear here when a module needs them.", dim()),
    ]);
    let foot = [
        Line::styled(" Ctrl+S writes the files · r reload from disk", dim()),
        Line::styled(" Roots are read from path.conf.", dim()),
        Line::raw(""),
        Line::raw(""),
    ];
    let room = area.height.saturating_sub(2) as usize;
    while lines.len() + foot.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(foot);
    f.render_widget(Paragraph::new(lines).block(pane("1 path.conf roots", true)), area);
}

fn row_line(s: &Settings, i: usize, r: &Row, vw: usize) -> Line<'static> {
    let value = match (&s.editing, i == s.sel) {
        (Some(t), true) => t.with_cursor(vw.saturating_sub(1)),
        _ => cut(&r.value, vw.saturating_sub(2)),
    };
    let mark = if r.changed() { "*" } else { " " };
    let (check, style) = check_text(&r.check);
    let head = format!(" {}{:<16}{mark}{:<vw$}", sel(i == s.sel), r.key, value);
    Line::from(vec![Span::raw(head), Span::styled(cut(&check, 26), style)])
}

fn selected_pane(f: &mut Frame, area: Rect, s: &Settings) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::raw("")];
    if let Some(r) = s.row() {
        // A long path goes on in the next row: its end says which folder it is.
        let mut field = |k: &str, v: &str| {
            let rows = crate::tui::widgets::wrap_line(&Line::raw(v.to_string()), w.saturating_sub(11));
            for (i, row) in rows.iter().enumerate() {
                lines.push(Line::raw(format!(" {:<10}{row}", if i == 0 { k } else { "" })));
            }
        };
        field("file", "path.conf");
        field("key", &r.key);
        field("on disk", &r.disk);
        if r.changed() {
            field("edited", &r.value);
        }
        lines.push(Line::raw(""));
        lines.push(Line::raw(" Validation"));
        let (text, style) = check_text(&r.check);
        for l in crate::tui::widgets::wrap(&text, w.saturating_sub(3)) {
            lines.push(Line::styled(format!(" {l}"), style));
        }
    }
    lines.push(Line::raw(""));
    if s.blocked().is_some() {
        lines.push(Line::styled(" Save is blocked while any root", warn()));
        lines.push(Line::styled(" has an error.", warn()));
        lines.push(Line::raw(""));
    }
    let others: Vec<&Row> = s.rows.iter().enumerate().filter(|(i, _)| *i != s.sel).map(|(_, r)| r).collect();
    let bad = others.iter().filter(|r| !r.check.ok()).count();
    lines.push(Line::raw(" Other roots"));
    let unset = others.iter().filter(|r| r.check == RootCheck::NotSet).count();
    lines.push(Line::raw(format!("   {} ✓ exist or can be created", others.len() - bad - unset)));
    if bad > 0 {
        lines.push(Line::styled(format!("   {bad} ✖ with an error"), warn()));
    }
    lines.push(Line::raw(""));
    lines.push(Line::raw(" Writes"));
    lines.push(Line::raw("   path.conf (through serve)"));
    lines.push(Line::raw("   magvault.conf (nothing yet)"));
    lines.push(Line::styled(" Moves no data. Restart serve", dim()));
    lines.push(Line::styled(" after a save.", dim()));
    let room = area.height.saturating_sub(2) as usize;
    while lines.len() + 1 < room {
        lines.push(Line::raw(""));
    }
    let keys = if s.editing.is_some() { crate::tui::settings::TYPING_PANE } else { " Enter edit · Esc dashboard" };
    lines.push(Line::styled(keys, dim()));
    f.render_widget(Paragraph::new(lines).block(pane("2 Selected setting", false)), area);
}

/// The Settings screen with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    let title = if app.settings.dirty() { "Settings (admin)  ·  unsaved changes" } else { "Settings (admin)" };
    header(f, head, title, app);
    draw(f, body, &app.settings);
    let line = if app.settings.editing.is_some() {
        crate::tui::settings::TYPING_KEYS
    } else {
        " ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Ctrl+L lists · a apps · F1 · Esc dashboard"
    };
    f.render_widget(Paragraph::new(Line::styled(line, dim())), keys);
    footer(f, foot, app, "");
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  The nine path.conf roots: where Magvault keeps mags, proxies, bins, the",
        "  database, logs, profiles, custom encodes, and its event folder (events,",
        "  requests and answers). Admin only.",
        "",
        "  ↑↓ root · Enter edit its value (Enter keeps it, Esc puts it back)",
        "  Each value is checked as it is typed: ✓ exists (and is writable),",
        "  + will be created by the save, ✖ what is wrong. event_folder not set: an",
        "  older install, with its requests and answers under mags/.incoming.",
        "  Ctrl+S sends the changed roots to serve, which checks them again, writes",
        "  path.conf and creates what is missing. Save is blocked while any root has",
        "  an error. A save moves no data: restart serve to use the new roots.",
        "  r reads path.conf again · Esc dashboard (both ask if something is unsaved)",
        "  magvault.conf has no settings yet.",
        "  Ctrl+L the locations and people lists ingest picks from (also l in the",
        "  Project manager) · a the programs that may read the archive.",
        "",
    ];
    ("Help · Settings".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 82)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::settings_app;
    use super::*;
    use crate::tui::server::tests::{key, press, screen};
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn the_screen_matches_the_mockup_at_both_sizes() {
        let mut a = settings_app();
        a.settings.sel = 4;
        a.settings.rows[4].value = "/var/log/magvault".into();
        a.settings.rows[4].check = RootCheck::Error("not writable by this account".into());
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in [
                "Settings (admin)  ·  unsaved changes",
                "1 path.conf roots",
                "2 Selected setting",
                "▶ logs",
                "/var/log/magvault",
                "✖ not writable by this",
                "custom_encode",
                "+ will be created",
                "✓ exists",
                "encoders",
                "magvault.conf (non-path settings)",
                "none defined",
                "Ctrl+S writes the files · r reload from disk",
                "on disk   /srv/magvault/logs",
                "edited    /var/log/magvault",
                "Save is blocked while any root",
                "8 ✓ exist or can be created",
                "magvault.conf (nothing yet)",
                "↑↓ move · Enter edit · Ctrl+S save · r reload from disk · Ctrl+L lists · a apps · F1 · Esc dashboard",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
        press(&mut a, &[key(KeyCode::Esc)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Discard changes and leave Settings?"), "{s}");
    }

    #[test]
    fn a_clean_screen_has_no_unsaved_mark_and_the_value_being_typed_has_a_cursor() {
        let mut a = settings_app();
        let s = screen(&a, 120, 36);
        assert!(!s.contains("unsaved changes") && !s.contains("Save is blocked"), "{s}");
        press(&mut a, &[key(KeyCode::Enter)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("/srv/magvault/mags▏"));
        assert!(s.contains("Enter keep · Esc put back") && !s.contains("Esc dashboard"), "{s}");
        // A path wider than the pane is whole, on two rows.
        press(&mut a, &[key(KeyCode::Esc)]);
        a.settings.rows[0].disk = "/srv/magvault/a-long-name/custom_encode_folder".into();
        let s = screen(&a, 120, 36);
        assert!(s.contains("on disk   /srv/magvault/a-long-") && s.contains("name/custom_encode_"), "{s}");
    }
}
