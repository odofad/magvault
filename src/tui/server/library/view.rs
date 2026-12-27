//! The Library screen's frame (header, keys line, footer) and its F1 help. The panes
//! themselves are drawn by `App::draw_library`.

use crate::tui::library::Pane;
use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::{next_keys, show_keys};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::Frame;

/// The Library screen with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Library", app);
    app.draw_library(f, body);
    show_keys(f, keys, &next_line(app));
    footer(f, foot, app);
}

/// What the selected project or mag may get. A producer browses: the admin's keys are not
/// offered.
fn next_line(app: &App) -> String {
    let l = &app.lib;
    let on_mag = l.pane() != Pane::Projects && l.marked.is_empty();
    let coming = on_mag && l.cancel_ask().is_some();
    let cold = on_mag && l.mag().is_some_and(|m| m.status == crate::mag::store::MagStatus::Cold);
    let now: &[&str] = match l.pane() {
        _ if l.search.is_some() => &["Enter open it", "/ search again"],
        _ if coming => &["x cancel the request", "/ search"],
        _ if cold => &["u bring back", "/ search"],
        _ if app.producer => &["Enter next pane", "/ search"],
        Pane::Projects => &["Enter its mags", "e export the whole project", "/ search"],
        Pane::Mags if l.marked.is_empty() => &["e export", "Space mark", "m move", "/ search"],
        Pane::Mags => &["e export the marked mags", "m move them", "c copy them", "x remove them"],
        _ => &["e export its mag", "Tab pane", "/ search"],
    };
    next_keys(now, if l.search.is_some() { "Esc close" } else { "Esc dashboard" })
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Every project, its mags and their clips. Whole mags are exported from",
        "  here, as ingested, into a folder in the bins.",
        "",
        "  Tab / ← →  pane · ↑↓ project, mag or clip · Enter next pane",
        "  /   search what was logged: animals (by any of their names), people,",
        "      type, size, movements, location, description and notes; and the",
        "      mags' names, folder, camera, location and projects. Every word",
        "      counts. Enter opens a mag that was found, Esc closes",
        "  Space  mark a mag (*) · Shift+↑↓ mark on · Esc no marks",
        "  e   export the mag, or the marked mags; in the projects pane, the",
        "      whole project",
        "  m   move the mag, or the marked mags, to another project",
        "  c   copy to another project: it stays here too",
        "  x   remove from this project; from its last one it goes to Unassigned",
        "  u   bring a cold mag back: it says whether there is room and which zmag to",
        "      dock, and copies it by itself once one is. x on it then cancels that",
        "  d   details · r refresh · Esc dashboard",
        "",
        "  An export: you name it, and the name is its folder in the bins. A name",
        "  this project used before adds to that export. Every file is checked",
        "  after the copy, and the folder shows on the share when every mag is",
        "  in. A cold mag comes back from its zmag first.",
        "",
        "  warm = on the server · cold = on a zmag only. Closed projects keep",
        "  their mags and take none. Exports and moves are the admin's.",
        "",
    ];
    ("Help · Library".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}
