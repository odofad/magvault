//! The dashboard: server status, field sets and staging with what waits for the server,
//! the module menu, the recent activity from the daily logs and the next action.

use super::*;

/// A log entry for the screen: its line, then its context lines indented under it.
fn activity(e: &LogEntry, tech: bool) -> Vec<Line<'static>> {
    let mut out = vec![if tech { Line::raw(format!(" {}", e.line)) } else { entry_line(&e.line) }];
    for c in &e.context {
        let text = if tech { c.clone() } else { scrub(c, false) };
        out.push(Line::styled(format!("          {text}"), dim()));
    }
    out
}

/// A log line `2026-11-26T23:33:41Z  INFO   ingest    message` for the screen.
fn entry_line(raw: &str) -> Line<'static> {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.len() < 4 || parts[0].len() < 16 || !parts[0].ends_with('Z') {
        return Line::raw(format!(" {}", scrub(raw, false)));
    }
    let time = &parts[0][11..16];
    let level = parts[1];
    let after_level = raw.find(level).map(|i| i + level.len()).unwrap_or(0);
    let after_module =
        raw[after_level..].find(parts[2]).map(|i| after_level + i + parts[2].len()).unwrap_or(after_level);
    let msg = scrub(raw[after_module..].trim(), false);
    let mark = match level {
        "WARN" => "⚠ ",
        "ERROR" => "✖ ",
        "DEBUG" => "· ",
        _ => "",
    };
    let st = if matches!(level, "WARN" | "ERROR") { warn() } else { Style::default() };
    Line::styled(format!(" {time}  {mark}{msg}"), st)
}

/// The one thing to do next, for the dashboard.
fn dashboard_next(app: &App) -> String {
    let pending = app.pending_total();
    match (&app.snap.server, pending) {
        (ServerState::CommitterDown(..), p) if p > 0 => {
            format!("{p} mag(s) wait for the server. Its committer is down: ask for `magvault serve` to be started.")
        }
        (ServerState::CommitterDown(..), _) => {
            "The server's committer is down: ingest still copies locally; sync waits.".into()
        }
        (ServerState::Offline(..), p) if p > 0 => {
            format!("{p} mag(s) wait for the server. Connect, then press y to sync.")
        }
        (ServerState::Ready(_), p) if p > 0 => format!("{p} mag(s) wait for the server. Press y to sync."),
        _ if !app.snap.cards.is_empty() => format!("{} card(s) detected. Press i to ingest.", app.snap.cards.len()),
        _ => "Insert a camera card, then press i to ingest.".into(),
    }
}

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let tech = app.show_tech;
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    header(f, head, "Dashboard", app);
    let menu_w = if area.width >= 150 { 30 } else { 26 };
    let [menu, right] = Layout::horizontal([Constraint::Length(menu_w), Constraint::Fill(1)]).areas(body);
    modules_pane(f, menu, app);

    let [next, top, recent] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(9), Constraint::Fill(1)]).areas(right);
    f.render_widget(
        Paragraph::new(Line::styled(
            format!(" {}", dashboard_next(app)),
            Style::default().add_modifier(Modifier::BOLD),
        ))
        .block(pane("Next", false)),
        next,
    );
    let [srv, local] = Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(top);
    server_pane(f, srv, app);

    local_pane(f, local, app);
    let lines: Vec<Line> = if app.snap.activity.is_empty() {
        vec![Line::styled(" nothing logged yet", dim())]
    } else {
        // Wrapped, not cut at the pane's edge: the newest lines are the ones read.
        let width = usize::from(recent.width.saturating_sub(2));
        app.snap
            .activity
            .iter()
            .flat_map(|a| activity(a, tech))
            .flat_map(|l| crate::tui::widgets::wrap_line(&l, width))
            .collect()
    };
    f.render_widget(Paragraph::new(lines).block(pane("4 Recent activity", false)), recent);
    f.render_widget(
        Paragraph::new(" ↑↓ Enter open · i ingest · y sync · r refresh · d details · h server dashboard · s settings · F1 help · q quit")
            .style(dim()),
        foot,
    );
}

/// 1 Modules: the menu and the keys.
fn modules_pane(f: &mut Frame, menu: Rect, app: &App) {
    let mut lines = vec![Line::raw("")];
    for (i, (k, name)) in MENU.iter().enumerate() {
        lines.push(Line::raw(format!("{}[{k}] {name}", sel(i == app.dash_sel))));
        lines.push(Line::raw(""));
    }
    lines.push(Line::styled(" g h: later phases", dim()));
    lines.push(Line::raw(""));
    lines.push(Line::styled(" ↑↓ move   Enter open", dim()));
    lines.push(Line::styled(" y sync   r refresh", dim()));
    lines.push(Line::styled(" d details   F1 help", dim()));
    lines.push(Line::styled(" q quit", dim()));
    f.render_widget(Paragraph::new(lines).block(pane("1 Modules", true)), menu);
}

/// 2 Server: its state in plain words and what it means for the mags.
fn server_pane(f: &mut Frame, srv: Rect, app: &App) {
    let tech = app.show_tech;
    let mut s = vec![
        Line::raw(""),
        Line::styled(format!(" {}", server_text(&app.snap.server, false)), server_style(&app.snap.server)),
    ];
    match &app.snap.server {
        ServerState::Ready(_) => s.push(Line::raw(" Uploads are verified and committed.")),
        ServerState::CommitterDown(_, why) => {
            s.push(Line::raw(" The server answers but does not commit"));
            s.push(Line::raw(" (magvault serve is not running)."));
            if tech {
                s.push(Line::styled(format!(" {why}"), dim()));
            }
        }
        ServerState::Offline(_, why) => {
            s.push(Line::raw(" Mags wait locally until it is back."));
            if tech {
                s.push(Line::styled(format!(" {why}"), dim()));
            }
        }
        ServerState::NotConfigured => s.push(Line::raw(" Mags stay local (no server in the config).")),
        ServerState::Connecting => s.push(Line::raw(" Asking the server; nothing is sent yet.")),
    }
    if tech {
        s.push(Line::styled(format!(" host {}", app.snap.server.host()), dim()));
        s.push(Line::styled(" queue depth not reported yet (Phase 2)", dim()));
    }
    f.render_widget(Paragraph::new(s).wrap(Wrap { trim: false }).block(pane("2 Server", false)), srv);
}

/// 3 Local media: staging (what it holds, its space), field sets and USB drives.
fn local_pane(f: &mut Frame, local: Rect, app: &App) {
    let tech = app.show_tech;
    let n = app.snap.staging_pending.len();
    let k = app.snap.staging_synced.len();
    let staged = match (n, k) {
        (0, 0) => " Local staging   empty".to_string(),
        (n, 0) => format!(" Local staging   {n} mag(s) waiting for the server"),
        (0, k) => format!(" Local staging   {k} on the server, kept"),
        (n, k) => format!(" Local staging   {n} waiting for the server · {k} on the server, kept"),
    };
    let (used, free) = app.snap.staging_usage;
    let mut l = vec![
        Line::raw(""),
        Line::raw(staged),
        Line::raw(format!(
            "                 {}  {} used / {} free",
            space_bar(used, free, 16),
            human(used),
            human(free)
        )),
    ];
    if tech {
        l.push(Line::styled(format!("                 {}", app.snap.staging.display()), dim()));
    }
    for set in &app.snap.sets {
        l.push(Line::raw(format!(" Field set {}  {} · {}", set.label, human(set.set_size), set_state(set))));
    }
    for d in &app.snap.drives {
        l.push(Line::raw(format!(" USB  {}", drive_text(d, tech))));
    }
    if app.snap.sets.is_empty() && app.snap.drives.is_empty() {
        l.push(Line::styled(" No field drive connected.", dim()));
    }
    let width = usize::from(local.width.saturating_sub(2));
    let l: Vec<Line> = l.iter().flat_map(|l| crate::tui::widgets::wrap_line(l, width)).collect();
    f.render_widget(Paragraph::new(l).block(pane("3 Local media", false)), local);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;

    #[test]
    fn committer_down_is_never_shown_as_reachable() {
        let mut s = snapshot();
        s.server = ServerState::CommitterDown("magvaultclient@courage".into(), "no heartbeat for 40 s".into());
        s.staging_pending = vec![F1.into()];
        let mut app = App::new(s, Vec::new());
        let d = screen(&app, 150, 42, "dashboard-committer-down");
        for want in [
            "◐ server up, committer down",
            "1 mag(s) wait for the server. Its committer is down",
            "The server answers but does not commit",
        ] {
            assert!(d.contains(want), "dashboard misses {want:?}\n{d}");
        }
        assert!(!d.contains("reachable") && !d.contains("● server ready"), "{d}");
        press(&mut app, &[ch('i')]);
        let i = screen(&app, 150, 42, "ingest-committer-down");
        assert!(
            crate::tui::testing::row_has(&i, "Server          server up, committer down — the mag waits locally"),
            "{i}"
        );
        assert!(i.contains("[!] No backup and server sync not confirmed"), "{i}");
        assert!(!i.contains("reachable"), "{i}");
        press(&mut app, &[ch('d')]);
        assert!(screen(&app, 150, 42, "ingest-committer-down-details").contains("(magvaultclient@courage)"));
    }
    #[test]
    fn local_media_is_whole_at_both_sizes() {
        let mut s = snapshot();
        s.staging_pending = Vec::new();
        s.staging_synced = (0..19).map(|i| format!("mag-{i}")).collect();
        s.staging_usage = (3_100_000_000, 10_700_000_000);
        let app = App::new(s, Vec::new());
        for (w, h) in [(120, 36), (150, 42)] {
            let d = screen(&app, w, h, "dashboard-local-media");
            assert!(d.contains("19 on the server, kept"), "{d}");
            assert!(d.contains("3.1 GB") && d.contains("10.7 GB") && d.contains("free "), "{d}");
        }
    }
}
