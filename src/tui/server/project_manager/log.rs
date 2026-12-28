//! All of a project's log, over the Project manager (Enter): its pane has room for the
//! latest lines only.

use super::super::app::{Action, App, Popup};
use super::super::view::Panel;
use crate::config::Config;
use crate::db::Db;
use crate::projects::store::{log_lines, LogLine};
use crate::tui::look;
use crate::tui::nav;
use crate::tui::widgets::{dim, key_words, look_mark, wrap_line};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::{Line, Span};

/// More than this is for the log files.
const LINES: usize = 5_000;
const WIDTH: u16 = 110;
/// The rows of the popup that are not log lines, and what stays free around it.
const AROUND: u16 = 9;

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectLog {
    of: String,
    /// Newest first.
    lines: Vec<LogLine>,
    top: usize,
}

impl ProjectLog {
    pub fn key(mut self, k: KeyEvent) -> Option<ProjectLog> {
        match k.code {
            KeyCode::Esc | KeyCode::Enter => return None,
            c if nav::moves(c) => self.top = nav::step(c, self.top, self.lines.len()),
            _ => {}
        }
        Some(self)
    }

    /// As many of the lines as a screen of this height has room for.
    pub fn panel(&self, height: u16) -> Panel {
        let room = usize::from(height.saturating_sub(AROUND)).max(1);
        let mut l = vec![Line::raw("")];
        for line in self.lines.iter().skip(self.top) {
            let rows = wrap_line(&row(line), usize::from(WIDTH) - 4);
            if l.len() + rows.len() > room + 1 {
                break;
            }
            l.extend(rows);
        }
        l.push(Line::raw(""));
        let at = format!("  {} of {}, newest first", (self.top + 1).min(self.lines.len()), self.lines.len());
        l.push(Line::styled(at, dim()));
        l.push(key_words("  ↑↓ move · Esc close"));
        (format!("Log of {}", self.of), l, WIDTH)
    }
}

/// A log line: when, whether it wants a look, and what it says.
pub fn row(LogLine { at, level, message }: &LogLine) -> Line<'static> {
    let mark = if level == crate::log::Level::Warn.as_str() { look::LOOK } else { " " };
    Line::from(vec![
        Span::styled(format!("  {}  ", crate::time::stored_when(at)), dim()),
        Span::styled(format!("{mark} "), look_mark()),
        Span::raw(message.clone()),
    ])
}

/// The loop's work for [`Action::ProjectLog`].
pub fn open(cfg: &Config, app: &mut App, id: &str) {
    let read = Db::open_readonly(&cfg.paths.db_file()).and_then(|db| log_lines(&db, id, LINES));
    let of = app.selected().map(crate::projects::store::Project::label).unwrap_or_default();
    app.popup = Some(match read {
        Ok(mut lines) => {
            lines.reverse();
            Popup::ProjectLog(ProjectLog { of, lines, top: 0 })
        }
        Err(e) => Popup::Failed(format!("Log of {of}"), vec![e.into_msg()]),
    });
}

impl App {
    /// Enter: the selected project's log, when it has one.
    pub(super) fn open_project_log(&self) -> Option<Action> {
        let p = self.selected()?;
        let any = self.data.log_totals.get(&p.id).is_some_and(|n| *n > 0);
        any.then(|| Action::ProjectLog(p.id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_log_is_moved_through_and_never_drawn_past_its_room() {
        let line = |i: usize| LogLine {
            at: "2026-11-21T10:00:00Z".into(),
            level: "WARN".into(),
            message: format!("line {i}: {}", "x".repeat(150)),
        };
        let mut log = ProjectLog { of: "ACME".into(), lines: (0..40).map(line).collect(), top: 0 };
        let text = |l: &ProjectLog| l.panel(36).1.iter().map(|l| format!("{l}\n")).collect::<String>();
        assert!(log.panel(36).1.len() <= 36 - 4, "{}", log.panel(36).1.len());
        assert!(text(&log).contains("line 0:") && text(&log).contains("1 of 40"));
        for _ in 0..60 {
            log = log.key(KeyEvent::from(KeyCode::Down)).unwrap();
        }
        assert!(text(&log).contains("line 39:") && text(&log).contains("40 of 40"));
        assert!(log.key(KeyEvent::from(KeyCode::Esc)).is_none());
    }
}
