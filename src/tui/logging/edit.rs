//! Setting a clip's values on the Logging screen: on every target at once, with undo; what
//! an earlier clip suggests; and the texts that are typed.

use super::{Ask, ClipRow, Edit, Logbook, Typing};
use crate::cliplog::closed::Closed;
use crate::cliplog::{check_text, ClipLog, Field, Held, Kind, SlowMotion, Value, TEXT_MAX};
use crate::projects::Request;
use crate::tui::input::TextInput;
use std::path::Path;

/// Whether a change can be undone, or is the undoing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keep {
    ForUndo,
    No,
}

impl Logbook {
    /// Every target gets these values.
    pub(super) fn set_all(&mut self, values: Vec<Value>) -> Vec<Request> {
        self.change(|_| values.clone())
    }

    /// Every target gets what `each` makes of its logging.
    pub(super) fn change(&mut self, each: impl Fn(&ClipLog) -> Vec<Value>) -> Vec<Request> {
        let changes = self.targets().iter().map(|c| (c.id.clone(), each(&c.saved))).collect();
        self.send(changes, Keep::ForUndo)
    }

    /// The values go onto the screen's clips and into requests, one for the clips that get
    /// the same. A value a clip has already is not sent.
    pub(super) fn send(&mut self, changes: Vec<(String, Vec<Value>)>, keep: Keep) -> Vec<Request> {
        self.note = None;
        let complete = self.mag().is_some_and(|m| m.mag.complete);
        let was_logged = self.logged();
        let mut next = self.open.clips.clone();
        let mut groups: Vec<(Vec<Value>, Vec<String>)> = Vec::new();
        let mut olds = Vec::new();
        for (id, values) in changes {
            let Some(row) = next.iter_mut().find(|c| c.id == id) else { continue };
            let new: Vec<Value> = values.into_iter().filter(|v| row.saved.value(v.field()) != *v).collect();
            if new.is_empty() {
                continue;
            }
            olds.push((id.clone(), new.iter().map(|v| row.saved.value(v.field())).collect()));
            new.iter().for_each(|v| row.saved.set(v.clone()));
            if complete && !row.saved.is_logged() {
                self.note = Some("The mag is complete: v opens it again before a clip loses its logging".into());
                return Vec::new();
            }
            match groups.iter_mut().find(|(v, _)| *v == new) {
                Some((_, ids)) => ids.push(id),
                None => groups.push((new, vec![id])),
            }
        }
        // Made before the screen changes: without a request there is no change.
        let made: Result<Vec<Request>, _> =
            groups.into_iter().map(|(values, ids)| Request::log_items(ids, values)).collect();
        let reqs = match made {
            Ok(r) if !r.is_empty() => r,
            Ok(_) => return Vec::new(),
            Err(e) => {
                self.note = Some(e.into_msg());
                return Vec::new();
            }
        };
        self.open.clips = next;
        if keep == Keep::ForUndo {
            self.undo.push(olds);
        }
        self.card_due = true;
        self.count();
        self.edited();
        if !complete && was_logged < self.open.clips.len() && self.logged() == self.open.clips.len() {
            self.ask = Ask::Complete;
        }
        reqs
    }

    /// `Ctrl+Z`: the mag's last change goes back, on every clip it was made on. When none of
    /// them is a target, the first of them is selected: what went back is on the screen.
    pub(super) fn undo_last(&mut self) -> Vec<Request> {
        let Some(last) = self.undo.last().cloned() else {
            self.note = Some("Nothing to undo since the mag was opened".into());
            return Vec::new();
        };
        let mut fields: Vec<&str> = last.iter().flat_map(|(_, v)| v.iter().map(|v| v.field().label())).collect();
        fields.sort_unstable();
        fields.dedup();
        let mut reqs = self.send(last.clone(), Keep::No);
        if self.note.is_some() {
            return reqs;
        }
        self.undo.pop();
        let changed = |c: &ClipRow| last.iter().any(|(id, _)| *id == c.id);
        if !self.targets().into_iter().any(changed) {
            if let Some(i) = self.open.clips.iter().position(changed) {
                self.marked.clear();
                reqs.extend(self.select_clip(i));
            }
        }
        let of: Vec<&ClipRow> = self.open.clips.iter().filter(|c| changed(c)).collect();
        let photos = of.iter().filter(|c| c.kind() == Kind::Photo).count();
        let on = match of.as_slice() {
            [one] => format!("{} {:03}", one.kind().word(), one.number),
            all => Held::of(all.len() as i64, photos as i64).some(all.len()),
        };
        self.note = Some(format!("Undone on {on}: {}", fields.join(", ")));
        reqs
    }

    /// The nearest earlier logged item of the kind under the cursor.
    fn earlier(&self) -> Option<&ClipRow> {
        self.open.clips[..self.csel].iter().rev().find(|c| c.kind() == self.kind() && c.saved.is_logged())
    }

    /// What the nearest earlier logged item suggests for the selected one, and that item's
    /// number. Of a burst, for its photo with the least set. Nothing while something is marked.
    pub fn suggested(&self) -> Option<(i64, Vec<Value>)> {
        if !self.marked.is_empty() {
            return None;
        }
        let from = self.earlier()?;
        let open = self.targets().into_iter().map(|c| &c.saved).filter(|s| !s.is_logged());
        let now = open.min_by_key(|s| (s.kind.is_some(), s.size.is_some()))?;
        let out = carried(now, &from.saved);
        (!out.is_empty()).then_some((from.number, out))
    }

    /// `Enter`: take what is suggested, then go to the next one that is not logged. A photo of
    /// a burst keeps what it has.
    pub(super) fn accept(&mut self) -> Vec<Request> {
        if !self.marked.is_empty() {
            self.note = Some(format!("Enter works on one {}: Esc takes the marks away", self.kind().word()));
            return Vec::new();
        }
        let mut out = match self.earlier().map(|c| c.saved.clone()) {
            Some(from) => self.change(|log| carried(log, &from)),
            None => Vec::new(),
        };
        if let Some(missing) = self.targets().iter().find_map(|c| c.saved.missing()) {
            self.note = Some(format!("The {} still needs {missing}", self.kind().word()));
            return out;
        }
        match self.next_unlogged() {
            Some(i) => out.extend(self.select_clip(i)),
            None => self.note = Some("All of this mag is logged".into()),
        }
        out
    }

    /// The slow motion of the targets: automatic, then the other way than the frame rates
    /// say, then automatic again.
    pub(super) fn turn_slow_motion(&mut self) -> Vec<Request> {
        let Some(first) = self.targets().first().map(|c| (c.saved.slow_motion, c.is_slow())) else { return Vec::new() };
        let next = match first {
            (SlowMotion::Auto, true) => SlowMotion::No,
            (SlowMotion::Auto, false) => SlowMotion::Yes,
            _ => SlowMotion::Auto,
        };
        self.set_all(vec![Value::SlowMotion(next)])
    }

    /// Start typing. A description starts from the clip's, unless the marked clips differ.
    pub(super) fn open_edit(&mut self, what: Typing) {
        let none = match what {
            Typing::MagNote => self.mag().is_none(),
            Typing::Description | Typing::ClipNote => self.targets().is_empty(),
        };
        if none {
            return;
        }
        let was = match what {
            Typing::Description if !self.differs(Field::Description) => self.shown().description,
            _ => String::new(),
        };
        self.note = None;
        self.edit = Some(Edit { what, input: TextInput::new(&was, TEXT_MAX), was });
    }

    /// The typed text differs from what was there.
    pub(super) fn edit_changed(&self) -> bool {
        self.edit.as_ref().is_some_and(|e| e.input.text().trim() != e.was)
    }

    /// The window is closed (PLAN.md D67): the text still being typed is taken as Enter takes
    /// it, and the clip is left as any key that leaves it does. With it what `Ctrl+Z` needs
    /// the next time, when it was a description.
    pub fn closing(&mut self) -> (Vec<Request>, Option<Closed>) {
        let described = self.edit.as_ref().is_some_and(|e| e.what == Typing::Description);
        let mut reqs = self.commit_edit();
        let before = self.undo.last().filter(|_| described && !reqs.is_empty());
        let text = |v: &[Value]| v.iter().flat_map(Value::words).collect::<Vec<_>>().concat();
        let closed = before.map(|last| Closed {
            mag: self.open_of.clone(),
            was: last.iter().map(|(id, v)| (id.clone(), text(v))).collect(),
        });
        if let Some(e) = &self.edit {
            crate::log::dbg("logging", &format!("the {} was not saved: {:?}", e.what.label(), self.note));
        }
        reqs.extend(self.leave_clip());
        (reqs, closed)
    }

    /// The mag with a description that was saved as the window closed may be open again; `file`
    /// is where that was written.
    pub fn take_closed(&mut self, file: &Path) {
        match Closed::take(file, &self.open_of) {
            Ok(c) => c.into_iter().for_each(|c| self.was_closed(c)),
            Err(e) => crate::log::dbg("logging", e.msg()),
        }
    }

    fn was_closed(&mut self, c: Closed) {
        let here = |id: &String| self.open.clips.iter().any(|c| c.id == *id);
        let was: Vec<_> = c.was.into_iter().filter(|(id, _)| here(id)).collect();
        if !was.is_empty() {
            self.undo.push(was.into_iter().map(|(id, text)| (id, vec![Value::Description(text)])).collect());
            self.note = Some("The text typed when the window closed is saved: Ctrl+Z takes it back".into());
        }
    }

    /// Take the typed text: the description of every target, or a new note.
    pub(super) fn commit_edit(&mut self) -> Vec<Request> {
        let Some(e) = self.edit.clone() else { return Vec::new() };
        let text = e.input.text().trim().to_string();
        if let Err(why) = check_text(e.what.label(), &text) {
            self.note = Some(why);
            return Vec::new();
        }
        let changed = self.edit_changed();
        self.edit = None;
        match e.what {
            _ if !changed => Vec::new(),
            Typing::Description => self.set_all(vec![Value::Description(text)]),
            Typing::ClipNote => {
                let ids: Vec<String> = self.targets().iter().map(|c| c.id.clone()).collect();
                ids.iter().filter_map(|id| Request::note_on_clip(id, &text).ok()).collect()
            }
            Typing::MagNote => {
                self.mag().and_then(|m| Request::note_on_mag(&m.mag.id, &text).ok()).into_iter().collect()
            }
        }
    }
}

/// What `from` has that `now` has not set. The movements go with the size, the people and
/// animals with the type. Nothing for one that is logged.
fn carried(now: &ClipLog, from: &ClipLog) -> Vec<Value> {
    let mut out = Vec::new();
    if now.is_logged() {
        return out;
    }
    if now.kind.is_none() {
        out.push(Value::Type(from.kind));
    }
    if now.size.is_none() {
        out.push(Value::Size(from.size));
        if now.movements.is_empty() && !from.movements.is_empty() {
            out.push(Value::Movements(from.movements.clone()));
        }
    }
    if now.kind.is_none() || now.kind == from.kind {
        if now.people.is_empty() && !from.people.is_empty() {
            out.push(Value::People(from.people.clone()));
        }
        if now.animals.is_empty() && !from.animals.is_empty() {
            out.push(Value::Animals(from.animals.clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn a_value_is_sent_the_moment_it_is_set_and_the_card_on_leaving_the_clip() {
        let mut a = logging();
        press(&mut a, &[key(KeyCode::Down)]);
        assert_eq!(items(&press(&mut a, &[ch('b')])), (vec![2], vec![Value::Type(Some(ClipType::BRoll))]));
        assert_eq!(items(&press(&mut a, &[ch('4')])), (vec![2], vec![Value::Size(Some(Size::Tight))]));
        assert!(press(&mut a, &[ch('4')]).is_empty(), "the same again sends nothing");
        for s in both(&a) {
            assert!(s.contains("Broll_Tight_002") && s.contains("✓ logged") && s.contains("2 of 4 logged"), "{s}");
        }
        let reqs = sent(&press(&mut a, &[key(KeyCode::Down)]));
        assert_eq!((actions(&reqs), a.log.csel), (vec![RequestAction::LogCard], 2));
        assert!(press(&mut a, &[key(KeyCode::Up)]).is_empty(), "the card is written once");
    }

    #[test]
    fn enter_takes_what_the_clip_before_suggests_and_goes_to_the_next_unlogged() {
        let mut a = logging();
        press(&mut a, &[ch('n')]);
        assert_eq!(a.log.csel, 1);
        for s in both(&a) {
            assert!(s.contains("Clip_002  → Wildlife_Lion_Wide_002 when accepted"), "{s}");
            assert!(s.contains("In brackets: from clip 001, not saved"), "{s}");
            assert!(s.contains("(Wildlife?)") && s.contains("(Wide?) + (Pan?)") && s.contains("(Lion?)"), "{s}");
        }
        let (clips, values) = items(&press(&mut a, &[key(KeyCode::Enter)]));
        assert_eq!(clips, [2]);
        let want = vec![
            Value::Type(Some(ClipType::Wildlife)),
            Value::Size(Some(Size::Wide)),
            Value::Movements(vec![Movement::Pan]),
            Value::Animals(vec![lion()]),
        ];
        assert_eq!(values, want, "not the rating");
        assert_eq!(a.log.csel, 2);
        // Another type: its animal is not suggested; the shot still is.
        press(&mut a, &[ch('i')]);
        assert_eq!(a.log.suggested().unwrap().1, want[1..3]);
        assert!(items(&press(&mut a, &[key(KeyCode::Enter)])).1.len() == 2 && a.log.csel == 2, "stays: no person");
        assert!(both(&a)[0].contains("The clip still needs a person"), "{}", both(&a)[0]);
        // Its own size: the movements go with the size, so they are not suggested.
        press(&mut a, &[ch('n'), ch('2')]);
        assert!(!a.log.suggested().unwrap().1.iter().any(|v| v.field() == Field::Movements));
    }

    #[test]
    fn rating_and_slow_motion_and_undo() {
        let mut a = logging();
        press(&mut a, &[ch('r')]);
        assert_eq!(items(&press(&mut a, &[ch('2')])).1, [Value::Rating(Some(2))]);
        press(&mut a, &[ch('r')]);
        assert_eq!(items(&press(&mut a, &[ch('0')])).1, [Value::Rating(None)]);
        // Any other key after r is itself.
        press(&mut a, &[ch('r')]);
        assert_eq!(items(&press(&mut a, &[ch('b')])).1, [Value::Type(Some(ClipType::BRoll))]);
        // Ctrl+Z goes back change by change, and says what went back.
        assert_eq!(items(&press(&mut a, &[ctrl_z()])).1, [Value::Type(Some(ClipType::Wildlife))]);
        assert!(both(&a)[0].contains("Undone on clip 001: Type"));
        assert_eq!(items(&press(&mut a, &[ctrl_z()])).1, [Value::Rating(Some(2))]);
        assert_eq!(items(&press(&mut a, &[ctrl_z()])).1, [Value::Rating(Some(4))]);
        assert!(press(&mut a, &[ctrl_z()]).is_empty() && both(&a)[0].contains("Nothing to undo"));
        // Slow motion: from the frame rates, until the logger says otherwise.
        press(&mut a, &[key(KeyCode::Down)]);
        assert!(both(&a)[1].contains("[x] automatic · recorded 100 fps, playback 25 fps"), "{}", both(&a)[1]);
        (a.log.pane, a.log.field) = (Pane::Form, Field::SlowMotion);
        let enter = key(KeyCode::Enter);
        assert_eq!(items(&press(&mut a, &[enter])).1, [Value::SlowMotion(SlowMotion::No)]);
        assert!(both(&a)[1].contains("[ ] set by the logger"));
        assert_eq!(items(&press(&mut a, &[enter])).1, [Value::SlowMotion(SlowMotion::Auto)]);
        a.log.pane = Pane::Clips;
        assert_eq!(items(&press(&mut a, &[ch('z')])).1, [Value::SlowMotion(SlowMotion::No)], "a key of its own");
    }

    #[test]
    fn undo_takes_back_the_whole_last_change_wherever_the_cursor_is() {
        let mut a = logging();
        a.log.marked = (2..=4).map(clip_id).collect();
        press(&mut a, &[ch('b'), key(KeyCode::Esc)]);
        press(&mut a, &[ch('p')]);
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]);
        // Clip 1's type was the last change: it goes back, and the cursor to it.
        let back = press(&mut a, &[ctrl_z()]);
        assert_eq!(items(&back), (vec![1], vec![Value::Type(Some(ClipType::Wildlife))]));
        assert_eq!((a.log.csel, a.log.undo.len()), (0, 1));
        // The one before was on three clips: all three go back at once.
        assert_eq!(items(&press(&mut a, &[ctrl_z()])), (vec![2, 3, 4], vec![Value::Type(None)]));
        assert_eq!(a.log.csel, 1);
        assert!(both(&a)[0].contains("Undone on 3 clips: Type"), "{}", both(&a)[0]);
        // Refused on a complete mag: it can still go back once the mag is open.
        press(&mut a, &[key(KeyCode::Up)]);
        a.log.marked = (2..=4).map(clip_id).collect();
        press(&mut a, &[ch('b'), ch('2')]);
        a.log.data.mags[0].mag.complete = true;
        assert!(press(&mut a, &[ctrl_z()]).is_empty() && a.log.undo.len() == 2);
        assert!(both(&a)[0].contains("v opens it again"));
    }

    #[test]
    fn a_description_is_typed_and_esc_asks_before_it_is_lost() {
        let mut a = logging();
        press(&mut a, &[ch('d')]);
        press(&mut a, &typed("Sun | set"));
        assert!(both(&a)[0].contains("Sun  set▏"), "'|' is never typed");
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.log.ask == Ask::Discard && both(&a)[0].contains("Keep the description you typed?"));
        press(&mut a, &[key(KeyCode::Esc)]);
        assert_eq!(items(&press(&mut a, &[key(KeyCode::Enter)])).1, [Value::Description("Sun  set".into())]);
        press(&mut a, &[ch('d'), ch('x'), key(KeyCode::Esc), ch('d')]);
        assert!(a.log.ask == Ask::Discard && a.log.edit.is_some(), "d opened it: it does not throw it away");
        press(&mut a, &[ch('x')]);
        assert!(a.log.edit.is_none() && a.log.shown().description == "Sun  set", "discarded");
        press(&mut a, &[ch('d'), key(KeyCode::Esc)]);
        assert!(a.log.edit.is_none() && a.log.ask == Ask::Nothing, "unchanged: Esc just closes");
    }

    #[test]
    fn a_closed_window_saves_the_text_and_ctrl_z_takes_it_back_the_next_time() {
        let mut a = logging();
        a.log.marked = [2, 3].map(clip_id).into();
        press(&mut a, &[ch('d')]);
        press(&mut a, &typed("Sunset"));
        let (reqs, closed) = a.log.closing();
        assert_eq!(items(&[Action::LogSend(reqs, None)]).1, [Value::Description("Sunset".into())]);
        let closed = closed.expect("a description can be taken back");
        assert_eq!(closed.was, [2, 3].map(|n| (clip_id(n), String::new())));
        // The next time: said once, and undone on both clips.
        let dir = crate::testkit::scratch("logging-closing");
        let file = dir.join("closed.txt");
        closed.write(&file).unwrap();
        let mut a = logging();
        a.log.take_closed(&file);
        assert!(both(&a)[0].contains("Ctrl+Z takes it back"), "{}", both(&a)[0]);
        for c in &mut a.log.open.clips[1..3] {
            c.saved.description = "Sunset".into();
        }
        assert_eq!(items(&press(&mut a, &[ctrl_z()])), (vec![2, 3], vec![Value::Description(String::new())]));
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_closed_window_saves_a_note_and_leaves_a_text_that_did_not_change() {
        let mut a = logging();
        assert_eq!(a.log.closing(), (Vec::new(), None), "nothing was typed");
        press(&mut a, &[ch('d')]);
        assert_eq!(a.log.closing(), (Vec::new(), None), "nor changed");
        a.log.open_edit(Typing::MagNote);
        press(&mut a, &typed("Lens is dirty"));
        let (reqs, closed) = a.log.closing();
        assert_eq!((actions(&reqs), closed), (vec![RequestAction::NoteAdd], None), "a note is only added");
    }
}
