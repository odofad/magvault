//! Drawing the server TUI: header and footer, the dashboard, the Project manager, and the
//! popups. The Encoder's screen and new-job popup are in `encoder/view.rs`.

use super::{App, Popup, Screen, MIN_H, MIN_W};
use crate::encoder::queue::JobStatus;
use crate::tui::look;
use crate::tui::widgets::{
    dim, good, key_words, look_mark, needs_look, needs_look_rows, next_keys, pane, popup_frame, sel, show_keys, State,
};
use crate::util::count;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

/// serve's state as the screens say it: "server running", "server not running: …". The
/// gate keeps sending "serve alive" / "serve down: …" (clients read those words); "serve"
/// read like a typo of "server".
pub(super) fn server_state(st: Option<&crate::gate::ServeState>) -> String {
    use crate::gate::ServeState;
    match st {
        None => "server ?".into(),
        Some(ServeState::Alive) => "server running".into(),
        Some(ServeState::Down(why)) => format!("server not running: {why}"),
        Some(ServeState::Unknown(why)) => format!("server state unknown: {why}"),
    }
}

/// serve's mark: green when it runs, one that needs a look otherwise.
fn serve_mark(app: &App) -> (&'static str, Style) {
    match app.data.serve.as_ref().is_some_and(|s| s.is_alive()) {
        true => (look::NOW, good()),
        false => (look::LOOK, look_mark()),
    }
}

pub(super) fn header(f: &mut Frame, area: Rect, title: &str, app: &App) {
    let who = if app.producer { "producer" } else { "admin" };
    let says = server_state(app.data.serve.as_ref());
    let (mark, style) = serve_mark(app);
    crate::tui::widgets::header(f, area, title, who, &State { mark, style, says: says.trim_start_matches("server ") });
}

pub(super) fn footer(f: &mut Frame, area: Rect, app: &App) {
    let line = match (&app.requests.batch, &app.status) {
        // A key refused while waiting (status is cleared when requests are sent): say both.
        (Some(p), Some(n)) if !n.ok() => {
            needs_look(format!(" {} ({} sent, waiting)", n.text, count(p.reqs.len(), "request")))
        }
        (Some(p), _) => {
            Line::raw(format!(" sent {} to serve; waiting for the answer …", count(p.reqs.len(), "request")))
        }
        (None, Some(n)) => n.one_row(usize::from(area.width)),
        (None, None) => Line::raw(""),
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
            show_keys(f, keys, &dashboard_keys(app));
            footer(f, foot, app);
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
        Screen::Damaged => super::damaged::view::screen(f, [head, body, keys, foot], app),
    }
    if let Some(p) = &app.popup {
        popup(f, area, app, p);
    }
}

/// The dashboard's keys line, from [`MODULES`] (the producer has no admin modules).
/// The Dashboard's keys line: each module's letter and name when the line fits `width`;
/// else the shared keys only, since the Modules pane lists every module with its letter.
pub(super) fn dashboard_keys(app: &App) -> String {
    let open = app.menu().get(app.dsel).map(|m| format!("Enter {}", m.name)).unwrap_or_default();
    let snapshots = if app.producer { "" } else { "f snapshots" };
    next_keys(&[&open, "↑↓ move", snapshots], "q quit")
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
        "  Coming back: mags asked back from a zmag, by a person, an export or a program,",
        "  and the zmags to dock one of (admin: z, then u, has them all).",
        "  f the snapshots of mags and proxies, and their space (admin)",
        "  h a mag with damaged files: which copies are good, and putting them back",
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
    let label = |i: usize| if i == 0 { "Coming back" } else { "" };
    text.into_iter().enumerate().map(|(i, t)| Line::raw(format!("  {:<13}{t}", label(i)))).collect()
}

/// A Status row that needs a look: its label, the mark, and what is so.
fn labelled(label: &str, says: &str) -> Line<'static> {
    let mut l = needs_look(says);
    l.spans.insert(0, Span::raw(format!("  {label:<13}")));
    l
}

fn dashboard(f: &mut Frame, area: Rect, app: &App) {
    let [menu, right] = Layout::horizontal([Constraint::Length(30), Constraint::Fill(1)]).areas(area);
    let mut m = vec![Line::raw("")];
    for (i, row) in app.menu().iter().enumerate() {
        m.push(Line::raw(format!("  {}{}  {}", sel(i == app.dsel), row.key, row.name)));
    }
    f.render_widget(Paragraph::new(m).block(pane("Modules", true)), menu);
    let c = &app.data.counts;
    let mut l = vec![
        Line::raw(""),
        Line::from(vec![
            Span::raw("  Server       "),
            Span::styled(format!("{} ", serve_mark(app).0), serve_mark(app).1),
            Span::raw(server_state(app.data.serve.as_ref()).trim_start_matches("server ").to_string()),
        ]),
        Line::raw(""),
        Line::raw(format!("  Projects     {} open · {} from the field · {} closed", c.open_real, c.temps, c.closed)),
    ];
    if c.temps > 0 {
        let waits = format!("{} in projects from the field, for a producer to", count(c.temp_mags as usize, "mag"));
        l.push(labelled("Waiting", &waits));
        l.push(Line::styled(format!("{:17}merge or approve them (m Project manager)", ""), dim()));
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
    l.extend(health_lines(app.data.health.as_ref(), &app.data.damaged));
    l.extend(super::damaged::view::dashboard_lines(app, right.width.saturating_sub(2) as usize));
    l.extend(pull_lines(&app.data.pulls, right.width.saturating_sub(2) as usize));
    if !app.producer {
        l.extend(super::snapshots::dashboard_lines(&app.data.snapshots, crate::time::now_secs()));
    }
    if let Some(e) = &app.data.error {
        l.push(Line::raw(""));
        l.push(needs_look(format!("  Database: {e}")));
    }
    f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }).block(pane("Status", false)), right);
}

/// The dashboard's Health rows: the health file as outside monitors see it (PLAN.md D34).
/// A damaged mag has its own line below, in plain words.
fn health_lines(h: Option<&crate::health::Check>, d: &crate::zmag::mend::shown::View) -> Vec<Line<'static>> {
    use crate::health::Check;
    match h {
        None => Vec::new(),
        Some(Check::Ok) => vec![Line::raw("  Health       ok")],
        Some(Check::Unreadable(why)) => vec![labelled("Health", &format!("its file cannot be read: {why}"))],
        Some(Check::Problems(lines)) => {
            let mut l = vec![labelled("Health", &count(lines.len(), "problem"))];
            let below = |p: &&String| !d.open().any(|m| **p == crate::health::in_mag(&m.folder));
            l.extend(lines.iter().filter(below).map(|p| Line::raw(format!("{:17}{p}", ""))));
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
                match failed && i + 1 == m.len() {
                    true => l.extend(needs_look_rows(format!("  {s}"), 90)),
                    false => {
                        l.extend(crate::tui::widgets::wrap(s, 88).into_iter().map(|t| Line::raw(format!("  {t}"))))
                    }
                }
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
            l.push(key_words("  y  Send to serve"));
            l.push(key_words("  Esc / n cancels"));
            ("Confirm".into(), l, 100)
        }
        Popup::Back(b) => ("Bring back".into(), b.panel(), 74),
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
            l.push(key_words("  ↑↓ pick · Enter next · Esc cancel"));
            ("Merge temp project".into(), l, 90)
        }
        Popup::Form(fm) => super::project_manager::view::form_panel(fm),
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
        Screen::Damaged => super::damaged::view::help(),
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
        assert!(s.contains("F1 all keys   q quit"), "the keys line keeps F1 and q\n{s}");
    }

    #[test]
    fn the_admins_dashboard_says_which_zmag_to_dock_for_whom() {
        let mut a = crate::tui::server::tests::admin();
        assert!(!screen(&a, 120, 36).contains("Coming back"));
        a.data.pulls = (1..6).map(|i| format!("1 mag waits to come back · dock zmag-0{i}")).collect();
        let s = screen(&a, 120, 36);
        assert!(s.contains("Coming back  1 mag waits to come back · dock zmag-01"), "{s}");
        assert!(s.contains("and 2 more: z, then u"), "{s}");
        let long = "2026_11_27_FieldTests_A7III_Mag23 asked by program mvtestask: dock zmag-02 or zmag-04";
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
            "MAGVAULT   Dashboard",
            "producer   ● running",
            "Server       ● running",
            "m  Project manager",
            "1 open · 1 from the field · 1 closed",
            "! 2 mags in projects from the field",
            "3 job(s) queued",
        ] {
            assert!(crate::tui::testing::row_has(&s, want), "dashboard misses {want:?}\n{s}");
        }
        assert!(!s.contains("read-only"), "the producer's changes go to serve: not read-only");
        assert_eq!(press(&mut a, &[ch('m')]), vec![Action::Refresh]);
        let s = screen(&a, 150, 42);
        for want in
            ["▶ ACME", "3 mags · 25 fps", "Waiting for you", "from the field · 2 mags", "Closed", "State      open"]
        {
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
            assert!(s.contains("Enter Project manager   ↑↓ move"), "{w}x{h}\n{s}");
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
            for want in ["Health       ! 2 problems", "zmag-02 pool DEGRADED", "encode of 20261201_a failed"] {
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
        assert!(s.contains("y Send to serve"), "the button is cut off\n{s}");
        assert!(s.contains("Esc / n cancels"), "the cancel hint is cut off\n{s}");
    }
}
