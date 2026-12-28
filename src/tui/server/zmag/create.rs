//! A new zmag from 2 to 12 raw drives (`n`; PLAN.md "Create flow", D33,
//! docs/mockups/zmag-manager.md "New zmag"): list the raw drives, mark them, choose one of the
//! layouts allowed for that count (the default first), confirm the next free name, the role
//! (chosen at creation, PLAN.md) and the fixed properties, then your password; the
//! helper creates the pool and mounts it, and the new zmag shows in the contents pane.

use super::{Action, App, Sub, Tab, ZAct};
use crate::tui::nav;
use crate::tui::widgets::{bad, dim, needs_look, needs_look_rows, next_keys, sel, Note};
use crate::tui::widgets::{cut, pane};
use crate::util::human;
use crate::zmag::drives::RawDrive;
use crate::zmag::helper::Op;
use crate::zmag::{layouts_for, Role, ZLayout, MAX_DRIVES, MIN_DRIVES};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Drives,
    Confirm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Create {
    pub drives: Vec<RawDrive>,
    /// Blank-looking drives that are not listed, and why.
    pub left_out: Vec<crate::zmag::drives::LeftOut>,
    /// The marked drives' names.
    pub marked: Vec<String>,
    pub sel: usize,
    pub pane: Pane,
    /// The next free `zmag-NN`.
    pub name: String,
    pub role: Role,
    /// One of the layouts allowed for the marked count; back to that count's default
    /// whenever a drive is marked or unmarked.
    pub layout: ZLayout,
    /// Pools on the system that are not zmags (listed, never touched).
    pub others: Vec<String>,
    /// The zmags there are.
    pub tabs: Vec<Tab>,
    pub error: Option<String>,
}

pub const HELP: &[&str] = &[
    "",
    "  A zmag is 2 to 12 drives in one ZFS parity group that survives the loss of any one",
    "  drive: a mirror of 2, raidz1 of 3 to 6, raidz2 of 7 to 12. Only raw drives are",
    "  listed: whole disks with no partitions, no filesystem or pool signature, nothing",
    "  mounted.",
    "",
    "  A disk reached by two paths (dual-ported) is one row; a multipath device is listed",
    "  instead of its paths. Drives of different sizes are each used at the smallest size.",
    "  Space marks or unmarks a drive. With 4 to 6, l chooses whether one or two drives may",
    "  fail; two take the room of one more. The role proposed is the one that is missing or has less",
    "  room; ←→ (or Space in the confirm pane) changes it (fixed once created). The name is the next free zmag-NN. Enter",
    "  creates it (asks for your password): the marked drives are erased, the pool is",
    "  created with the fixed properties and mounted at /mnt/zmags/<name>.",
    "  Pools that are not zmags are never touched. A drive SMART calls failing is refused",
    "  by the helper. A drive with an empty partition table is not listed (named below the",
    "  list): wipe it first. The serial tells two drives of one model apart.",
    "",
    "  Tab pane · r read again · Esc back to the zmag manager",
];

pub fn keys_line(c: &Create) -> String {
    let now: &[&str] = if c.marked.is_empty() {
        &["↑↓ move", "Space mark a drive"]
    } else if choices(c.marked.len()).is_empty() {
        &["Enter create (your password)", "Space mark", "←→ role"]
    } else {
        &["Enter create (your password)", "Space mark", "l one or two may fail", "←→ role"]
    };
    next_keys(now, "Esc back")
}

impl Create {
    /// Unmark a drive just found failing (the helper refused it), so the confirm pane no
    /// longer offers to erase it and Enter cannot send the same create again.
    fn unmark_failing(&mut self) {
        let bad: Vec<String> = self.drives.iter().filter(|d| d.failing).map(|d| d.name.clone()).collect();
        self.marked.retain(|m| !bad.contains(m));
    }

    /// Read the raw drives again (marks kept on drives still there, those SMART called
    /// failing marked) and the next name.
    pub fn load(&mut self, tabs: &[Tab], others: &[String], failing: &std::collections::BTreeSet<String>) {
        match crate::zmag::drives::list() {
            Ok(d) => (self.drives, self.left_out, self.error) = (d.raw, d.left_out, None),
            Err(e) => (self.drives, self.left_out, self.error) = (Vec::new(), Vec::new(), Some(e.into_msg())),
        }
        crate::zmag::drives::mark_failing(&mut self.drives, failing);
        self.unmark_failing();
        self.set_drives(tabs, others);
    }

    /// The drives are in `self.drives`: keep the marks that still apply, name the zmag.
    pub fn set_drives(&mut self, tabs: &[Tab], others: &[String]) {
        let names: Vec<String> = self.drives.iter().map(|d| d.name.clone()).collect();
        self.marked.retain(|m| names.contains(m));
        self.sel = self.sel.min(self.drives.len().saturating_sub(1));
        // Proposed once: what the person then chose stays.
        if self.name.is_empty() {
            self.role = crate::zmag::view::missing_role(tabs);
        }
        self.name = crate::zmag::next_name(tabs.iter().map(|t| t.id.as_str()).chain(others.iter().map(String::as_str)));
        (self.others, self.tabs) = (others.to_vec(), tabs.to_vec());
    }

    /// When the marked drives differ in size: the smallest, at which ZFS uses each of them.
    pub fn smallest(&self) -> Option<u64> {
        let sizes: Vec<u64> = self.drives.iter().filter(|d| self.marked.contains(&d.name)).map(|d| d.size).collect();
        let min = sizes.iter().min().copied()?;
        sizes.iter().any(|s| *s != min).then_some(min)
    }

    /// Usable space.
    pub fn usable(&self) -> u64 {
        self.room_in(self.layout)
    }

    fn room_in(&self, layout: ZLayout) -> u64 {
        let sizes: Vec<u64> = self.drives.iter().filter(|d| self.marked.contains(&d.name)).map(|d| d.size).collect();
        crate::shared::zmag_rules::room(layout, &sizes)
    }

    /// The marked count changed: its default layout.
    fn default_layout(&mut self) {
        self.layout = layouts_for(self.marked.len()).first().copied().unwrap_or(ZLayout::Raidz2);
    }

    /// `l`: the other choice, where there is one.
    fn next_layout(&mut self) {
        let offered = choices(self.marked.len());
        let at = offered.iter().position(|l| *l == self.layout).map_or(0, |i| i + 1);
        if let Some(l) = offered.get(at % offered.len().max(1)) {
            self.layout = *l;
        }
    }
}

impl App {
    /// `n` in the main view.
    pub(super) fn open_create(&mut self) -> Option<Action> {
        let c = Create {
            drives: Vec::new(),
            left_out: Vec::new(),
            marked: Vec::new(),
            sel: 0,
            pane: Pane::Drives,
            name: String::new(),
            role: Role::Primary,
            layout: ZLayout::Raidz2,
            others: Vec::new(),
            tabs: Vec::new(),
            error: None,
        };
        self.zmag.sub = Sub::Create(c);
        Some(Action::Zmag(ZAct::Load))
    }

    pub(super) fn create_key(&mut self, k: KeyEvent) -> Option<Action> {
        let Sub::Create(c) = &mut self.zmag.sub else { return None };
        match k.code {
            KeyCode::Esc => self.zmag.sub = Sub::Main,
            KeyCode::Char('r') => return Some(Action::Zmag(ZAct::Load)),
            KeyCode::Tab | KeyCode::BackTab => {
                c.pane = if c.pane == Pane::Drives { Pane::Confirm } else { Pane::Drives }
            }
            to if nav::moves(to) => c.sel = nav::step(to, c.sel, c.drives.len()),
            KeyCode::Char(' ') if c.pane == Pane::Drives && c.drives.get(c.sel).is_some_and(|d| d.failing) => {
                let d = c.drives.get(c.sel)?;
                self.status = Some(Note::warn(format!("{} ({}) is SMART failing; it is not used", d.name, d.serial)));
            }
            KeyCode::Char(' ') if c.pane == Pane::Drives => {
                let name = c.drives.get(c.sel)?.name.clone();
                if let Some(i) = c.marked.iter().position(|m| *m == name) {
                    c.marked.remove(i);
                } else if c.marked.len() < MAX_DRIVES {
                    c.marked.push(name);
                } else {
                    self.status = Some(Note::warn(format!("{MAX_DRIVES} drives are marked already; unmark one first")));
                }
                c.default_layout();
            }
            KeyCode::Char('l') => c.next_layout(),
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') => c.role = c.role.other(),
            KeyCode::Enter if !crate::zmag::layout_allowed(c.layout, c.marked.len()) => {
                let n = c.marked.len();
                self.status = Some(Note::warn(format!("mark {MIN_DRIVES} to {MAX_DRIVES} drives ({n} marked)")));
            }
            KeyCode::Enter => {
                // In the list's order, as the screen shows them.
                let disks: Vec<String> =
                    c.drives.iter().filter(|d| c.marked.contains(&d.name)).map(|d| d.name.clone()).collect();
                let op = Op::Create { name: c.name.clone(), role: c.role, layout: c.layout, disks };
                return self.zmag.sudo_step(op);
            }
            _ => {}
        }
        None
    }
}

pub fn draw(f: &mut Frame, area: Rect, c: &Create) {
    let rw = if area.width >= 150 { 71 } else { 58 };
    let [left, right] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(rw)]).areas(area);
    let w = left.width.saturating_sub(2) as usize;
    // Room for the whole serial and "SMART failing" at 120x36: the model gives way.
    let head = format!(" {:<11}{:<11}{:<13}{:<9}state", "drive", "model", "serial", "size");
    let mut l = vec![Line::raw(""), Line::styled(head, dim())];
    for (i, d) in c.drives.iter().enumerate() {
        let mark = if c.marked.contains(&d.name) { "[x]" } else { "[ ]" };
        let on = i == c.sel && c.pane == Pane::Drives;
        let (model, serial) = (cut(&d.model, 10), cut(&d.serial, 12));
        let state = if d.failing { "SMART failing" } else { "raw" };
        let row =
            cut(&format!(" {}{mark} {:<7}{model:<11}{serial:<13}{:<9}{state}", sel(on), d.name, human(d.size)), w);
        l.push(if d.failing { Line::styled(row, bad()) } else { Line::raw(row) });
        if !d.note().is_empty() {
            l.push(Line::styled(cut(&format!("         {} (one disk)", d.note()), w), dim()));
        }
    }
    match &c.error {
        Some(e) => l.push(needs_look(cut(&format!("   {e}"), w.saturating_sub(2)))),
        None if c.drives.is_empty() => l.push(Line::styled("   no raw drives", dim())),
        None => {}
    }
    for o in &c.left_out {
        let text = format!("not listed: {} {}", o.drive, o.why);
        l.extend(needs_look_rows(format!("   {text}"), w));
    }
    l.push(Line::raw(""));
    l.push(Line::raw(format!(" {} marked ({MIN_DRIVES} to {MAX_DRIVES})", c.marked.len())));
    l.push(Line::raw(""));
    l.push(Line::raw(" Space mark / unmark"));
    l.push(Line::styled(" Only drives with no pool and no partitions are listed.", dim()));
    l.push(Line::styled(" A disk with two paths is one drive (one row).", dim()));
    l.push(Line::raw(""));
    l.push(Line::raw(" Pools already on the system (not listed, never touched):"));
    if c.others.is_empty() {
        l.push(Line::styled("   none", dim()));
    }
    for o in &c.others {
        l.push(Line::styled(format!("   {o:<10}not a zmag, ignored"), dim()));
    }
    f.render_widget(Paragraph::new(l).block(pane("Raw drives (mark 2 to 12)", c.pane == Pane::Drives)), left);
    confirm(f, right, c);
}

fn confirm(f: &mut Frame, area: Rect, c: &Create) {
    let picked: Vec<&str> = c.drives.iter().filter(|d| c.marked.contains(&d.name)).map(|d| d.name.as_str()).collect();
    let role = |r: Role| if r == c.role { format!("[{r}]") } else { format!(" {r} ") };
    let mut l = vec![
        Line::raw(""),
        Line::raw(format!(" name          {}  (auto-generated, next free)", c.name)),
        Line::raw(format!(" role          {} {}   ←→ chooses", role(Role::Primary), role(Role::Backup))),
    ];
    // The layouts and the usable size only once enough are marked; until then, how many are
    // (6562fcb/78837b2).
    l.extend(layout_lines(c));
    l.extend([match c.smallest() {
        Some(min) => needs_look(format!(" mixed sizes: each drive used at {}", human(min))),
        None => Line::raw(""),
    }]);
    l.extend(partner_line(c));
    l.push(Line::raw(" fixed properties"));
    let safe = crate::shared::zmag_rules::SAFE_PROPS;
    for (k, v) in crate::shared::zmag_rules::FIXED_PROPS.iter().filter(|p| !safe.contains(p)) {
        l.push(Line::raw(format!("   {k}={v}")));
    }
    // Nothing on a zmag runs or is shared: one line for the five.
    l.push(Line::raw(format!("   {}=off", safe.map(|p| p.0).join(", "))));
    l.push(Line::raw(format!("   magvault:role={}", c.role)));
    l.push(Line::raw(""));
    if crate::zmag::layout_allowed(c.layout, picked.len()) {
        // By serial first, as the drives are picked.
        let named: Vec<String> = c
            .drives
            .iter()
            .filter(|d| c.marked.contains(&d.name))
            .map(|d| if d.serial.is_empty() { d.name.clone() } else { format!("{} ({})", d.serial, d.name) })
            .collect();
        let text = format!(" Drives {} will be erased.", and_list(&named));
        let w = area.width.saturating_sub(4) as usize;
        l.extend(needs_look_rows(text, w));
        l.push(Line::raw(" This cannot be undone."));
    } else {
        l.push(Line::styled(format!(" Mark {MIN_DRIVES} to {MAX_DRIVES} drives ({} marked).", picked.len()), dim()));
        l.push(Line::raw(""));
    }
    l.push(Line::raw(""));
    l.push(Line::raw(" Needs your password: the drives are erased and joined."));
    l.push(Line::raw(""));
    l.push(Line::raw("  Enter  Create the zmag   Esc  Cancel"));
    l.push(Line::raw(""));
    l.push(Line::raw(""));
    l.push(Line::raw(format!(" 3  Create the pool and mount it at {}/{}.", crate::zmag::MOUNT_BASE, c.name)));
    l.push(Line::raw("     New zmag then appears in the contents pane."));
    f.render_widget(Paragraph::new(l).block(pane("Confirm", c.pane == Pane::Confirm)), area);
}

/// `a`, `a and b`, `a, b and c`.
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Each mag has a copy on a primary and on a backup: that the new zmag cannot hold all of the
/// largest one of the other role is said before anything is erased.
fn partner_line(c: &Create) -> Option<Line<'static>> {
    let made = crate::zmag::layout_allowed(c.layout, c.marked.len());
    let larger = crate::zmag::view::larger_partner(&c.tabs, c.role, c.usable()).filter(|_| made)?;
    Some(needs_look(format!(" cannot hold all of {} ({})", larger.id, human(larger.size))))
}

/// What the zmag survives and what goes on it. A question only where it is a real one (4 to
/// 6 drives, [`choices`]); until enough are marked, how many are.
fn layout_lines(c: &Create) -> Vec<Line<'static>> {
    let n = c.marked.len();
    if layouts_for(n).is_empty() {
        return vec![
            Line::raw(format!(" layout        {MIN_DRIVES} to {MAX_DRIVES} drives · {n} marked")),
            Line::raw(""),
        ];
    }
    let gives = |l: ZLayout| {
        let lost = match l.survives(n) {
            1 => "One drive may fail".into(),
            2 => "Two drives may fail".into(),
            more => format!("{more} drives may fail"),
        };
        format!("{lost} · room for {}", human(c.room_in(l)))
    };
    let all = choices(n);
    if all.is_empty() {
        return vec![Line::raw(format!(" layout        {}", gives(c.layout))), Line::raw("")];
    }
    let mut l: Vec<_> = all
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let head = if i == 0 { " layout        " } else { "               " };
            Line::raw(format!("{head}{}{}", sel(*x == c.layout), gives(*x)))
        })
        .collect();
    l.push(Line::styled("   With a second zmag as backup, one is enough.", dim()));
    l
}

/// The layouts to choose from (owner, 28 December 2026); none where one is plainly best:
/// `magvault zmags create --layout` still takes the others.
fn choices(drives: usize) -> &'static [ZLayout] {
    if (4..=6).contains(&drives) {
        layouts_for(drives)
    } else {
        &[]
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::super::*;
    use crate::tui::server::tests::{ch, key, press, screen};
    use crate::zmag::ZLayout;

    fn one(a: &mut App, k: KeyEvent) -> Option<Action> {
        press(a, &[k]).into_iter().next()
    }

    /// The create screen with five raw 4 TB drives and one stale multipath map.
    fn five_drives() -> App {
        let mut a = zmag_app();
        assert_eq!(one(&mut a, ch('n')), Some(Action::Zmag(ZAct::Load)));
        let lsblk: String = [("sdi", "ST4000VN006"), ("sdj", "ST4000VN006"), ("sdk", "ST4000VN006"), ("sdl", "ST4000VN006"), ("sdm", "WD40EFAX")]
            .iter()
            .map(|(n, m)| format!("NAME=\"{n}\" PATH=\"/dev/{n}\" SIZE=\"4000787030016\" TYPE=\"disk\" FSTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"\" MODEL=\"{m}\" SERIAL=\"ZC2{n}\"\n"))
            .collect();
        let (tabs, others) = (a.zmag.data.tabs.clone(), a.zmag.data.others.clone());
        let Sub::Create(c) = &mut a.zmag.sub else { panic!("create") };
        c.drives = crate::zmag::drives::raw(&lsblk, crate::zmag::drives::Loops::Hidden);
        let stale = "NAME=\"mpathc\" KNAME=\"dm-3\" SIZE=\"4000787030016\" TYPE=\"mpath\" FSTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"\"\nNAME=\"mpathc-part1\" KNAME=\"dm-4\" SIZE=\"4000000000000\" TYPE=\"part\" FSTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"dm-3\"\n";
        c.left_out = crate::zmag::drives::left_out(stale);
        c.set_drives(&tabs, &others);
        assert_eq!(c.name, "zmag-04", "the next free name, the remote zmag-03 counted");
        a
    }

    #[test]
    fn the_layouts_offered_follow_the_marked_count() {
        let mut a = five_drives();
        // One marked: Enter refuses; no layout or usable size yet.
        press(&mut a, &[ch(' ')]);
        assert_eq!(one(&mut a, key(KeyCode::Enter)), None);
        assert!(a.status.as_ref().unwrap().text.contains("mark 2 to 12 drives (1 marked)"));
        let s = screen(&a, 150, 42);
        assert!(
            crate::tui::testing::row_has(&s, "layout        2 to 12 drives · 1 marked") && !s.contains("usable"),
            "{s}"
        );
        // Two: a mirror, the only layout offered.
        press(&mut a, &[key(KeyCode::Down), ch(' ')]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("layout        One drive may fail · room for 3.9 TB") && !s.contains("one or two"), "{s}");
        // Three: raidz1, and nothing to choose.
        press(&mut a, &[key(KeyCode::Down), ch(' '), ch('l')]);
        assert!(screen(&a, 150, 42).contains("layout        One drive may fail · room for 7.8 TB"));
        // Twelve at most.
        let Sub::Create(c) = &mut a.zmag.sub else { panic!("create") };
        let keep = std::mem::replace(&mut c.marked, (0..12).map(|i| format!("x{i}")).collect());
        press(&mut a, &[key(KeyCode::Down), ch(' ')]);
        assert!(a.status.as_ref().unwrap().text.contains("12 drives are marked already"));
        let Sub::Create(c) = &mut a.zmag.sub else { panic!("create") };
        c.marked = keep;
        press(&mut a, &[ch(' ')]);
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            assert!(s.contains("layout        ▶ One drive may fail · room for 11.6 TB"), "one by default\n{s}");
            assert!(s.contains("Two drives may fail · room for 7.8 TB") && s.contains("one is enough"), "{s}");
            assert!(s.contains("l one or two may fail") && s.contains("New zmag then appears"), "{s}");
        }
        press(&mut a, &[ch('l')]);
        assert!(screen(&a, 150, 42).contains("▶ Two drives may fail"));
    }

    #[test]
    fn a_new_zmag_from_four_raw_drives_in_raidz1() {
        let mut a = five_drives();
        let four = [ch(' '), key(KeyCode::Down), ch(' '), key(KeyCode::Down), ch(' '), key(KeyCode::Down), ch(' ')];
        press(&mut a, &four);
        // A drive SMART called failing is red and cannot be marked.
        let Sub::Create(c) = &mut a.zmag.sub else { panic!("create") };
        // Refused by the helper while marked: unmarked when the drives are read again.
        c.marked.push(c.drives[4].name.clone());
        c.drives[4].failing = true;
        c.unmark_failing();
        assert!(!c.marked.contains(&c.drives[4].name));
        press(&mut a, &[key(KeyCode::Down), ch(' ')]);
        assert!(a.status.as_ref().unwrap().text.contains("sdm (ZC2sdm) is SMART failing; it is not used"));
        for (w, h) in [(150, 42), (120, 36)] {
            assert!(screen(&a, w, h).contains("SMART failing"), "whole at {w}x{h}\n{}", screen(&a, w, h));
        }
        let Sub::Create(c) = &mut a.zmag.sub else { panic!("create") };
        c.drives[4].failing = false;
        assert_eq!(c.marked.len(), 4);
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            for want in [
                "Zmag manager  ·  new zmag",
                "Raw drives (mark 2 to 12)",
                "[x] sdi    ST4000VN0… ZC2sdi       4.0 TB   raw",
                "[ ] sdm",
                "not listed: dm-3 (mpathc) has a partition table",
                "nothing on it;",
                "to use it",
                "4 marked (2 to 12)",
                "tank      not a zmag, ignored",
                "Confirm",
                "zmag-04  (auto-generated, next free)",
                "[primary]  backup",
                "▶ One drive may fail · room for 11.6 TB",
                "cannot hold all of zmag-03 (15.0 TB)",
                "recordsize=1M",
                "compression=lz4",
                "atime=off",
                "magvault:type=zmag",
                "! Drives ZC2sdi (sdi), ZC2sdj (sdj),",
                "Enter  Create the zmag   Esc  Cancel",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
        // The role is chosen here (fixed once created).
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Right)]);
        assert!(screen(&a, 120, 36).contains(" primary  [backup]"));
        press(&mut a, &[key(KeyCode::Enter)]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("Create zmag-04 (backup, raidz1) from sdi sdj sdk sdl needs your"), "{s}");
        // A longer action wraps inside the popup's margin, never into its border.
        let long = Op::Create {
            name: "zmag-11".into(),
            role: crate::zmag::Role::Primary,
            layout: ZLayout::Raidz2,
            disks: ["dm-1", "sdi", "sdk", "dm-12", "sdo"].map(String::from).to_vec(),
        };
        let keep = a.zmag.ask.replace(super::super::Ask::Password { op: long, text: super::super::Pw("ab".into()) });
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            let row = s.lines().find(|l| l.contains("password.")).unwrap_or_default();
            let wrapped = ["  password.", "  your password.", "  Create zmag-11"];
            assert!(wrapped.iter().any(|t| row.contains(t)), "{w}x{h}\n{s}");
            assert!(!s.contains("password.║"), "{w}x{h}\n{s}");
        }
        a.zmag.ask = keep;
        press(&mut a, &[ch('s')]);
        let disks = ["sdi", "sdj", "sdk", "sdl"].map(String::from).to_vec();
        let want =
            Op::Create { name: "zmag-04".into(), role: crate::zmag::Role::Backup, layout: ZLayout::Raidz1, disks };
        assert_eq!(one(&mut a, key(KeyCode::Enter)), Some(Action::Zmag(ZAct::Helper(want, Some(Pw("s".into()))))));
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(a.zmag.sub, Sub::Main);
    }

    #[test]
    fn a_dual_ported_disk_is_one_row_and_mixed_sizes_are_used_at_the_smallest() {
        let mut a = zmag_app();
        one(&mut a, ch('n'));
        let disk = |n: &str, tb: u64, m: &str, w: &str| {
            format!("NAME=\"{n}\" KNAME=\"{n}\" SIZE=\"{}\" TYPE=\"disk\" FSTYPE=\"\" MOUNTPOINT=\"\" PKNAME=\"\" MODEL=\"{m}\" WWN=\"{w}\"\n", tb * 1_000_000_000_000)
        };
        let lsblk = disk("sdk", 2, "ST2000NM0033-9ZM", "0x5000c50090a46e0d")
            + &disk("sdl", 2, "ST2000NM0055-1V4", "0x5000c500a27ffad0")
            + &disk("sdm", 3, "HGST HUS724030AL", "0x5000cca05859fccc")
            + &disk("sdn", 2, "TOSHIBA MG04ACA2", "0x5000039aabb80159")
            + &disk("sdo", 3, "HGST HUS724030AL", "0x5000cca05859fccc");
        let (tabs, others) = (a.zmag.data.tabs.clone(), a.zmag.data.others.clone());
        let Sub::Create(c) = &mut a.zmag.sub else { panic!("create") };
        c.drives = crate::zmag::drives::raw(&lsblk, crate::zmag::drives::Loops::Hidden);
        c.set_drives(&tabs, &others);
        assert_eq!(c.drives.len(), 4, "sdo is sdm's second path, not a fifth drive");
        // Mark every row: four, never both paths of the HGST.
        press(
            &mut a,
            &[ch(' '), key(KeyCode::Down), ch(' '), key(KeyCode::Down), ch(' '), key(KeyCode::Down), ch(' ')],
        );
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            for want in [
                "[x] sdm    HGST HUS7…              3.0 TB   raw",
                "2 paths: sdm sdo (one disk)",
                "4 marked (2 to 12)",
                "One drive may fail · room for 5.8 TB",
                "mixed sizes: each drive used at 2.0 TB",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
            assert!(!s.contains("[ ] sdo") && !s.contains("[x] sdo"), "{s}");
        }
        press(&mut a, &[key(KeyCode::Enter), ch('s')]);
        let disks = ["sdk", "sdl", "sdm", "sdn"].map(String::from).to_vec();
        let want =
            Op::Create { name: "zmag-04".into(), role: crate::zmag::Role::Primary, layout: ZLayout::Raidz1, disks };
        assert_eq!(one(&mut a, key(KeyCode::Enter)), Some(Action::Zmag(ZAct::Helper(want, Some(Pw("s".into()))))));
    }
}
