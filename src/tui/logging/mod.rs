//! The Logging screen (PLAN.md D39, D60; docs/mockups/logging.md), on the server and on
//! clients: the mags above the selected mag's clips on the left; the mag's facts, the selected
//! clip's fields and the player's line on the right. On a photo the right side is its picture
//! over its fields (docs/mockups/logging-photos.md).
//!
//! Saving: a value is sent the moment it is set (`log-items`), for every marked clip or for
//! the selected one; the screen shows it at once and goes on while serve answers. The mag
//! card is written (`log-card`) when the logger leaves the clip, the mag or the screen. serve
//! applies them in the order sent (D2). The screen says what to do ([`Do`]); the server's TUI
//! (`tui::server::logging`) and the client's (`tui::client::logging`) each send and read in their own way.
//!
//! Files: this one (the state), `edit` (setting values, undo, the
//! carry-forward), `rows` (the list's rows, the bursts), `picker`, `import` (what an outside tool offers), `keys`, `player` (the player's pane), `view` (the screen), `form` (the clip's pane), `photo` (a photo's picture and pane), `tests`;
//! what it shows is read by `cliplog::view`.

use crate::claims::{Claim, Holder};
use crate::cliplog::recent::Recent;
use crate::cliplog::{ClipLog, Field, Held, Kind, Value};
use crate::projects::{Request, RequestAction};
use crate::tui::input::TextInput;
use crate::tui::picture::{Over, Picture};
use crate::tui::question::Question;
use std::collections::BTreeSet;

mod edit;
mod form;
mod import;
mod keys;
mod photo;
mod picker;
pub mod player;
mod rows;
pub mod view;
pub use crate::cliplog::view::{load, load_clips, ClipRow, LogData, MagClips, MagRow};
pub use picker::{Pick, Picker};
pub use view::{draw, help, keys_line, title};

#[cfg(test)]
pub(in crate::tui) mod tests;

/// Where the screen is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Place {
    /// On the server, which has no display for a player.
    #[default]
    Server,
    Client,
}

/// What a key asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// Send these in order and go on; then read the clips of the mag named, if one is.
    Send(Vec<Request>, Option<String>),
    /// Send these and wait for the answer.
    Submit(Vec<Request>),
    /// Ask first; on yes, as `Submit`.
    Confirm(Question),
    /// Send these, then back to the dashboard.
    Leave(Vec<Request>),
    /// To the player.
    Play(player::Press),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Mags,
    Clips,
    Mag,
    Form,
}

/// A text being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typing {
    Description,
    ClipNote,
    MagNote,
}

impl Typing {
    pub fn label(self) -> &'static str {
        match self {
            Typing::Description => "description",
            Typing::ClipNote | Typing::MagNote => "note",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub what: Typing,
    pub input: TextInput,
    /// What it held when it was opened.
    was: String,
}

/// What the next key answers, when it is not one of the screen's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Nothing,
    /// `r` was pressed: a digit is the rating.
    Rating,
    /// The last clip was logged: mark the mag complete?
    Complete,
    /// `Esc` in a changed text: keep or discard it?
    Discard,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SaveState {
    Saved,
    Saving,
    /// On this client, in its outbox: sent when the server answers.
    Kept,
    /// serve refused, or did not answer in time.
    Failed(String),
}

pub struct Logbook {
    pub place: Place,
    pub data: LogData,
    pub msel: usize,
    /// The selected mag's clips and notes (`open_of`: that mag's id). A clip's `saved` is
    /// what it holds with the values already sent.
    pub open: MagClips,
    pub open_of: String,
    pub csel: usize,
    /// The cursor is in an open burst: on one of its photos.
    inside: bool,
    /// The photo under the cursor fills the screen (`Space`).
    closer: bool,
    /// The selected photo's picture.
    pub picture: Picture,
    pub pane: Pane,
    /// The selected field of the clip's pane.
    pub field: Field,
    /// The marked clips' ids: the next value goes to all of them.
    pub marked: BTreeSet<String>,
    /// Every change since the mag was opened, the last one last (`Ctrl+Z`).
    undo: Vec<Change>,
    /// `n` went on to this mag: its first clip that is not logged is selected when they come.
    to_unlogged: bool,
    pub edit: Option<Edit>,
    pub picker: Option<Picker>,
    /// A whole mag's import being looked through (`i`).
    pub preview: Option<import::Preview>,
    pub ask: Ask,
    pub save: SaveState,
    /// Values were sent since the mag card was last written.
    pub card_due: bool,
    /// `Esc` pressed on the server: back to the dashboard once serve has answered.
    pub leaving: bool,
    /// What the last key could not do, or did.
    pub note: Option<String>,
    /// This logger's own id in a claim; empty while a client does not know it.
    pub me: String,
    /// The animals last picked on this computer.
    pub recent: Recent,
    /// The player beside the screen, on a client.
    pub deck: player::Deck,
}

/// One change: what each of its clips held before.
type Change = Vec<(String, Vec<Value>)>;

impl Default for Logbook {
    fn default() -> Self {
        Logbook {
            place: Place::default(),
            data: LogData::default(),
            msel: 0,
            open: MagClips::default(),
            open_of: String::new(),
            csel: 0,
            inside: false,
            closer: false,
            picture: Picture::default(),
            pane: Pane::Mags,
            field: Field::Type,
            marked: BTreeSet::new(),
            undo: Vec::new(),
            to_unlogged: false,
            edit: None,
            picker: None,
            preview: None,
            ask: Ask::Nothing,
            save: SaveState::Saved,
            card_due: false,
            leaving: false,
            note: None,
            me: String::new(),
            recent: Recent::default(),
            deck: player::Deck::default(),
        }
    }
}

impl Logbook {
    /// The screen as it opens.
    pub fn at(place: Place) -> Logbook {
        Logbook { place, ..Logbook::default() }
    }

    pub fn mag(&self) -> Option<&MagRow> {
        self.data.mags.get(self.msel)
    }

    /// The claim is this logger's own; `None` while a client cannot tell.
    pub fn is_mine(&self, c: &Claim) -> Option<bool> {
        if c.holder == Holder::here() {
            return Some(true);
        }
        (!self.me.is_empty()).then(|| c.holder.id == self.me)
    }

    /// Who else is logging the mag: a change of this logger's would be refused.
    pub fn taken(&self) -> Option<&Claim> {
        self.mag()?.claim.as_ref().filter(|c| self.is_mine(c) != Some(true))
    }

    pub fn clip(&self) -> Option<&ClipRow> {
        self.open.clips.get(self.csel)
    }

    /// What the mag open on the screen holds.
    pub fn held(&self) -> Held {
        let photos = self.open.clips.iter().filter(|c| c.photo.is_some()).count();
        Held::of(self.open.clips.len() as i64, photos as i64)
    }

    /// What the selected item is; the first of an empty list is a clip's.
    pub fn kind(&self) -> Kind {
        self.clip().map_or(Kind::Video, ClipRow::kind)
    }

    /// No text is being typed and no question or list is open: the shared keys work.
    pub fn at_rest(&self) -> bool {
        self.edit.is_none()
            && self.picker.is_none()
            && self.preview.is_none()
            && self.ask != Ask::Discard
            && !self.leaving
    }

    /// What the next value goes to: the marked ones of the kind under the cursor (a photo's
    /// keys are not a clip's), or what is under the cursor.
    pub fn targets(&self) -> Vec<&ClipRow> {
        let clips = &self.open.clips;
        if self.marked.is_empty() {
            return self.under_cursor().into_iter().map(|i| &clips[i]).collect();
        }
        clips.iter().filter(|c| self.marked.contains(&c.id) && c.kind() == self.kind()).collect()
    }

    /// The targets do not agree on this field.
    pub fn differs(&self, f: Field) -> bool {
        let of = self.targets();
        of.iter().any(|c| c.saved.value(f) != of[0].saved.value(f))
    }

    /// What the pane shows: the first target's logging, or the selected item's when all that
    /// is marked is of the other kind.
    pub fn shown(&self) -> ClipLog {
        self.targets().first().copied().or(self.clip()).map(|c| c.saved.clone()).unwrap_or_default()
    }

    /// Something is drawn over the screen's panes.
    fn is_covered(&self) -> bool {
        let boxed = |e: &Edit| e.what != Typing::Description || self.closer;
        self.picker.is_some()
            || self.preview.is_some()
            || matches!(self.ask, Ask::Complete | Ask::Discard)
            || self.edit.as_ref().is_some_and(boxed)
    }

    /// The picture's file for the next drawing; `over`: what else lies over the screen.
    pub fn show_picture(&mut self, file: Option<std::path::PathBuf>, over: Over) {
        let over = if self.is_covered() { Over::Something } else { over };
        self.picture.show(file.filter(|_| self.kind() == Kind::Photo), over);
    }

    /// New mag list and shared lists; the selection stays on the same mag.
    pub fn set_data(&mut self, d: LogData) {
        let id = self.mag().map(|m| m.mag.id.clone()).unwrap_or_else(|| self.open_of.clone());
        self.data = d;
        self.msel = self.data.mags.iter().position(|m| m.mag.id == id).unwrap_or(0);
    }

    /// The clips of `mag`, read from the database. The selection stays on the same clip.
    /// While values are on their way ([`Fresh::Behind`]) the screen is ahead of the database
    /// and keeps what it has.
    pub fn set_clips(&mut self, mag: &str, open: MagClips, fresh: Fresh) {
        if self.mag().is_some_and(|m| m.mag.id != mag) {
            return;
        }
        let same = self.open_of == mag;
        if same && fresh == Fresh::Behind && !self.open.clips.is_empty() {
            return;
        }
        let id = same.then(|| self.clip().map(|c| c.id.clone())).flatten();
        self.open_of = mag.to_string();
        self.open = open;
        let clips = &self.open.clips;
        let found = id.as_ref().is_some_and(|id| clips.iter().any(|c| c.id == *id));
        self.csel = match id {
            Some(id) => clips.iter().position(|c| c.id == id),
            None if self.to_unlogged => clips.iter().position(|c| !c.saved.is_logged()),
            None => None,
        }
        .unwrap_or(0);
        self.to_unlogged = false;
        (self.inside, self.closer) = (self.inside && found, self.closer && found);
        self.marked.retain(|id| self.open.clips.iter().any(|c| c.id == *id));
        self.count();
    }

    /// What was sent was refused: the undo steps are about values that are not there.
    pub fn forget_undo(&mut self) {
        self.undo.clear();
    }

    /// The mag's logged count, from the clips on the screen.
    fn count(&mut self) {
        let logged = self.logged() as i64;
        if let Some(m) = self.data.mags.get_mut(self.msel) {
            m.mag.logged = logged;
        }
    }

    pub fn logged(&self) -> usize {
        self.open.clips.iter().filter(|c| c.saved.is_logged()).count()
    }

    /// A request about the selected mag.
    fn mag_request(&self, action: RequestAction) -> Option<Request> {
        Request::on_mag(action, &self.mag()?.mag.id).ok()
    }

    /// Leaving the clip, the mag or the screen: the mag card is written when values were
    /// sent since it last was.
    fn leave_clip(&mut self) -> Vec<Request> {
        self.note = None;
        if !std::mem::take(&mut self.card_due) {
            return Vec::new();
        }
        self.mag_request(RequestAction::LogCard).into_iter().collect()
    }

    /// Select mag `i`: the requests to send, and the mag whose clips are read next.
    fn select_mag(&mut self, i: usize) -> (Vec<Request>, Option<String>) {
        if i == self.msel || i >= self.data.mags.len() {
            return (Vec::new(), None);
        }
        let out = self.leave_clip();
        self.msel = i;
        self.open = MagClips::default();
        (self.csel, self.inside, self.closer) = (0, false, false);
        self.marked.clear();
        self.undo.clear();
        self.to_unlogged = false;
        self.open_of = self.data.mags[i].mag.id.clone();
        (out, Some(self.open_of.clone()))
    }

    /// The next mag with clips to log, from the selected one on and round the end.
    fn next_unlogged_mag(&self) -> Option<usize> {
        let mags = &self.data.mags;
        let n = mags.len();
        (1..n).map(|k| (self.msel + k) % n).find(|&i| mags[i].mag.logged < mags[i].mag.clips)
    }

    /// A complete mag's logging changes: it says so until it is signed off again.
    fn edited(&mut self) {
        if let Some(m) = self.data.mags.get_mut(self.msel) {
            m.mag.edited = m.mag.complete;
        }
    }
}

/// How the clips read from the database stand to what the screen sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fresh {
    /// serve has answered everything.
    Current,
    /// Values are on their way.
    Behind,
}

#[cfg(test)]
mod unit {
    use super::tests::*;
    use super::*;

    #[test]
    fn the_same_mag_stays_selected_when_the_list_is_read_again() {
        let mut l = Logbook::at(Place::Client);
        let rows = |ids: &[&str]| ids.iter().map(|id| mag_row(id, id, 1)).collect();
        l.set_data(LogData { mags: rows(&[MAG, OTHER]), ..LogData::default() });
        l.msel = 1;
        l.set_data(LogData { mags: rows(&["new", MAG, OTHER]), ..LogData::default() });
        assert_eq!((l.place, l.mag().unwrap().mag.id.as_str()), (Place::Client, OTHER));
        // Late clips of another mag are not taken.
        l.set_clips(
            MAG,
            MagClips { clips: vec![clip_row(1, ClipLog::default())], ..MagClips::default() },
            Fresh::Current,
        );
        assert!(l.clip().is_none());
    }
}
