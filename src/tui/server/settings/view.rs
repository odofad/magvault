//! Drawing the server's Settings screen (docs/mockups/settings.md): where everything is, and
//! the lists, opened from here.

use super::{name_of, Settings};
use crate::config::roots::RootCheck;
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::{bad, cut, dim, good, key_words, needs_look_rows, next_keys, pane, show_keys, wrap};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// Is the folder there?
fn check_text(c: &RootCheck) -> (String, Style) {
    match c {
        RootCheck::Exists => ("✓ here".into(), good()),
        RootCheck::WillCreate => ("✖ missing".into(), bad()),
        RootCheck::NotSet => ("· not used".into(), dim()),
        RootCheck::Error(e) => (format!("✖ {e}"), bad()),
    }
}

pub fn draw(f: &mut Frame, area: Rect, s: &Settings) {
    let side = if area.width >= 150 { 46 } else { 38 };
    let [left, right] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(side)]).areas(area);
    folders(f, left, s);
    let w = usize::from(right.width.saturating_sub(4));
    let mut l = vec![Line::raw("")];
    l.push(key_words(" Ctrl+L  the lists"));
    let says = "The locations and the people that ingest and Logging offer.";
    l.extend(wrap(says, w).into_iter().map(|t| Line::styled(format!(" {t}"), dim())));
    f.render_widget(Paragraph::new(l).block(pane("Opened from here", false)), right);
}

fn folders(f: &mut Frame, area: Rect, s: &Settings) {
    let w = usize::from(area.width.saturating_sub(2));
    let room = w.saturating_sub(20 + 24);
    let mut l = vec![Line::raw("")];
    for fact in &s.facts {
        let (says, style) = check_text(&fact.check);
        l.push(Line::from(vec![
            Span::raw(format!(" {:<18}{:<room$} ", name_of(&fact.key), cut(&fact.path, room))),
            Span::styled(cut(&says, 23), style),
        ]));
    }
    l.push(Line::raw(format!(" {:<18}{}", "Settings", cut(&s.config.display().to_string(), room))));
    if let Some(e) = &s.error {
        l.extend(needs_look_rows(format!(" {e}"), w));
    }
    l.push(Line::raw(""));
    let why =
        "This is where Magvault keeps everything. It is not changed here: another path would move no footage, and \
               the server would not find it any more.";
    l.extend(wrap(why, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), dim())));
    f.render_widget(Paragraph::new(l).block(pane("Where everything is", true)), area);
}

/// The Settings screen with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Settings (admin)", app);
    draw(f, body, &app.settings);
    show_keys(f, keys, &next_keys(&["Ctrl+L lists", "r look again"], "Esc dashboard"));
    footer(f, foot, app);
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Where Magvault keeps the mags, the proxies, the exports, the database, the logs,",
        "  the profiles, the custom encodes and its event folder, and whether each is there.",
        "  Admin only. Nothing is changed here: the setup put it all on the server's drives,",
        "  and another path would move no footage.",
        "",
        "  ✓ here · ✖ missing, or why Magvault cannot write in it · not used: an older",
        "  server without an event folder. r looks again · Esc dashboard",
        "",
        "  Ctrl+L the locations and people lists ingest picks from (also l in the",
        "  Project manager)",
        "  Who may read the archive, people and programs, is on the Access screen (k).",
        "",
    ];
    ("Help · Settings".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 84)
}

#[cfg(test)]
mod tests {
    use super::super::Fact;
    use super::*;
    use crate::tui::server::tests::{app, screen};
    use crate::tui::server::Screen;

    #[test]
    fn every_folder_has_its_name_its_path_and_whether_it_is_there() {
        let mut a = app();
        (a.producer, a.screen) = (false, Screen::Settings);
        let fact = |key: &str, check| Fact { key: key.into(), path: format!("/srv/magvault/{key}"), check };
        a.settings.config = "/srv/magvault/config".into();
        a.settings.facts = vec![
            fact("mags", RootCheck::Exists),
            fact("custom_encode", RootCheck::WillCreate),
            fact("logs", RootCheck::Error("not writable by this account".into())),
            fact("event_folder", RootCheck::NotSet),
        ];
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in [
                "Where everything is",
                "Mags              /srv/magvault/mags",
                "✓ here",
                "Custom encodes    /srv/magvault/custom_encode",
                "✖ missing",
                "✖ not writable by this",
                "· not used",
                "Settings          /srv/magvault/config",
                "It is not changed here",
                "Ctrl+L  the lists",
                "Ctrl+L lists   r look again",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
    }
}
