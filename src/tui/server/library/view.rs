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
    f.render_widget(
        Paragraph::new(Line::styled(
            " Tab pane · ↑↓ move · Enter next pane · a add the mag to the export · r refresh · F1 · Esc dashboard",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Browse every project (closed ones too), its mags and their clips, and",
        "  export whole mags, as ingested, into a folder in the bins: the export",
        "  list is the export card in bins/<name>/. Every change is a request to",
        "  serve, and exports are the admin's.",
        "",
        "  Tab / ← →  pane · ↑↓ project, mag or clip · Enter next pane",
        "  a   add the selected mag, whole, to the export; the first a asks for",
        "      the export's name (its folder in the bins). One project per",
        "      export. A cold mag gets a cold-pull request for the Zmag manager",
        "      first. The card before each add is kept as exportcard.txt.backup",
        "  warm = online on the server · cold = on a zmag only",
        "  d details · r refresh · Esc dashboard",
        "",
    ];
    ("Help · Library".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}
