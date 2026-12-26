//! Drawing the server TUI: header and footer, the dashboard, the Project manager, and the
//! popups. The Encoder's screen and new-job popup are in `encoder/view.rs`.

use super::{App, Popup, Screen, MIN_H, MIN_W};
use crate::encoder::queue::JobStatus;
use crate::tui::widgets::{dim, good, pane, popup_frame, sel, warn};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

/// serve's state as the screens say it: "server running", "server not running: …". The
/// gate keeps sending "serve alive" / "serve down: …" (clients read those words); "serve"
/// read like a typo of "server" (serval close-out a6e31e8, finding 10).
pub(super) fn server_state(st: Option<&crate::gate::ServeState>) -> String {
    use crate::gate::ServeState;
    match st {
        None => "server ?".into(),
        Some(ServeState::Alive) => "server running".into(),
        Some(ServeState::Down(why)) => format!("server not running: {why}"),
        Some(ServeState::Unknown(why)) => format!("server state unknown: {why}"),
    }
}

/// Green when serve runs, amber otherwise.
fn serve_style(app: &App) -> Style {
    if app.data.serve.as_ref().is_some_and(|s| s.is_alive()) {
        good()
    } else {
        warn()
    }
}

pub(super) fn header(f: &mut Frame, area: Rect, title: &str, app: &App) {
    let who = if app.producer { format!("{} · producer", app.user) } else { format!("{} · admin", app.user) };
    let left = format!(" MAGVAULT  ·  server  ·  {title}  ·  {who}");
    let st = server_state(app.data.serve.as_ref());
    let pad = (area.width as usize).saturating_sub(left.chars().count() + st.chars().count() + 1);
    let style = serve_style(app);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(left, Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(" ".repeat(pad)),
            Span::styled(st, style),
        ])),
        area,
    );
}

pub(super) fn footer(f: &mut Frame, area: Rect, app: &App, keys: &str) {
    let line = match (&app.requests.batch, &app.status) {
        // A key refused while waiting (status is cleared when requests are sent): say both.
        (Some(p), Some(n)) if !n.ok() => {
            Line::styled(format!(" {} ({} request(s) sent, waiting)", n.text, p.reqs.len()), warn())
        }
        (Some(p), _) => {
            Line::styled(format!(" sent {} request(s) to serve; waiting for the answer …", p.reqs.len()), warn())
        }
        // One row: its end (where to, what happened) stays on screen.
        (None, Some(n)) => Line::styled(
            format!(" {}", crate::util::fit_line(&n.text, area.width.saturating_sub(1) as usize)),
            n.style(),
        ),
        _ => Line::styled(keys.to_string(), dim()),
    };
    f.render_widget(Paragraph::new(line), area);
}

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    if area.width < MIN_W || area.height < MIN_H {
        f.render_widget(
            Paragraph::new(format!(
                "Magvault needs at least {MIN_W}x{MIN_H} cells (now {}x{}). Resize the terminal. q quits.",
                area.width, area.height
            ))
            .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let [head, body, keys, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)])
            .areas(area);
    match app.screen {
        Screen::Dashboard => {
            header(f, head, "Dashboard", app);
            dashboard(f, body, app);
            f.render_widget(Paragraph::new(Line::styled(dashboard_keys(app, keys.width), dim())), keys);
            footer(f, foot, app, "");
        }
        Screen::Encoder => super::encoder::view::screen(f, [head, body, keys, foot], app),
        Screen::Projects => super::project_manager::view::screen(f, [head, body, keys, foot], app),
        Screen::Logging => super::logging::screen(f, [head, body, keys, foot], app),
        Screen::Library => super::library::view::screen(f, [head, body, keys, foot], app),
        Screen::Bins => super::bins::view::screen(f, [head, body, keys, foot], app),
        Screen::Settings => super::settings::view::screen(f, [head, body, keys, foot], app),
        Screen::Logs => super::logs::view::screen(f, [head, body, keys, foot], app),
        Screen::Keys => super::clientkeys::view::screen(f, [head, body, keys, foot], app),
        Screen::Zmag => super::zmag::view::screen(f, [head, body, keys, foot], app),
        Screen::Profiles => super::profiles::view::screen(f, [head, body, keys, foot], app),
    }
    if let Some(p) = &app.popup {
        popup(f, area, app, p);
    }
}

/// The dashboard's keys line, from [`MODULES`] (the producer has no admin modules).
/// The Dashboard's keys line: each module's letter and name when the line fits `width`;
/// else the shared keys only, since the Modules pane lists every module with its letter.
pub(super) fn dashboard_keys(app: &App, width: u16) -> String {
    let modules: Vec<String> = app.menu().iter().map(|m| format!("{} {}", m.key, m.short)).collect();
    let (help, snaps) = if app.producer { ("F1 help", "") } else { ("F1", "f snapshots · ") };
    let full = format!(" {} · {snaps}r refresh · d details · {help} · q quit", modules.join(" · "));
    if full.chars().count() <= width as usize {
        full
    } else {
        format!(" ↑↓ Enter open · a module's letter opens it · {snaps}r refresh · d details · F1 help · q quit")
    }
}

/// The Dashboard's help (F1): what it shows and its keys.
fn dashboard_help(app: &App) -> Panel {
    let mut l = vec![
        Line::raw(""),
        Line::raw("  The Dashboard shows serve's state, the projects, the mags waiting in"),
        Line::raw("  temp projects and the encoder queue. Each module opens from here:"),
        Line::raw(""),
    ];
    for m in app.menu() {
        l.push(Line::raw(format!("  {}   {}", m.key, m.name)));
    }
    for line in [
        "",
        "  ↑↓ and Enter open the selected module, as its letter does.",
        "  Cold pulls: mags asked back from a zmag, by an export or a program, and the",
        "  zmags to dock one of (admin; z, then u, has them all).",
        "  f the snapshots of mags and proxies, and their space (admin)",
        "  r refresh · d details · q quit",
        "",
    ] {
        l.push(Line::raw(line));
    }
    ("Help · Dashboard".into(), l, 80)
}

/// The mags asked back from a zmag: the admin docks the zmag named.
fn pull_lines(pulls: &[String], w: usize) -> Vec<Line<'static>> {
    const SHOWN: usize = 3;
    // Wrapped here, so that a long one goes on under its own text.
    let shown = pulls.iter().take(SHOWN);
    let mut text: Vec<String> =
        shown.flat_map(|p| crate::tui::widgets::wrap(&crate::util::esc(p), w.saturating_sub(16))).collect();
    if pulls.len() > SHOWN {
        text.push(format!("and {} more: z, then u", pulls.len() - SHOWN));
    }
    let label = |i: usize| if i == 0 { "Cold pulls" } else { "" };
    text.into_iter().enumerate().map(|(i, t)| Line::styled(format!("  {:<13}{t}", label(i)), warn())).collect()
}

fn dashboard(f: &mut Frame, area: Rect, app: &App) {
    let [menu, right] = Layout::horizontal([Constraint::Length(30), Constraint::Fill(1)]).areas(area);
    let mut m = vec![Line::raw("")];
    for (i, row) in app.menu().iter().enumerate() {
        m.push(Line::raw(format!("  {}{}  {}", sel(i == app.dsel), row.key, row.name)));
    }
    m.push(Line::raw(""));
    m.push(Line::styled("  ↑↓ move · Enter open", dim()));
    f.render_widget(Paragraph::new(m).block(pane("Modules", true)), menu);
    let c = &app.data.counts;
    let mut l = vec![
        Line::raw(""),
        Line::from(vec![
            Span::raw("  Server       "),
            Span::styled(
                server_state(app.data.serve.as_ref()).trim_start_matches("server ").to_string(),
                serve_style(app),
            ),
        ]),
        Line::raw(""),
        Line::raw(format!("  Projects     {} open real · {} temp (T) · {} closed", c.open_real, c.temps, c.closed)),
    ];
    if c.temps > 0 {
        l.push(Line::styled(
            format!("  Waiting      {} mag(s) in temp projects, for a producer to", c.temp_mags),
            warn(),
        ));
        l.push(Line::styled("               merge or approve them (m Project manager)", warn()));
    }
    let running = app
        .data
        .jobs
        .iter()
        .filter(|j| j.status == JobStatus::Running)
        .map(|j| format!("{} {}%", j.name, j.progress))
        .collect::<Vec<_>>();
    l.push(Line::raw(format!(
        "  Encoder      {} job(s) queued{}{}",
        c.queued_jobs,
        if app.data.paused { " · PAUSED" } else { "" },
        if running.is_empty() { String::new() } else { format!(" · running {}", running.join(", ")) }
    )));
    l.extend(health_lines(app.data.health.as_ref()));
    if !app.producer {
        l.extend(pull_lines(&app.data.pulls, right.width.saturating_sub(2) as usize));
        l.extend(super::snapshots::dashboard_lines(&app.data.snapshots, crate::time::now_secs()));
    }
    if let Some(e) = &app.data.error {
        l.push(Line::raw(""));
        l.push(Line::styled(format!("  Database: {e}"), warn()));
    }
    f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }).block(pane("Status", false)), right);
}

/// The dashboard's Health rows: the health file as outside monitors see it (PLAN.md D34).
fn health_lines(h: Option<&crate::health::Check>) -> Vec<Line<'static>> {
    use crate::health::Check;
    match h {
        None => Vec::new(),
        Some(Check::Ok) => vec![Line::raw("  Health       ok")],
        Some(Check::Unreadable(why)) => vec![Line::styled(format!("  Health       file unreadable: {why}"), warn())],
        Some(Check::Problems(lines)) => {
            let mut l = vec![Line::styled(format!("  Health       {} problem(s)", lines.len()), warn())];
            l.extend(lines.iter().map(|p| Line::styled(format!("               {p}"), warn())));
            l
        }
    }
}

fn popup(f: &mut Frame, area: Rect, app: &App, p: &Popup) {
    let (title, lines, w): (String, Vec<Line>, u16) = match p {
        Popup::Message(m) => {
            let mut l = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(crate::tui::widgets::closes());
            (if app.screen == Screen::Encoder { "Encoder" } else { "Project manager" }.into(), l, 96)
        }
        Popup::Notice(title, m) | Popup::Failed(title, m) => {
            // Wrapped inside the popup's margin; an action that did not run has its reason
            // (the last line) in amber, as the footer.
            let failed = matches!(p, Popup::Failed(..));
            let mut l = vec![Line::raw("")];
            for (i, s) in m.iter().enumerate() {
                let style = if failed && i + 1 == m.len() { warn() } else { Style::default() };
                l.extend(crate::tui::widgets::wrap(s, 88).into_iter().map(|t| Line::styled(format!("  {t}"), style)));
            }
            l.push(Line::raw(""));
            l.push(crate::tui::widgets::closes());
            (title.clone(), l, 96)
        }
        Popup::Help => crate::tui::widgets::help_popup(screen_help(app)),
        Popup::About => crate::tui::widgets::about_panel(),
        Popup::Confirm { text, .. } => {
            let mut l = vec![Line::raw("")];
            l.extend(text.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(Line::raw("  [ y  Send to serve ]"));
            l.push(Line::styled("  Esc / n cancels", dim()));
            ("Confirm".into(), l, 100)
        }
        Popup::NewJob(nj) => super::encoder::view::new_job_panel(app, nj),
        Popup::Merge { temp, into, sel: s } => {
            let mut l = vec![
                Line::raw(""),
                Line::raw(format!("  Merge {} ({} mag(s)) into:", temp.label(), temp.mags)),
                Line::raw(""),
            ];
            for (i, p) in into.iter().enumerate() {
                l.push(Line::raw(format!("  {}{}  · requires {}", sel(i == *s), p.name, p.requirements.display())));
            }
            l.push(Line::raw(""));
            l.push(Line::styled("  ↑↓ pick · Enter next · Esc cancel", dim()));
            ("Merge temp project".into(), l, 90)
        }
        Popup::Form(fm) => super::project_manager::view::form_panel(fm),
        Popup::ToZmag(t) => super::project_manager::tozmag::panel(t),
        Popup::Lists(l) => super::lists::panel(l, &app.data),
        Popup::Readers(r) => super::readers::panel(r),
        Popup::Snapshots(s) => super::snapshots::panel(s, crate::time::now_secs()),
        Popup::Discard(fm) => super::project_manager::view::discard_panel(fm),
    };
    popup_frame(f, area, &title, lines, w);
}

/// A popup's title, lines and width.
pub(super) type Panel = (String, Vec<Line<'static>>, u16);

/// F1: the keys and rules of the screen it was opened on.
/// The help of the screen on show (F1).
pub(super) fn screen_help(app: &App) -> Panel {
    match app.screen {
        Screen::Logging => crate::tui::logging::help(crate::tui::logging::Place::Server),
        Screen::Library => super::library::view::help(),
        Screen::Bins => super::bins::view::help(),
        Screen::Settings => super::settings::view::help(),
        Screen::Logs => super::logs::view::help(),
        Screen::Keys => super::clientkeys::view::help(),
        Screen::Zmag => super::zmag::view::help(&app.zmag),
        Screen::Profiles => super::profiles::view::help(),
        Screen::Encoder => super::encoder::view::help(),
        Screen::Dashboard => dashboard_help(app),
        Screen::Projects => super::project_manager::view::help(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press, screen};
    use super::*;
    use crate::tui::server::Action;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn the_dashboards_help_is_its_own() {
        let mut a = super::super::tests::admin();
        press(&mut a, &[key(KeyCode::F(1))]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("Help · Dashboard") && s.contains("z   Zmag manager"), "{s}");
        assert!(!s.contains("Real projects are made here only"), "not the Project manager's help\n{s}");
        let s = screen(&super::super::tests::admin(), 150, 42);
        assert!(s.contains("F1 help · q quit"), "the keys line keeps F1 and q\n{s}");
    }

    #[test]
    fn the_admins_dashboard_says_which_zmag_to_dock_for_whom() {
        let mut a = crate::tui::server::tests::admin();
        assert!(!screen(&a, 120, 36).contains("Cold pulls"));
        a.data.pulls = (1..6).map(|i| format!("Mag0{i} asked by program speciesnet: dock zmag-01")).collect();
        let s = screen(&a, 120, 36);
        assert!(s.contains("Cold pulls   Mag01 asked by program speciesnet: dock zmag-01"), "{s}");
        assert!(s.contains("and 2 more: z, then u"), "{s}");
        let long = "2026_11_27_ServalTest_A7III_Mag23 asked by program mvtestask: dock zmag-02 or zmag-04";
        a.data.pulls = vec![long.into()];
        let s = screen(&a, 120, 36);
        assert!(s.contains("│               "), "{s}");
        assert!(!s.contains("│zmag") && s.contains("or zmag-04"), "{s}");
        a.producer = true;
        assert!(!screen(&a, 120, 36).contains("Cold pulls"), "the Zmag manager is the admin's");
    }

    #[test]
    fn dashboard_then_projects() {
        let mut a = app();
        let s = screen(&a, 120, 36);
        for want in [
            "server  ·  Dashboard  ·  magvault-producer · producer",
            "server running",
            "Server       running",
            "m  Project manager",
            "1 open real · 1 temp (T) · 1 closed",
            "2 mag(s) in temp projects",
            "3 job(s) queued",
        ] {
            assert!(crate::tui::testing::row_has(&s, want), "dashboard misses {want:?}\n{s}");
        }
        assert!(!s.contains("read-only"), "the producer's changes go to serve: not read-only");
        assert_eq!(press(&mut a, &[ch('m')]), vec![Action::Refresh]);
        let s = screen(&a, 150, 42);
        for want in [
            "Open real projects",
            "▶ ACME  · 3 mag(s)  · requires 25 fps",
            "Temp projects (T): waiting for a producer",
            "Night (T)  · requires 25 fps",
            "Closed",
            "Kind       real · open",
        ] {
            assert!(crate::tui::testing::row_has(&s, want), "projects misses {want:?}\n{s}");
        }
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert_eq!(a.screen, Screen::Dashboard);
        assert_eq!(press(&mut a, &[ch('q')]), vec![Action::Quit]);
    }

    #[test]
    fn the_dashboard_menu_moves_with_the_arrows_and_opens_with_enter() {
        // D25 (seen at 6562fcb): only the letters worked.
        let mut a = super::super::tests::admin();
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            assert!(s.contains("▶ m  Project manager"), "{w}x{h}\n{s}");
            assert!(s.contains("↑↓ move · Enter open"), "{w}x{h}\n{s}");
        }
        assert!(press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]).is_empty());
        assert!(screen(&a, 120, 36).contains("▶ l  Library"));
        assert!(press(&mut a, &[key(KeyCode::Up)]).is_empty());
        assert!(screen(&a, 150, 42).contains("▶ g  Logging"));
        assert_eq!(press(&mut a, &[key(KeyCode::Enter)]), vec![Action::LogLoad]);
        assert_eq!(a.screen, Screen::Logging);
        // The admin's menu ends at the Profile Editor; ↓ stops there.
        let mut a = super::super::tests::admin();
        press(&mut a, &[key(KeyCode::Down); 12]);
        assert!(screen(&a, 120, 36).contains("▶ p  Profile Editor"));
        // ↑ at the top stays on the first module, and Enter opens the Project manager.
        press(&mut a, &[key(KeyCode::Up); 12]);
        assert_eq!(press(&mut a, &[key(KeyCode::Enter)]), vec![Action::Refresh]);
        assert_eq!(a.screen, Screen::Projects);
    }

    #[test]
    fn the_dashboard_shows_the_health_file_as_monitors_see_it() {
        use crate::health::Check;
        let mut a = super::super::tests::admin();
        a.data.health =
            Some(Check::Problems(vec!["zmag-02 pool DEGRADED".into(), "encode of 20261201_a failed".into()]));
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            for want in ["Health       2 problem(s)", "zmag-02 pool DEGRADED", "encode of 20261201_a failed"] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h} misses {want:?}\n{s}");
            }
        }
        a.data.health = Some(Check::Ok);
        assert!(crate::tui::testing::row_has(&screen(&a, 120, 36), "Health       ok"));
    }

    #[test]
    fn the_producers_dashboard_menu_stops_at_its_own_modules() {
        let mut a = app();
        press(&mut a, &[key(KeyCode::Down); 12]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("▶ v  Logs"), "{s}");
        assert!(!s.contains("t  Encoder"), "the producer has no Encoder in the menu\n{s}");
        assert_eq!(press(&mut a, &[key(KeyCode::Enter)]), vec![Action::LogsLoad]);
    }

    #[test]
    fn a_popup_with_wrapped_lines_keeps_its_last_lines_in_view() {
        // Regression: the popup was as high as its line count, so long
        // lines that wrap pushed "Send to serve" and the cancel hint out of view.
        let mut a = app();
        let long = "a confirmation line long enough to wrap twice in a hundred-wide popup ".repeat(3);
        a.popup = Some(Popup::Confirm { text: vec![long.clone(), long.clone(), long], reqs: Vec::new() });
        let s = screen(&a, 120, 36);
        assert!(s.contains("[ y  Send to serve ]"), "the button is cut off\n{s}");
        assert!(s.contains("Esc / n cancels"), "the cancel hint is cut off\n{s}");
    }
}
