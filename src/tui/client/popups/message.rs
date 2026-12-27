//! The popups any key closes: a message, the whole ingest log (l) and the help for the
//! screen it was opened on (F1).

use super::*;
use crate::tui::logging::Place;
use crate::tui::widgets::dim;

pub(super) fn help_panel(screen: Screen) -> Panel {
    if screen == Screen::Logging {
        return crate::tui::logging::help(Place::Client);
    }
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

/// F1 text for the client's Settings.
fn settings_help() -> Vec<String> {
    vec![
        "  What this client may change in its own path.conf: the proxy cache, and".to_string(),
        "  the server's SSH host and user (a name only). No server paths, no admin".to_string(),
        "  settings: those are the server admin's.".to_string(),
        "  ↑↓ setting · Enter edit (Enter keeps it, Esc puts it back) · Ctrl+S save".to_string(),
        "  r read again · Esc dashboard (both ask if something is unsaved)".to_string(),
        "  A save is in use at once, or as soon as a step that runs has ended.".to_string(),
    ]
}

/// Ingest's help: the panes, the keys, and the field-shoot SOP (PLAN.md D37).
fn ingest_help() -> Vec<String> {
    vec![
        "  Detected  one new card is picked and read by itself; of more, Enter picks".to_string(),
        "            Format a card only when its dot is green, \"safe to format\": its mag is".to_string(),
        "            on both field drives or on the server. Red: not dumped. Yellow: keep it".to_string(),
        "  Card      shoot date and clip times, clips, size, frame rate, resolution".to_string(),
        "  Project   Enter picks; n new temp project (T): name and frame rate".to_string(),
        "            required, resolution, GOP and notes optional. e edits, x deletes".to_string(),
        "            a local temp with no mags (asks first); once a mag is assigned it is".to_string(),
        "            locked and the producer changes it on the server. Real projects".to_string(),
        "            are made in the Project manager. A card that does not meet the".to_string(),
        "            requirements is a warning, not a stop; it is logged to the project.".to_string(),
        "  Details   camera, shoot day, notes, location, operator (one not on the list:".to_string(),
        "            leave it not set and say who in Notes). Format, gamma and gamut are".to_string(),
        "            asked only when the card and the camera do not say".to_string(),
        "  Targets   the mag goes to everything that is there (→). Enter takes another".to_string(),
        "            field set, or prepares a drive (o); c cleans a synced set".to_string(),
        "".to_string(),
        "  p pull   n new project   r read again   l log   y send waiting mags now".to_string(),
        "  While pulling: x aborts (nothing is committed). Waiting mags go to the".to_string(),
        "  server by themselves; a pull comes first. Staging is cleaned once two".to_string(),
        "  backups exist (server + field set), never when it is the only copy.".to_string(),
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
                "  i Ingest   j Job card   g Logging   h Server dashboard   s Settings".to_string(),
                "  l what happened here   r read again   c empty the field drives (when it is offered)".to_string(),
                "  Mags that wait are sent by themselves.".to_string(),
                "  \"Ready for the field\": check it before leaving; every line must have its tick.".to_string(),
                "  The Server dashboard comes in a later phase.".to_string(),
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
                "  A local temp (T) is changed in Ingest (Project, e). r refreshes.".to_string(),
            ],
        ),
        Screen::Settings => ("Help · Settings", settings_help()),
        Screen::Logging | Screen::Stub(_) => {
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
            (Screen::Dashboard, "j Job card"),
            (Screen::Ingest, "Targets"),
            (Screen::JobCard, "producer key"),
            (Screen::Settings, "No server paths"),
        ] {
            let (title, lines) = help_lines(screen);
            assert!(title.starts_with("Help"), "{title}");
            assert!(lines.iter().any(|l| l.contains(want)), "{title}: {want}");
            assert!(lines.iter().any(|l| l.contains("Esc  back to the dashboard")), "{title}");
        }
    }
}
