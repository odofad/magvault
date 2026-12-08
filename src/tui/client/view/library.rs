//! The Library screen (docs/mockups/library.md): the shared four panes and strip
//! (`tui::library`), with the client's header and keys line.

use super::*;
use crate::tui::library::view::Detail;

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [head, body, keys] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    header(f, head, "Library", app);
    let detail = if app.show_tech { Detail::Tech } else { Detail::Plain };
    crate::tui::library::draw(f, body, &app.lib.lib, detail);
    let sending = if app.lib.sending { "sending to the server … · " } else { "" };
    let text = format!(
        " {sending}Tab pane · ↑↓ move · a add to list · e export · p pull proxies · r refresh · F1 · Esc dashboard"
    );
    f.render_widget(Paragraph::new(Line::styled(text, dim())), keys);
}
