//! The server's Library screen (PLAN.md "Library module"; docs/mockups/library.md):
//! Projects → Mags → Clips → the Player and the export list. The export list is the export
//! card: `a` adds the selected clip (the first `a` asks for the export's name, and serve
//! creates it), `e` starts the export (serve asks the Zmag manager to pull its cold mags).
//! Every change is a request to serve; the screen reads the database again when serve
//! answers.
//!
//! Files: this one (the state), `keys`, `view`, `data` (what it reads), `tests`.

use super::{Action, App, Request, RequestAction};
use crate::library::store::{ColdPull, ExportClip};
use crate::mag::store::{MagState, MagStatus};
use crate::projects::store::Project;
use crate::tui::input::TextInput;

mod data;
mod keys;
mod view;
pub use data::load;
pub use view::draw;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Projects,
    Mags,
    Clips,
    Export,
}

/// A clip in the Clips pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRow {
    pub id: String,
    pub rel: String,
}

/// The export being built, as the database has it.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportView {
    pub id: String,
    pub name: String,
    pub project_id: String,
    pub started: String,
    pub clips: Vec<ExportClip>,
    pub pulls: Vec<ColdPull>,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    pub projects: Vec<Project>,
    pub psel: usize,
    pub mags: Vec<MagState>,
    pub msel: usize,
    pub clips: Vec<ClipRow>,
    pub csel: usize,
    pub pane: Option<Pane>,
    /// The export this screen builds (its id once `a` named it).
    pub export_id: String,
    pub export: Option<ExportView>,
    /// The first `a`: the export's name being typed, and the clip it adds.
    pub naming: Option<TextInput>,
    pub naming_clip: String,
    /// Why the name was not taken, or a key's refusal.
    pub note: Option<String>,
    pub error: Option<String>,
}

/// The ids of what is selected, so a reload keeps the selection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selected {
    pub project: String,
    pub mag: String,
    pub clip: String,
}

impl Library {
    pub fn pane(&self) -> Pane {
        self.pane.unwrap_or(Pane::Projects)
    }

    pub fn project(&self) -> Option<&Project> {
        self.projects.get(self.psel)
    }

    pub fn mag(&self) -> Option<&MagState> {
        self.mags.get(self.msel)
    }

    pub fn clip(&self) -> Option<&ClipRow> {
        self.clips.get(self.csel)
    }

    pub fn selected(&self) -> Selected {
        Selected {
            project: self.project().map(|p| p.id.clone()).unwrap_or_default(),
            mag: self.mag().map(|m| m.id.clone()).unwrap_or_default(),
            clip: self.clip().map(|c| c.id.clone()).unwrap_or_default(),
        }
    }

    /// The clip is on the export list.
    pub fn listed(&self, clip: &str) -> bool {
        self.export.as_ref().is_some_and(|e| e.clips.iter().any(|c| c.clip_id == clip))
    }

    /// Clips on the export list by their mag's state: (warm, cold, pulling).
    pub fn strip(&self) -> (usize, usize, usize) {
        let clips = self.export.as_ref().map(|e| e.clips.as_slice()).unwrap_or_default();
        let n = |s: MagStatus| clips.iter().filter(|c| c.mag_status == s).count();
        (n(MagStatus::Online), n(MagStatus::Cold), n(MagStatus::Pulling))
    }

    fn request(&self, action: RequestAction) -> Option<Request> {
        let mut r = Request::new(action).ok()?;
        r.export = self.export_id.clone();
        Some(r)
    }

    /// `a`: the selected clip onto the export; the first time, ask for the export's name.
    pub fn add(&mut self) -> Option<Action> {
        let clip = self.clip()?.clone();
        self.note = None;
        if self.listed(&clip.id) {
            self.note = Some(format!("{} is on the export list already", clip.rel));
            return None;
        }
        let Some(e) = &self.export else {
            self.naming = Some(TextInput::new("", crate::library::NAME_MAX));
            self.naming_clip = clip.id;
            return None;
        };
        if self.project().is_some_and(|p| p.id != e.project_id) {
            self.note = Some(format!("{} is an export of another project", e.name));
            return None;
        }
        let mut r = self.request(RequestAction::ExportAdd)?;
        r.clip = clip.id;
        Some(Action::Submit(vec![r]))
    }

    /// Enter on the name: serve creates the export, then adds the clip.
    pub fn name_entered(&mut self) -> Option<Action> {
        let name = self.naming.as_ref()?.text().trim().to_string();
        if let Err(e) = crate::library::check_name(&name) {
            self.note = Some(e);
            return None;
        }
        let project = self.project()?.id.clone();
        self.export_id = crate::util::uuid_v4().ok()?;
        let mut create = self.request(RequestAction::ExportCreate)?;
        (create.name, create.project) = (name, project);
        let mut add = self.request(RequestAction::ExportAdd)?;
        add.clip = std::mem::take(&mut self.naming_clip);
        self.naming = None;
        self.note = None;
        Some(Action::Submit(vec![create, add]))
    }

    /// `e`: start the export.
    pub fn start(&mut self) -> Option<Action> {
        if self.export.is_none() {
            self.note = Some("nothing to export yet: a adds the selected clip".into());
            return None;
        }
        Some(Action::Submit(vec![self.request(RequestAction::ExportStart)?]))
    }
}

impl App {
    /// The Library screen opened from the dashboard: a fresh screen, read from the database.
    pub fn open_library(&mut self) -> Action {
        self.screen = super::Screen::Library;
        self.lib = Library::default();
        Action::LibLoad
    }
}

#[cfg(test)]
mod state_tests {
    use super::tests::*;
    use super::*;

    #[test]
    fn the_first_add_asks_for_a_name_then_creates_the_export_and_adds_the_clip() {
        let mut a = library();
        a.lib.csel = 1;
        assert_eq!(a.lib.add(), None);
        assert!(a.lib.naming.is_some());
        a.lib.naming.as_mut().unwrap().set("has space");
        assert_eq!(a.lib.name_entered(), None);
        assert!(a.lib.note.as_deref().unwrap().contains("' '"), "{:?}", a.lib.note);
        a.lib.naming.as_mut().unwrap().set("Bamba-Cutaways");
        let Some(Action::Submit(reqs)) = a.lib.name_entered() else { panic!("no requests") };
        assert_eq!(
            reqs.iter().map(|r| r.action).collect::<Vec<_>>(),
            [RequestAction::ExportCreate, RequestAction::ExportAdd]
        );
        assert_eq!((reqs[0].name.as_str(), reqs[0].project.as_str()), ("Bamba-Cutaways", P));
        assert!(crate::util::uuid_ok(&reqs[0].export) && reqs[1].export == reqs[0].export);
        assert_eq!(reqs[1].clip, clip_id(2));
        assert!(a.lib.naming.is_none() && a.lib.export_id == reqs[0].export);
    }

    #[test]
    fn later_adds_go_to_the_export_once_and_for_its_project_only() {
        let mut a = library();
        with_export(&mut a);
        let Some(Action::Submit(reqs)) = a.lib.add() else { panic!("no add") };
        assert_eq!(
            (reqs[0].action, reqs[0].export.as_str(), reqs[0].clip.clone()),
            (RequestAction::ExportAdd, X, clip_id(1))
        );
        a.lib.csel = 1;
        assert_eq!(a.lib.add(), None);
        assert!(a.lib.note.as_deref().unwrap().contains("already"));
        (a.lib.psel, a.lib.csel) = (1, 0);
        assert_eq!(a.lib.add(), None);
        assert!(a.lib.note.as_deref().unwrap().contains("another project"));
    }

    #[test]
    fn export_needs_a_list_and_the_strip_counts_its_clips() {
        let mut a = library();
        assert_eq!(a.lib.start(), None);
        assert!(a.lib.note.as_deref().unwrap().contains("nothing to export"));
        assert_eq!(a.lib.strip(), (0, 0, 0));
        with_export(&mut a);
        assert_eq!(a.lib.strip(), (1, 1, 0));
        let Some(Action::Submit(reqs)) = a.lib.start() else { panic!("no start") };
        assert_eq!((reqs[0].action, reqs[0].export.as_str()), (RequestAction::ExportStart, X));
    }
}
