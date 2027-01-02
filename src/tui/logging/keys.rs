//! Keys of the Logging screen (PLAN.md D39, D60; docs/mockups/logging.md "Keys"): the panes
//! and lists, the values' own keys, a text being typed, a list being picked from, and the
//! questions.

use super::player::Press;
use super::{Ask, Do, Logbook, Pane, Pick, Place, SaveState, Typing};
use crate::cliplog::{Field, Kind, Size, Value};
use crate::projects::{Request, RequestAction};
use crate::tui::input::cycle_in;
use crate::tui::nav;
use crate::tui::question::Question;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

const NO_PLAYER: &str = "No player on the server: loggers play the proxies on a client";
const PANES: [Pane; 4] = [Pane::Mags, Pane::Clips, Pane::Mag, Pane::Form];

/// The playing keys of a clip.
fn playing(c: char) -> Option<Press> {
    Some(match c {
        ' ' => Press::Toggle,
        'j' => Press::Back,
        'k' => Press::Stop,
        'l' => Press::Forward,
        '[' => Press::Jump(-5),
        ']' => Press::Jump(5),
        '.' => Press::Sound,
        _ => return None,
    })
}

/// Send these and go on; nothing to do when there are none.
fn send(reqs: Vec<Request>) -> Option<Do> {
    (!reqs.is_empty()).then_some(Do::Send(reqs, None))
}

impl Logbook {
    /// A key, with no popup open.
    pub fn key(&mut self, k: KeyEvent) -> Option<Do> {
        self.deck.again = false;
        if self.leaving {
            // Waiting for serve's answers before the dashboard.
            return None;
        }
        if self.picker.is_some() {
            return send(self.picker_key(k));
        }
        if self.preview.is_some() {
            return self.preview_key(k);
        }
        match std::mem::replace(&mut self.ask, Ask::Nothing) {
            Ask::Discard => return send(self.discard_key(k)),
            Ask::Rating => {
                if let KeyCode::Char(c @ '0'..='5') = k.code {
                    let stars = c.to_digit(10).filter(|&n| n > 0).map(|n| n as u8);
                    return send(self.set_all(vec![Value::Rating(stars)]));
                }
                self.note = None;
            }
            Ask::Complete if k.code == KeyCode::Enter => return self.complete(),
            Ask::Complete if k.code == KeyCode::Esc => return None,
            Ask::Complete | Ask::Nothing => {}
        }
        if self.edit.is_some() {
            return send(self.edit_key(k));
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            return match k.code {
                KeyCode::Char('z') => send(self.undo_last()),
                _ => None,
            };
        }
        match k.code {
            KeyCode::Esc => self.esc(),
            KeyCode::Tab | KeyCode::BackTab if self.closer => None,
            KeyCode::Tab => self.pane(1),
            KeyCode::BackTab => self.pane(-1),
            KeyCode::Up | KeyCode::Down if k.modifiers.contains(KeyModifiers::SHIFT) => send(self.mark_run(k.code)),
            c if nav::moves(c) => self.go(nav::by(c)),
            KeyCode::Enter => self.enter(),
            KeyCode::Left => self.side(-1),
            KeyCode::Right => self.side(1),
            KeyCode::Char(c) => self.letter(c),
            _ => None,
        }
    }

    fn play(&mut self, p: Press) -> Option<Do> {
        match self.place {
            Place::Server => self.say(NO_PLAYER),
            Place::Client => Some(Do::Play(p)),
        }
    }

    /// `←` `→`: a frame of a clip; a burst's photos, or the photo beside the large one.
    fn side(&mut self, d: i32) -> Option<Do> {
        match self.kind() {
            Kind::Video => self.play(Press::Step(d.into())),
            Kind::Photo => send(self.sideways(d)),
        }
    }

    /// `u`: let the mag go, so another logger can go on with it.
    fn release(&mut self) -> Option<Do> {
        let Some(c) = self.mag()?.claim.clone() else {
            // The first value is still on its way, and reserves the mag; this goes after it.
            let on_its_way = matches!(self.save, SaveState::Saving | SaveState::Kept) && !self.undo.is_empty();
            if on_its_way {
                return self.let_go();
            }
            return self.say("Nobody is logging this mag: it is reserved with the first value set");
        };
        // A client that does not know its own name yet never reserved a mag.
        if self.is_mine(&c) != Some(true) {
            return self.say(&format!("Only {} can let it go. It is free again by itself in the end", c.holder.name));
        }
        self.let_go()
    }

    fn let_go(&mut self) -> Option<Do> {
        let mut reqs = self.leave_clip();
        reqs.extend(self.mag_request(RequestAction::LogRelease));
        send(reqs)
    }

    fn say(&mut self, what: &str) -> Option<Do> {
        self.note = Some(what.into());
        None
    }

    fn letter(&mut self, c: char) -> Option<Do> {
        match (self.kind(), playing(c)) {
            (Kind::Video, Some(p)) => return self.play(p),
            (Kind::Photo, Some(Press::Toggle)) => return self.look(),
            // There is nothing to play: `l` is a type there, the others are no keys.
            _ => {}
        }
        match c {
            'n' => self.next(),
            'c' => self.complete(),
            'v' => self.reopen(),
            'x' => {
                let mag = matches!(self.pane, Pane::Mags | Pane::Mag);
                self.open_edit(if mag { Typing::MagNote } else { Typing::ClipNote });
                None
            }
            'u' => self.release(),
            'y' => send(self.take_offered()),
            'i' if self.pane == Pane::Mags => self.open_preview(),
            _ if matches!(self.pane, Pane::Clips | Pane::Form) => send(self.value_key(c)),
            _ => None,
        }
    }

    /// The keys that set a clip's values: in the clips and in the clip's pane.
    fn value_key(&mut self, c: char) -> Vec<Request> {
        let l = self;
        if let Some(t) = l.kind().type_on(c) {
            return l.set_all(vec![Value::Type(Some(t))]);
        }
        if let Some(s) = Size::of_digit(c) {
            return l.set_all(vec![Value::Size(Some(s))]);
        }
        let video = l.kind() == Kind::Video;
        match c {
            's' if video => l.open_picker(Pick::Movements),
            'z' if video && l.clip().is_some() => return l.turn_slow_motion(),
            'h' => l.open_picker(Pick::People),
            'a' => l.open_picker(Pick::Animals),
            'g' => l.open_picker(Pick::Location),
            'd' => l.open_edit(Typing::Description),
            'r' if l.clip().is_some() => {
                l.ask = Ask::Rating;
                l.note = Some("Rating: 1 to 5, 0 clears".into());
            }
            'm' => l.turn_mark(),
            _ => {}
        }
        Vec::new()
    }

    /// `Shift+↑↓`: mark this row and the next one.
    fn mark_run(&mut self, to: KeyCode) -> Vec<Request> {
        let l = self;
        if l.pane != Pane::Clips {
            return Vec::new();
        }
        l.marked.extend(l.ids_under_cursor());
        let out = l.move_by(nav::by(to));
        l.marked.extend(l.ids_under_cursor());
        out
    }

    fn pane(&mut self, d: i32) -> Option<Do> {
        self.pane = cycle_in(&PANES, self.pane, d);
        None
    }

    fn go(&mut self, d: i32) -> Option<Do> {
        let l = self;
        let step = |at: usize, len: usize| nav::go(at, d, len);
        match l.pane {
            Pane::Mags => {
                let (reqs, load) = l.select_mag(step(l.msel, l.data.mags.len()));
                (!reqs.is_empty() || load.is_some()).then_some(Do::Send(reqs, load))
            }
            Pane::Clips => send(l.move_by(d)),
            Pane::Mag => None,
            Pane::Form => {
                let fields = l.fields();
                let at = fields.iter().position(|f| *f == l.field).unwrap_or(0);
                l.field = fields[step(at, fields.len())];
                None
            }
        }
    }

    fn enter(&mut self) -> Option<Do> {
        let l = self;
        match l.pane {
            Pane::Mags => l.pane = Pane::Clips,
            Pane::Clips => return send(l.accept()),
            Pane::Mag => l.open_picker(Pick::Operator),
            Pane::Form => match l.field {
                Field::Type => {
                    let keys: Vec<String> = l.kind().types().iter().map(|t| t.key().to_string()).collect();
                    return l.say(&format!("The type has its own keys: {}", keys.join(" ")));
                }
                Field::Size => return l.say("The size is on 1 to 5"),
                Field::Movements => l.open_picker(Pick::Movements),
                Field::People => l.open_picker(Pick::People),
                Field::Animals => l.open_picker(Pick::Animals),
                Field::Location => l.open_picker(Pick::Location),
                Field::Description => l.open_edit(Typing::Description),
                Field::Rating => return send(l.value_key('r')),
                Field::SlowMotion => return send(l.turn_slow_motion()),
            },
        }
        None
    }

    /// `n`: the next clip that is not logged; the next mag that has one when this mag has none.
    fn next(&mut self) -> Option<Do> {
        let l = self;
        if let Some(i) = l.next_unlogged() {
            l.pane = Pane::Clips;
            return send(l.select_clip(i));
        }
        if l.open.clips.is_empty() && l.mag().is_some_and(|m| m.mag.clips > 0) {
            // Its clips are being read.
            return None;
        }
        let Some(i) = l.next_unlogged_mag() else { return l.say("Every mag here is logged") };
        let (reqs, load) = l.select_mag(i);
        (l.pane, l.to_unlogged) = (Pane::Clips, true);
        l.note = Some("The mag before is all logged: this is the next one to log".into());
        Some(Do::Send(reqs, load))
    }

    /// `c`: mark the mag complete, once every clip is logged; again when it was edited after.
    fn complete(&mut self) -> Option<Do> {
        let mag = &self.mag()?.mag;
        let complete = mag.complete && !mag.edited;
        let open = self.open.clips.len() - self.logged();
        if complete {
            return self.say("The mag is complete already: v opens it again");
        }
        if open > 0 {
            return self.say(&format!("{} still to log: n goes to the next one", self.held().some(open)));
        }
        let mut reqs = self.leave_clip();
        reqs.extend(self.mag_request(RequestAction::LogComplete));
        Some(Do::Submit(reqs))
    }

    /// `v`: open a complete mag again, after a question.
    fn reopen(&mut self) -> Option<Do> {
        let row = self.mag()?;
        if !row.mag.complete {
            return self.say("The mag is not marked complete");
        }
        let text = vec![
            format!("Open the logging of {} again?", crate::mag::shown::on_screen(&row.name)),
            "It is no longer marked complete until it is signed off again (c).".into(),
        ];
        let mut reqs = self.leave_clip();
        reqs.extend(self.mag_request(RequestAction::LogReopen));
        Some(Do::Confirm(Question { text, yes: "open it again", reqs }))
    }

    /// `Esc`: back from the large picture; the marks go; without any, back to the mag list, and from there to the
    /// dashboard. The mag card is written on the way.
    fn esc(&mut self) -> Option<Do> {
        if self.closer {
            return self.look();
        }
        if !self.marked.is_empty() {
            self.marked.clear();
            return None;
        }
        let reqs = self.leave_clip();
        if self.pane != Pane::Mags {
            self.pane = Pane::Mags;
            return send(reqs);
        }
        Some(Do::Leave(reqs))
    }

    /// Typing a description or a note.
    fn edit_key(&mut self, k: KeyEvent) -> Vec<Request> {
        let l = self;
        match k.code {
            KeyCode::Esc if l.edit_changed() => l.ask = Ask::Discard,
            KeyCode::Esc => l.edit = None,
            KeyCode::Enter | KeyCode::Tab => return l.commit_edit(),
            // The card's field separator: never typed into a text.
            KeyCode::Char('|') => {}
            _ => {
                if let Some(e) = &mut l.edit {
                    e.input.key(&k);
                }
            }
        }
        Vec::new()
    }

    /// `Esc` in a changed text: keep (s, Enter), discard (x), or go on typing (Esc).
    fn discard_key(&mut self, k: KeyEvent) -> Vec<Request> {
        let l = self;
        match k.code {
            KeyCode::Char('s') | KeyCode::Enter => return l.commit_edit(),
            KeyCode::Char('x') => l.edit = None,
            KeyCode::Esc => {}
            _ => l.ask = Ask::Discard,
        }
        Vec::new()
    }

    /// A list being picked from.
    fn picker_key(&mut self, k: KeyEvent) -> Vec<Request> {
        let l = self;
        let len = l.choices().len();
        let Some(p) = &mut l.picker else { return Vec::new() };
        // `Home` and `End` are the text's once there is some.
        let list = if p.query.text().is_empty() { nav::moves } else { nav::moves_beside_text };
        match k.code {
            KeyCode::Esc | KeyCode::Tab => l.picker = None,
            KeyCode::Down if !p.chosen => p.chosen = true,
            c if list(c) => (p.sel, p.chosen) = (nav::step(c, p.sel, len), true),
            KeyCode::Enter => return l.pick(),
            KeyCode::Backspace if p.query.text().is_empty() => return l.pick_last_off(),
            KeyCode::Char('s') if !p.what.types() => l.picker = None,
            KeyCode::Char(c) if !p.what.types() => return l.pick_digit(c),
            _ => {
                let before = p.query.text().to_string();
                if p.query.key(&k) && p.query.text() != before {
                    (p.sel, p.chosen) = (0, !p.query.text().trim().is_empty());
                }
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::tui::server::{Action, Popup, Screen};

    #[test]
    fn end_goes_down_the_list_until_there_is_text_then_along_the_text() {
        let mut a = logging();
        press(&mut a, &[ch('a'), key(KeyCode::End)]);
        let at = |a: &crate::tui::server::App| a.log.picker.as_ref().unwrap().sel;
        assert_eq!(at(&a), a.log.choices().len() - 1);
        press(&mut a, &[key(KeyCode::Home)]);
        assert_eq!(at(&a), 0);
        press(&mut a, &[ch('e'), key(KeyCode::Down)]);
        let there = at(&a);
        press(&mut a, &[key(KeyCode::End)]);
        assert!(there > 0 && at(&a) == there, "{there} {}", at(&a));
    }

    #[test]
    fn marked_clips_all_get_the_next_value_until_esc() {
        let mut a = logging();
        let down = with(KeyCode::Down, KeyModifiers::SHIFT);
        press(&mut a, &[key(KeyCode::Down), down, down]);
        assert_eq!(items(&press(&mut a, &[ch('b')])).0, [2, 3, 4]);
        for s in both(&a) {
            assert!(s.contains("3 clips marked · 002 to 004") && s.contains("◆○ Clip_003"), "{s}");
            assert!(s.contains("The next value goes to all 3 marked clips"), "{s}");
        }
        press(&mut a, &[ch('m')]);
        assert_eq!(items(&press(&mut a, &[ch('2')])).0, [2, 3], "m took clip 4 out");
        // An animal is added to each; what a clip has already stays.
        press(&mut a, &[key(KeyCode::Esc)]);
        assert!(a.log.marked.is_empty() && a.screen == Screen::Logging);
        a.log.marked = [clip_id(1), clip_id(2)].into();
        press(&mut a, &[ch('a')]);
        press(&mut a, &typed("bird"));
        let reqs = sent(&press(&mut a, &[key(KeyCode::Enter)]));
        let of = |i: usize| reqs[i].logging().unwrap().values.clone();
        let bird = animal(&lists(), "Bird");
        assert_eq!((reqs.len(), of(0)), (2, vec![Value::Animals(vec![lion(), bird.clone()])]));
        assert_eq!(of(1), [Value::Animals(vec![bird])]);
        assert!(both(&a)[1].contains("Animals"));
    }

    #[test]
    fn complete_is_offered_with_the_last_clip_and_needs_them_all() {
        let mut a = logging();
        assert!(press(&mut a, &[ch('c')]).is_empty());
        assert!(both(&a)[0].contains("3 clips still to log"));
        a.log.marked = (2..=4).map(clip_id).collect();
        press(&mut a, &[ch('b'), ch('2')]);
        for s in both(&a) {
            assert!(s.contains("All 4 clips are logged.") && s.contains("Mark this mag complete?"), "{s}");
        }
        // Another key is itself; the offer goes.
        press(&mut a, &[key(KeyCode::Up)]);
        assert_eq!(a.log.ask, Ask::Nothing);
        a.log.ask = Ask::Complete;
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(reqs.last().unwrap().action, RequestAction::LogComplete);
        // Complete: a value may change, but no clip may lose its logging; v asks to open it.
        a.log.data.mags[0].mag.complete = true;
        a.log.marked.clear();
        a.log.csel = 0;
        assert!(press(&mut a, &[ch('i')]).is_empty(), "an interview without a person");
        assert!(both(&a)[0].contains("v opens it again") && a.log.shown().kind == Some(ClipType::Wildlife));
        assert!(press(&mut a, &[ch('v')]).is_empty());
        let Some(Popup::Confirm(Question { text, reqs, .. })) = &a.popup else { panic!("no question") };
        assert!(text[0].contains("Open the logging of 1 Dec 2026 · ACME · FX6 · Mag 01"), "{text:?}");
        assert_eq!(reqs.last().unwrap().action, RequestAction::LogReopen);
        // A correction on a complete mag shows until it is signed off again.
        a.popup = None;
        press(&mut a, &[ch('c')]);
        assert!(both(&a)[0].contains("complete already") && !both(&a)[0].contains("edited after"));
        press(&mut a, &[ch('3')]);
        for s in both(&a) {
            assert!(s.contains("4/4!") && s.contains("Complete, edited after · c signs it off again"), "{s}");
        }
        let acts = press(&mut a, &[ch('c')]);
        let [Action::Submit(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(actions(reqs), [RequestAction::LogCard, RequestAction::LogComplete]);
    }

    #[test]
    fn n_goes_on_to_the_next_mag_with_clips_to_log() {
        let mut a = logging();
        a.log.marked = (2..=4).map(clip_id).collect();
        press(&mut a, &[ch('b'), ch('2'), key(KeyCode::Esc), key(KeyCode::Esc)]);
        let acts = press(&mut a, &[ch('n')]);
        let [Action::LogSend(_, Some(mag))] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((mag.as_str(), a.log.pane), (OTHER, Pane::Clips));
        assert!(press(&mut a, &[ch('n')]).is_empty() && a.log.msel == 1, "its clips are not here yet");
        let clips = vec![clip_row(1, lion_wide()), clip_row(2, ClipLog::default())];
        a.log.set_clips(OTHER, MagClips { clips, ..MagClips::default() }, Fresh::Current);
        assert_eq!(a.log.csel, 1, "its first one that is not logged");
        press(&mut a, &[ch('b'), ch('2'), key(KeyCode::Esc)]);
        a.log.data.mags[1].mag.clips = 2;
        assert!(press(&mut a, &[ch('n')]).is_empty());
        assert!(both(&a)[0].contains("Every mag here is logged"), "{}", both(&a)[0]);
    }

    #[test]
    fn the_server_plays_nothing_and_keys_for_later_steps_say_so() {
        let mut a = logging();
        for k in [ch(' '), ch('j'), ch('['), ch('.'), key(KeyCode::Left)] {
            assert!(press(&mut a, &[k]).is_empty());
            assert!(a.log.note.as_deref().unwrap_or("").contains("No player on the server"), "{k:?}");
            a.log.note = None;
        }
        a.log.pane = Pane::Mags;
        assert!(press(&mut a, &[ch('i')]).is_empty() && a.log.note.is_some(), "the import, not Interview");
        a.log.note = None;
        assert!(press(&mut a, &[ch('b')]).is_empty() && a.log.note.is_none(), "no clip's value from the mag list");
    }
}
