//! The cold pulls that wait (`u` in the main view; PLAN.md D36): which mag, who asked (an
//! export or a program), and which zmag to dock. serve copies a mag back by itself once its
//! zmag is there; `x` cancels a request (asks).

use super::view::LIST_W;
use super::{Action, App, Sub, ZAct, ZData};
use crate::library::store::{Asker, OpenPull};
use crate::projects::Request;
use crate::tui::nav;
use crate::tui::question::{answer, keys, Answer};
use crate::tui::widgets::{bold, cut, dim, next_keys, pane, sel, Note};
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
    /// `x` was pressed on this one: Enter cancels it.
    pub sure: Option<String>,
}

pub const HELP: &[&str] = &[
    "",
    "  Mags asked back from a zmag, the oldest first. An export asks for the cold",
    "  mags on it, and a person in the Library (u). A program asks when the admin lets it: Settings, a, then c; the",
    "  Key module for a program on another machine.",
    "",
    "  Dock one of the zmags named: serve copies the mag back, checks every file,",
    "  and the mag is online again. A program's request ends after 7 days; an",
    "  export's waits.",
    "",
    "  x cancels the selected request (asks). An export's mag is then marked failed:",
    "  add it to the export again to retry. One being copied back now goes on.",
    "",
    "  r read again · Esc back to the zmag manager",
];

pub fn keys_line(d: &ZData) -> String {
    let now: &[&str] =
        if d.pulls.is_empty() { &["r read again"] } else { &["↑↓ move", "x cancel the request (asks)"] };
    next_keys(now, "Esc back")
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
            match answer(k) {
                Answer::Yes => return self.zmag_submit(Request::pull_cancel(&id).ok()?),
                Answer::No => {}
                Answer::NotYet => {
                    p.sure = Some(id);
                    return None;
                }
            }
            self.status = Some(Note::warn(STAYS.into()));
            return None;
        }
        let i = p.index(list);
        match k.code {
            KeyCode::Esc => self.zmag.sub = Sub::Main,
            KeyCode::Char('r') => return Some(Action::Zmag(ZAct::Load)),
            c if nav::moves(c) => p.at = list.get(nav::step(c, i, list.len())).map(|x| x.id.clone()),
            KeyCode::Char('x') => match list.get(i) {
                Some(x) => p.sure = Some(x.id.clone()),
                None => self.status = Some(Note::warn("no request waits".into())),
            },
            _ => {}
        }
        None
    }
}

/// The answer to `n` at the question of `x`.
const STAYS: &str = "the request stays; nothing was sent";

/// The list was read again: a line about a request goes when none is left to be about.
pub(super) fn settle(app: &mut App) {
    if app.zmag.data.pulls.is_empty() && app.status.as_ref() == Some(&Note::warn(STAYS.into())) {
        app.status = None;
    }
}

/// ` 2 mags asked back from a zmag, by 3 requests`.
fn count(pulls: &[OpenPull]) -> String {
    let mags: std::collections::BTreeSet<&str> = pulls.iter().map(|p| p.mag_id.as_str()).collect();
    let by = if mags.len() < pulls.len() { format!(", by {} requests", pulls.len()) } else { String::new() };
    format!(" {mags} asked back from a zmag{by}", mags = crate::util::count(mags.len(), "mag"))
}

/// `at` (as stored, UTC) and `days` later, in local time to the minute.
fn minute(at: &str, days: i64) -> String {
    let Some(secs) = crate::time::parse_iso(at) else { return at.to_string() };
    crate::time::when(secs + days * 86_400)
}

pub fn draw(f: &mut Frame, area: Rect, p: &Pulls, d: &ZData) {
    let w = area.width.saturating_sub(2) as usize;
    let mag = |x: &OpenPull| super::view::short(&d.names, &x.folder);
    // Each column is cut, with a gap after it; a wider screen shows more of who asked.
    let asked = (w.saturating_sub(3 + LIST_W + 2 + 24 + 17)).clamp(30, 70);
    let row = |a: &str, b: &str, c: &str, e: &str| format!("{a}  {:<asked$}{:<24}{e}", cut(b, asked - 2), cut(c, 22));
    let mut l = vec![
        Line::raw(""),
        Line::raw(count(&d.pulls)),
        Line::raw(""),
        Line::styled(
            cut(&format!("   {}", row(&crate::mag::shown::heads(LIST_W), "ASKED", "WHAT IT WAITS FOR", "SINCE")), w),
            dim(),
        ),
    ];
    let at = p.index(&d.pulls);
    // Above the rows: the head; below them: the selected one's lines.
    let room = (area.height as usize).saturating_sub(2 + l.len() + 5).max(1);
    for (i, x) in d.pulls.iter().enumerate().skip((at + 1).saturating_sub(room)).take(room) {
        let since = minute(&x.asked_at, 0);
        l.push(Line::raw(cut(
            &format!(
                " {}{}",
                sel(i == at),
                row(&super::view::listed(d, &x.folder, LIST_W), &x.asked(), &x.waits_for(), &since)
            ),
            w,
        )));
    }
    if d.pulls.is_empty() {
        l.push(Line::styled("   none: no mag is asked for", dim()));
    }
    l.push(Line::raw(""));
    if let Some(x) = d.pulls.get(at) {
        if x.asker() == Asker::Program {
            let why = if x.reason.is_empty() { "no reason given" } else { &x.reason };
            let ends = minute(&x.asked_at, WAIT_DAYS);
            let text = format!(" {}: ends {ends} · {}", mag(x), crate::util::esc(why));
            l.push(Line::styled(cut(&text, w), dim()));
        }
        if p.sure.as_ref() == Some(&x.id) {
            l.push(Line::styled(cut(&format!(" Cancel the pull of {} {}?", mag(x), x.asked()), w), bold()));
            l.push(keys("cancel it", "it stays"));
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
                "2 mags asked back",
                "for the export Bamba_Cutaways",
                "dock zmag-03",
                "asked by program speciesnet",
                "back from zmag-02",
                "20 Dec 2026",
            ] {
                assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
            }
        }
        press(&mut a, &[key(KeyCode::Down)]);
        assert!(screen(&a, 120, 36).contains("ends 27 Dec 2026 ") && screen(&a, 120, 36).contains(" · species run"));
        press(&mut a, &[ch('x')]);
        assert!(screen(&a, 120, 36).contains("asked by program speciesnet?"));
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert!(screen(&a, 120, 36).contains("the request stays; nothing was sent"));
        let acts = press(&mut a, &[ch('x'), key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(r[0].action, RequestAction::PullCancel);
        assert_eq!(r[0].zmag().unwrap().pull, "cce28b9f-0000-4000-8000-0000000000e2");
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(a.zmag.sub, Sub::Main);
    }

    #[test]
    fn a_long_export_name_keeps_a_gap_before_the_next_column() {
        let mut a = with_pulls();
        let mut d = a.zmag.data.clone();
        d.pulls[0].export_name = "S05-Exp-with-a-long-name-for-the-dashboard".into();
        a.zmag.set_data(d);
        press(&mut a, &[ch('u')]);
        for (w, h) in [(120, 36), (150, 42)] {
            let s = screen(&a, w, h);
            assert!(s.contains("  dock zmag-03 ") && s.contains("for the export S05-Exp-with-a-l"), "{w}x{h}\n{s}");
            assert!(s.contains("20 Dec 2026 "), "the time is whole\n{s}");
        }
    }

    #[test]
    fn the_selection_stays_on_its_request_and_an_empty_list_says_so() {
        let mut a = with_pulls();
        press(&mut a, &[ch('u'), key(KeyCode::Down)]);
        let mut d = a.zmag.data.clone();
        d.pulls[1].mag_id = d.pulls[0].mag_id.clone();
        assert_eq!(count(&d.pulls), " 1 mag asked back from a zmag, by 2 requests");
        d.pulls.remove(0);
        a.zmag.set_data(d.clone());
        press(&mut a, &[ch('x')]);
        assert!(screen(&a, 120, 36).contains("Cancel the pull of Bamba · FX6 · Mag 06"));
        press(&mut a, &[key(KeyCode::Esc)]);
        settle(&mut a);
        assert!(screen(&a, 120, 36).contains(STAYS));
        d.pulls.clear();
        a.zmag.set_data(d);
        settle(&mut a);
        assert!(!screen(&a, 120, 36).contains(STAYS), "read again: the line about it goes with the request");
        press(&mut a, &[ch('x')]);
        let s = screen(&a, 120, 36);
        assert!(
            s.contains("no request waits") && !s.contains("x cancel") && s.contains("none: no mag is asked for"),
            "{s}"
        );
    }
}
