//! The cold pulls that wait (`u` in the main view; PLAN.md D36): which mag, who asked (an
//! export or a program), and which zmag to dock. serve copies a mag back by itself once its
//! zmag is there; `x` cancels a request (asks).

use super::{Action, App, Sub, ZAct, ZData};
use crate::library::store::OpenPull;
use crate::projects::Request;
use crate::tui::widgets::{cut, dim, pane, sel, warn, Note};
use crate::zmag::asks::WAIT_DAYS;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pulls {
    /// The selected request's id: the list changes while it is on show.
    pub at: Option<String>,
    /// `x` was pressed on this one: `y` cancels it.
    pub sure: Option<String>,
}

pub const HELP: &[&str] = &[
    "",
    "  Mags asked back from a zmag, the oldest first. An export asks for the cold mags on it;",
    "  a program asks when the admin lets it (Settings, a, then c; the Key module for a",
    "  program on another machine).",
    "",
    "  Dock the zmag named here: serve copies the mag back, checks every file, and the mag is",
    "  online again. A program's request ends after 7 days; an export's waits.",
    "",
    "  x cancels the selected request (asks). An export's mag is then marked failed: add it to",
    "  the export again to retry. One being copied back now goes on to its end.",
    "",
    "  Esc back to the zmag manager",
];

pub fn keys_line() -> &'static str {
    " ↑↓ move · x cancel the request (asks) · r read again · F1 · Esc back"
}

impl Pulls {
    fn index(&self, pulls: &[OpenPull]) -> usize {
        pulls.iter().position(|p| Some(&p.id) == self.at.as_ref()).unwrap_or(0)
    }
}

impl App {
    /// `u` in the main view.
    pub(super) fn open_pulls(&mut self) -> Option<Action> {
        self.zmag.sub = Sub::Pulls(Pulls::default());
        Some(Action::Zmag(ZAct::Load))
    }

    pub(super) fn pulls_key(&mut self, k: KeyEvent) -> Option<Action> {
        let list = &self.zmag.data.pulls;
        let Sub::Pulls(p) = &mut self.zmag.sub else { return None };
        // One that ended meanwhile is not asked about any more.
        if let Some(id) = p.sure.take().filter(|id| list.iter().any(|x| x.id == *id)) {
            if k.code == KeyCode::Char('y') {
                return self.zmag_submit(Request::pull_cancel(&id).ok()?);
            }
            self.status = Some(Note::warn("the request stays; nothing was sent".into()));
            return None;
        }
        let i = p.index(list);
        match k.code {
            KeyCode::Esc => self.zmag.sub = Sub::Main,
            KeyCode::Char('r') => return Some(Action::Zmag(ZAct::Load)),
            KeyCode::Up => p.at = list.get(i.saturating_sub(1)).map(|x| x.id.clone()),
            KeyCode::Down => p.at = list.get((i + 1).min(list.len().saturating_sub(1))).map(|x| x.id.clone()),
            KeyCode::Char('x') => match list.get(i) {
                Some(x) => p.sure = Some(x.id.clone()),
                None => self.status = Some(Note::warn("no request waits".into())),
            },
            _ => {}
        }
        None
    }
}

pub fn draw(f: &mut Frame, area: Rect, p: &Pulls, d: &ZData) {
    let w = area.width.saturating_sub(2) as usize;
    let mag = |x: &OpenPull| super::view::short(&d.names, &x.folder);
    let row = |a: &str, b: &str, c: &str, e: &str| format!("{a:<28}{b:<36}{c:<30}{e}");
    let mut l = vec![
        Line::raw(""),
        Line::raw(format!(" {} mag(s) asked back from a zmag", d.pulls.len())),
        Line::raw(""),
        Line::styled(cut(&format!("   {}", row("mag", "asked", "what it waits for", "since")), w), dim()),
    ];
    let at = p.index(&d.pulls);
    // Above the rows: the head; below them: the selected one's lines.
    let room = (area.height as usize).saturating_sub(2 + l.len() + 5).max(1);
    for (i, x) in d.pulls.iter().enumerate().skip((at + 1).saturating_sub(room)).take(room) {
        let day = x.asked_at.get(..10).unwrap_or_default();
        l.push(Line::raw(cut(&format!(" {}{}", sel(i == at), row(&mag(x), &x.asked(), &x.waits_for(), day)), w)));
    }
    if d.pulls.is_empty() {
        l.push(Line::styled("   none: no mag is asked for", dim()));
    }
    l.push(Line::raw(""));
    if let Some(x) = d.pulls.get(at) {
        if x.by_program() {
            let why = if x.reason.is_empty() { "no reason given" } else { &x.reason };
            let text = format!(" {}: {} · ends {WAIT_DAYS} days after it was asked", mag(x), crate::util::esc(why));
            l.push(Line::styled(cut(&text, w), dim()));
        }
        if p.sure.as_ref() == Some(&x.id) {
            l.push(Line::styled(cut(&format!(" Cancel the pull of {} {}?", mag(x), x.asked()), w), warn()));
            l.push(Line::styled(" y cancel it · n / Esc it stays", dim()));
        }
    }
    f.render_widget(Paragraph::new(l).block(pane("Cold pulls", true)), area);
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::*;
    use crate::library::store::PullStatus;
    use crate::projects::RequestAction;
    use crate::tui::server::tests::{ch, key, press, screen};

    /// The sample with a program's request beside the export's.
    fn with_pulls() -> App {
        let mut a = zmag_app();
        let mut d = data();
        let asked = OpenPull {
            id: "cce28b9f-0000-4000-8000-0000000000e2".into(),
            export_id: String::new(),
            export_name: String::new(),
            by: "program speciesnet".into(),
            reason: "species run".into(),
            zmag_id: "zmag-02".into(),
            status: PullStatus::Pulling,
            ..pull(&d.mags[5], "zmag-02")
        };
        d.pulls.push(asked);
        a.zmag.set_data(d);
        a
    }

    #[test]
    fn who_asked_and_which_zmag_to_dock_are_listed_and_one_is_cancelled_after_a_question() {
        let mut a = with_pulls();
        press(&mut a, &[ch('u')]);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            for want in [
                "Zmag manager  ·  cold pulls",
                "2 mag(s) asked back",
                "for the export Bamba_Cutaways",
                "dock zmag-03",
                "asked by program speciesnet",
                "coming back from zmag-02",
                "2026-12-20",
            ] {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
        }
        press(&mut a, &[key(KeyCode::Down)]);
        assert!(screen(&a, 120, 36).contains("species run · ends 7 days after it was asked"));
        press(&mut a, &[ch('x')]);
        assert!(screen(&a, 120, 36).contains("asked by program speciesnet?"));
        assert!(press(&mut a, &[ch('n')]).is_empty());
        assert!(screen(&a, 120, 36).contains("the request stays; nothing was sent"));
        let acts = press(&mut a, &[ch('x'), ch('y')]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(r[0].action, RequestAction::PullCancel);
        assert_eq!(r[0].zmag().unwrap().pull, "cce28b9f-0000-4000-8000-0000000000e2");
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(a.zmag.sub, Sub::Main);
    }

    #[test]
    fn the_selection_stays_on_its_request_and_an_empty_list_says_so() {
        let mut a = with_pulls();
        press(&mut a, &[ch('u'), key(KeyCode::Down)]);
        let mut d = a.zmag.data.clone();
        d.pulls.remove(0);
        a.zmag.set_data(d.clone());
        press(&mut a, &[ch('x')]);
        assert!(screen(&a, 120, 36).contains("Cancel the pull of Bamba_FX6_Mag06"));
        d.pulls.clear();
        a.zmag.set_data(d);
        press(&mut a, &[ch('n'), ch('x')]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("no request waits") && s.contains("none: no mag is asked for"), "{s}");
    }
}
