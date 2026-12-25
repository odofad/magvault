//! The Library screen's frame (header, keys line, footer) and its F1 help. The panes
//! themselves are drawn by `App::draw_library`.

use crate::tui::server::view::{footer, header, Panel};
use crate::tui::server::App;
use crate::tui::widgets::dim;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// The Library screen with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Library", app);
    app.draw_library(f, body);
    // A producer browses: the admin's keys are not offered.
    let line = if app.producer {
        " Tab pane · ↑↓ move · / search · d details · r refresh · F1 · Esc dashboard"
    } else {
        " Tab · ↑↓ · Space mark · e/E export mag/project · / search · m move · c copy · u remove · z to zmag · d · r · F1 · Esc"
    };
    f.render_widget(Paragraph::new(Line::styled(line, dim())), keys);
    footer(f, foot, app, "");
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Browse every project (Unassigned, open, closed), its mags and their",
        "  clips (read-only), and export whole mags, as ingested, into a folder",
        "  in the bins. Every change is a request to serve; exports are the",
        "  admin's, as are m, c, u and z.",
        "",
        "  Tab / ← →  pane · ↑↓ project, mag or clip · Enter next pane",
        "  Space  mark a mag (*) · Shift+↑↓ mark on · Esc no marks. e, m, c, u",
        "      and z act on the marked mags; m, c, u and z on all of them or none",
        "  e   export the selected mag: a name prompt offers its name",
        "  E   export every mag of the project: the prompt offers its name",
        "      The name is the folder in the bins; a name of one of this",
        "      project's exports adds to it. serve copies each mag, checks every",
        "      file against its stored SHA-256, and shows the folder when every",
        "      mag is in. A cold mag is pulled back from its zmag first; a mag",
        "      exported again is checked, and copied again if it must be.",
        "  /   search: words, ANDed, matched without case against what was",
        "      logged (description, technical note, shot type, tags, people)",
        "      and the mags' names, folder, camera, location and projects.",
        "      Enter runs it; the mags found list with how many clips matched;",
        "      Enter opens one in its project, Esc closes",
        "  m   move the selected mag to another project (a popup of open real",
        "      projects and Unassigned, filtered as you type), asking first",
        "  c   copy it to another project: it stays here too",
        "  u   remove it from this project, asking first; its last project",
        "      gone, it returns to Unassigned. Closed projects keep their mags",
        "      and take none. The mag card follows every change",
        "  z   send the marked mags, or the project, to a zmag",
        "  warm = online on the server · cold = on a zmag only",
        "  d details · r refresh · Esc dashboard",
        "",
    ];
    ("Help · Library".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}
