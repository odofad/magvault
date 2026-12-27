//! A running step (pull, sync, Prepare, Clean) over the screen: its stage, the progress
//! bar (bytes and percent) and the latest lines it printed. An inline pull is drawn in
//! Ingest instead.

use super::*;
use crate::tui::widgets::{centered, dim, progress};

/// The running step: stage, progress bar (bytes and percent), the latest lines.
pub(super) fn draw(f: &mut Frame, area: Rect, app: &App, j: &Job) {
    let r = centered(area, 96, 20);
    crate::tui::look::clear(f, r);
    let block = pane(&j.title, true);
    let inner = block.inner(r);
    f.render_widget(block, r);
    let [stage, gauge, _, lines, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let stage_text = if j.cancelling { "cancelling…".to_string() } else { j.stage.clone() };
    f.render_widget(Paragraph::new(format!(" {stage_text}")), stage);
    if j.total > 0 {
        f.render_widget(progress_of(j, gauge), gauge);
    } else {
        f.render_widget(Paragraph::new(" working…").style(dim()), gauge);
    }
    let n = lines.height as usize;
    let tail: Vec<Line> =
        j.lines.iter().rev().take(n).rev().map(|s| Line::raw(format!(" {}", scrub(s, app.show_tech)))).collect();
    f.render_widget(Paragraph::new(tail).wrap(Wrap { trim: false }), lines);
    f.render_widget(
        Paragraph::new(" Ctrl-C cancels (nothing is committed; a mag already copied stays pending) · d details")
            .style(dim()),
        foot,
    );
}

/// How far a step is: the progress line, the bytes and the percent.
pub(super) fn progress_of(j: &Job, area: Rect) -> Line<'static> {
    let pct = ((j.done as f64 / j.total.max(1) as f64) * 100.0).round().min(100.0) as i64;
    let says = format!("{} / {}  ({pct} %)", human(j.done), human(j.total));
    progress(pct, usize::from(area.width), &says)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::app::{Action, Popup};
    use crate::tui::client::tests::*;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn running_step_shows_progress_and_ctrl_c_cancels() {
        use crate::out::Msg;
        let mut app = in_ingest_with_card();
        app.start_job("Pull A7SIII_128");
        app.job_msg(Msg::Line {
            err: true,
            text: format!("copying with rsync → /home/op/mvclient/staging/.incoming/{F1}/"),
        });
        app.job_msg(Msg::Progress { label: "copying".into(), done: 25_000_000, total: 50_000_000 });
        let s = screen(&app, 150, 42, "job-progress");
        for want in [
            "Pull A7SIII_128",
            " copying",
            "25.0 MB / 50.0 MB  (50 %)",
            "copying with rsync → mag 26 Nov 2026",
            "Ctrl-C cancels",
        ] {
            assert!(s.contains(want), "job popup misses {want:?}\n{s}");
        }
        assert!(!s.contains("/home/op") && !s.contains("aaaaaaaa-bbbb"), "paths and UUIDs only with d\n{s}");
        // While it runs, other keys do nothing; Ctrl-C asks once to stop.
        assert!(press(&mut app, &[ch('p'), key(KeyCode::Esc), ch('o')]).is_empty());
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(matches!(press(&mut app, &[ctrl_c]).as_slice(), [Action::Cancel]));
        assert!(press(&mut app, &[ctrl_c]).is_empty());
        assert!(screen(&app, 150, 42, "job-cancelling").contains("cancelling…"));
        // The step ends: back on Ingest (no "press Enter"), the failure in a popup.
        app.job_done(Err("interrupted by SIGINT; nothing committed".into()));
        assert!(app.job.is_none());
        assert_eq!(app.screen, Screen::Ingest);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0] == "Pull A7SIII_128 failed:"));
    }
}
