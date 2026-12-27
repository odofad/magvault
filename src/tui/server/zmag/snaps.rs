//! The snapshots screen (`s`; docs/mockups/zmag-manager.md "Snapshots"): a scope list (each
//! zmag, or the mag selected in the main view) and the scope's snapshots with created, used
//! and hold. `h` holds or releases, `d` destroys after a confirmation; both need the sudo
//! password. A held snapshot is never destroyed.

use super::{Action, App, Ask, Sub, Tab, ZAct, ZData};
use crate::tui::nav;
use crate::tui::widgets::{cut, dim, needs_look, next_keys, pane};
use crate::tui::widgets::{sel, Note};
use crate::util::human;
use crate::zmag::helper::Op;
use crate::zmag::store::{Placement, PlacementStatus};
use crate::zmag::zfs::Snapshot;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// Whose snapshots are listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Zmag(String),
    /// The zmags holding this mag (id, display name): their snapshots taken since its copy.
    Mag(String, String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    Scope,
    #[default]
    List,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snaps {
    pub scope: Scope,
    /// The zmag selected in the scope list (an index into the tabs).
    pub zsel: usize,
    /// The mag selected in the main view (id, folder).
    pub mag: Option<(String, String)>,
    pub list: Vec<Snapshot>,
    pub sel: usize,
    pub pane: Pane,
    pub error: Option<String>,
}

pub const HELP: &[&str] = &[
    "",
    "  The scope's ZFS snapshots: name, created, used (space only it holds), hold.",
    "  Scope: a zmag (↑↓ in the scope pane, z), or the mag selected in the main view (m):",
    "  the snapshots taken since its copy, on each zmag that holds it.",
    "",
    "  h holds or releases the selected snapshot (hold tag magvault).",
    "  x destroys it after you confirm (y); it frees about its used space.",
    "  Held snapshots cannot be destroyed until released. Both ask for the sudo password.",
    "  Remote stations' zmags are status only here.",
    "",
    "  Tab pane · r read again · Esc back to the zmag manager",
];

pub fn keys_line(s: &Snaps) -> String {
    let now: &[&str] = match s.selected() {
        Some(x) if x.held() => &["h release", "m mag snapshots", "z zmag snapshots"],
        Some(_) => &["h hold", "x destroy (asks)", "m mag snapshots", "z zmag snapshots"],
        None => &["m mag snapshots", "z zmag snapshots"],
    };
    next_keys(now, "Esc back")
}

impl Snaps {
    /// Read the scope's snapshots.
    pub fn load(&mut self, tabs: &[Tab], placements: &[Placement]) {
        let keep = self.selected().map(|s| s.name.clone());
        let (list, error) = read(&self.scope, tabs, placements);
        (self.list, self.error) = (list, error);
        self.sel = keep.and_then(|k| self.list.iter().position(|s| s.name == k)).unwrap_or(self.sel);
        self.sel = self.sel.min(self.list.len().saturating_sub(1));
    }

    pub fn selected(&self) -> Option<&Snapshot> {
        self.list.get(self.sel)
    }

    pub fn title(&self) -> String {
        match &self.scope {
            Scope::Zmag(z) => z.clone(),
            Scope::Mag(_, name) => crate::mag::shown::fitted(name, 24),
        }
    }
}

fn read(scope: &Scope, tabs: &[Tab], placements: &[Placement]) -> (Vec<Snapshot>, Option<String>) {
    let here = |id: &str| tabs.iter().any(|t| t.id == id && matches!(t.place, super::Place::Local { .. }));
    match scope {
        Scope::Zmag(z) if !here(z) => (Vec::new(), Some(format!("{z} is not here (a remote station's, or unplugged)"))),
        Scope::Zmag(z) => match crate::zmag::zfs::snapshots(z) {
            Ok(l) => (l, None),
            Err(e) => (Vec::new(), Some(e.into_msg())),
        },
        Scope::Mag(mag, _) => {
            let mut all = Vec::new();
            for p in placements.iter().filter(|p| p.mag_id == *mag && p.status == PlacementStatus::Complete) {
                if !here(&p.zmag_id) {
                    continue;
                }
                let since = crate::time::parse_iso(&p.copied_at).unwrap_or(0);
                match crate::zmag::zfs::snapshots(&p.zmag_id) {
                    Ok(l) => all.extend(l.into_iter().filter(|s| s.created >= since)),
                    Err(e) => return (all, Some(e.into_msg())),
                }
            }
            all.sort_by_key(|s| std::cmp::Reverse(s.created));
            (all, None)
        }
    }
}

impl App {
    /// `s` in the main view.
    pub(super) fn open_snaps(&mut self) -> Option<Action> {
        let z = &self.zmag;
        let Some(t) = z.zmag() else {
            self.status = Some(Note::warn("no zmag to show snapshots of".into()));
            return None;
        };
        let mag = z.mag().map(|m| (m.id.clone(), z.data.name(&m.folder).to_string()));
        let s = Snaps {
            scope: Scope::Zmag(t.id.clone()),
            zsel: z.tab,
            mag,
            list: Vec::new(),
            sel: 0,
            pane: Pane::List,
            error: None,
        };
        self.zmag.sub = Sub::Snaps(s);
        Some(Action::Zmag(ZAct::Load))
    }

    pub(super) fn snaps_key(&mut self, k: KeyEvent) -> Option<Action> {
        let tabs = self.zmag.data.tabs.clone();
        let Sub::Snaps(s) = &mut self.zmag.sub else { return None };
        match k.code {
            KeyCode::Esc => self.zmag.sub = Sub::Main,
            KeyCode::Char('r') => return Some(Action::Zmag(ZAct::Load)),
            KeyCode::Tab | KeyCode::BackTab => s.pane = if s.pane == Pane::List { Pane::Scope } else { Pane::List },
            to if nav::moves(to) => {
                let (at, n) = match s.pane {
                    Pane::Scope => (&mut s.zsel, tabs.len()),
                    Pane::List => (&mut s.sel, s.list.len()),
                };
                *at = nav::step(to, *at, n);
            }
            KeyCode::Char('z') | KeyCode::Enter if s.pane == Pane::Scope || k.code == KeyCode::Char('z') => {
                let t = tabs.get(s.zsel)?;
                (s.scope, s.sel, s.pane) = (Scope::Zmag(t.id.clone()), 0, Pane::List);
                return Some(Action::Zmag(ZAct::Load));
            }
            KeyCode::Char('m') => {
                let Some((id, name)) = s.mag.clone() else {
                    self.status = Some(Note::warn("no mag selected in the main view".into()));
                    return None;
                };
                (s.scope, s.sel, s.pane) = (Scope::Mag(id, name), 0, Pane::List);
                return Some(Action::Zmag(ZAct::Load));
            }
            KeyCode::Char('h') => {
                let snap = s.selected()?;
                let op = if snap.held() { Op::Release(snap.name.clone()) } else { Op::Hold(snap.name.clone()) };
                return self.zmag.sudo_step(op);
            }
            KeyCode::Char('x') => {
                let snap = s.selected()?.clone();
                if snap.held() {
                    self.status = Some(Note::warn(format!("{} is held; release it first (h)", snap.name)));
                    return None;
                }
                let lines = vec![
                    format!("Destroy {} ?", snap.name),
                    format!("Frees about {}. This cannot be undone.", human(snap.used)),
                    "Needs sudo password.   y confirm   n cancel".into(),
                    String::new(),
                ];
                self.zmag.ask = Some(Ask::Confirm { op: Op::Destroy(snap.name), lines });
            }
            _ => {}
        }
        None
    }
}

pub fn draw(f: &mut Frame, area: Rect, s: &Snaps, d: &ZData) {
    let w = if area.width >= 150 { 30 } else { 26 };
    let [left, right] = Layout::horizontal([Constraint::Length(w), Constraint::Fill(1)]).areas(area);
    let mut l = vec![Line::raw("")];
    for (i, t) in d.tabs.iter().enumerate() {
        let note = if t.remote() {
            "remote"
        } else if t.forgotten() {
            "forgotten"
        } else if matches!(t.place, super::Place::Away { .. }) {
            "away"
        } else {
            "here"
        };
        let on = i == s.zsel && s.pane == Pane::Scope;
        let chosen = s.scope == Scope::Zmag(t.id.clone());
        let row = format!(" {}{:<10}{note}", sel(on || (chosen && s.pane != Pane::Scope)), t.id);
        l.push(Line::raw(row));
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" selected mag"));
    l.push(Line::raw(format!(" {}", s.mag.as_ref().map_or("none".into(), |(_, n)| crate::mag::shown::fitted(n, 25)))));
    l.push(Line::raw(""));
    l.push(Line::raw(" m mag snapshots"));
    l.push(Line::raw(" z zmag snapshots"));
    f.render_widget(Paragraph::new(l).block(pane("Scope", s.pane == Pane::Scope)), left);
    list(f, right, s);
}

fn list(f: &mut Frame, area: Rect, s: &Snaps) {
    let w = area.width.saturating_sub(2) as usize;
    let nw = w.saturating_sub(40).clamp(20, 44);
    let mut l =
        vec![Line::raw(""), Line::styled(format!(" {:<nw$}{:<18}{:<10}HOLD", "  SNAPSHOT", "CREATED", "USED"), dim())];
    let room = (area.height as usize).saturating_sub(2 + 2 + 5);
    let start = (s.sel + 1).saturating_sub(room);
    for (i, x) in s.list.iter().enumerate().skip(start).take(room) {
        l.push(Line::raw(format!(
            " {}{:<w2$}{:<18}{:<10}{}",
            sel(i == s.sel && s.pane == Pane::List),
            cut(&x.name, nw.saturating_sub(3)),
            crate::time::when(x.created),
            human(x.used),
            if x.held() { "yes" } else { "no" },
            w2 = nw.saturating_sub(2)
        )));
    }
    match (&s.error, s.list.is_empty()) {
        (Some(e), _) => l.push(needs_look(cut(&format!("   {e}"), w.saturating_sub(2)))),
        (None, true) => l.push(Line::styled("   no snapshots", dim())),
        _ => {}
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" h  hold / release      x  destroy (asks)"));
    let room = (area.height as usize).saturating_sub(2);
    l.truncate(room.saturating_sub(2));
    while l.len() + 2 < room {
        l.push(Line::raw(""));
    }
    l.push(Line::styled(" Held snapshots cannot be destroyed until released.", dim()));
    l.push(Line::raw(""));
    f.render_widget(Paragraph::new(l).block(pane(&format!("Snapshots · {}", s.title()), s.pane == Pane::List)), area);
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::super::*;
    use crate::tui::server::tests::{ch, key, press, screen};
    use crate::zmag::zfs::parse_snapshots;

    fn one(a: &mut App, k: KeyEvent) -> Option<Action> {
        press(a, &[k]).into_iter().next()
    }

    #[test]
    fn snapshots_hold_and_destroy_ask_first() {
        let mut a = zmag_app();
        press(&mut a, &[key(KeyCode::Right)]);
        assert_eq!(one(&mut a, ch('s')), Some(Action::Zmag(ZAct::Load)));
        let Sub::Snaps(s) = &mut a.zmag.sub else { panic!("snapshots") };
        assert_eq!(s.scope, snaps::Scope::Zmag("zmag-02".into()));
        s.list = parse_snapshots(
            "zmag-02@auto-20251122-0200\t1763776800\t1200000000\t0\nzmag-02@auto-20251115-0200\t1763172000\t3800000000\t0\n\
    zmag-02@pre-scrub-20251101\t1762020840\t400000000\t1\n",
        );
        for (w, h) in [(150, 42), (120, 36)] {
            let sc = screen(&a, w, h);
            for want in [
                "Zmag manager  ·  snapshots",
                "Scope",
                "Snapshots · zmag-02",
                "zmag-02@auto-20251122-0200",
                "22 Nov 2025 0",
                "1.2 GB",
                "remote",
                "zmag-01   here",
                "selected mag",
                "Bamba · FX6 · Mag 01",
                "Held snapshots cannot be destroyed until released.",
                "F1 all keys   Esc back",
            ] {
                assert!(crate::tui::testing::row_has(&sc, want), "{w}x{h}: {want}\n{sc}");
            }
        }
        // h: hold, after the sudo password (dots on screen, handed to the helper once).
        assert_eq!(one(&mut a, ch('h')), None);
        press(&mut a, &[ch('p'), ch('w')]);
        assert!(screen(&a, 120, 36).contains("Hold zmag-02@auto-20251122-0200 needs your sudo password."));
        assert!(screen(&a, 120, 36).contains("Password  ••▏"));
        assert_eq!(
            one(&mut a, key(KeyCode::Enter)),
            Some(Action::Zmag(ZAct::Helper(Op::Hold("zmag-02@auto-20251122-0200".into()), Some(Pw("pw".into())))))
        );
        // d on the second: confirm (with the space it frees), then the password; n cancels.
        press(&mut a, &[key(KeyCode::Down), ch('x')]);
        let sc = screen(&a, 150, 42);
        for want in [
            "Confirm destroy",
            "Destroy zmag-02@auto-20251115-0200 ?",
            "Frees about 3.8 GB. This cannot be undone.",
            "y confirm   n cancel",
        ] {
            assert!(crate::tui::testing::row_has(&sc, want), "{want}\n{sc}");
        }
        assert_eq!(one(&mut a, ch('n')), None);
        assert!(a.zmag.ask.is_none() && a.status.as_ref().unwrap().text.ends_with("cancelled"));
        press(&mut a, &[ch('x'), ch('y'), ch('x')]);
        assert_eq!(
            one(&mut a, key(KeyCode::Enter)),
            Some(Action::Zmag(ZAct::Helper(Op::Destroy("zmag-02@auto-20251115-0200".into()), Some(Pw("x".into())))))
        );
        // A held snapshot is not destroyed; h releases it.
        press(&mut a, &[key(KeyCode::Down), ch('x')]);
        assert!(a.zmag.ask.is_none() && a.status.as_ref().unwrap().text.contains("is held; release it first"));
        press(&mut a, &[ch('h')]);
        assert!(matches!(&a.zmag.ask, Some(Ask::Password { op: Op::Release(_), .. })));
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.status.as_ref().unwrap().text.contains("cancelled; nothing was run"));
        // m: the selected mag's snapshots; Esc back to the main view.
        assert_eq!(one(&mut a, ch('m')), Some(Action::Zmag(ZAct::Load)));
        assert!(
            matches!(&a.zmag.sub, Sub::Snaps(s) if matches!(&s.scope, snaps::Scope::Mag(_, n) if n == "2025_05_20_Bamba_FX6_Mag01"))
        );
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!((a.screen, &a.zmag.sub), (Screen::Zmag, &Sub::Main));
    }
}
