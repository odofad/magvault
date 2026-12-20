//! Keys of the Logging screen: the panes and lists, the form's fields, a text field being
//! typed, the type-ahead popup, and the keep-or-discard question.

use super::{form_step, Field, FieldKind, Pane};
use crate::projects::RequestAction;
use crate::tui::input::cycle_in;
use crate::tui::server::{Action, App, Popup, Request, Screen};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Send these (autosave, card) and go on; nothing to do when there are none.
fn send(reqs: Vec<Request>) -> Option<Action> {
    (!reqs.is_empty()).then_some(Action::LogSend(reqs, None))
}

fn ctrl_z(k: &KeyEvent) -> bool {
    k.code == KeyCode::Char('z') && k.modifiers.contains(KeyModifiers::CONTROL)
}

impl App {
    /// A key on the Logging screen (no popup open).
    pub fn logging_key(&mut self, k: KeyEvent) -> Option<Action> {
        if self.log.ask_discard {
            return self.log_discard_key(k);
        }
        if self.log.chooser.is_some() {
            return self.log_chooser_key(k);
        }
        if self.log.edit.is_some() {
            return self.log_edit_key(k);
        }
        if self.log.leaving {
            // Waiting for serve's answers before the dashboard.
            return None;
        }
        if ctrl_z(&k) {
            self.log.undo_field();
            return send(self.log.save_now().into_iter().collect());
        }
        match k.code {
            KeyCode::Esc => self.log_leave(),
            KeyCode::Tab | KeyCode::Right => self.log_pane(1),
            KeyCode::BackTab | KeyCode::Left => self.log_pane(-1),
            KeyCode::Up => self.log_move(-1),
            KeyCode::Down => self.log_move(1),
            KeyCode::Enter => self.log_enter(),
            _ => self.log_letter(k.code),
        }
    }

    /// The single-letter actions (docs/mockups/logging.md "Keys").
    fn log_letter(&mut self, code: KeyCode) -> Option<Action> {
        let l = &mut self.log;
        match code {
            KeyCode::Char(c @ '0'..='5') if l.clip().is_some() => {
                l.draft.rating = c.to_digit(10).filter(|&n| n > 0).map(|n| n as u8);
                send(l.save_now().into_iter().collect())
            }
            KeyCode::Char('m') if l.clip().is_some() => {
                l.draft.slow_motion = !l.draft.slow_motion;
                send(l.save_now().into_iter().collect())
            }
            KeyCode::Char('t') if l.clip().is_some() => {
                l.pane = Pane::Form;
                l.field = Field::Tags;
                l.open_chooser();
                None
            }
            KeyCode::Char(']') => self.log_unlogged(1),
            KeyCode::Char('[') => self.log_unlogged(-1),
            KeyCode::Char('c') => self.log_complete(),
            KeyCode::Char('v') => self.log_revert(),
            KeyCode::Char('r') => Some(Action::LogLoad),
            _ => None,
        }
    }

    fn log_pane(&mut self, d: i32) -> Option<Action> {
        self.log.pane = cycle_in(&[Pane::Mags, Pane::Clips, Pane::Form], self.log.pane, d);
        None
    }

    fn log_move(&mut self, d: i32) -> Option<Action> {
        let l = &mut self.log;
        let step = |at: usize, len: usize| (at as i32 + d).clamp(0, len.saturating_sub(1) as i32) as usize;
        match l.pane {
            Pane::Mags => {
                let (reqs, load) = l.select_mag(step(l.msel, l.data.mags.len()));
                (!reqs.is_empty() || load.is_some()).then_some(Action::LogSend(reqs, load))
            }
            Pane::Clips => {
                let i = step(l.csel, l.clips.len());
                send(l.select_clip(i))
            }
            Pane::Form => {
                l.field = form_step(l.field, d);
                None
            }
        }
    }

    fn log_enter(&mut self) -> Option<Action> {
        let l = &mut self.log;
        match l.pane {
            Pane::Mags => l.pane = Pane::Clips,
            Pane::Clips => l.pane = Pane::Form,
            Pane::Form if l.clip().is_some() => match l.field().kind() {
                FieldKind::Text => l.open_edit(),
                FieldKind::Names(_) | FieldKind::Choice => l.open_chooser(),
                FieldKind::Toggle => {
                    l.draft.slow_motion = !l.draft.slow_motion;
                    return send(l.save_now().into_iter().collect());
                }
                FieldKind::Rating => l.note = Some("1-5 sets the rating · 0 clears it".into()),
            },
            Pane::Form => {}
        }
        None
    }

    fn log_unlogged(&mut self, step: isize) -> Option<Action> {
        let Some(i) = self.log.unlogged(step) else {
            self.log.note = Some("every other clip of this mag is logged".into());
            return None;
        };
        self.log.pane = Pane::Clips;
        send(self.log.select_clip(i))
    }

    /// `c`: mark the mag "logging complete" (or open it again). The clip is saved first.
    /// `c`: mark the mag's logging complete; on a complete mag, open it again after a
    /// question (a second press no longer undoes the sign-off by itself; serval retest
    /// 5a74744, finding 4).
    fn log_complete(&mut self) -> Option<Action> {
        let row = self.log.mag()?;
        let (complete, folder) = (row.mag.complete, row.name.clone());
        let (total, logged) = (self.log.clips.len(), self.log.clips.iter().filter(|c| c.saved.is_logged()).count());
        let mut reqs = self.log.leave_clip();
        if !complete && logged == total {
            reqs.extend(self.log.mag_request(RequestAction::LogComplete));
            return Some(Action::Submit(reqs));
        }
        if !complete {
            // Not every clip logged: say so before signing it off (serval close-out a6e31e8,
            // finding 12).
            reqs.extend(self.log.mag_request(RequestAction::LogComplete));
            self.popup = Some(Popup::Confirm {
                text: vec![
                    format!("Mark the logging of {folder} complete with {logged} of {total} clips logged?"),
                    "The unlogged clips stay as they are; c opens it again.".into(),
                ],
                reqs,
            });
            return None;
        }
        reqs.extend(self.log.mag_request(RequestAction::LogReopen));
        self.popup = Some(Popup::Confirm {
            text: vec![
                format!("Open the logging of {folder} again?"),
                "It is no longer marked complete until it is signed off again (c).".into(),
            ],
            reqs,
        });
        None
    }

    /// `v`: revert the mag's logging to the last backup of its card, after a question. The
    /// clip is saved and the card written first, so the backup is the card before that.
    fn log_revert(&mut self) -> Option<Action> {
        let folder = self.log.mag()?.name.clone();
        let mut reqs = self.log.leave_clip();
        reqs.extend(self.log.mag_request(RequestAction::LogRevert));
        self.popup = Some(Popup::Confirm {
            text: vec![
                format!("Revert the logging of {folder} to the last backup of its mag card?"),
                "Every clip of the mag gets the logging that card has; a second revert undoes it.".into(),
            ],
            reqs,
        });
        None
    }

    /// `Esc`: the clip is saved, the card written; back to the dashboard once serve has
    /// answered (at once when nothing is on its way).
    fn log_leave(&mut self) -> Option<Action> {
        let reqs = self.log.leave_clip();
        if reqs.is_empty() && !self.requests.unwaited_open() {
            self.screen = Screen::Dashboard;
            return Some(Action::Refresh);
        }
        self.log.leaving = true;
        send(reqs)
    }

    /// Typing into Description or Technical note.
    fn log_edit_key(&mut self, k: KeyEvent) -> Option<Action> {
        let l = &mut self.log;
        if ctrl_z(&k) {
            let was = l.entered.text(l.field()).unwrap_or_default().to_string();
            l.edit.as_mut()?.set(&was);
            return None;
        }
        match k.code {
            KeyCode::Esc if l.edit_changed() => l.ask_discard = true,
            KeyCode::Esc => l.edit = None,
            KeyCode::Enter | KeyCode::Tab | KeyCode::Up | KeyCode::Down => {
                l.commit_edit();
                match k.code {
                    KeyCode::Tab | KeyCode::Down => l.field = form_step(l.field, 1),
                    KeyCode::Up => l.field = form_step(l.field, -1),
                    _ => {}
                }
                return send(l.save_now().into_iter().collect());
            }
            // The card's field separator: never typed into a field.
            KeyCode::Char('|') => {}
            _ => {
                l.edit.as_mut()?.key(&k);
            }
        }
        None
    }

    /// `Esc` in a changed text field: keep (s, Enter), discard (d), or go on typing (Esc).
    fn log_discard_key(&mut self, k: KeyEvent) -> Option<Action> {
        let l = &mut self.log;
        match k.code {
            KeyCode::Char('s') | KeyCode::Enter => {
                l.commit_edit();
                return send(l.save_now().into_iter().collect());
            }
            KeyCode::Char('d') => {
                l.edit = None;
                l.ask_discard = false;
            }
            KeyCode::Esc => l.ask_discard = false,
            _ => {}
        }
        None
    }

    /// The type-ahead popup (or the shot type list).
    fn log_chooser_key(&mut self, k: KeyEvent) -> Option<Action> {
        let l = &mut self.log;
        let n = l.choices().len();
        let c = l.chooser.as_mut()?;
        match k.code {
            KeyCode::Esc | KeyCode::Tab => l.chooser = None,
            KeyCode::Up => c.sel = c.sel.saturating_sub(1),
            KeyCode::Down => c.sel = (c.sel + 1).min(n.saturating_sub(1)),
            KeyCode::Enter => return send(l.pick().into_iter().collect()),
            // Backspace with nothing typed takes the last name off.
            KeyCode::Backspace if c.query.text().is_empty() && c.names().is_some() => {
                let f = c.field;
                l.draft.names_mut(f)?.pop()?;
                l.field = f;
                return send(l.save_now().into_iter().collect());
            }
            _ if c.names().is_none() => {}
            KeyCode::Char('|') => {}
            _ => {
                if c.query.key(&k) {
                    c.sel = 0;
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::super::*;
    use crate::cliplog::ShotType;
    use crate::tui::server::Popup;
    use crate::tui::widgets::Note;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn typing_a_description_saves_the_clip_when_the_field_is_left() {
        let mut a = logging();
        // Clips, then the form; Enter on Description opens the field.
        assert!(press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Tab), key(KeyCode::Enter)]).is_empty());
        assert!(a.log.edit.is_some());
        press(&mut a, &typed("Sun | set"));
        assert!(screen(&a, 120, 36).contains("Sun  set▏"), "'|' is never typed");
        let reqs = sent(&press(&mut a, &[key(KeyCode::Enter)]));
        assert_eq!(reqs.len(), 1);
        assert_eq!(
            (reqs[0].action, reqs[0].logging().unwrap().log.description.as_str()),
            (RequestAction::LogClip, "Sun  set")
        );
        assert_eq!(reqs[0].logging().unwrap().log.rating, Some(4), "the whole clip is sent");
        assert!(a.log.card_due);
        // Leaving the clip: nothing more to save, the mag card is written.
        press(&mut a, &[key(KeyCode::BackTab)]);
        let reqs = sent(&press(&mut a, &[key(KeyCode::Down)]));
        assert_eq!(reqs.iter().map(|r| r.action).collect::<Vec<_>>(), [RequestAction::LogCard]);
        assert_eq!(reqs[0].logging().unwrap().mag, MAG);
        assert_eq!(a.log.csel, 1);
    }

    #[test]
    fn esc_in_a_changed_field_asks_and_ctrl_z_puts_it_back() {
        let mut a = logging();
        press(&mut a, &[key(KeyCode::Tab), key(KeyCode::Tab), key(KeyCode::Enter)]);
        press(&mut a, &typed("draft"));
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert!(a.log.ask_discard && screen(&a, 120, 36).contains("Keep the change to Description?"));
        press(&mut a, &[ch('d')]);
        assert!(a.log.edit.is_none() && a.log.draft.description.is_empty(), "discarded");
        // Ctrl+Z while typing: the text as it was.
        press(&mut a, &[key(KeyCode::Enter)]);
        press(&mut a, &typed("x"));
        press(&mut a, &[ctrl('z')]);
        assert_eq!(a.log.edit.as_ref().unwrap().text(), "");
        // Unchanged: Esc just leaves the field.
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.log.edit.is_none() && !a.log.ask_discard);
    }

    #[test]
    fn tags_are_picked_from_the_list_created_once_and_taken_off() {
        let mut a = logging();
        press(&mut a, &[ch('t')]);
        assert_eq!(a.log.field(), Field::Tags);
        press(&mut a, &typed("sun"));
        assert_eq!(
            a.log.choices(),
            [
                Choice::Name("sunrise".into(), Added::No),
                Choice::Name("sunset".into(), Added::No),
                Choice::Create("sun".into())
            ]
        );
        assert!(screen(&a, 120, 36).contains("[create \"sun\"]"));
        let reqs = sent(&press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter)]));
        assert_eq!(reqs[0].logging().unwrap().log.tags, ["sunset"]);
        assert!(a.log.chooser.as_ref().unwrap().query.text().is_empty(), "ready for the next");
        // A new one: once, then it is in the list.
        press(&mut a, &typed("dusk"));
        assert_eq!(a.log.choices(), [Choice::Create("dusk".into())]);
        let reqs = sent(&press(&mut a, &[key(KeyCode::Enter)]));
        assert_eq!(reqs[0].logging().unwrap().log.tags, ["sunset", "dusk"]);
        assert!(a.log.data.tags.contains(&"dusk".to_string()));
        // Enter on one the clip has takes it off; Backspace with nothing typed, the last.
        press(&mut a, &typed("sunset"));
        assert_eq!(a.log.choices(), [Choice::Name("sunset".into(), Added::Yes)]);
        assert_eq!(sent(&press(&mut a, &[key(KeyCode::Enter)]))[0].logging().unwrap().log.tags, ["dusk"]);
        assert!(sent(&press(&mut a, &[key(KeyCode::Backspace)]))[0].logging().unwrap().log.tags.is_empty());
        // A name serve would refuse is not taken.
        press(&mut a, &typed("a;b"));
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(a.log.note.as_deref().unwrap_or("").contains("';'"));
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.log.chooser.is_none());
    }

    #[test]
    fn people_come_from_one_list_and_the_shot_type_from_its_own() {
        let mut a = logging();
        a.log.pane = Pane::Form;
        a.log.field = Field::Director;
        press(&mut a, &[key(KeyCode::Enter)]);
        press(&mut a, &typed("tha"));
        assert_eq!(a.log.choices(), [Choice::Name("Thabo".into(), Added::No), Choice::Create("tha".into())]);
        assert_eq!(sent(&press(&mut a, &[key(KeyCode::Enter)]))[0].logging().unwrap().log.directors, ["Thabo"]);
        press(&mut a, &[key(KeyCode::Esc)]);
        a.log.field = Field::Shot;
        press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(a.log.choices().len(), 5, "(none) and the four types");
        press(&mut a, &typed("x"));
        let reqs =
            sent(&press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Enter)]));
        assert_eq!(reqs[0].logging().unwrap().log.shot_type, Some(ShotType::Close));
        assert!(a.log.chooser.is_none(), "a shot type is one pick");
    }

    #[test]
    fn rating_slow_motion_and_undo_save_at_once() {
        let mut a = logging();
        assert_eq!(sent(&press(&mut a, &[ch('2')]))[0].logging().unwrap().log.rating, Some(2));
        assert_eq!(sent(&press(&mut a, &[ch('0')]))[0].logging().unwrap().log.rating, None);
        assert!(sent(&press(&mut a, &[ch('m')]))[0].logging().unwrap().log.slow_motion);
        // Ctrl+Z on the selected field (Description: unchanged) sends nothing; on Rating, 4 again.
        assert!(press(&mut a, &[ctrl('z')]).is_empty());
        a.log.field = Field::Rating;
        assert_eq!(sent(&press(&mut a, &[ctrl('z')]))[0].logging().unwrap().log.rating, Some(4));
        // The same value again sends nothing.
        assert!(press(&mut a, &[ch('4')]).is_empty());
    }

    #[test]
    fn complete_and_revert_save_the_clip_and_write_the_card_first() {
        let mut a = logging();
        press(&mut a, &[ch('3')]);
        // Not every clip logged: c asks first, with the count.
        assert!(press(&mut a, &[ch('c')]).is_empty());
        let Some(Popup::Confirm { text, reqs }) = &a.popup else { panic!("no question") };
        assert!(text[0].contains("complete with ") && text[0].contains(" clips logged?"), "{text:?}");
        assert_eq!(
            reqs.iter().map(|r| r.action).collect::<Vec<_>>(),
            [RequestAction::LogCard, RequestAction::LogComplete]
        );
        // Every clip logged: one key, no question.
        let mut a = logging();
        for c in &mut a.log.clips {
            c.saved.description = "logged".into();
        }
        let acts = press(&mut a, &[ch('c')]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(reqs.last().unwrap().action, RequestAction::LogComplete);
        let mut a = logging();
        press(&mut a, &[ch('3')]);
        assert!(press(&mut a, &[ch('v')]).is_empty());
        let Some(Popup::Confirm { text, reqs }) = &a.popup else { panic!("no question") };
        assert!(text[0].contains("Revert the logging of 2026_12_01_ACME_FX6_Mag01"), "by its name (D1): {text:?}");
        assert_eq!(
            reqs.iter().map(|r| r.action).collect::<Vec<_>>(),
            [RequestAction::LogCard, RequestAction::LogRevert]
        );
        // A complete mag offers to open it again, after a question.
        a.popup = None;
        a.log.data.mags[0].mag.complete = true;
        assert!(screen(&a, 120, 36).contains("open logging again"));
        assert!(press(&mut a, &[ch('c')]).is_empty());
        let Some(Popup::Confirm { text, reqs }) = &a.popup else { panic!("no question") };
        assert!(text[0].contains("Open the logging of 2026_12_01_ACME_FX6_Mag01"), "{text:?}");
        assert_eq!(reqs.last().unwrap().action, RequestAction::LogReopen);
        // Leaving the screen takes its status line with it.
        a.popup = None;
        a.status = Some(Note::good("marked open again".into()));
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!((a.screen, a.status.clone()), (crate::tui::server::Screen::Dashboard, None));
    }
}
