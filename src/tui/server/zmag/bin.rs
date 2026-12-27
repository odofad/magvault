//! The recycle bin (`b`; decided 2026-12-10): mags evicted to cold whose folder is still on
//! the server ("warm & cold"). Each shows its size and the zmags holding its copies. `u` puts
//! a mag back online (nothing is copied); `x` clears the selected (or marked) mags from the
//! server after a typed `yes`, once nothing cleared before still waits to be deleted. serve checks again, against the database, before it deletes.

use super::view::{listed, LIST_W};
use super::{Action, App, Ask, Sub, ZAct, ZData};
use crate::mag::store::MagSize;
use crate::projects::{Request, RequestAction};
use crate::tui::input::TextInput;
use crate::tui::nav;
use crate::tui::widgets::{cut, dim, needs_look, next_keys, pane};
use crate::tui::widgets::{sel, Note};
use crate::util::human;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bin {
    pub sel: usize,
    /// The marked mags' ids (Space; `a` marks all or none).
    pub marked: Vec<String>,
}

pub const HELP: &[&str] = &[
    "",
    "  Mags evicted to cold (e in the main view) whose working copy is still on the server:",
    "  warm & cold. Their copies are on at least two zmags; nothing here has been deleted.",
    "",
    "  Space marks a mag, a marks all (or none). u puts the selected or marked mags back",
    "  online at once (nothing is copied). x clears them from the server: type yes, Enter;",
    "  serve moves each folder aside at once, then the sudo password lets the helper delete",
    "  its files (they belong to the client account). If the password was not",
    "  given then, they wait, and x finishes those first. The zmag copies stay; a cold pull brings a mag back.",
    "",
    "  r read again · Esc back to the zmag manager",
];

pub fn keys_line(d: &ZData) -> String {
    let now: &[&str] = match (d.bin.is_empty(), d.waiting.is_empty()) {
        (true, true) => &[],
        (true, false) => &["x clear what waits"],
        (false, _) => &["Space mark", "a all/none", "u back online", "x clear from the server"],
    };
    next_keys(now, "Esc back")
}

impl Bin {
    /// The list changed: marks on mags no longer here go, the selection stays in range.
    pub fn fit(&mut self, bin: &[MagSize]) {
        self.marked.retain(|m| bin.iter().any(|b| b.id == *m));
        self.sel = self.sel.min(bin.len().saturating_sub(1));
    }

    /// What a key acts on: the marked mags, else the selected one.
    pub fn chosen<'a>(&self, bin: &'a [MagSize]) -> Vec<&'a MagSize> {
        if self.marked.is_empty() {
            bin.get(self.sel).into_iter().collect()
        } else {
            bin.iter().filter(|m| self.marked.contains(&m.id)).collect()
        }
    }
}

impl App {
    /// `b` in the main view.
    pub(super) fn open_bin(&mut self) -> Option<Action> {
        self.zmag.sub = Sub::Bin(Bin::default());
        Some(Action::Zmag(ZAct::Load))
    }

    pub(super) fn bin_key(&mut self, k: KeyEvent) -> Option<Action> {
        let list = self.zmag.data.bin.clone();
        let Sub::Bin(b) = &mut self.zmag.sub else { return None };
        match k.code {
            KeyCode::Esc => self.zmag.sub = Sub::Main,
            KeyCode::Char('r') => return Some(Action::Zmag(ZAct::Load)),
            c if nav::moves(c) => b.sel = nav::step(c, b.sel, list.len()),
            KeyCode::Char(' ') => {
                let id = list.get(b.sel)?.id.clone();
                match b.marked.iter().position(|m| *m == id) {
                    Some(i) => {
                        b.marked.remove(i);
                    }
                    None => b.marked.push(id),
                }
            }
            KeyCode::Char('a') => {
                b.marked =
                    if b.marked.len() == list.len() { Vec::new() } else { list.iter().map(|m| m.id.clone()).collect() };
            }
            KeyCode::Char('u') => {
                let reqs: Vec<Request> = b
                    .chosen(&list)
                    .iter()
                    .filter_map(|m| Request::on_mag(RequestAction::MagUnevict, &m.id).ok())
                    .collect();
                b.marked.clear();
                return self.zmag_submit_all(reqs);
            }
            // What was cleared and still waits for the password goes first.
            KeyCode::Char('x') if !self.zmag.data.waiting.is_empty() => {
                let op = crate::zmag::helper::Op::Clear(self.zmag.data.mags_root.clone());
                return self.zmag.sudo_step(op);
            }
            KeyCode::Char('x') => {
                let mags: Vec<(String, String, u64)> =
                    b.chosen(&list).iter().map(|m| (m.id.clone(), m.folder.clone(), m.size)).collect();
                if mags.is_empty() {
                    self.status = Some(Note::warn("the recycle bin is empty".into()));
                } else {
                    self.zmag.ask = Some(Ask::Clear { mags, text: TextInput::new("", super::TYPED_MAX) });
                }
            }
            _ => {}
        }
        None
    }
}

pub fn draw(f: &mut Frame, area: Rect, b: &Bin, d: &ZData) {
    let w = area.width.saturating_sub(2) as usize;
    let total: u64 = d.bin.iter().map(|m| m.size).sum();
    let marked: u64 = d.bin.iter().filter(|m| b.marked.contains(&m.id)).map(|m| m.size).sum();
    let waiting = d.waiting_sizes();
    let mut head =
        format!(" {mags} warm & cold, {} on the server", human(total), mags = crate::util::count(d.bin.len(), "mag"));
    if !waiting.is_empty() {
        let left: u64 = waiting.iter().map(|w| w.1).sum();
        head.push_str(&format!(" + {} waiting to be deleted", human(left)));
    }
    if !b.marked.is_empty() {
        head.push_str(&format!(" · {} marked, {}", b.marked.len(), human(marked)));
    }
    let mut l = vec![
        Line::raw(""),
        Line::raw(cut(&head, w)),
        Line::raw(""),
        Line::styled(format!("       {}{:>11}  COPIES ON", crate::mag::shown::heads(LIST_W), "SIZE"), dim()),
    ];
    let room = (area.height as usize).saturating_sub(2 + l.len() + 3);
    let start = (b.sel + 1).saturating_sub(room);
    for (i, m) in d.bin.iter().enumerate().skip(start).take(room) {
        let mark = if b.marked.contains(&m.id) { "[x]" } else { "[ ]" };
        let row = format!(
            " {}{mark} {}{:>11}  {}",
            sel(i == b.sel),
            listed(d, &m.folder, LIST_W),
            human(m.size),
            d.copies(&m.id).join(", ")
        );
        l.push(Line::raw(cut(&row, w)));
    }
    if d.bin.is_empty() {
        l.push(Line::styled("   empty: no evicted mag is still on the server", dim()));
    }
    if !d.waiting.is_empty() {
        l.push(Line::raw(""));
        let mags = crate::util::count(d.waiting.len(), "cleared mag");
        l.push(needs_look(cut(&format!(" {mags} still to be deleted: x (sudo password)"), w.saturating_sub(2))));
        for (f, size) in waiting.iter().take(4) {
            l.push(Line::styled(format!("       {}{:>11}", listed(d, f, LIST_W), human(*size)), dim()));
        }
    }
    l.push(Line::raw(""));
    l.push(Line::styled(" x deletes only the server's working copy; the zmag copies stay.", dim()));
    f.render_widget(Paragraph::new(l).block(pane("Recycle bin · warm & cold", true)), area);
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::super::view::{listed, LIST_W};
    use super::super::*;
    use crate::mag::store::MagStatus;
    use crate::tui::server::tests::{ch, key, press, screen};

    fn one(a: &mut App, k: KeyEvent) -> Option<Action> {
        press(a, &[k]).into_iter().next()
    }

    /// The sample with two of its mags evicted and still on the server.
    fn with_bin() -> App {
        let mut a = zmag_app();
        let mut d = data();
        for m in d.all_mags.iter_mut().filter(|m| m.folder.starts_with("20250518") || m.folder.starts_with("20250517"))
        {
            m.status = MagStatus::Cold;
            d.bin.push(m.clone());
        }
        d.mags.retain(|m| !d.bin.iter().any(|b| b.id == m.id));
        a.zmag.set_data(d);
        a
    }

    #[test]
    fn the_helper_s_marked_steps_go_to_the_log_and_its_answer_to_the_screen() {
        let out =
            "· zmag-02: found on the attached drives (pool id 123, ONLINE)\n· zmag-02: checked\nzmag-02: imported\n\n";
        let (steps, said) = crate::zmag::helper::split_steps(out);
        assert_eq!(steps, ["zmag-02: found on the attached drives (pool id 123, ONLINE)", "zmag-02: checked"]);
        assert_eq!(said, ["zmag-02: imported"]);
    }

    #[test]
    fn the_main_view_evicts_ejects_and_imports() {
        let mut a = zmag_app();
        // 20250520_a3f9c2 has no copy: refused here.
        assert_eq!(one(&mut a, ch('e')), None);
        assert!(a.status.as_ref().unwrap().text.ends_with("has 0 zmag copies; evicting needs two"));
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]);
        let Some(Action::Submit(r)) = one(&mut a, ch('e')) else { panic!("an evict request") };
        assert_eq!(
            (r[0].action, r[0].zmag().unwrap().mag.as_str()),
            (RequestAction::MagEvict, a.zmag.mag().unwrap().id.as_str())
        );
        // x ejects the selected zmag after the password; zmag-02 is busy with a copy.
        press(&mut a, &[ch('x')]);
        assert!(matches!(&a.zmag.ask, Some(Ask::Password { op: Op::Export(z), .. }) if z == "zmag-01"));
        press(&mut a, &[key(KeyCode::Esc), key(KeyCode::Right), ch('x')]);
        assert!(a.zmag.ask.is_none() && a.status.as_ref().unwrap().text.contains("is in use by a copy or pull"));
        press(&mut a, &[key(KeyCode::Right), ch('x')]);
        assert!(a.zmag.ask.is_none() && a.status.as_ref().unwrap().text.contains("select a zmag plugged in here"));
        // A zmag known here but not plugged in: x forgets it, its name typed.
        let mut d = data();
        d.tabs.push(Tab {
            id: "zmag-04".into(),
            role: Some(crate::zmag::Role::Primary),
            place: Place::Away { station: crate::zmag::store::Station::Local },
            health: String::new(),
            size: 0,
            alloc: 0,
            last_seen: "2026-12-09T20:00:00Z".into(),
        });
        a.zmag.set_data(d);
        press(&mut a, &[key(KeyCode::Right), ch('x')]);
        assert!(screen(&a, 120, 36).contains("Type zmag-04 to forget it:"));
        press(&mut a, &[ch('z'), key(KeyCode::Enter)]);
        assert!(a.status.as_ref().unwrap().text.contains("type zmag-04 to forget it; nothing was changed"));
        press(&mut a, &[ch('x')]);
        for c in "zmag-04".chars() {
            press(&mut a, &[ch(c)]);
        }
        let Some(Action::Submit(r)) = one(&mut a, key(KeyCode::Enter)) else { panic!("a forget request") };
        assert_eq!((r[0].action, r[0].zmag().unwrap().zmag.as_str()), (RequestAction::ZmagForget, "zmag-04"));
        // A forgotten zmag's tab says so.
        let mut d = data();
        d.tabs[2].place = Place::Away { station: crate::zmag::store::Station::Forgotten };
        a.zmag.set_data(d);
        a.zmag.tab = 2;
        assert!(screen(&a, 150, 42).contains("zmag-03  backup · forgotten · its copies do not count"));
        // i imports, after the password.
        press(&mut a, &[ch('i')]);
        assert!(screen(&a, 120, 36).contains("Import the zmags on the attached drives needs your sudo password."));
        for (w, h) in [(150, 42), (120, 36)] {
            // The bin is empty, so the last line does not name it.
            let s = screen(&a, w, h);
            assert!(
                s.contains("e evict   u pulls   Tab the zmags   F1 all keys") && !s.contains("b bin   "),
                "{w}x{h}"
            );
        }
    }

    #[test]
    fn the_recycle_bin_lists_hot_and_cold_mags_and_clears_after_a_typed_yes() {
        let mut a = with_bin();
        // The contents pane says which of zmag-01's mags are warm & cold.
        let s = screen(&a, 150, 42);
        assert!(s.contains("warm & cold") && s.contains("b bin   "));
        assert_eq!(one(&mut a, ch('b')), Some(Action::Zmag(ZAct::Load)));
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            for want in [
                "Zmag manager  ·  recycle bin",
                "Recycle bin · warm & cold",
                "2 mags warm & cold, 236.0 GB on the server",
                "Bamba     FX6     03    96.0 GB  zmag-01, zmag-02",
                "x deletes only the server's working copy; the zmag copies stay.",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
        }
        // u on the selected one: back online.
        let Some(Action::Submit(r)) = one(&mut a, ch('u')) else { panic!("an un-evict request") };
        assert_eq!((r.len(), r[0].action), (1, RequestAction::MagUnevict));
        // a marks both; x asks for a typed yes; "no" does nothing; "yes" clears both.
        press(&mut a, &[ch('a'), ch('x')]);
        let s = screen(&a, 150, 42);
        assert!(
            s.contains("Clear 2 mags from the server, 236.0 GB in all:") && s.contains("Type yes to clear:"),
            "{s}"
        );
        press(&mut a, &[ch('n'), ch('o')]);
        assert_eq!(one(&mut a, key(KeyCode::Enter)), None);
        assert!(a.status.as_ref().unwrap().text.contains("type yes to clear; nothing was deleted"));
        press(&mut a, &[ch('x'), ch('y'), ch('e'), ch('s')]);
        let Some(Action::Submit(r)) = one(&mut a, key(KeyCode::Enter)) else { panic!("clear requests") };
        assert_eq!(r.iter().map(|x| x.action).collect::<Vec<_>>(), [RequestAction::MagPurge, RequestAction::MagPurge]);
        assert!(a.zmag.clear_after, "the password comes once serve has moved them aside");
        // serve moved one aside: the next read asks for the password; the helper deletes it.
        let mut d = a.zmag.data.clone();
        d.waiting = vec![d.bin[0].folder.clone()];
        a.zmag.set_data(d);
        super::super::ask_to_delete(&mut a.zmag);
        assert!(matches!(&a.zmag.ask, Some(Ask::Password { op: Op::Clear(root), .. }) if root == "/srv/magvault/mags"));
        assert!(!a.zmag.clear_after);
        press(&mut a, &[key(KeyCode::Esc)]);
        // Cancelled: the bin says what waits; x asks again.
        let s = screen(&a, 120, 36);
        assert!(s.contains("! 1 cleared mag still to be deleted: x (sudo password)"), "{s}");
        // Its files are still on the server: the total says so, and its row has its size.
        let size = crate::util::human(a.zmag.data.bin[0].size);
        assert!(s.contains(&format!("+ {size} waiting to be deleted")), "{s}");
        assert!(s.contains(&format!("{}{size:>11}", listed(&a.zmag.data, &a.zmag.data.bin[0].folder, LIST_W))), "{s}");
        press(&mut a, &[ch('x')]);
        assert!(matches!(&a.zmag.ask, Some(Ask::Password { op: Op::Clear(_), .. })));
        press(&mut a, &[key(KeyCode::Esc)]);
        // Nothing waits any more: x is the clearing of a mag again.
        a.zmag.data.waiting.clear();
        press(&mut a, &[ch('x'), key(KeyCode::Esc)]);
        assert!(a.status.as_ref().unwrap().text.contains("clear cancelled"));
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(a.zmag.sub, Sub::Main);
    }
}
