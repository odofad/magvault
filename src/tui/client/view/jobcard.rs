//! The Job card screen: an open project's requirements (frame rate, resolution, GOP).
//! A producer key may change them (the Job card popup).

use super::*;
use crate::gate::Role;
use crate::tui::widgets::{bold, dim, good, next_keys, sel};

/// The Job card lines of a project's requirements (big, plain).
fn card_lines(r: &crate::cardinfo::Requirements) -> Vec<Line<'static>> {
    if r.is_empty() {
        return vec![Line::styled("  No requirements set: the producer has not filled in this Job card.", dim())];
    }
    let v = |o: Option<String>| o.unwrap_or_else(|| "any".into());
    vec![
        Line::raw(format!("  Frame rate   {}", v(r.fps.map(|f| format!("{f} fps"))))),
        Line::raw(format!("  Resolution   {}", v(r.res.map(|x| x.as_str().to_string())))),
        Line::raw(format!("  GOP          {}", v(r.gop.map(|g| g.as_str().to_string())))),
    ]
}

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    header(f, head, "Job card", app);
    let [left, right] = Layout::horizontal([Constraint::Percentage(40), Constraint::Fill(1)]).areas(body);
    let list = app.projects();
    let mut l = vec![Line::raw("")];
    for (i, p) in list.iter().enumerate() {
        l.push(Line::raw(format!(" {}{}", sel(i == app.jc_sel), p.label())));
    }
    if list.is_empty() {
        l.push(Line::styled("  No open project known yet (connect to the server once).", dim()));
    }
    f.render_widget(Paragraph::new(l).block(pane("Open projects", true)), left);
    let mut d = vec![Line::raw("")];
    if let Some(p) = list.get(app.jc_sel) {
        d.push(Line::styled(format!("  {}", p.label()), bold()));
        let kind = match p.lock {
            crate::client::temps::Lock::Real => "real project",
            crate::client::temps::Lock::OnServer => "temp project (T) on the server",
            _ => "local temp project (T): not on the server yet",
        };
        d.push(Line::styled(format!("  {kind}"), dim()));
        if app.show_tech {
            d.push(Line::styled(format!("  {}", p.id), dim()));
        }
        d.push(Line::raw(""));
        d.extend(card_lines(&app.snap.requirements.get(&p.id).copied().unwrap_or_default()));
        d.push(Line::raw(""));
        d.push(Line::styled("  A card that does not meet these is a warning at ingest, logged to the project.", dim()));
    }
    d.push(Line::raw(""));
    let role = match app.snap.role.map(Role::manages_projects) {
        Some(true) => Line::styled("  This key: producer · e changes the Job card of an open project", good()),
        Some(false) => Line::styled("  This key: read-only (a producer key may change the Job card)", dim()),
        None => Line::styled("  This key: not known yet (the server has not been reached)", dim()),
    };
    d.push(role);
    if app.jc_sending {
        d.push(Line::raw("  Sending the change to the server …"));
    }
    let width = usize::from(right.width.saturating_sub(2));
    let d: Vec<Line> = d.iter().flat_map(|l| crate::tui::widgets::wrap_line(l, width)).collect();
    f.render_widget(Paragraph::new(d).block(pane("Job card", false)), right);
    // The key of a producer key only; `e` with another key says why it does nothing.
    let change = if app.snap.manages_projects() { "e change" } else { "" };
    let keys = next_keys(&[change, "↑↓ project", "r refresh"], "Esc dashboard");
    show_keys(f, foot, &keys);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;

    #[test]
    fn the_change_key_is_shown_to_a_producer_key_only_and_wrapped_lines_keep_their_indent() {
        let mut app = App::new(snapshot(), Vec::new());
        app.screen = Screen::JobCard;
        app.snap.role = Some(Role::Operator);
        let d = screen(&app, 120, 36, "jobcard-operator");
        assert!(!d.contains("e change"), "{d}");
        assert!(d.contains("│  the project."), "the wrapped line keeps its indent\n{d}");
        app.snap.role = Some(Role::Producer);
        assert!(screen(&app, 120, 36, "jobcard-producer").contains(" e change   "));
    }
}
