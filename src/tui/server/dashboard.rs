//! The dashboard: the modules, the Status pane (the server, the projects, what waits, the
//! health lines in plain words), what is still to do on a new server, and what everything is
//! kept on. `o` starts the server again when it stopped.

use super::plain::{explain, Shown};
use super::view::{serve_mark, server_state, Panel};
use super::{Action, App, Popup};
use crate::config::Config;
use crate::encoder::queue::JobStatus;
use crate::health::Check;
use crate::storage::{Age, Todo};
use crate::tui::look;
use crate::tui::password::{self, Pw, PwKey};
use crate::tui::widgets::{bad, dim, good, look_mark, needs_look, next_keys, pane, sel, wrap, Note};
use crate::util::{count, human};
use crate::zmag::helper::Op;
use crate::zmag::view::{Place, Tab};
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

/// The keys line: the shared keys only, since the Modules pane lists every module with its
/// letter.
pub(super) fn keys(app: &App) -> String {
    let open = app.menu().get(app.dsel).map(|m| format!("Enter {}", m.name)).unwrap_or_default();
    let snapshots = if app.producer { "" } else { "f snapshots" };
    next_keys(&[&open, "↑↓ move", snapshots], "q quit")
}

/// The Dashboard's help (F1): what it shows and its keys.
pub(super) fn help(app: &App) -> Panel {
    let mut l = vec![
        Line::raw(""),
        Line::raw("  The Dashboard shows how the server is, the projects, the mags waiting in"),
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
        "  o the server started again when it stopped, its drives opened first (admin)",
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

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [menu, right] = Layout::horizontal([Constraint::Length(30), Constraint::Fill(1)]).areas(area);
    let mut m = vec![Line::raw("")];
    for (i, row) in app.menu().iter().enumerate() {
        m.push(Line::raw(format!("  {}{}  {}", sel(i == app.dsel), row.key, row.name)));
    }
    f.render_widget(Paragraph::new(m).block(pane("Modules", true)), menu);
    let width = usize::from(right.width.saturating_sub(2));
    let (todo, storage) = (todo_lines(app, width), storage_lines(app));
    let rows = |l: &[Line]| if l.is_empty() { 0 } else { l.len() as u16 + 2 };
    let [status, to_do, stored] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(rows(&todo)), Constraint::Length(rows(&storage))])
            .areas(right);
    let lines = Paragraph::new(status_lines(app, width)).wrap(Wrap { trim: false });
    f.render_widget(lines.block(pane("Status", false)), status);
    f.render_widget(Paragraph::new(todo).block(pane("Still to do", false)), to_do);
    f.render_widget(Paragraph::new(storage).block(pane("Storage", false)), stored);
}

fn status_lines(app: &App, width: usize) -> Vec<Line<'static>> {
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
        l.push(Line::styled(format!("{:17}merge or approve them (m Projects)", ""), dim()));
    }
    let places = app.data.locations.iter().filter(|l| l.state == crate::lists::State::FromField).count();
    if places > 0 {
        l.push(labelled("Waiting", &format!("{} made in the field, for a producer to", count(places, "place"))));
        l.push(Line::styled(format!("{:17}confirm or merge (m Projects, then l lists)", ""), dim()));
    }
    let running = app.data.jobs.iter().filter(|j| j.status == JobStatus::Running);
    let running: Vec<String> = running.map(|j| format!("{} {}%", j.name, j.progress)).collect();
    l.push(Line::raw(format!(
        "  Encoder      {jobs} queued{}{}",
        if app.data.paused { " · PAUSED" } else { "" },
        if running.is_empty() { String::new() } else { format!(" · running {}", running.join(", ")) },
        jobs = count(c.queued_jobs, "job")
    )));
    l.extend(health_lines(app, width));
    l.extend(super::damaged::view::dashboard_lines(app, width));
    l.extend(pull_lines(&app.data.pulls, width));
    if let Some(e) = &app.data.error {
        l.push(Line::raw(""));
        let rows = wrap(&format!("Database: {e}"), width.saturating_sub(6)).into_iter().enumerate();
        l.extend(rows.map(|(i, t)| if i == 0 { needs_look(format!("  {t}")) } else { Line::raw(format!("    {t}")) }));
    }
    l
}

fn server_runs(app: &App) -> bool {
    app.data.serve.as_ref().is_some_and(|s| s.is_alive())
}

/// The Health rows: the health file as outside monitors see it (PLAN.md D34), in plain words
/// and with what to do. A damaged mag has its own line below.
fn health_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    let lines = match &app.data.health {
        None => return Vec::new(),
        Some(Check::Ok) => return vec![Line::raw("  Health       ok")],
        Some(Check::Unreadable(why)) => return vec![labelled("Health", &format!("its file cannot be read: {why}"))],
        // A server that has just started writes its health file within a minute.
        Some(Check::Problems(lines)) if lines == &[crate::health::NOT_RUNNING] && server_runs(app) => {
            return vec![Line::raw("  Health       being looked at")];
        }
        Some(Check::Problems(lines)) => lines,
    };
    let mut l = vec![labelled("Health", &count(lines.len(), "problem"))];
    let damaged = |p: &String| app.data.damaged.open().any(|m| *p == crate::health::in_mag(&m.folder));
    let mut shown: Vec<Shown> = lines.iter().filter(|p| !damaged(p)).map(|p| explain(p)).collect();
    shown.sort_by_key(|s| !s.risk);
    for s in shown {
        for (i, says) in wrap(&s.says, width.saturating_sub(18)).into_iter().enumerate() {
            let (mark, style) =
                if i == 0 { (look::LOOK, if s.risk { bad() } else { look_mark() }) } else { (" ", dim()) };
            l.push(Line::from(vec![
                Span::raw(format!("{:15}", "")),
                Span::styled(format!("{mark} "), style),
                Span::raw(says),
            ]));
        }
        let todo = if app.producer { "tell the admin (magvault)" } else { &s.todo };
        let rows = wrap(todo, width.saturating_sub(18));
        l.extend(rows.into_iter().map(|t| Line::styled(format!("{:17}{t}", ""), dim())));
    }
    l
}

/// A new server's first two tasks, each with its key, until both are done.
fn todo_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    let todo = if app.producer { Vec::new() } else { app.data.storage.to_do() };
    if todo.is_empty() {
        return Vec::new();
    }
    let row = |t: &Todo| match t {
        Todo::Door(_) => ("Let computers log in to this server", ' '),
        Todo::Admin => ("Say who runs this server: leave, and open Magvault again", ' '),
        Todo::Clients => ("Let the computers in that will send mags", 'k'),
        Todo::Zmags(0) => ("Make the first two zmags: every mag gets two cold copies", 'z'),
        Todo::Zmags(_) => ("Make the second zmag: every mag gets two cold copies", 'z'),
    };
    let rows = todo.iter().map(row).enumerate();
    let mut l: Vec<Line> = rows.map(|(i, (says, key))| Line::raw(format!("  {}  {says:<58}{key}", i + 1))).collect();
    // The door is the first, when it is there at all.
    if let Some(Todo::Door(why)) = todo.first() {
        let under = wrap(&format!("{why}. Then make a code (k, n), which looks again."), width.saturating_sub(7));
        l.splice(1..1, under.into_iter().map(|t| Line::styled(format!("     {t}"), dim())));
    }
    l.push(Line::styled("  This block goes away when it is done.", dim()));
    l
}

/// What everything is kept on (PLAN.md D16).
fn storage_lines(app: &App) -> Vec<Line<'static>> {
    let s = &app.data.storage;
    let now = crate::time::now_secs();
    let mut l = Vec::new();
    if let Some(p) = &s.pool {
        let room = format!("{} free of {}", human(p.size.saturating_sub(p.alloc)), human(p.size));
        l.push(match p.health.as_str() {
            "ONLINE" => marked("Drives", good(), look::NOW, &format!("healthy · {room}")),
            state => marked("Drives", bad(), look::LOOK, &format!("{} · {room}", state_word(state))),
        });
    }
    if let Some(t) = s.copies.newest() {
        let says = format!("copied {}", crate::time::when(t));
        l.push(match s.copies.age(now) {
            Age::Fresh => marked("Database", good(), look::NOW, &says),
            Age::Late => marked("Database", look_mark(), look::LOOK, &format!("{says}; a snapshot is due every hour")),
            Age::TooOld => marked("Database", bad(), look::LOOK, &format!("{says}: too long ago")),
        });
    }
    if s.here + s.cold > 0 {
        l.push(Line::raw(format!("  {:<13}{} · {} here · {} cold", "Mags", s.here + s.cold, s.here, s.cold)));
    }
    if !s.zmags.is_empty() {
        l.push(Line::raw(format!("  {:<13}{}", "Zmags", zmags(&s.zmags))));
        if s.waiting > 0 {
            let has = if s.waiting == 1 { "does" } else { "do" };
            let says = format!("{} {has} not have two cold copies yet", count(s.waiting, "mag"));
            l.push(Line::raw(format!("  {:<13}{says}", "")));
        }
    }
    if !app.producer {
        l.extend(super::snapshots::dashboard_lines(&app.data.snapshots, now));
        if s.pool.is_some() || !s.zmags.is_empty() {
            l.push(Line::styled("  z, then p: the drives, one by one", dim()));
        }
    }
    if let Some(e) = &s.error {
        l.push(needs_look(format!("  {e}")));
    }
    l
}

fn marked(label: &str, style: Style, mark: &str, says: &str) -> Line<'static> {
    Line::from(vec![
        Span::raw(format!("  {label:<13}")),
        Span::styled(format!("{mark} "), style),
        Span::raw(says.to_string()),
    ])
}

/// A pool's state in a person's words.
fn state_word(state: &str) -> String {
    match state {
        "DEGRADED" => "a drive failed or is missing".into(),
        other => format!("they do not work ({other})"),
    }
}

/// The zmags on one row: those here first, the others as a number when there are many.
fn zmags(all: &[Tab]) -> String {
    let (here, away): (Vec<&Tab>, Vec<&Tab>) = all.iter().partition(|t| matches!(t.place, Place::Local { .. }));
    let word =
        |t: &&Tab| if t.health == "ONLINE" { t.id.clone() } else { format!("{} ({})", t.id, state_word(&t.health)) };
    let docked =
        if here.is_empty() { "none".to_string() } else { here.iter().map(word).collect::<Vec<_>>().join(", ") };
    match away.len() {
        0 => format!("{docked} docked"),
        n => format!("{docked} docked · {n} not docked"),
    }
}

impl App {
    /// `o`: the server started again, its drives opened first (issue 52, points 1 and 2).
    pub(super) fn open_start(&mut self) -> Option<Action> {
        if self.producer {
            self.status = Some(Note::warn("only the admin (magvault) can start the server".into()));
            return None;
        }
        let gone = |p: &String| p.starts_with("root ") || p.starts_with("database not read");
        let missing = matches!(&self.data.health, Some(Check::Problems(p)) if p.iter().any(gone));
        if self.data.serve.as_ref().is_some_and(|s| s.is_alive()) && !missing {
            self.status = Some(Note::good("the server is running".into()));
            return None;
        }
        if !crate::bridge::errand::needs_password() {
            return Some(Action::Start(None));
        }
        self.popup = Some(Popup::Start(Pw::empty()));
        None
    }

    pub(super) fn start_key(&mut self, mut pw: Pw, k: KeyEvent) -> Option<Action> {
        match pw.key(k) {
            PwKey::Cancel => self.status = Some(Note::warn("cancelled; nothing was run".into())),
            PwKey::On => self.popup = Some(Popup::Start(pw)),
            PwKey::Run => {
                self.status = Some(Note::good("the server is being started …".into()));
                return Some(Action::Start(Some(pw)));
            }
        }
        None
    }
}

pub(super) fn start_panel(pw: &Pw) -> Panel {
    let mut l = vec![
        Line::raw(""),
        Line::raw("  Magvault opens the server's drives when they are closed, and starts the server."),
        Line::raw(""),
    ];
    l.extend(password::lines("This", pw));
    l.push(Line::raw(""));
    ("Start the server again".into(), l, 88)
}

/// The loop's side: the root helper starts it.
pub(super) fn perform(cfg: &Config, app: &mut App, pw: Option<Pw>) {
    let ran = crate::zmag::helper::run_logged(cfg, &Op::Start, &app.user, pw.map(Pw::secret));
    app.set_data(super::gather(cfg));
    match ran {
        Ok(ran) => app.status = Some(Note::good(ran.said)),
        Err(f) => {
            app.status = None;
            app.popup = Some(Popup::Failed("The server does not run".into(), vec![f.msg]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press, screen};
    use super::super::Screen;
    use super::*;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn the_dashboards_help_is_its_own() {
        let mut a = super::super::tests::admin();
        press(&mut a, &[key(KeyCode::F(1))]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("Help · Dashboard") && s.contains("z   Zmag manager"), "{s}");
        assert!(!s.contains("Real projects are made here only"), "not the Projects screen's help\n{s}");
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
            "m  Projects",
            "1 open · 1 from the field · 1 closed",
            "! 2 mags in projects from the field",
            "3 jobs queued",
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
            assert!(s.contains("▶ m  Projects"), "{w}x{h}\n{s}");
            assert!(s.contains("Enter Projects   ↑↓ move"), "{w}x{h}\n{s}");
        }
        assert!(press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]).is_empty());
        assert!(screen(&a, 120, 36).contains("▶ l  Library"));
        assert!(press(&mut a, &[key(KeyCode::Up)]).is_empty());
        assert!(screen(&a, 150, 42).contains("▶ g  Logging"));
        assert_eq!(press(&mut a, &[key(KeyCode::Enter)]), vec![Action::LogLoad]);
        assert_eq!(a.screen, Screen::Logging);
        // The admin's menu ends at the Profile editor; ↓ stops there.
        let mut a = super::super::tests::admin();
        press(&mut a, &[key(KeyCode::Down); 12]);
        assert!(screen(&a, 120, 36).contains("▶ p  Profile editor"));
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
            for want in [
                "Health       ! 2 problems",
                "! a drive of zmag-02 failed or is missing; nothing is lost yet",
                "  put a new drive in its place: z, then p",
                "! the proxies of 20261201_a could not be made; the footage is fine",
            ] {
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
    fn the_storage_block_and_what_is_still_to_do_on_a_new_server() {
        let mut a = super::super::tests::admin();
        let now = crate::time::now_secs();
        let s = &mut a.data.storage;
        s.copies.hourly = Some(Some(now - 600));
        let shown = screen(&a, 120, 36);
        for want in ["Still to do", "1  Let the computers in", "2  Make the first two zmags", "● copied "] {
            assert!(shown.contains(want), "{want}\n{shown}");
        }
        let place = || Place::Local { mounted: true };
        let zmag = |id: &str, place| crate::zmag::view::fixture::tab(id, 1000, 100, place);
        let away = Place::Away { station: crate::zmag::store::Station::Local };
        let s = &mut a.data.storage;
        (s.clients, s.here, s.cold, s.waiting) = (1, 310, 894, 3);
        s.zmags = vec![zmag("zmag-01", place()), zmag("zmag-02", away)];
        s.copies.hourly = Some(Some(now - 4 * 3600));
        for (w, h) in [(150, 42), (120, 36)] {
            let shown = screen(&a, w, h);
            for want in [
                "a snapshot is due every hour",
                "Mags         1204 · 310 here · 894 cold",
                "Zmags        zmag-01 docked · 1 not docked",
                "3 mags do not have two cold copies yet",
                "z, then p: the drives, one by one",
            ] {
                assert!(shown.contains(want), "{w}x{h} {want}\n{shown}");
            }
            assert!(!shown.contains("Still to do"), "{shown}");
        }
        a.data.storage.door_shut =
            Some("In /etc/ssh/sshd_config its line has to be: AllowUsers anna mg_* magvault-join".into());
        let shown = screen(&a, 120, 36);
        for want in ["1  Let computers log in to this server", "AllowUsers anna mg_*", "make a code (k, n)"] {
            assert!(shown.contains(want), "{want}\n{shown}");
        }
        a.producer = true;
        a.data.storage.clients = 0;
        assert!(!screen(&a, 120, 36).contains("Still to do"), "the admin's");
    }

    #[test]
    fn a_stopped_server_is_started_with_a_key_and_a_running_one_is_left() {
        let mut a = super::super::tests::admin();
        assert!(press(&mut a, &[ch('o')]).is_empty() && a.popup.is_none());
        assert!(a.status.as_ref().unwrap().text.contains("the server is running"));
        a.data.serve = Some(crate::gate::ServeState::Down("no heartbeat".into()));
        a.data.health = Some(Check::Problems(vec![crate::health::NOT_RUNNING.into()]));
        let s = screen(&a, 120, 36);
        assert!(s.contains("the server is not running: nothing is taken in") && s.contains("o starts it again"), "{s}");
        a.data.serve = Some(crate::gate::ServeState::Alive);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Health       being looked at") && !s.contains("not running"), "just started: {s}");
        a.popup = Some(Popup::Start(Pw::empty()));
        assert!(screen(&a, 120, 36).contains("Start the server again"));
        assert_eq!(press(&mut a, &[ch('x'), key(KeyCode::Enter)]), [Action::Start(Some(Pw("x".into())))]);
        a.popup = Some(Popup::Start(Pw::empty()));
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none());
        a.producer = true;
        assert!(press(&mut a, &[ch('o')]).is_empty());
        assert!(a.status.as_ref().unwrap().text.contains("only the admin"));
    }
}
