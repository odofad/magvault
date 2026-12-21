//! The popups any key closes: a message, the whole ingest log (l) and the help for the
//! screen it was opened on (F1).

use super::*;

pub(super) fn help_panel(screen: Screen) -> Panel {
    let (t, h) = help_lines(screen);
    let mut l: Vec<Line> = vec![Line::raw("")];
    l.extend(h.into_iter().map(Line::raw));
    l.push(Line::raw(""));
    (t, l, 96)
}

pub(super) fn log_panel(app: &App) -> Panel {
    let tech = app.show_tech;
    let mut l: Vec<Line> = vec![Line::raw("")];
    if app.log.is_empty() {
        l.push(Line::styled("  nothing logged yet", dim()));
    }
    l.extend(app.log.iter().rev().take(24).rev().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
    l.push(Line::raw(""));
    l.push(crate::tui::widgets::closes());
    ("Ingest log".into(), l, 110)
}

pub(super) fn message_panel(app: &App, m: &[String]) -> Panel {
    let tech = app.show_tech;
    let mut l: Vec<Line> = vec![Line::raw("")];
    l.extend(m.iter().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
    l.push(Line::raw(""));
    l.push(crate::tui::widgets::closes());
    ("Magvault".into(), l, 84)
}

/// F1 text for the Library.
fn library_help() -> Vec<String> {
    vec![
        "  1 Projects  every project on the server, open and closed".to_string(),
        "  2 Mags      the project's mags: warm (online on the server), cold (on a zmag)".to_string(),
        "  3 Clips     each clip's 320p proxy: local (in the proxy cache), missing (on the".to_string(),
        "              server: p pulls the mag's missing ones), pulling, not made yet".to_string(),
        "  4 Player and export list   playback comes later; the list is the export card".to_string(),
        "".to_string(),
        "  a add the clip to the export list (the first a asks for the export's name)".to_string(),
        "  e export: the server starts it and asks the Zmag manager for cold mags".to_string(),
        "  Both are requests to the server: it applies them and answers. Online only.".to_string(),
        "  p pull missing proxies   r read again from the server".to_string(),
    ]
}

/// F1 text for the client's Settings.
fn settings_help() -> Vec<String> {
    vec![
        "  What this client may change in its own path.conf: the proxy cache, and".to_string(),
        "  the server's SSH host and user (a name only). No server paths, no admin".to_string(),
        "  settings: those are the server admin's.".to_string(),
        "  ↑↓ setting · Enter edit (Enter keeps it, Esc puts it back) · Ctrl+S save".to_string(),
        "  r read again · Esc dashboard (both ask if something is unsaved)".to_string(),
        "  A save is used from the next start of magvault (ui, ingest, sync).".to_string(),
    ]
}

/// Ingest's help: the panes, the keys, and the field-shoot SOP (PLAN.md D37).
fn ingest_help() -> Vec<String> {
    vec![
        "  1 Detected  pick a card (dot: red not dumped, yellow dumped but not yet safe,".to_string(),
        "              green two copies and on the server)".to_string(),
        "  2 Card      shoot date and clip times, clips, size, frame rate, resolution".to_string(),
        "  3 Project   Enter picks; n new temp project (T): name and frame rate".to_string(),
        "              required, resolution, GOP and notes optional. e edits, Del deletes".to_string(),
        "              a local temp with no mags (asks first); once a mag is assigned it is".to_string(),
        "              locked and the producer changes it on the server. Real projects".to_string(),
        "              are made in the Project manager. A card that does not meet the".to_string(),
        "              requirements is a warning, not a stop; it is logged to the project.".to_string(),
        "  4 Details   camera, format, gamma, gamut, shoot day, notes; location, operator".to_string(),
        "              (an operator not on the list: leave it not set and say who in Notes)".to_string(),
        "  5 Targets   local staging, server, field set (Enter / space toggles)".to_string(),
        "".to_string(),
        "  p pull   o Prepare a USB drive   c Clean a synced set   y sync   r rescan   l log".to_string(),
        "  While pulling: x aborts (nothing is committed).".to_string(),
        "  Staging is cleaned once two backups exist (server + field set); never".to_string(),
        "  when it is the only copy. A card with several cameras asks before Pull.".to_string(),
        "  Before a shoot: docs/sop/field-shoot.md (the locations and people lists".to_string(),
        "  synced today; the folder name is fixed for good).".to_string(),
    ]
}

/// F1 text for a screen.
fn help_lines(screen: Screen) -> (String, Vec<String>) {
    let shared = vec![
        "".to_string(),
        "  Shared keys".to_string(),
        "  ←→ / Tab   move between panes        ↑↓   select the item".to_string(),
        "  Enter      confirm, open, select     Esc  back to the dashboard".to_string(),
        "  F1         this help                 q    quit (dashboard only)".to_string(),
        "  d          show / hide details (paths, UUIDs, device names)".to_string(),
    ];
    let (title, mut l) = match screen {
        Screen::Dashboard => (
            "Help · Dashboard",
            vec![
                "  i Ingest   j Job card   g Logging   l Library   h Server dashboard   s Settings".to_string(),
                "  y sync pending mags with the server   r refresh".to_string(),
                "  Logging and the Server dashboard come in later phases.".to_string(),
            ],
        ),
        Screen::Ingest => ("Help · Ingest", ingest_help()),
        Screen::JobCard => (
            "Help · Job card",
            vec![
                "  What the producer requires of a project: frame rate, resolution, GOP.".to_string(),
                "  Check it before setting up the gear. A card that does not meet it is a".to_string(),
                "  warning at ingest and is logged to the project.".to_string(),
                "".to_string(),
                "  Read-only for normal keys. A producer key may change it on an open project".to_string(),
                "  (e; frame rate required): the server applies it and logs it with this key.".to_string(),
                "  A local temp (T) is changed in Ingest (3 Project, e). r refreshes.".to_string(),
            ],
        ),
        Screen::Library => ("Help · Library", library_help()),
        Screen::Settings => ("Help · Settings", settings_help()),
        Screen::Stub(_) => {
            ("Help", vec!["  This module comes in a later phase. Esc returns to the dashboard.".to_string()])
        }
    };
    l.extend(shared);
    (title.to_string(), l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_has_its_help_and_the_shared_keys() {
        for (screen, want) in [
            (Screen::Dashboard, "l Library"),
            (Screen::Ingest, "5 Targets"),
            (Screen::JobCard, "producer key"),
            (Screen::Library, "p pull missing proxies"),
            (Screen::Settings, "No server paths"),
        ] {
            let (title, lines) = help_lines(screen);
            assert!(title.starts_with("Help"), "{title}");
            assert!(lines.iter().any(|l| l.contains(want)), "{title}: {want}");
            assert!(lines.iter().any(|l| l.contains("Esc  back to the dashboard")), "{title}");
        }
    }
}
