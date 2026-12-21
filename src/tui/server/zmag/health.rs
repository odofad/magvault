//! The pool health screen (`p`; docs/mockups/zmag-manager.md "Pool / drive health"): the
//! zmags, the selected pool's state, errors, last scrub and drives, and a SMART panel for the
//! selected drive. `b` scrub, `r` replace the drive with a raw one, `t` SMART self-test, `m`
//! read SMART: each asks for the sudo password. Local pools only; a remote station's zmag
//! shows "not managed here".

use super::view::health_style;
use super::{Action, App, Place, Sub, Tab, ZAct, ZData};
use crate::tui::widgets::Note;
use crate::tui::widgets::{bad, cut, dim, pane, popup_frame, sel, warn, wrap};
use crate::util::human;
use crate::zmag::drives::RawDrive;
use crate::zmag::helper::Op;
use crate::zmag::paths::{self as mpaths, PathState};
use crate::zmag::smart::Smart;
use crate::zmag::zfs::Status;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Pools,
    Drives,
}

/// The replacement drive in the `r` popup: nothing until ↑↓ picks one (Enter on nothing is
/// refused), so a drive is never rebuilt onto by a stray Enter. With one drive, that one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Nothing,
    At(usize),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Health {
    /// The selected pool (an index into the tabs).
    pub psel: usize,
    pub status: Option<Status>,
    pub error: Option<String>,
    /// The selected drive in the status.
    pub dsel: usize,
    pub pane: Pane,
    /// The last SMART read: (drive, values).
    pub smart: Option<(String, Smart)>,
    /// Raw drives a replacement can use.
    pub raw: Vec<RawDrive>,
    /// Blank-looking drives that are not listed, and why.
    pub left_out: Vec<crate::zmag::drives::LeftOut>,
    /// `r`: the replacement being chosen.
    pub pick: Option<Pick>,
    /// A multipath drive's paths and their states (`dm-1` → `sdm`, `sdo`), shown beside it.
    pub paths: std::collections::BTreeMap<String, Vec<PathState>>,
    /// Each drive's serial and WWN by name, shown beside it.
    pub ids: std::collections::BTreeMap<String, crate::zmag::drives::DriveId>,
}

pub const HELP: &[&str] = &[
    "",
    "  The selected zmag: state, errors, last scrub, layout and size, then each drive with",
    "  its state and read / write / checksum errors. The SMART panel shows the last read of",
    "  the selected drive (m reads it; t starts a short self-test, m shows its result later).",
    "  A multipath drive (dm-N) shows its paths; one that is down is amber (n of 2 paths up)",
    "  and logged as a WARN. SMART reads the disk through the first path.",
    "",
    "  b scrub the pool · r replace the selected drive with a raw one (resilver runs by",
    "  itself) · t SMART self-test · m read SMART. Each asks for the sudo password.",
    "  Local pools only: a remote station's zmag is not managed here.",
    "",
    "  Tab pane · ↑↓ move · Esc back to the zmag manager",
];

pub fn keys_line() -> &'static str {
    " ↑↓ move · b scrub · r replace drive · t self-test · m refresh SMART · Tab pane · F1 · Esc back to zmag manager"
}

impl Health {
    pub fn tab<'a>(&self, tabs: &'a [Tab]) -> Option<&'a Tab> {
        tabs.get(self.psel)
    }

    /// Read the selected pool's status (when it is here) and the raw drives (those SMART
    /// called failing marked).
    pub fn load(&mut self, tabs: &[Tab], failing: &std::collections::BTreeSet<String>) {
        (self.status, self.error) = match self.tab(tabs) {
            Some(t) if matches!(t.place, Place::Local { .. }) => match crate::zmag::zfs::status(&t.id) {
                Ok(s) => (Some(s), None),
                Err(e) => (None, Some(e.into_msg())),
            },
            _ => (None, None),
        };
        // A failed list says so: never "no raw drives".
        let found = crate::zmag::drives::list().unwrap_or_else(|e| {
            self.error.get_or_insert_with(|| format!("drives not read: {}", e.msg()));
            crate::zmag::drives::Found::default()
        });
        (self.raw, self.left_out, self.ids) = (found.raw, found.left_out, found.ids);
        crate::zmag::drives::mark_failing(&mut self.raw, failing);
        self.paths = self
            .status
            .iter()
            .flat_map(|s| s.drives.iter())
            .map(|d| (d.name.clone(), mpaths::states(std::path::Path::new(mpaths::SYS_BLOCK), &d.name)))
            .filter(|(_, p)| !p.is_empty())
            .collect();
        self.dsel = self.dsel.min(self.status.as_ref().map_or(0, |s| s.drives.len()).saturating_sub(1));
    }

    /// The raw drives a replacement may use (not those SMART called failing), by index.
    pub fn usable(&self) -> Vec<usize> {
        self.raw.iter().enumerate().filter(|(_, d)| !d.failing).map(|(i, _)| i).collect()
    }

    pub fn drive(&self) -> Option<&str> {
        self.status.as_ref().and_then(|s| s.drives.get(self.dsel)).map(|d| d.name.as_str())
    }
}

impl App {
    /// `p` in the main view.
    pub(super) fn open_health(&mut self) -> Option<Action> {
        self.zmag.sub = Sub::Health(Box::new(Health { psel: self.zmag.tab, ..Health::default() }));
        Some(Action::Zmag(ZAct::Load))
    }

    pub(super) fn health_key(&mut self, k: KeyEvent) -> Option<Action> {
        let tabs = self.zmag.data.tabs.clone();
        let Sub::Health(h) = &mut self.zmag.sub else { return None };
        if let Some(p) = h.pick {
            return self.pick_key(p, k);
        }
        let here = h.tab(&tabs).filter(|t| matches!(t.place, Place::Local { .. })).map(|t| t.id.clone());
        match k.code {
            KeyCode::Esc => self.zmag.sub = super::Sub::Main,
            KeyCode::Tab | KeyCode::BackTab => h.pane = if h.pane == Pane::Pools { Pane::Drives } else { Pane::Pools },
            KeyCode::Up | KeyCode::Down if h.pane == Pane::Pools => {
                let n = tabs.len();
                let at = if k.code == KeyCode::Down {
                    (h.psel + 1).min(n.saturating_sub(1))
                } else {
                    h.psel.saturating_sub(1)
                };
                if at != h.psel {
                    (h.psel, h.dsel, h.smart) = (at, 0, None);
                    return Some(Action::Zmag(ZAct::Load));
                }
            }
            KeyCode::Up | KeyCode::Down => {
                let n = h.status.as_ref().map_or(0, |s| s.drives.len());
                h.dsel = if k.code == KeyCode::Down {
                    (h.dsel + 1).min(n.saturating_sub(1))
                } else {
                    h.dsel.saturating_sub(1)
                };
            }
            KeyCode::Char('b' | 'r' | 't' | 'm') if here.is_none() => {
                self.status = Some(Note::warn("not managed here: pool actions are for local zmags only".into()));
            }
            KeyCode::Char('b') => return self.zmag.sudo_step(Op::Scrub(here?)),
            KeyCode::Char(c @ ('t' | 'm')) => {
                let Some(d) = h.drive().map(str::to_string) else {
                    self.status = Some(Note::warn("select a drive first (Tab, ↑↓)".into()));
                    return None;
                };
                return self.zmag.sudo_step(if c == 't' { Op::SelfTest(d) } else { Op::Smart(d) });
            }
            KeyCode::Char('r') if h.drive().is_none() || h.usable().is_empty() => {
                let why = if h.drive().is_none() {
                    "select the drive to replace first".to_string()
                } else {
                    let failing = h.raw.iter().filter(|d| d.failing).count();
                    format!("no raw drive to replace it with ({failing} SMART failing, not used)")
                };
                self.status = Some(Note::warn(why));
            }
            KeyCode::Char('r') => {
                let usable = h.usable();
                h.pick = Some(if usable.len() == 1 { Pick::At(usable[0]) } else { Pick::Nothing });
            }
            _ => {}
        }
        None
    }

    /// Choosing the replacement drive: ↑↓, Enter (then the password), Esc.
    fn pick_key(&mut self, pick: Pick, k: KeyEvent) -> Option<Action> {
        let tabs = self.zmag.data.tabs.clone();
        let Sub::Health(h) = &mut self.zmag.sub else { return None };
        // ↑↓ move among the usable drives only: a failing one is never under the cursor.
        let usable = h.usable();
        let at = |i: usize| usable.iter().position(|&u| u == i).unwrap_or(0);
        let step = |i: Option<usize>, down: bool| match i {
            None => usable.first().copied(),
            Some(i) if down => usable.get((at(i) + 1).min(usable.len().saturating_sub(1))).copied(),
            Some(i) => usable.get(at(i).saturating_sub(1)).copied(),
        };
        match (k.code, pick) {
            (KeyCode::Esc, _) => h.pick = None,
            (KeyCode::Up | KeyCode::Down, p) => {
                let from = if let Pick::At(i) = p { Some(i) } else { None };
                h.pick = Some(step(from, k.code == KeyCode::Down).map_or(Pick::Nothing, Pick::At));
            }
            (KeyCode::Enter, Pick::Nothing) => {
                self.status = Some(Note::warn("choose the new drive with ↑↓ first (check its serial)".into()));
            }
            (KeyCode::Enter, Pick::At(i)) => {
                h.pick = None;
                let op = Op::Replace {
                    pool: h.tab(&tabs)?.id.clone(),
                    old: h.drive()?.to_string(),
                    new: h.raw.get(i)?.name.clone(),
                };
                return self.zmag.sudo_step(op);
            }
            _ => {}
        }
        None
    }
}

pub fn draw(f: &mut Frame, area: Rect, h: &Health, d: &ZData) {
    let lw = if area.width >= 150 { 30 } else { 26 };
    let [left, right] = Layout::horizontal([Constraint::Length(lw), Constraint::Fill(1)]).areas(area);
    pools(f, left, h, d);
    let [status, smart] = Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).areas(right);
    status_pane(f, status, h, d);
    smart_pane(f, smart, h);
    if let Some(p) = h.pick {
        let mut l = vec![Line::raw(""), Line::raw(format!(" Replace {} with:", h.drive().unwrap_or("?")))];
        l.push(Line::styled(format!("   {:<8}{:<17}{:<13}size", "drive", "model", "serial"), dim()));
        for (n, r) in h.raw.iter().enumerate() {
            let (model, serial) = (cut(&r.model, 16), cut(&r.serial, 12));
            let on = p == Pick::At(n);
            let row = format!(" {}{:<8}{model:<17}{serial:<13}{}", sel(on), r.name, human(r.size));
            l.push(if r.failing { Line::styled(format!("{row}  SMART failing"), bad()) } else { Line::raw(row) });
        }
        for o in &h.left_out {
            let text = format!("not listed: {} {}", o.drive, o.why);
            l.extend(wrap(&text, 64).into_iter().map(|t| Line::styled(format!(" {t}"), warn())));
        }
        l.push(Line::raw(""));
        if p == Pick::Nothing {
            l.push(Line::styled(" Nothing chosen yet: check the serial, then ↑↓.", warn()));
        }
        l.push(Line::styled(" Red: SMART failing; skipped, never chosen.", dim()));
        l.push(Line::styled(" ↑↓ choose · Enter replace (asks sudo password) · Esc cancel", dim()));
        popup_frame(f, area, "Replace drive", l, 70);
    }
}

fn pools(f: &mut Frame, area: Rect, h: &Health, d: &ZData) {
    let mut l = vec![Line::raw("")];
    for (i, t) in d.tabs.iter().enumerate() {
        let on = i == h.psel;
        match &t.place {
            Place::Local { .. } => l.push(Line::from(vec![
                Span::raw(format!(" {}{:<12}", sel(on), t.id)),
                Span::styled(t.health.clone(), health_style(&t.health)),
            ])),
            Place::Away { .. } => {
                let what = if t.remote() { "remote" } else { "away" };
                l.push(Line::raw(format!(" {}{:<12}{what}", sel(on), t.id)));
                l.push(Line::styled("     not managed here", dim()));
            }
        }
    }
    if let Some(s) = &h.status {
        if s.state != "ONLINE" {
            l.push(Line::raw(""));
            l.push(Line::styled(
                format!(" {} is {}", d.tabs.get(h.psel).map_or("", |t| t.id.as_str()), s.state),
                warn(),
            ));
            for dr in s.drives.iter().filter(|x| x.state != "ONLINE") {
                l.push(Line::styled(format!(" {} {}", dr.name, dr.state), warn()));
            }
        }
    }
    f.render_widget(Paragraph::new(l).block(pane("1 Pools", h.pane == Pane::Pools)), area);
}

fn status_pane(f: &mut Frame, area: Rect, h: &Health, d: &ZData) {
    let w = area.width.saturating_sub(2) as usize;
    let t = h.tab(&d.tabs);
    let mut l = vec![Line::raw("")];
    match (&h.status, t) {
        (Some(s), Some(t)) => {
            l.push(Line::from(vec![
                Span::raw(" state   "),
                Span::styled(format!("{:<12}", s.state), health_style(&s.state)),
                Span::raw(format!(
                    "{} · {} drives · {} · {} used",
                    if s.layout.is_empty() { "?" } else { s.layout.as_str() },
                    s.drives.len(),
                    human(t.size),
                    human(t.alloc)
                )),
            ]));
            l.push(Line::raw(cut(&format!(" errors  {}", s.errors), w)));
            l.push(Line::raw(cut(&format!(" scrub   {}", if s.scan.is_empty() { "none yet" } else { &s.scan }), w)));
            l.push(Line::raw(""));
            l.push(Line::styled(format!(" {:<12}{:<12}{:<18}serial", "drive", "state", "read/write/cksum"), dim()));
            for (i, dr) in s.drives.iter().enumerate() {
                l.push(Line::from(vec![
                    Span::raw(format!(" {}{:<10}", sel(i == h.dsel && h.pane == Pane::Drives), dr.name)),
                    Span::styled(format!("{:<12}", dr.state), health_style(&dr.state)),
                    Span::raw(format!(
                        "{:<18}{}",
                        format!("{} {} {}", dr.read, dr.write, dr.cksum),
                        h.ids.get(&dr.name).map_or(String::new(), |i| i.serial.clone())
                    )),
                    match h.paths.get(&dr.name) {
                        Some(p) => Span::styled(
                            format!("   {}", mpaths::note(p)),
                            if mpaths::whole(p) { dim() } else { warn() },
                        ),
                        None => Span::raw(""),
                    },
                ]));
            }
            if let Some(bad) = s.drives.iter().find(|x| x.state != "ONLINE") {
                l.push(Line::raw(""));
                l.push(Line::styled(format!(" [!] replace {}, then resilver runs automatically", bad.name), warn()));
            }
            if let Some((d, p)) = h.paths.iter().find(|(_, p)| !mpaths::whole(p)) {
                let (up, all) = mpaths::counts(p);
                let line = format!(" [!] {d} has {up} of {all} paths up: check the cable and HBA of the missing path");
                l.push(Line::styled(cut(&line, w), warn()));
            }
        }
        (None, Some(t)) if !matches!(t.place, Place::Local { .. }) => {
            l.push(Line::raw(format!(" {} is not managed here.", t.id)));
            l.push(Line::styled(" Pool health is for zmags plugged into this server.", dim()));
        }
        _ => l.push(Line::styled(cut(&format!(" {}", h.error.as_deref().unwrap_or("no pool")), w), warn())),
    }
    let title = format!("2 {} status", t.map_or("pool", |t| t.id.as_str()));
    f.render_widget(Paragraph::new(l).block(pane(&title, h.pane == Pane::Drives)), area);
}

fn smart_pane(f: &mut Frame, area: Rect, h: &Health) {
    let mut l = vec![Line::raw("")];
    let title = match &h.smart {
        Some((drive, s)) if Some(drive.as_str()) == h.drive() => {
            let row = |k: &str, v: &str| Line::raw(format!(" {k:<22}{}", if v.is_empty() { "-" } else { v }));
            l.extend([
                row("model", &s.model),
                Line::from(vec![
                    Span::raw(format!(" {:<22}", "health")),
                    Span::styled(s.health.clone(), if s.health.starts_with("PASSED") { dim() } else { warn() }),
                ]),
                row("temperature", &s.temperature),
                row("power-on hours", &s.power_on_hours),
                row("reallocated sectors", &s.reallocated),
                row("pending sectors", &s.pending),
                row("last self-test", &s.last_self_test),
            ]);
            format!("3 SMART · selected drive {drive}")
        }
        _ => {
            l.push(Line::styled(" m reads SMART for the selected drive (sudo password).", dim()));
            format!("3 SMART · selected drive {}", h.drive().unwrap_or("-"))
        }
    };
    l.push(Line::raw(""));
    l.push(Line::raw(" b  scrub   r  replace drive   t  SMART self-test   m  refresh SMART"));
    l.push(Line::styled(" zpool actions need the sudo password. Local pools only.", dim()));
    f.render_widget(Paragraph::new(l).block(pane(&title, false)), area);
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::super::*;
    use crate::tui::server::tests::{ch, key, press, screen};
    use crate::zmag::zfs::{parse_status, samples};

    fn one(a: &mut App, k: KeyEvent) -> Option<Action> {
        press(a, &[k]).into_iter().next()
    }

    #[test]
    fn pool_health_shows_the_drives_and_its_actions_ask_for_sudo() {
        let mut a = zmag_app();
        press(&mut a, &[key(KeyCode::Right)]);
        assert_eq!(one(&mut a, ch('p')), Some(Action::Zmag(ZAct::Load)));
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        h.status = Some(parse_status(samples::STATUS));
        // A multipath drive shows its paths (here as if sdh were one).
        let path = |n: &str, st: &str| crate::zmag::paths::PathState { name: n.into(), state: st.into() };
        h.paths.insert("sdh".into(), vec![path("sdm", "running"), path("sdo", "running")]);
        h.raw = two_raw();
        let id = crate::zmag::drives::DriveId { serial: "ZA1B2C3D".into(), wwn: String::new() };
        h.ids.insert("sdg".into(), id);
        for (w, hh) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, hh);
            for want in [
                "Zmag manager  ·  pool health",
                "ZA1B2C3D",
                "1 Pools",
                "2 zmag-02 status",
                "DEGRADED",
                "raidz1 · 4 drives",
                "scrub   scrub repaired 0B in 01:02:03 with 0 errors",
                "sdg",
                "FAULTED",
                "12 4 0",
                "[!] replace sdg, then resilver runs automatically",
                "multipath (sdm sdo)",
                "zmag-03",
                "not managed here",
                "3 SMART · selected drive sde",
                "b  scrub   r  replace drive   t  SMART self-test   m  refresh SMART",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{hh}: {want}\n{s}");
            }
        }
        // A path down: amber beside the drive and a line under the drives.
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        h.paths.insert("sdh".into(), vec![path("sdm", "offline"), path("sdo", "running")]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("multipath (sdm offline, sdo) · 1 of 2 paths up"), "{s}");
        assert!(s.contains("[!] sdh has 1 of 2 paths up: check the cable and HBA"), "{s}");
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        h.paths.insert("sdh".into(), vec![path("sdm", "running"), path("sdo", "running")]);
        // The drives pane: sdg, m reads its SMART (password first), the panel shows it.
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Down), key(KeyCode::Down), ch('m'), ch('k')]);
        assert_eq!(
            one(&mut a, key(KeyCode::Enter)),
            Some(Action::Zmag(ZAct::Helper(Op::Smart("sdg".into()), Some(Pw("k".into())))))
        );
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        h.smart = Some((
            "sdg".into(),
            crate::zmag::smart::parse(
                "Device Model: ST4000VN006\nSMART overall-health self-assessment test result: FAILED!\n",
            ),
        ));
        let s = screen(&a, 150, 42);
        assert!(
            s.contains("3 SMART · selected drive sdg") && s.contains("ST4000VN006") && s.contains("FAILED!"),
            "{s}"
        );
        // r: nothing is chosen until ↑↓ (two drives of one model, told apart by serial).
        press(&mut a, &[ch('r')]);
        let s = screen(&a, 120, 36);
        for want in ["Replace sdg with:", "sdm     WD40EFAX         WD-A1", "WD-B2", "Nothing chosen yet"] {
            assert!(crate::tui::testing::row_has(&s, want), "{want}\n{s}");
        }
        assert!(!s.contains("▶ sdm") && !s.contains("▶ sdq"), "not preselected\n{s}");
        assert_eq!(one(&mut a, key(KeyCode::Enter)), None);
        assert!(a.status.as_ref().unwrap().text.starts_with("choose the new drive with ↑↓ first"));
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter), ch('k')]);
        let want = Op::Replace { pool: "zmag-02".into(), old: "sdg".into(), new: "sdm".into() };
        assert_eq!(one(&mut a, key(KeyCode::Enter)), Some(Action::Zmag(ZAct::Helper(want, Some(Pw("k".into()))))));
        press(&mut a, &[ch('t')]);
        assert!(matches!(&a.zmag.ask, Some(Ask::Password { op: Op::SelfTest(d), .. }) if d == "sdg"));
        press(&mut a, &[key(KeyCode::Esc), ch('b')]);
        assert!(matches!(&a.zmag.ask, Some(Ask::Password { op: Op::Scrub(p), .. }) if p == "zmag-02"));
        press(&mut a, &[key(KeyCode::Esc)]);
        // The remote zmag-03: not managed here; no action is offered.
        press(&mut a, &[key(KeyCode::BackTab), key(KeyCode::Down)]);
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        h.status = None;
        assert!(screen(&a, 150, 42).contains("zmag-03 is not managed here."));
        assert_eq!(one(&mut a, ch('b')), None);
        assert!(a.zmag.ask.is_none() && a.status.as_ref().unwrap().text.starts_with("not managed here"));
        // As root nobody is asked.
        a.zmag.sudo = Sudo::Root;
        press(&mut a, &[key(KeyCode::Up)]);
        assert_eq!(one(&mut a, ch('b')), Some(Action::Zmag(ZAct::Helper(Op::Scrub("zmag-02".into()), None))));
    }

    #[test]
    fn a_drive_smart_called_failing_is_red_and_never_chosen() {
        let mut a = zmag_app();
        press(&mut a, &[key(KeyCode::Right)]);
        one(&mut a, ch('p'));
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        h.status = Some(parse_status(samples::STATUS));
        h.raw = two_raw();
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Down), key(KeyCode::Down)]);
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        // sdm is remembered as SMART failing: red, the cursor skips it, sdq is the only choice.
        h.raw[0].failing = true;
        h.left_out = crate::zmag::drives::left_out(
            "NAME=\"sdr\" SIZE=\"4000787030016\" TYPE=\"disk\" FSTYPE=\"\" PTTYPE=\"gpt\" MOUNTPOINT=\"\" PKNAME=\"\"\n",
        );
        press(&mut a, &[ch('r')]);
        for (w, hh) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, hh);
            assert!(s.contains("WD-A1") && s.contains("SMART failing") && s.contains("▶ sdq"), "{w}x{hh}\n{s}");
            assert!(
                s.contains("not listed: sdr has a partition table") && s.contains("use it"),
                "whole: {w}x{hh}\n{s}"
            );
        }
        press(&mut a, &[key(KeyCode::Up), key(KeyCode::Up)]);
        assert!(matches!(&a.zmag.sub, Sub::Health(h) if h.pick == Some(super::Pick::At(1))), "never onto sdm");
        press(&mut a, &[key(KeyCode::Esc)]);
        let Sub::Health(h) = &mut a.zmag.sub else { panic!("health") };
        h.raw[1].failing = true;
        press(&mut a, &[ch('r')]);
        assert!(a.status.as_ref().unwrap().text.contains("no raw drive to replace it with (2 SMART failing"));
    }

    /// Two raw drives of one model, told apart by serial.
    fn two_raw() -> Vec<crate::zmag::drives::RawDrive> {
        crate::zmag::drives::raw(
            concat!(
                r#"NAME="sdm" PATH="/dev/sdm" SIZE="4000787030016" TYPE="disk" FSTYPE="" MOUNTPOINT="" PKNAME="" MODEL="WD40EFAX" SERIAL="WD-A1""#,
                "\n",
                r#"NAME="sdq" PATH="/dev/sdq" SIZE="4000787030016" TYPE="disk" FSTYPE="" MOUNTPOINT="" PKNAME="" MODEL="WD40EFAX" SERIAL="WD-B2""#,
            ),
            crate::zmag::drives::Loops::Hidden,
        )
    }
}
