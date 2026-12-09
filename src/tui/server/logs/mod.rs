//! The server's Logs viewer (PLAN.md "Logs module"; docs/mockups/logs.md): the daily
//! files under `logs/`, newest first, filtered by module and level; the selected entry with
//! the context lines that follow it; follow mode keeps the newest entry selected as lines
//! arrive. Read-only. `log_retention_days` is shown as a note.
//!
//! Files: this one (the state, its keys and the read), `view`.

use super::{Action, App, Popup, Screen};
use crate::config::Config;
use crate::log::Level;
use crate::logview::{self, Entry};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::path::Path;

pub mod view;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    Filter,
    #[default]
    List,
    Entry,
}

const PANES: [Pane; 3] = [Pane::Filter, Pane::List, Pane::Entry];

/// The filter pane's rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FilterRow {
    #[default]
    Module,
    Level,
}

/// The level row: all, then each level.
pub const LEVELS: [Option<Level>; 5] =
    [None, Some(Level::Debug), Some(Level::Info), Some(Level::Warn), Some(Level::Error)];

/// Follow mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Follow {
    #[default]
    Off,
    On,
}

#[derive(Debug, Clone, Default)]
pub struct Logs {
    pub entries: Vec<Entry>,
    /// "all" is not in it: the modules found in the files, sorted.
    pub modules: Vec<String>,
    /// The module row's choice: 0 all, else `modules[mi - 1]`.
    pub mi: usize,
    /// The level row's choice in [`LEVELS`].
    pub li: usize,
    pub pane: Pane,
    pub row: FilterRow,
    /// The selection, in the filtered list.
    pub sel: usize,
    pub follow: Follow,
    /// The files as last read (name, size): read again only when they change.
    pub seen: Vec<(String, u64)>,
    pub left_out: usize,
    pub error: Option<String>,
    /// `log_retention_days` from magvault.conf, as written (empty: unset, 30).
    pub retention: String,
}

impl Logs {
    pub fn module(&self) -> Option<&str> {
        self.mi.checked_sub(1).and_then(|i| self.modules.get(i)).map(String::as_str)
    }

    pub fn level(&self) -> Option<Level> {
        LEVELS.get(self.li).copied().flatten()
    }

    /// The entries the filter lets through, newest first.
    pub fn shown(&self) -> Vec<&Entry> {
        let (m, l) = (self.module(), self.level());
        self.entries.iter().filter(|e| m.is_none_or(|m| e.module == m) && l.is_none_or(|l| e.level == l)).collect()
    }

    pub fn selected(&self) -> Option<&Entry> {
        self.shown().get(self.sel).copied()
    }

    fn clamp(&mut self) {
        let n = self.shown().len();
        self.sel = if self.follow == Follow::On { 0 } else { self.sel.min(n.saturating_sub(1)) };
    }

    /// Move the module (`d` = 1) or level choice round, keeping the selected entry when it
    /// is still shown.
    fn cycle(&mut self, row: FilterRow, d: i32) {
        let keep = self.selected().cloned();
        let (at, n) = match row {
            FilterRow::Module => (&mut self.mi, self.modules.len() + 1),
            FilterRow::Level => (&mut self.li, LEVELS.len()),
        };
        *at = (*at as i32 + d).rem_euclid(n as i32) as usize;
        self.sel = keep.and_then(|k| self.shown().iter().position(|e| **e == k)).unwrap_or(0);
        self.clamp();
    }
}

/// Read the day files again when they changed (a new line, a new day), keeping the
/// selected entry, or the newest one in follow mode.
pub fn load(cfg: &Config, l: &mut Logs) {
    l.retention = cfg.settings.log_retention_days.clone().unwrap_or_default();
    read(&cfg.paths.logs, l);
}

fn read(dir: &Path, l: &mut Logs) {
    let now = logview::files(dir);
    if now == l.seen && l.error.is_none() && !now.is_empty() {
        return;
    }
    let keep = l.selected().cloned();
    match logview::read(dir) {
        Ok(r) => {
            l.error = None;
            l.seen = now;
            l.left_out = r.left_out;
            l.entries = r.entries;
            let mut m: Vec<String> = l.entries.iter().map(|e| e.module.clone()).collect();
            m.sort();
            m.dedup();
            let chosen = l.module().map(str::to_string);
            l.modules = m;
            l.mi = chosen.and_then(|c| l.modules.iter().position(|x| *x == c)).map_or(0, |i| i + 1);
        }
        Err(e) => l.error = Some(format!("cannot read {}: {e}", dir.display())),
    }
    l.sel = keep.and_then(|k| l.shown().iter().position(|e| **e == k)).unwrap_or(l.sel);
    l.clamp();
}

impl App {
    /// `v` on the dashboard: the Logs viewer.
    pub fn open_logs(&mut self) -> Action {
        self.screen = Screen::Logs;
        self.logs = Logs::default();
        Action::LogsLoad
    }

    /// A key on the Logs screen (no popup open).
    pub fn logs_key(&mut self, k: KeyEvent) -> Option<Action> {
        let l = &mut self.logs;
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                return Some(Action::Refresh);
            }
            KeyCode::F(1) => self.popup = Some(Popup::Help),
            KeyCode::Char('d') => self.show_tech = !self.show_tech,
            KeyCode::Char('r') => {
                l.seen.clear();
                return Some(Action::LogsLoad);
            }
            KeyCode::Char('f') => {
                l.follow = if l.follow == Follow::On { Follow::Off } else { Follow::On };
                l.clamp();
            }
            KeyCode::Char('m') => l.cycle(FilterRow::Module, 1),
            KeyCode::Char('l') => l.cycle(FilterRow::Level, 1),
            KeyCode::Tab => l.pane = PANES[(PANES.iter().position(|&p| p == l.pane).unwrap_or(0) + 1) % 3],
            KeyCode::BackTab => l.pane = PANES[(PANES.iter().position(|&p| p == l.pane).unwrap_or(0) + 2) % 3],
            KeyCode::Up | KeyCode::Down if l.pane == Pane::Filter => {
                l.row = if k.code == KeyCode::Up { FilterRow::Module } else { FilterRow::Level };
            }
            KeyCode::Left | KeyCode::Right if l.pane == Pane::Filter => {
                let row = l.row;
                l.cycle(row, if k.code == KeyCode::Left { -1 } else { 1 });
            }
            KeyCode::Enter if l.pane == Pane::Filter => l.pane = Pane::List,
            KeyCode::Enter if l.pane == Pane::List => l.pane = Pane::Entry,
            // Moving away from the newest entry ends follow.
            KeyCode::Up | KeyCode::Down if l.pane == Pane::List => {
                let n = l.shown().len();
                let d: i32 = if k.code == KeyCode::Up { -1 } else { 1 };
                let i = (l.sel as i32 + d).clamp(0, n.saturating_sub(1) as i32) as usize;
                if i != l.sel {
                    l.follow = Follow::Off;
                    l.sel = i;
                }
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
pub(super) mod fixtures {
    //! The viewer on the mockup's sample: two day files.
    use super::*;

    pub const DAY1: &str = "2026-11-21T22:31:30Z  INFO   ingest    Mag 20250520_b71e04 ingested (61 GB)\n\
2026-11-21T22:40:09Z  ERROR  encoder   Proxy failed for B002_C011.mov: no profile match\n\
2026-11-21T23:12:44Z  INFO   library   Export started: 3 clips\n\
2026-11-21T23:58:10Z  INFO   system    magvault stopped\n";

    pub const DAY2: &str = "2026-11-22T21:00:00Z  INFO   system    magvault started\n\
2026-11-22T21:10:15Z  WARN   ingest    USB drive slow to mount\n\
2026-11-22T21:14:02Z  INFO   encoder   Proxy started for A001_C004.mov\n\
2026-11-22T21:14:51Z  INFO   ingest    rsync finished, MHL verified\n\
2026-11-22T21:15:03Z  INFO   ingest    Mag 20250520_a3f9c2 ingested (84 GB)\n\
2026-11-22T21:15:04Z  WARN   encoder   Proxy failed for A001_C005.mov: timeout\n\
2026-11-22T21:15:05Z  ERROR  zmag      zmag-02 degraded: sdg faulted\n\x20 pool: zmag-02\n\x20 state: DEGRADED\n\
\x20 sdg   FAULTED  too many errors\n\
2026-11-22T21:15:22Z  INFO   zmag      Snapshot created for zmag-01\n\
2026-11-22T21:15:40Z  INFO   encoder   Proxy done for A001_C004.mov\n\
2026-11-22T21:15:58Z  INFO   logging   Log entry saved for mag 20250520_a3f9c2\n\
2026-11-22T21:16:12Z  INFO   settings  path.conf saved (logs changed)\n\
2026-11-22T21:16:40Z  INFO   library   Export list updated: 3 clips (exportcard.txt)\n";

    /// A server whose logs are the two day files, and the viewer read from them.
    pub fn viewer(name: &str) -> (crate::testkit::Server, App) {
        let s = crate::testkit::server(name);
        // Only the two files: none of the test server's own lines (a failure shows below).
        let _ = std::fs::remove_dir_all(&s.cfg.paths.logs);
        std::fs::create_dir_all(&s.cfg.paths.logs).ok();
        std::fs::write(s.cfg.paths.logs.join("2026-11-21.log"), DAY1).ok();
        std::fs::write(s.cfg.paths.logs.join("2026-11-22.log"), DAY2).ok();
        let mut a = super::super::tests::app();
        let act = a.open_logs();
        assert!(matches!(act, Action::LogsLoad));
        load(&s.cfg, &mut a.logs);
        (s, a)
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::tui::server::tests::{ch, key, press};

    fn clocks(a: &App) -> Vec<String> {
        a.logs.shown().iter().map(|e| e.clock().to_string()).collect()
    }

    #[test]
    fn the_dashboard_opens_the_viewer_newest_first() {
        let (s, mut a) = viewer("tui-logs-open");
        assert_eq!(a.screen, Screen::Logs);
        assert_eq!(clocks(&a)[..3], ["21:16:40", "21:16:12", "21:15:58"]);
        assert_eq!(clocks(&a).last().map(String::as_str), Some("22:31:30"));
        assert_eq!(a.logs.modules, ["encoder", "ingest", "library", "logging", "settings", "system", "zmag"]);
        let mut d = crate::tui::server::tests::app();
        assert!(matches!(press(&mut d, &[ch('v')]).as_slice(), [Action::LogsLoad]));
        assert_eq!(d.screen, Screen::Logs);
        assert!(matches!(press(&mut a, &[key(KeyCode::Esc)]).as_slice(), [Action::Refresh]));
        assert_eq!(a.screen, Screen::Dashboard);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn m_and_l_filter_and_the_selection_stays_on_its_entry() {
        let (s, mut a) = viewer("tui-logs-filter");
        a.logs.sel = 5; // 21:15:05 ERROR zmag
        assert_eq!(a.logs.selected().unwrap().module, "zmag");
        press(&mut a, &[ch('l'), ch('l'), ch('l'), ch('l')]);
        assert_eq!(a.logs.level(), Some(Level::Error));
        assert_eq!(clocks(&a), ["21:15:05", "22:40:09"]);
        assert_eq!(a.logs.selected().unwrap().clock(), "21:15:05", "still selected");
        press(&mut a, &[ch('l')]);
        assert_eq!(a.logs.level(), None, "round to all");
        press(&mut a, &[ch('m')]);
        assert_eq!(a.logs.module(), Some("encoder"));
        assert_eq!(clocks(&a), ["21:15:40", "21:15:04", "21:14:02", "22:40:09"]);
        // The filter pane: Down to the level row, Right moves along it.
        press(
            &mut a,
            &[key(KeyCode::BackTab), key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Right)],
        );
        assert_eq!((a.logs.pane, a.logs.level()), (Pane::Filter, Some(Level::Warn)));
        assert_eq!(clocks(&a), ["21:15:04"]);
        press(&mut a, &[key(KeyCode::Up), key(KeyCode::Left)]);
        assert_eq!(a.logs.module(), None);
        press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(a.logs.pane, Pane::List);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn follow_keeps_the_newest_entry_selected_as_lines_arrive() {
        let (s, mut a) = viewer("tui-logs-follow");
        a.logs.sel = 4;
        press(&mut a, &[ch('f')]);
        assert_eq!((a.logs.follow, a.logs.sel), (Follow::On, 0));
        crate::log::Log::new(&s.cfg.paths.logs).info("encoder", "Proxy done for A001_C006.mov");
        load(&s.cfg, &mut a.logs);
        assert_eq!(a.logs.selected().unwrap().message, "Proxy done for A001_C006.mov", "the new line, selected");
        assert_eq!(a.logs.shown().len(), 17);
        // Unchanged files are not read again.
        a.logs.entries.clear();
        load(&s.cfg, &mut a.logs);
        assert!(a.logs.entries.is_empty());
        press(&mut a, &[ch('r')]);
        load(&s.cfg, &mut a.logs);
        assert_eq!(a.logs.entries.len(), 17, "r reads again");
        // Moving away ends follow; without follow a new line keeps the selection.
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]);
        assert_eq!((a.logs.follow, a.logs.sel), (Follow::Off, 2));
        let picked = a.logs.selected().cloned();
        crate::log::Log::new(&s.cfg.paths.logs).warn("zmag", "scrub started");
        load(&s.cfg, &mut a.logs);
        assert_eq!(a.logs.selected().cloned(), picked);
        assert_eq!(a.logs.sel, 3);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
