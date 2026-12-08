//! The server's Logging screen (PLAN.md "Logging module", "Logging screen behaviour";
//! docs/mockups/logging.md): the mag list, the selected mag's clips, and the selected clip's
//! locked fields.
//!
//! Saving: the screen sends a clip's whole logging (`log-clip`) when the operator leaves a
//! text field, or changes the rating, slow motion, shot type or a name list (autosave); it
//! asks serve to write the mag card (`log-card`) when they leave the clip, the mag or the
//! screen. serve applies them in the order sent (D2). The screen goes on while serve
//! answers; `Esc` waits for the answers before it goes back to the dashboard.
//!
//! Files: this one (the state and what an edit does), `keys`, `view`, `data` (what it reads
//! from the database), `tests`.

use super::{Action, App, Outcome, Request, RequestAction};
use crate::cliplog::{clean_name, ClipLog, ShotType, NAME_MAX, TEXT_MAX};
use crate::mag::store::{LogMag, ProxyStatus};
use crate::tui::input::TextInput;
use std::time::Instant;

mod data;
mod keys;
mod view;
pub use data::{load, load_clips};
pub use view::draw;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Mags,
    Clips,
    Form,
}

/// The locked fields, in the order the form shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Description,
    Tags,
    Rating,
    SlowMotion,
    Note,
    Shot,
    CameraOperator,
    Director,
}

impl Field {
    pub const ALL: [Field; 8] = [
        Field::Description,
        Field::Tags,
        Field::Rating,
        Field::SlowMotion,
        Field::Note,
        Field::Shot,
        Field::CameraOperator,
        Field::Director,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Description => "Description",
            Field::Tags => "Tags",
            Field::Rating => "Rating",
            Field::SlowMotion => "Slow motion",
            Field::Note => "Technical note",
            Field::Shot => "Shot type",
            Field::CameraOperator => "Camera operator",
            Field::Director => "Director / Producer",
        }
    }
}

/// A mag in the list, with its project's label.
#[derive(Debug, Clone, PartialEq)]
pub struct MagRow {
    pub mag: LogMag,
    pub project: String,
}

/// A clip in the list: its path, proxy, media line and logging as serve has it (or as
/// sent, before serve answers).
#[derive(Debug, Clone, PartialEq)]
pub struct ClipRow {
    pub id: String,
    pub rel: String,
    pub proxy: ProxyStatus,
    /// `1920x1080 · 25 fps · 0:41`.
    pub info: String,
    pub saved: ClipLog,
}

/// What the screen reads when it opens (and after serve answers).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogData {
    pub mags: Vec<MagRow>,
    /// The type-ahead lists: every tag; every camera operator and director / producer.
    pub tags: Vec<String>,
    pub people: Vec<String>,
    pub error: Option<String>,
}

/// One line of the type-ahead popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// A name from the list; `Added` when the clip has it (Enter takes it off).
    Name(String, Added),
    /// `[create "…"]`: no name in the list matches what was typed.
    Create(String),
    Shot(Option<ShotType>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    Yes,
    No,
}

/// The type-ahead popup of a name list, or the shot type list.
#[derive(Debug, Clone, PartialEq)]
pub struct Chooser {
    pub field: Field,
    pub query: TextInput,
    pub sel: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SaveState {
    Saved,
    Saving,
    /// serve refused, or did not answer in time.
    Failed(String),
}

pub struct Logbook {
    pub data: LogData,
    pub msel: usize,
    /// The selected mag's clips (`clips_of`: that mag's id).
    pub clips: Vec<ClipRow>,
    pub clips_of: String,
    pub csel: usize,
    pub pane: Pane,
    /// Index in [`Field::ALL`].
    pub field: usize,
    /// The selected clip's logging as edited; `entered` is what it was when the clip was
    /// selected (`Ctrl+Z` puts a field back to it).
    pub draft: ClipLog,
    pub entered: ClipLog,
    /// A text field being typed into.
    pub edit: Option<TextInput>,
    pub chooser: Option<Chooser>,
    /// `Esc` in a changed text field: keep or discard the change?
    pub ask_discard: bool,
    /// Requests sent and not answered yet.
    pub inflight: Vec<(String, Instant)>,
    pub save: SaveState,
    /// Clip saves since the mag card was last written.
    pub card_due: bool,
    /// `Esc` pressed: back to the dashboard once serve has answered.
    pub leaving: bool,
    /// Why the last edit was not taken (a bad name).
    pub note: Option<String>,
}

impl Default for Logbook {
    fn default() -> Self {
        Logbook {
            data: LogData::default(),
            msel: 0,
            clips: Vec::new(),
            clips_of: String::new(),
            csel: 0,
            pane: Pane::Mags,
            field: 0,
            draft: ClipLog::default(),
            entered: ClipLog::default(),
            edit: None,
            chooser: None,
            ask_discard: false,
            inflight: Vec::new(),
            save: SaveState::Saved,
            card_due: false,
            leaving: false,
            note: None,
        }
    }
}

impl Logbook {
    pub fn mag(&self) -> Option<&MagRow> {
        self.data.mags.get(self.msel)
    }

    pub fn clip(&self) -> Option<&ClipRow> {
        self.clips.get(self.csel)
    }

    pub fn field(&self) -> Field {
        Field::ALL[self.field.min(Field::ALL.len() - 1)]
    }

    /// Typing into a field or the popup: keys are text.
    pub fn typing(&self) -> bool {
        self.edit.is_some() || self.chooser.as_ref().is_some_and(|c| c.field != Field::Shot)
    }

    /// New mag list and type-ahead lists; the selection stays on the same mag.
    pub fn set_data(&mut self, d: LogData) {
        let id = self.mag().map(|m| m.mag.id.clone()).unwrap_or_else(|| self.clips_of.clone());
        self.data = d;
        self.msel = self.data.mags.iter().position(|m| m.mag.id == id).unwrap_or(0);
    }

    /// The clips of `mag`, read from the database. The selection stays on the same clip; the
    /// form shows what serve has, unless a field is being edited or a save is on its way.
    pub fn set_clips(&mut self, mag: &str, rows: Vec<ClipRow>) {
        if self.mag().is_some_and(|m| m.mag.id != mag) {
            return;
        }
        let id = (self.clips_of == mag).then(|| self.clip().map(|c| c.id.clone())).flatten();
        self.clips_of = mag.to_string();
        self.clips = rows;
        self.csel = id.and_then(|id| self.clips.iter().position(|c| c.id == id)).unwrap_or(0);
        if self.edit.is_none() && self.chooser.is_none() && self.inflight.is_empty() {
            self.draft = self.clip().map(|c| c.saved.clone()).unwrap_or_default();
            self.entered = self.draft.clone();
        }
    }

    /// A request about the selected mag.
    pub fn mag_request(&self, action: RequestAction) -> Option<Request> {
        let mut r = Request::new(action).ok()?;
        r.mag = self.mag()?.mag.id.clone();
        Some(r)
    }

    /// The typed text goes into the field (trimmed); the field is left.
    pub fn commit_edit(&mut self) {
        let Some(t) = self.edit.take() else { return };
        let text = t.text().trim().to_string();
        match self.field() {
            Field::Description => self.draft.description = text,
            Field::Note => self.draft.technical_note = text,
            _ => {}
        }
        self.ask_discard = false;
    }

    /// Autosave: the clip's whole logging when it differs from what was last sent.
    pub fn save_now(&mut self) -> Option<Request> {
        let i = self.csel;
        let row = self.clips.get(i)?;
        if row.saved == self.draft {
            return None;
        }
        let mut r = Request::new(RequestAction::LogClip).ok()?;
        (r.clip, r.log) = (row.id.clone(), self.draft.clone());
        self.clips[i].saved = self.draft.clone();
        let logged = self.clips.iter().filter(|c| c.saved.is_logged()).count() as i64;
        if let Some(m) = self.data.mags.get_mut(self.msel) {
            m.mag.logged = logged;
        }
        self.card_due = true;
        Some(r)
    }

    /// Leaving the clip (or the mag, or the screen): the open field is taken, the clip
    /// saved, and the mag card written if a save went out since it last was.
    pub fn leave_clip(&mut self) -> Vec<Request> {
        self.commit_edit();
        self.chooser = None;
        let mut out: Vec<Request> = self.save_now().into_iter().collect();
        if self.card_due {
            out.extend(self.mag_request(RequestAction::LogCard));
            self.card_due = false;
        }
        out
    }

    /// Select clip `i` (after leaving the one selected).
    pub fn select_clip(&mut self, i: usize) -> Vec<Request> {
        if i == self.csel || i >= self.clips.len() {
            return Vec::new();
        }
        let out = self.leave_clip();
        self.csel = i;
        self.draft = self.clips[i].saved.clone();
        self.entered = self.draft.clone();
        self.note = None;
        out
    }

    /// Select mag `i` (after leaving the clip): the requests to send, and the mag whose
    /// clips are read next.
    pub fn select_mag(&mut self, i: usize) -> (Vec<Request>, Option<String>) {
        if i == self.msel || i >= self.data.mags.len() {
            return (Vec::new(), None);
        }
        let out = self.leave_clip();
        self.msel = i;
        self.clips.clear();
        self.csel = 0;
        self.clips_of = self.data.mags[i].mag.id.clone();
        self.draft = ClipLog::default();
        self.entered = ClipLog::default();
        (out, Some(self.clips_of.clone()))
    }

    /// The next (`step` 1) or previous (-1) clip with no logging, from the selected one on.
    pub fn unlogged(&self, step: isize) -> Option<usize> {
        let n = self.clips.len() as isize;
        (1..n)
            .map(|k| (self.csel as isize + step * k).rem_euclid(n) as usize)
            .find(|&i| !self.clips[i].saved.is_logged())
    }

    /// The name list a field edits.
    fn names_mut(&mut self, f: Field) -> Option<&mut Vec<String>> {
        match f {
            Field::Tags => Some(&mut self.draft.tags),
            Field::CameraOperator => Some(&mut self.draft.camera_operators),
            Field::Director => Some(&mut self.draft.directors),
            _ => None,
        }
    }

    pub fn names(&self, f: Field) -> &[String] {
        match f {
            Field::Tags => &self.draft.tags,
            Field::CameraOperator => &self.draft.camera_operators,
            Field::Director => &self.draft.directors,
            _ => &[],
        }
    }

    /// Open the popup of the selected field (a name list or the shot type).
    pub fn open_chooser(&mut self) {
        let field = self.field();
        let sel = match (field, self.draft.shot_type) {
            (Field::Shot, Some(t)) => ShotType::ALL.iter().position(|&s| s == t).map_or(0, |p| p + 1),
            _ => 0,
        };
        self.chooser = Some(Chooser { field, query: TextInput::new("", NAME_MAX), sel });
    }

    /// The popup's lines: the shot types; or the names matching what was typed (those
    /// starting with it first), then `[create "…"]` when none is exactly it.
    pub fn choices(&self) -> Vec<Choice> {
        let Some(c) = &self.chooser else { return Vec::new() };
        if c.field == Field::Shot {
            return std::iter::once(None).chain(ShotType::ALL.iter().copied().map(Some)).map(Choice::Shot).collect();
        }
        let list = if c.field == Field::Tags { &self.data.tags } else { &self.data.people };
        let q = c.query.text().trim().to_lowercase();
        let mine = self.names(c.field);
        let added = |n: &str| if mine.iter().any(|m| m.eq_ignore_ascii_case(n)) { Added::Yes } else { Added::No };
        let mut hits: Vec<&String> = list.iter().filter(|n| n.to_lowercase().starts_with(&q)).collect();
        hits.extend(list.iter().filter(|n| !n.to_lowercase().starts_with(&q) && n.to_lowercase().contains(&q)));
        let mut out: Vec<Choice> = hits.into_iter().map(|n| Choice::Name(n.clone(), added(n))).collect();
        if !q.is_empty() && !list.iter().any(|n| n.to_lowercase() == q) {
            out.push(Choice::Create(c.query.text().trim().to_string()));
        }
        out
    }

    /// Enter in the popup: a name goes on the list (or off, when the clip has it), a new
    /// one is created, or the shot type is set. Then the clip is saved.
    pub fn pick(&mut self) -> Option<Request> {
        let choice = self.choices().get(self.chooser.as_ref()?.sel)?.clone();
        let field = self.chooser.as_ref()?.field;
        self.note = None;
        match choice {
            Choice::Shot(t) => {
                self.draft.shot_type = t;
                self.chooser = None;
            }
            Choice::Name(n, Added::Yes) => self.names_mut(field)?.retain(|m| !m.eq_ignore_ascii_case(&n)),
            Choice::Name(n, Added::No) => self.names_mut(field)?.push(n),
            Choice::Create(raw) => match clean_name(&raw) {
                Ok(n) => {
                    let list = if field == Field::Tags { &mut self.data.tags } else { &mut self.data.people };
                    list.push(n.clone());
                    list.sort_by_key(|a| a.to_lowercase());
                    self.names_mut(field)?.push(n);
                }
                Err(e) => {
                    self.note = Some(format!("{raw:?}: {e}"));
                    return None;
                }
            },
        }
        if let Some(c) = &mut self.chooser {
            c.query.set("");
            c.sel = 0;
        }
        self.save_now()
    }

    /// `Ctrl+Z`: the field goes back to what it was when the clip was selected.
    pub fn undo_field(&mut self) {
        let e = self.entered.clone();
        match self.field() {
            Field::Description => self.draft.description = e.description,
            Field::Tags => self.draft.tags = e.tags,
            Field::Rating => self.draft.rating = e.rating,
            Field::SlowMotion => self.draft.slow_motion = e.slow_motion,
            Field::Note => self.draft.technical_note = e.technical_note,
            Field::Shot => self.draft.shot_type = e.shot_type,
            Field::CameraOperator => self.draft.camera_operators = e.camera_operators,
            Field::Director => self.draft.directors = e.directors,
        }
    }

    /// The text field being typed starts from the field's value.
    pub fn open_edit(&mut self) {
        let text = match self.field() {
            Field::Description => &self.draft.description,
            Field::Note => &self.draft.technical_note,
            _ => return,
        };
        self.edit = Some(TextInput::new(text, TEXT_MAX));
    }

    /// The typed text differs from the field.
    pub fn edit_changed(&self) -> bool {
        let Some(t) = &self.edit else { return false };
        let now = if self.field() == Field::Note { &self.draft.technical_note } else { &self.draft.description };
        t.text().trim() != now
    }
}

impl App {
    /// Requests the Logging screen sent: tracked until serve answers.
    pub fn log_sent(&mut self, ids: Vec<String>) {
        let now = Instant::now();
        self.log.inflight.extend(ids.into_iter().map(|id| (id, now)));
        if !self.log.inflight.is_empty() {
            self.log.save = SaveState::Saving;
        }
    }

    /// serve answered some of them. A refusal is shown and the clips are read again (what
    /// serve has is what counts); when all are answered and `Esc` was pressed, the
    /// dashboard.
    pub fn log_answers(&mut self, answers: Vec<(String, Outcome)>) -> Option<Action> {
        self.log.inflight.retain(|(id, _)| !answers.iter().any(|(a, _)| a == id));
        if let Some((_, o)) = answers.iter().find(|(_, o)| !o.ok) {
            self.log.save = SaveState::Failed(format!("not saved: {}", o.message));
            self.log.leaving = false;
            return Some(Action::LogLoad);
        }
        if !self.log.inflight.is_empty() {
            return None;
        }
        if !matches!(self.log.save, SaveState::Failed(_)) {
            self.log.save = SaveState::Saved;
        }
        if self.log.leaving {
            self.log.leaving = false;
            self.screen = super::Screen::Dashboard;
            return Some(Action::Refresh);
        }
        Some(Action::LogLoad)
    }

    /// No answer in time: the saves stay queued in serve's spool.
    pub fn log_timed_out(&mut self, secs: u64) {
        self.log.inflight.clear();
        self.log.leaving = false;
        self.log.save = SaveState::Failed(format!("no answer from serve within {secs} s; the saves stay queued"));
    }
}

#[cfg(test)]
mod state_tests {
    use super::tests::*;
    use super::*;
    use crate::mag::store::LogMag;

    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn the_next_unlogged_clip_skips_the_logged_ones() {
        let mut a = logging();
        press(&mut a, &[ch(']')]);
        assert_eq!(a.log.csel, 2);
        press(&mut a, &[ch(']')]);
        assert_eq!(a.log.csel, 3);
        press(&mut a, &[ch(']')]);
        assert_eq!(a.log.csel, 2, "round to the first unlogged");
        press(&mut a, &[ch('[')]);
        assert_eq!(a.log.csel, 3);
    }

    #[test]
    fn another_mag_saves_this_one_and_reads_its_clips() {
        let mut a = logging();
        let other = LogMag {
            id: "cce28b9f-0000-4000-8000-0000000000a2".into(),
            folder: "20261130_b".into(),
            project_id: "p".into(),
            logged: 0,
            clips: 1,
            complete: true,
        };
        a.log.data.mags.push(MagRow { mag: other, project: "ACME".into() });
        press(&mut a, &[ch('3')]);
        // Back to the Mags pane; Down picks the next mag.
        a.log.pane = Pane::Mags;
        let acts = press(&mut a, &[key(KeyCode::Down)]);
        let [Action::LogSend(reqs, Some(mag))] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(reqs.iter().map(|r| r.action).collect::<Vec<_>>(), [RequestAction::LogCard]);
        assert_eq!(mag, "cce28b9f-0000-4000-8000-0000000000a2");
        assert!(a.log.clips.is_empty());
        // The other mag's clips arrive; the first mag's are ignored when late.
        a.log.set_clips(MAG, vec![clip_row(1, ClipLog::default())]);
        assert!(a.log.clips.is_empty());
        a.log.set_clips(mag, vec![clip_row(9, ClipLog::default())]);
        assert_eq!(a.log.clips.len(), 1);
    }
}
