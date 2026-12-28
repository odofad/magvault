//! The dashboard: the module menu, what to do next, the checks before a shoot ("Ready for the
//! field") and what happened to the mags lately.

use super::*;
use crate::tui::client::ready::{self, Stand};
use crate::tui::look;
use crate::tui::widgets::{bold, dim, good, key_words, look_mark, next_keys, sel};

/// A log entry as the log has it: its line, then its context lines indented under it.
fn activity(e: &LogEntry) -> Vec<Line<'static>> {
    let context = e.context.iter().map(|c| Line::styled(format!("          {c}"), dim()));
    std::iter::once(Line::raw(format!(" {}", e.line))).chain(context).collect()
}

/// A new client, before its first server.
const NOT_JOINED: &str = "Join this computer to the server: the admin does it (s, server host).";

/// What to do next, and what after that.
fn next_pane(f: &mut Frame, area: Rect, app: &App) {
    let mut waits = app.waiting().into_iter();
    // Without a server there is no list of places, and no card can be copied.
    let joined = app.snap.server != ServerState::NotConfigured || app.snap.lists_at.is_some();
    let nothing = if joined { "Insert a camera card, then press i to ingest." } else { NOT_JOINED };
    let first = waits.next().filter(|_| joined).unwrap_or_else(|| nothing.into());
    let mut l = vec![Line::styled(format!(" {first}"), bold())];
    l.extend(waits.next().map(|then| Line::raw(format!(" Then: {then}"))));
    f.render_widget(Paragraph::new(l).block(pane("Next", false)), area);
}

/// Words that lead nowhere in quiet, a key among them bold.
fn quiet(text: &str) -> Vec<Span<'static>> {
    key_words(text).spans.into_iter().map(|s| if s.style == Style::default() { s.style(dim()) } else { s }).collect()
}

/// "Ready for the field": each check on one line, or on two where it is long.
fn ready_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    let checks = ready::checks(app);
    // The first column is as wide as its longest line, within half of the pane.
    let what_w = checks.iter().map(|c| c.what.chars().count()).max().unwrap_or(0).min(width / 2);
    let mut l = Vec::new();
    for c in &checks {
        let (mark, style) = match c.stand {
            Stand::Good => (look::DONE, good()),
            Stand::ToDo => (look::LOOK, look_mark()),
            Stand::Unknown => (look::NOT_YET, dim()),
        };
        let mut row = vec![Span::styled(format!(" {mark}  "), style)];
        let pad = what_w.saturating_sub(c.what.chars().count());
        if c.what.chars().count() + 7 + pad + c.says.chars().count() <= width {
            row.push(Span::raw(format!("{}{}   ", c.what, " ".repeat(pad))));
            row.extend(quiet(&c.says));
            l.push(Line::from(row));
            continue;
        }
        let what = wrap_indent(&c.what, width, "    ");
        row.push(Span::raw(what[0].trim_start().to_string()));
        l.push(Line::from(row));
        l.extend(what.into_iter().skip(1).map(Line::raw));
        l.extend(wrap_indent(&c.says, width, "      ").iter().map(|t| Line::from(quiet(t))));
    }
    let left = checks.iter().any(|c| c.stand != Stand::Good);
    l.push(Line::styled(format!(" {}", ready::verdict(&checks)), if left { dim() } else { good() }));
    l
}

/// What happened to the mags, newest first; the log itself while the details are on.
fn lately_pane(f: &mut Frame, area: Rect, app: &App) {
    let width = usize::from(area.width.saturating_sub(2));
    let today = crate::time::local_date(app.now());
    let mut lines: Vec<Line> = Vec::new();
    if app.show_tech {
        lines.extend(app.snap.activity.iter().flat_map(activity));
    } else {
        lines.extend(app.snap.lately.iter().map(|e| {
            let at = crate::time::when(e.at);
            // The day only where it is not today's.
            let at = if crate::time::local_date(e.at) == today { &at[at.len() - 5..] } else { &at };
            let mark = if e.concern { look::LOOK } else { " " };
            Line::from(vec![
                Span::styled(format!(" {at}  "), dim()),
                Span::styled(format!("{mark} "), look_mark()),
                Span::raw(e.text.clone()),
            ])
        }));
    }
    if lines.is_empty() {
        lines.push(Line::styled(" nothing yet", dim()));
    }
    // Wrapped, not cut at the pane's edge: the newest lines are the ones read.
    let lines: Vec<Line> = lines.iter().flat_map(|l| crate::tui::widgets::wrap_line(l, width)).collect();
    f.render_widget(Paragraph::new(lines).block(pane("Lately", false)), area);
}

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    header(f, head, "Dashboard", app);
    let menu_w = if area.width >= 150 { 30 } else { 26 };
    let [menu, right] = Layout::horizontal([Constraint::Length(menu_w), Constraint::Fill(1)]).areas(body);
    modules_pane(f, menu, app);

    let checks = match ready::shown(&app.snap) {
        true => ready_lines(app, usize::from(right.width.saturating_sub(2))),
        false => Vec::new(),
    };
    let ready_h = if checks.is_empty() { 0 } else { checks.len() as u16 + 2 };
    let [next, field, recent] =
        Layout::vertical([Constraint::Length(4), Constraint::Length(ready_h), Constraint::Fill(1)]).areas(right);
    next_pane(f, next, app);
    if !checks.is_empty() {
        f.render_widget(Paragraph::new(checks).block(pane("Ready for the field", false)), field);
    }
    lately_pane(f, recent, app);
    let clean = if app.clean_due().is_some() { "c empty the field drives" } else { "" };
    let keys = next_keys(&["i ingest", "g logging", clean, "↑↓ Enter open"], "q quit");
    show_keys(f, foot, &keys);
}

/// Modules: the menu and the keys.
fn modules_pane(f: &mut Frame, menu: Rect, app: &App) {
    let mut lines = vec![Line::raw("")];
    for (i, (k, name)) in app.menu().iter().enumerate() {
        lines.push(Line::raw(format!("{}{k}  {name}", sel(i == app.dash_sel))));
        lines.push(Line::raw(""));
    }
    lines.push(key_words(" r read again"));
    lines.push(key_words(" d details"));
    f.render_widget(Paragraph::new(lines).block(pane("Modules", true)), menu);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn committer_down_is_never_shown_as_reachable() {
        let mut s = snapshot();
        s.server = ServerState::CommitterDown("magvaultclient@archive".into(), "no heartbeat for 40 s".into());
        s.staging_pending = vec![F1.into()];
        let mut app = App::new(s, Vec::new());
        let d = screen(&app, 150, 42, "dashboard-committer-down");
        for want in [
            "◐ server not taking mags",
            "Then: The server is not taking mags right now. They wait here, safely. Tell the admin.",
            "The server is not taking mags",
        ] {
            assert!(d.contains(want), "dashboard misses {want:?}\n{d}");
        }
        assert!(!d.contains("reachable") && !d.contains("committer") && !d.contains("● server ready"), "{d}");
        press(&mut app, &[ch('i')]);
        let i = screen(&app, 150, 42, "ingest-committer-down");
        assert!(
            crate::tui::testing::row_has(&i, "Server          not taking mags right now: the mag waits here"),
            "{i}"
        );
        assert!(i.contains("! No field backup, and the server does not answer"), "{i}");
        assert!(!i.contains("reachable"), "{i}");
        press(&mut app, &[ch('d')]);
        assert!(screen(&app, 150, 42, "ingest-committer-down-details").contains("(magvaultclient@archive)"));
    }

    #[test]
    fn the_checks_are_whole_at_both_sizes_and_c_empties_the_drives() {
        let mut s = snapshot();
        s.sets = vec![set("FIELD-A", Some(crate::fieldset::MagState::Synced))];
        s.staging_usage = (3 * GB, 20 * GB);
        let mut app = App::new(s, Vec::new());
        for (w, h) in [(120, 36), (150, 42)] {
            let d = screen(&app, w, h, "dashboard-ready");
            for want in [
                "Ready for the field",
                "!  Projects, places and people are missing",
                "✓  Nothing waits from the last shoot",
                "20.0 GB free",
                "!  FIELD-A still holds 1 mag",
                "all safe on the server   c empties both drives",
                "3 things to do before this computer is ready for the field.",
                "Lately",
                "c empty the field drives",
            ] {
                assert!(d.contains(want), "{w}x{h} misses {want:?}\n{d}");
            }
        }
        press(&mut app, &[ch('c')]);
        assert!(screen(&app, 120, 36, "dashboard-clean").contains("All mags on FIELD-A are on the server."));
        press(&mut app, &[key(KeyCode::Esc)]);
        app.snap.sets.clear();
        assert!(press(&mut app, &[ch('c')]).is_empty() && app.popup.is_none(), "nothing to empty");
    }
}
