//! A damaged mag (PLAN.md D66; Forgejo issue 53, screen 2): its damaged files, which copies
//! are good, and Enter puts the good files back. `h` on the dashboard opens it. Magvault has
//! looked already: serve compares a mag's files and its copies as soon as a problem is found
//! (`zmag/mend`), so the screen opens with answers.

#[cfg(test)]
mod tests;
pub(super) mod view;

use super::{Action, App, Popup, Screen};
use crate::projects::{Request, RequestAction};
use crate::tui::nav;
use crate::tui::question::Question;
use crate::tui::widgets::Note;
use crate::zmag::mend::shown::{n_files, Damaged};
use crate::zmag::mend::store::{MagCopy, State, Step};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

/// Which mag and which copy the cursor is on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cursor {
    mag: String,
    /// The copy's name, once a person moved to it; the best one before.
    copy: Option<String>,
}

impl App {
    /// `h` on the dashboard.
    pub(super) fn open_damaged(&mut self) -> Option<Action> {
        // One to do something about first.
        let v = &self.data.damaged;
        let Some(m) = v.open().next().or(v.mags.first()) else {
            self.status = Some(Note::good("no mag is damaged".into()));
            return None;
        };
        self.damaged = Cursor { mag: m.id.clone(), copy: None };
        self.screen = Screen::Damaged;
        None
    }

    /// The mag on show; the first one when it is gone.
    pub(super) fn damaged_mag(&self) -> Option<&Damaged> {
        let mags = &self.data.damaged.mags;
        mags.iter().find(|m| m.id == self.damaged.mag).or(mags.first())
    }

    /// The copy the cursor is on: the best one until it is moved.
    pub(super) fn damaged_copy(&self) -> Option<&MagCopy> {
        let m = self.damaged_mag()?;
        let chosen = self.damaged.copy.as_ref().and_then(|c| m.copies.iter().find(|x| x.source == *c));
        chosen.or_else(|| m.best(self.data.damaged.drives.as_deref())).or(m.copies.first())
    }

    pub(super) fn damaged_key(&mut self, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            KeyCode::Char('r') => Some(Action::Refresh),
            KeyCode::Tab => {
                let mags = &self.data.damaged.mags;
                let at = mags.iter().position(|m| m.id == self.damaged.mag).unwrap_or(0);
                if let Some(m) = mags.get(at + 1).or(mags.first()) {
                    self.damaged = Cursor { mag: m.id.clone(), copy: None };
                }
                None
            }
            c if nav::moves(c) => {
                let at = self.damaged_copy().map(|c| c.source.clone());
                let copies = &self.damaged_mag()?.copies;
                let i = copies.iter().position(|c| Some(&c.source) == at.as_ref()).unwrap_or(0);
                self.damaged.copy = copies.get(nav::step(c, i, copies.len())).map(|c| c.source.clone());
                None
            }
            KeyCode::Enter => self.mend(),
            KeyCode::Char('v') => {
                let id = self.may_act()?.id.clone();
                Some(Action::Submit(vec![Request::on_mag(RequestAction::MagLook, &id).ok()?]))
            }
            _ => None,
        }
    }

    /// The mag, when this account may change it and nothing is under way; else why not.
    fn may_act(&mut self) -> Option<&Damaged> {
        if self.busy() {
            return None;
        }
        let step = self.damaged_mag()?.damage.step;
        let why = match step {
            _ if self.producer => "the admin (magvault) puts files back",
            Step::Look => "Magvault is comparing its files; wait for it",
            Step::Put => "the good files are being put back; wait for it",
            Step::Mended => "it is mended; there is nothing to do",
            Step::Looked => return self.damaged_mag(),
        };
        self.status = Some(Note::warn(why.into()));
        None
    }

    /// Enter: the question, then the good files are put back.
    fn mend(&mut self) -> Option<Action> {
        let m = self.may_act()?;
        let (id, name, can, dock) = (m.id.clone(), m.name.clone(), m.can_mend(), m.to_dock());
        let record = m.only_records();
        let c = self.damaged_copy().cloned();
        let why = match c {
            Some(c) if matches!(c.state, State::Good | State::Partly) => {
                let n = usize::try_from(c.good).unwrap_or_default();
                let (ask, then, yes) = if record {
                    let ask = format!("Put the server's record of {} right?", n_files(n));
                    let then = format!("The card's own list and {} say the same. No file is touched.", c.name());
                    (ask, then, "put it right")
                } else {
                    let ask = format!("Put {} back from {}?", n_files(n), copy_in_text(&c));
                    let then = "The damaged files are kept aside until the whole mag has been checked.".into();
                    (ask, then, "put them back")
                };
                self.popup = Some(Popup::Confirm(Question {
                    text: vec![ask, name, then],
                    yes,
                    reqs: vec![Request::mag_mend(&id, &c.source).ok()?],
                }));
                return None;
            }
            Some(c) if c.state == State::Away => {
                format!("{} is not docked; dock it, and Magvault compares its copy", c.name())
            }
            Some(_) if can => "that copy is not good; pick a good one".into(),
            _ if record && dock.is_empty() => "no zmag holds a copy that agrees; the record stays".to_string(),
            _ if dock.is_empty() => "there is no good copy to put back".to_string(),
            _ => format!("no good copy is here; dock {dock}"),
        };
        self.status = Some(Note::warn(why));
        None
    }
}

/// `the snapshot of 25 Dec 2026`; a zmag's name.
fn copy_in_text(c: &MagCopy) -> String {
    let name = c.name();
    name.strip_prefix("Snapshot").map_or(name.clone(), |rest| format!("the snapshot{rest}"))
}

#[cfg(test)]
mod who_may {
    use super::super::tests::{app, ch, key, press};
    use super::*;
    use crate::zmag::mend::fixtures;
    use crate::zmag::mend::shown::View;

    #[test]
    fn a_producer_sees_it_and_the_admin_mends_it() {
        let mut a = app();
        a.data.damaged = View { mags: vec![fixtures::damaged()], drives: None };
        press(&mut a, &[ch('h'), key(KeyCode::Enter)]);
        assert_eq!(a.screen, Screen::Damaged);
        assert!(a.popup.is_none() && a.status.as_ref().unwrap().text.contains("the admin"));
    }
}
