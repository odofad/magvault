//! The picture Magvault opens with (PLAN.md D44): the rhino, the name and the tagline, for a
//! few seconds at every start, while the screens load behind it. Any key ends it, and that key
//! goes nowhere else.

use super::look::{self, ink, Role};
use super::widgets::{bold, dim};
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::layout::{Constraint, Layout};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::time::{Duration, Instant};

/// How long it stays when the screens are ready sooner.
const STAYS: Duration = Duration::from_secs(3);
/// How long at most: a server that does not answer is said on the dashboard, not waited for.
const AT_MOST: Duration = Duration::from_secs(6);
/// Without this many columns only the name and the tagline show.
const RHINO_COLS: u16 = 100;

/// The rhino in fine lines (braille dots), as the owner picked it. It is not drawn by hand:
/// it comes from one outline, as the solid one does.
const FINE: &str = include_str!("../../share/rhino-fine.txt");
/// The same animal in half blocks, for a terminal whose font has no braille.
const SOLID: &str = include_str!("../../share/rhino-solid.txt");

/// The splash while it is on show.
pub struct Splash {
    since: Instant,
    rhino: &'static str,
}

impl Splash {
    /// For a start of the screens; none when they were opened from another Magvault (`from`),
    /// which has shown it already.
    pub fn at_start(from: Opened) -> Option<Splash> {
        (from == Opened::ByAPerson).then(|| Splash { since: Instant::now(), rhino: rhino(|n| std::env::var(n).ok()) })
    }

    /// Time is up, and what loads behind it is there or takes too long.
    pub fn over(&self, loading: Loading) -> bool {
        let shown = self.since.elapsed();
        shown >= AT_MOST || (loading == Loading::Done && shown >= STAYS)
    }

    /// Stay on `terminal` until the time is up or a key is pressed; everything is loaded.
    pub fn hold(&self, terminal: &mut ratatui::DefaultTerminal) -> std::io::Result<()> {
        while !self.over(Loading::Done) && !crate::interrupt::closed() {
            terminal.draw(|f| look::frame(f, |f| self.draw(f)))?;
            if crate::tui::event_within(STAYS.saturating_sub(self.since.elapsed()))? && is_press(&event::read()?) {
                break;
            }
        }
        Ok(())
    }

    pub fn draw(&self, f: &mut Frame) {
        let area = f.area();
        let mut lines: Vec<Line> = Vec::new();
        if area.width >= RHINO_COLS && usize::from(area.height) > self.rhino.lines().count() + 5 {
            // Every row as wide as the widest, so centring keeps the drawing whole.
            let wide = self.rhino.lines().map(|l| l.chars().count()).max().unwrap_or_default();
            lines.extend(self.rhino.lines().map(|l| Line::styled(format!("{l:<wide$}"), ink(Role::Text))));
            lines.extend([Line::raw(""), Line::raw("")]);
        }
        lines.push(Line::styled("M A G V A U L T", ink(Role::Accent).patch(bold())));
        lines.push(Line::raw(""));
        lines.push(Line::styled("Archive Media Vault", dim()));
        let [_, middle, _] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(lines.len() as u16), Constraint::Fill(1)])
                .areas(area);
        f.render_widget(Paragraph::new(lines).centered(), middle);
    }
}

fn is_press(e: &Event) -> bool {
    matches!(e, Event::Key(k) if k.kind == KeyEventKind::Press)
}

/// Who opened the screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    ByAPerson,
    /// By a program: a test, or another Magvault that has shown the splash.
    ByAProgram,
}

/// Is what the splash waits for there?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loading {
    Running,
    Done,
}

/// The variable a program that opens the screens sets, so that they open at once.
const NO_SPLASH: &str = "MAGVAULT_NO_SPLASH";

/// Who opened this one.
pub fn opened() -> Opened {
    match std::env::var_os(NO_SPLASH).is_some_and(|v| !v.is_empty()) {
        true => Opened::ByAProgram,
        false => Opened::ByAPerson,
    }
}

/// Braille everywhere but on the bare Linux console and without UTF-8: a terminal does not
/// say which characters its font has.
fn rhino(env: impl Fn(&str) -> Option<String>) -> &'static str {
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|n| env(n).filter(|v| !v.is_empty()));
    let utf8 = locale.is_some_and(|l| l.to_lowercase().replace('-', "").contains("utf8"));
    match env("TERM").as_deref() {
        Some("linux") => SOLID,
        _ if !utf8 => SOLID,
        _ => FINE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::testing::render;

    fn splash(rhino: &'static str) -> Splash {
        Splash { since: Instant::now(), rhino }
    }

    #[test]
    fn the_rhino_stands_whole_in_the_middle_with_the_name_under_it() {
        for (w, h) in [(120, 36), (150, 42)] {
            for (name, rhino) in [("fine", FINE), ("solid", SOLID)] {
                let s = render(w, h, &format!("splash-{name}"), |f| splash(rhino).draw(f));
                let rows: Vec<&str> = s.lines().collect();
                let top = rows.iter().position(|r| !r.trim().is_empty()).unwrap();
                // Every row starts in the same column: the drawing is not bent.
                let wide = rhino.lines().map(|l| l.chars().count()).max().unwrap();
                let left = usize::from(w) / 2 - wide / 2;
                for (row, want) in rows[top..].iter().zip(rhino.lines()) {
                    let got: String = row.chars().skip(left).take(wide).collect();
                    assert_eq!(got.trim_end(), want.trim_end(), "{name} {w}x{h}\n{s}");
                }
                assert!(s.contains("M A G V A U L T") && s.contains("Archive Media Vault"), "{s}");
            }
        }
        let small = render(90, 30, "splash-small", |f| splash(FINE).draw(f));
        assert!(small.contains("M A G V A U L T") && !small.contains('⣿'), "{small}");
    }

    #[test]
    fn it_stays_its_time_and_as_long_as_something_loads() {
        let mut s = splash(FINE);
        assert!(!s.over(Loading::Done));
        s.since = Instant::now() - STAYS;
        assert!(s.over(Loading::Done) && !s.over(Loading::Running));
        s.since = Instant::now() - AT_MOST;
        assert!(s.over(Loading::Running), "a server that does not answer is not waited for");
        assert!(Splash::at_start(Opened::ByAProgram).is_none());
    }

    #[test]
    fn braille_only_where_it_can_be_shown() {
        let on = |vars: &'static [(&'static str, &'static str)]| {
            rhino(|n| vars.iter().find(|(k, _)| *k == n).map(|(_, v)| (*v).to_string()))
        };
        assert_eq!(on(&[("TERM", "xterm-256color"), ("LANG", "en_ZA.UTF-8")]), FINE);
        assert_eq!(on(&[("TERM", "linux"), ("LANG", "en_ZA.UTF-8")]), SOLID);
        assert_eq!(on(&[("TERM", "xterm-256color"), ("LANG", "C")]), SOLID);
        assert_eq!(on(&[("TERM", "xterm"), ("LC_ALL", "C.utf8"), ("LANG", "C")]), FINE, "LC_ALL wins");
    }
}
