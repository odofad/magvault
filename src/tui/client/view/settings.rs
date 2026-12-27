//! The client's Settings screen (docs/mockups/settings.md, client): 1 Client settings on
//! the left, 2 Selected setting on the right. The header says CLIENT VIEW so it is not
//! taken for the server's screen.

use super::*;
use crate::config::roots::RootCheck;
use crate::config::{AUTOPLAY, MIRROR_PROJECTS, PLAYING_KEYS, PROXY_CACHE, PROXY_CACHE_GB, PROXY_FETCH, SERVER_HOST};
use crate::tui::client::settings::label;
use crate::tui::settings::{Discard, Edit, Row};
use crate::tui::widgets::{cut, dim, key_words, next_keys, popup_frame, sel, show_keys, wrap};

/// What the selected setting does.
fn about(key: &str) -> &'static str {
    match key {
        PROXY_CACHE => "Holds the local 320p proxy cache.",
        PROXY_FETCH => {
            "Which proxies are fetched: the selected clip's and the next ones (as-you-play), all of an open mag's \
             (whole-mag), or every one of the projects below (mirror)."
        }
        PROXY_CACHE_GB => {
            "When the cache is full, the mag used longest ago goes first. A mag you are logging, or a mirrored one, \
             stays."
        }
        MIRROR_PROJECTS => {
            "With fetch on mirror: the projects whose proxies are all kept here, for work without a server."
        }
        AUTOPLAY => "In Logging, a clip plays by itself once it was selected this long.",
        _ => "How this client reaches the server over SSH. A name only; the key and transport are not changed here.",
    }
}

/// A row's check in words: a folder's, or a name's.
fn check_words(r: &Row) -> (String, Style) {
    match (&r.check, r.key.as_str()) {
        (RootCheck::Error(e), _) => (format!("✖ {e}"), warn()),
        (RootCheck::Exists, PROXY_CACHE) => ("✓ exists".into(), good()),
        (RootCheck::WillCreate, _) => ("+ will be created".into(), Style::default()),
        (_, SERVER_HOST) if r.value.is_empty() => ("no server: offline only".into(), dim()),
        (_, PROXY_FETCH) => ("as-you-play, whole-mag or mirror".into(), dim()),
        (_, PROXY_CACHE_GB) => ("GB at most".into(), dim()),
        (_, MIRROR_PROJECTS) => ("projects to mirror, with commas".into(), dim()),
        (_, AUTOPLAY) => ("seconds on a clip before it plays; 0: off".into(), dim()),
        _ => ("limited edit".into(), dim()),
    }
}

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [head, body, keys] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    header(f, head, "Settings  ·  CLIENT VIEW", app);
    let s = &app.settings;
    let wide = area.width >= 150;
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(if wide { 46 } else { 36 })]).areas(body);
    let vw = (left.width as usize).saturating_sub(20);
    let mut l = vec![Line::raw(""), Line::styled(format!(" {:<14}value", "setting"), dim())];
    for (i, r) in s.rows.iter().enumerate() {
        let value = match (&s.editing, i == s.sel) {
            (Some(t), true) => t.with_cursor(vw),
            _ => cut(&r.value, vw),
        };
        let mark = if r.changed() { "*" } else { " " };
        l.push(Line::raw(format!(" {}{:<12}{mark}{value}", sel(i == s.sel), label(&r.key))));
        let (words, style) = check_words(r);
        l.push(Line::styled(format!("{:16}{}", "", cut(&words, vw)), style));
    }
    if !s.rows.iter().any(|r| r.key == SERVER_HOST) {
        l.push(Line::styled("   server host / user: the local test transport (not over SSH)", dim()));
    }
    l.extend([
        Line::raw(""),
        Line::raw(" Not shown on the client"),
        Line::styled("   server paths, admin settings", dim()),
        Line::raw(""),
        Line::styled(" Proxy cache path comes from the client path.conf.", dim()),
    ]);
    let room = left.height.saturating_sub(2) as usize;
    while l.len() + 4 < room {
        l.push(Line::raw(""));
    }
    l.extend([key_words(" Ctrl+S saves · r reload from disk"), Line::raw(""), Line::raw(""), Line::raw("")]);
    f.render_widget(Paragraph::new(l).block(pane("1 Client settings", true)), left);
    selected(f, right, s);
    let text = if s.editing.is_some() {
        crate::tui::settings::TYPING_KEYS.to_string()
    } else {
        let save = if s.dirty() { "Ctrl+S save" } else { "" };
        next_keys(&[save, "↑↓ move", "Enter edit"], "Esc dashboard")
    };
    show_keys(f, keys, &text);
    if let Some(d) = s.asking {
        let what = if d == Discard::Leave { "leave Settings" } else { "read the files again" };
        let lines = vec![
            Line::raw(""),
            Line::raw(format!("  Discard changes and {what}?")),
            Line::raw(""),
            key_words("  y discard · n / Esc keep editing"),
        ];
        popup_frame(f, area, "Discard changes?", lines, 56);
    }
}

fn selected(f: &mut Frame, area: Rect, s: &crate::tui::settings::Settings) {
    let w = area.width.saturating_sub(2) as usize;
    let mut l = vec![Line::raw("")];
    if let Some(r) = s.row() {
        let mut field = |k: &str, v: &str| l.extend(crate::tui::settings::field(k, v, w));
        let playing = PLAYING_KEYS.contains(&r.key.as_str());
        field("file", if playing { "client magvault.conf" } else { "client path.conf" });
        field("key", label(&r.key));
        field("value", &r.disk);
        if r.changed() {
            field("edited", &r.value);
        }
        l.push(Line::raw(""));
        l.push(Line::raw(" Validation"));
        let (words, style) = check_words(r);
        let words = match (&r.check, r.key.as_str()) {
            (RootCheck::Exists, PROXY_CACHE) => "✓ folder exists".into(),
            (RootCheck::Exists, SERVER_HOST) if r.value.is_empty() => words,
            (RootCheck::Exists, _) if playing => "✓ a valid value".into(),
            (RootCheck::Exists, _) => "✓ a valid name".into(),
            _ => words,
        };
        l.extend(wrap(&words, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), style)));
        l.push(Line::raw(""));
        l.extend(wrap(about(&r.key), w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), dim())));
        if r.edit == Edit::Limited {
            l.push(Line::raw(""));
            l.push(Line::raw(" Server host / user"));
            l.push(Line::styled("   limited edit", dim()));
        }
    }
    if let Some(n) = &s.note {
        l.push(Line::raw(""));
        l.extend(wrap(&n.text, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), n.style())));
    }
    if let Some(e) = &s.error {
        l.extend(wrap(e, w.saturating_sub(2)).into_iter().map(|t| Line::styled(format!(" {t}"), warn())));
    }
    let room = area.height.saturating_sub(2) as usize;
    while l.len() + 1 < room {
        l.push(Line::raw(""));
    }
    let keys = if s.editing.is_some() { crate::tui::settings::TYPING_PANE } else { " Enter edit · Esc dashboard" };
    l.push(key_words(keys));
    f.render_widget(Paragraph::new(l).block(pane("2 Selected setting", false)), area);
}

#[cfg(test)]
mod tests {
    use crate::tui::client::app::{App, Screen};
    use crate::tui::client::tests::{key, press, screen, snapshot};
    use crate::tui::settings::Edit;
    use ratatui::crossterm::event::KeyCode;

    fn settings(rows: Vec<(&str, &str, Edit)>) -> App {
        let mut a = App::new(snapshot(), Vec::new());
        a.screen = Screen::Settings;
        a.settings.config = std::path::PathBuf::from("/nonexistent-magvault/config");
        a.settings.set_rows(rows.into_iter().map(|(k, v, e)| (k.to_string(), v.to_string(), e)).collect());
        a
    }

    #[test]
    fn the_client_view_at_both_sizes_and_its_questions() {
        let mut a = settings(vec![
            ("proxy_cache", "client-proxies", Edit::Free),
            ("server_host", "", Edit::Limited),
            ("server_user", "Bad User", Edit::Limited),
        ]);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h, "client-settings-errors");
            for want in [
                "Settings  ·  CLIENT VIEW",
                "▶ proxy cache  client-proxies",
                "no server: offline only",
                "✖ a user name",
                "Not shown on the client",
                "Ctrl+S saves   r reload from disk",
                "Holds the local 320p proxy",
                "↑↓ move   Enter edit   F1 all keys   Esc dashboard",
            ] {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
        }
        a.settings.rows[0].value = "elsewhere".into();
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(screen(&a, 120, 36, "client-settings-discard").contains("Discard changes and leave Settings?"));
        let long =
            settings(vec![("proxy_cache", "/home/ubuntu/mvclient-remote/client-proxies/of-this-client", Edit::Free)]);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&long, w, h, "client-settings-long");
            let pane: String = s.lines().filter_map(|l| l.rsplit('│').nth(1)).map(str::trim).collect();
            assert!(pane.contains("/home/ubuntu/mvclient-remote/client-proxies/of-this-client"), "{w}x{h}: {s}");
        }
        let a = settings(vec![("proxy_cache", "client-proxies", Edit::Free)]);
        let s = screen(&a, 120, 36, "client-settings-local");
        assert!(s.contains("the local test transport (not over SSH)"), "{s}");
    }
}
