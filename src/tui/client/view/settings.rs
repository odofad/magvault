//! "This computer" (docs/mockups/settings.md, client): its facts, and the one pick.

use super::*;
use crate::tui::client::settings::{Server, Settings};
use crate::tui::widgets::{cut, dim, key_words, needs_look_rows, next_keys, show_keys, wrap};
use crate::util::human;

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [head, body, keys] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    header(f, head, "This computer", app);
    let s = &app.settings;
    let w = usize::from(body.width.saturating_sub(2));
    let mut l = vec![Line::raw("")];
    l.extend(server(s, w));
    let mut fact = |name: &str, value: &str| l.push(Line::raw(cut(&format!(" {name:<24}{value}"), w)));
    fact("", "");
    fact("Cards are copied to", &s.cards.display().to_string());
    fact("Proxies kept here", &format!("{} of at most {}", human(s.held), human(s.limit)));
    fact("", &s.proxies.display().to_string());
    if app.show_tech {
        fact("", "");
        if let Server::Named { account, .. } = &s.server {
            fact("Account", account);
        }
    }
    let quiet = |l: &mut Vec<Line<'static>>, text: &str| {
        l.extend(wrap(text, w.saturating_sub(26)).into_iter().map(|t| Line::styled(format!("{:25}{t}", ""), dim())));
    };
    quiet(&mut l, "Magvault sees to the room: the mag looked at longest ago goes first, one being logged never.");
    l.push(Line::raw(""));
    l.push(Line::raw(format!(" {:<24}{}", "A clip plays by itself", crate::tui::forms::pick(&wait_words(s.autoplay)))));
    quiet(&mut l, "In Logging, when the cursor has rested on a clip.");
    l.push(Line::raw(""));
    if let Some(n) = &s.note {
        l.extend(n.rows(1, w));
    }
    if let Some(e) = &s.error {
        l.extend(needs_look_rows(format!(" {e}"), w));
    }
    f.render_widget(Paragraph::new(l).block(pane("This computer", true)), body);
    show_keys(f, keys, &next_keys(&["←→ change", "c connect to a server"], "Esc dashboard"));
}

fn server(s: &Settings, w: usize) -> Vec<Line<'static>> {
    let (name, what) = match &s.server {
        Server::None => {
            ("none yet: this computer works by itself", "connect to a server, with a code from its administrator")
        }
        Server::Here => ("on this computer", "connect to another server, with a code from its administrator"),
        Server::Named { host, .. } => (host.as_str(), "connect to another server, with a code from its administrator"),
    };
    vec![Line::raw(cut(&format!(" {:<24}{name}", "Server"), w)), key_words(&format!("{:25}c  {what}", ""))]
}

fn wait_words(seconds: u64) -> String {
    match seconds {
        0 => "Off".into(),
        n => format!("After {}", crate::util::count(n, "second")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::{screen, snapshot};

    #[test]
    fn a_computer_without_a_server_and_what_is_wrong_are_said() {
        let mut a = App::new(snapshot(), Vec::new());
        a.screen = Screen::Settings;
        a.settings.error = Some("cannot read the proxies".into());
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h, "client-settings-none");
            for want in [
                "none yet: this computer works by itself",
                "c connect to a server, with a code",
                "cannot read the proxies",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
        assert_eq!((wait_words(1), wait_words(20)), ("After 1 second".into(), "After 20 seconds".into()));
    }
}
