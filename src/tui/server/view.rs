//! Drawing the server TUI: header and footer, the dashboard, the Project manager, and the
//! popups. The Encoder's screen and new-job popup are in `encoder/view.rs`.

use super::{App, Popup, Screen, MIN_H, MIN_W};
use crate::tui::look;
use crate::tui::widgets::{
    good, key_words, look_mark, needs_look, needs_look_rows, popup_frame, sel, show_keys, State,
};
use crate::util::count;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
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
        Some(ServeState::Stopped(at)) => format!("server not running: stopped {}", crate::time::when(*at)),
        Some(ServeState::Down(why)) => format!("server not running: {why}"),
        Some(ServeState::Unknown(why)) => format!("server state unknown: {why}"),
    }
}

/// serve's mark: green when it runs, one that needs a look otherwise.
pub(super) fn serve_mark(app: &App) -> (&'static str, Style) {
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
            needs_look(format!(" {} ({} sent, waiting)", n.text, count(p.reqs.len(), "change")))
        }
        (Some(p), _) => Line::raw(format!(" {} sent to the server, waiting …", count(p.reqs.len(), "change"))),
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
            super::dashboard::draw(f, body, app);
            show_keys(f, keys, &super::dashboard::keys(app));
            footer(f, foot, app);
        }
        Screen::Encoder => super::encoder::view::screen(f, [head, body, keys, foot], app),
        Screen::Projects => super::project_manager::view::screen(f, [head, body, keys, foot], app),
        Screen::Logging => super::logging::screen(f, [head, body, keys, foot], app),
        Screen::Library => super::library::view::screen(f, [head, body, keys, foot], app),
        Screen::Bins => super::bins::view::screen(f, [head, body, keys, foot], app),
        Screen::Settings => super::settings::view::screen(f, [head, body, keys, foot], app),
        Screen::Logs => super::logs::view::screen(f, [head, body, keys, foot], app),
        Screen::Access => super::access::view::screen(f, [head, body, keys, foot], app),
        Screen::Zmag => super::zmag::view::screen(f, [head, body, keys, foot], app),
        Screen::Profiles => super::profiles::view::screen(f, [head, body, keys, foot], app),
        Screen::Damaged => super::damaged::view::screen(f, [head, body, keys, foot], app),
    }
    if let Some(p) = &app.popup {
        popup(f, area, app, p);
    }
}

fn popup(f: &mut Frame, area: Rect, app: &App, p: &Popup) {
    let (title, lines, w): (String, Vec<Line>, u16) = match p {
        Popup::Message(m) => {
            let mut l = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(crate::tui::widgets::closes());
            (if app.screen == Screen::Encoder { "Encoder" } else { "Projects" }.into(), l, 96)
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
        Popup::Help => crate::tui::widgets::screen_help(screen_help(app)),
        Popup::About => crate::tui::widgets::about_panel(),
        Popup::Manual(m) => m.panel(area.height),
        Popup::ProjectLog(log) => log.panel(area.height),
        Popup::Confirm(ask) => ask.panel(),
        Popup::Back(b) => ("Bring back".into(), b.panel(), 74),
        Popup::Merge { temp, into, sel: s } => {
            let mut l = vec![
                Line::raw(""),
                Line::raw(format!(
                    "  Merge {} ({mags}) into:",
                    super::project_manager::project_name(temp),
                    mags = crate::util::count(temp.mags, "mag")
                )),
                Line::raw(""),
            ];
            for (i, p) in into.iter().enumerate() {
                l.push(Line::raw(format!("  {}{}  · requires {}", sel(i == *s), p.name, p.requirements.display())));
            }
            l.push(Line::raw(""));
            l.push(key_words("  ↑↓ pick · Enter next · Esc cancel"));
            ("Merge a project from the field".into(), l, 90)
        }
        Popup::Form(fm) => super::project_manager::view::form_panel(fm),
        Popup::Lists(l) => super::lists::panel(l, &app.data),
        Popup::Readers(r) => super::readers::panel(r),
        Popup::Start(pw) => super::dashboard::start_panel(pw),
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
        Screen::Access => super::access::view::help(),
        Screen::Zmag => super::zmag::view::help(&app.zmag),
        Screen::Profiles => super::profiles::view::help(),
        Screen::Damaged => super::damaged::view::help(),
        Screen::Encoder => super::encoder::view::help(),
        Screen::Dashboard => super::dashboard::help(app),
        Screen::Projects => super::project_manager::view::help(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, screen};
    use super::*;

    #[test]
    fn a_popup_with_wrapped_lines_keeps_its_last_lines_in_view() {
        // Regression: the popup was as high as its line count, so long
        // lines that wrap pushed the keys out of view.
        let mut a = app();
        let long = "a confirmation line long enough to wrap twice in a hundred-wide popup ".repeat(3);
        a.popup = Some(Popup::Confirm(crate::tui::question::Question {
            text: vec![long.clone(), long.clone(), long],
            yes: "send it",
            reqs: Vec::new(),
        }));
        let s = screen(&a, 120, 36);
        assert!(s.contains("Enter send it"), "the button is cut off\n{s}");
        assert!(s.contains("Esc not now"), "the cancel hint is cut off\n{s}");
    }
}
