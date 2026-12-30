//! The Library screen (PLAN.md D35, "The basic Library"; docs/mockups/library.md): Projects
//! (Unassigned, open, closed) → Mags (each with its frame rates, logged count and state) →
//! Clips, read-only → the selected mag's details. `e` exports the selected mag and `E` every
//! mag of the project, whole, into a folder in the bins the admin names (serve creates it
//! and queues the copies). Every change is a request to serve.
//!
//! This module holds the state and its keys' effects, reads it from the server's database
//! ([`load`]), and draws the panes ([`view`]). The client's Library went with D35.

use crate::library::rows::LibProject;
use crate::library::source::MagDetail;
use crate::mag::store::{MagState, MagStatus, ProjectMag};
use crate::projects::Request;
use crate::tui::input::TextInput;
use crate::tui::nav;
use crate::tui::projects::titled;
use crate::tui::question::Question;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::collections::{BTreeMap, BTreeSet};

mod back;
mod load;
pub mod view;
pub use back::Back;
pub use load::{load, LoadAsk, Loaded};
pub use view::draw;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Projects,
    Mags,
    Clips,
    Details,
}

const PANES: [Pane; 4] = [Pane::Projects, Pane::Mags, Pane::Clips, Pane::Details];

/// A clip in the Clips pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRow {
    pub id: String,
    pub rel: String,
}

/// `e` / `E`: the export's name being typed, and the mags it gets.
#[derive(Debug, Clone)]
pub struct Naming {
    pub input: TextInput,
    pub mags: Vec<String>,
    /// What is exported, for the prompt: a mag's name, or `every mag of <project>`.
    pub what: String,
}

/// `/`: the basic search (D35). While it is open the Mags pane lists the mags it found.
#[derive(Debug, Clone)]
pub struct Search {
    pub input: TextInput,
    /// The words are being typed; Enter runs the search.
    pub typing: bool,
    pub hits: Vec<crate::library::search::Hit>,
    pub sel: usize,
}

/// `m` or `c`: what the project popup does with the mag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Move,
    Copy,
}

/// `m` / `c`: the project popup (PLAN.md D7): open real projects and Unassigned, with a
/// filter box.
#[derive(Debug, Clone)]
pub struct Picker {
    pub sort: Sort,
    /// The mags it is about: the marked ones, or the selected one.
    pub mags: Vec<String>,
    /// The mag's name, or how many, for the question.
    pub name: String,
    /// The project it is browsed in (a move takes it out of this one).
    pub from: String,
    pub filter: TextInput,
    pub sel: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    pub projects: Vec<LibProject>,
    /// How many mags each project holds.
    pub counts: std::collections::BTreeMap<String, i64>,
    pub psel: usize,
    pub mags: Vec<MagState>,
    /// Cold mags whose folder is still on the server ("warm & cold"), by id.
    pub hot: BTreeSet<String>,
    /// Online mags whose folder is not on the server, by id.
    pub missing: BTreeSet<String>,
    /// Each mag's display name in the project (PLAN.md D1, D2), by id; the folder without one.
    pub names: BTreeMap<String, String>,
    /// Each mag's number, day, camera, frame rates and logged count in the project, by id.
    pub facts: BTreeMap<String, ProjectMag>,
    /// The mags asked back from a zmag, by id.
    pub pulls: BTreeMap<String, crate::library::store::OpenPull>,
    pub msel: usize,
    /// The marked mags of the project, by id (PLAN.md D7): `e`, `m`, `c`, `u` and `z` act on
    /// them; none marked, on the selected mag (`z`: the project).
    pub marked: BTreeSet<String>,
    /// The selected mag's record, size and exports (the Details pane).
    pub detail: Option<MagDetail>,
    pub clips: Vec<ClipRow>,
    pub csel: usize,
    pub pane: Option<Pane>,
    /// Every export's name and project: a name typed again adds to that export.
    pub exports: Vec<crate::library::ExportName>,
    pub naming: Option<Naming>,
    pub search: Option<Search>,
    pub picker: Option<Picker>,
    /// Why the name was not taken, or a key's refusal.
    pub note: Option<String>,
    pub error: Option<String>,
    /// What the next read selects (the Export bins browser opens an export's project);
    /// otherwise the read keeps the selection.
    pub select: Option<Selected>,
}

/// The ids of what is selected, so a reload keeps the selection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selected {
    pub project: String,
    pub mag: String,
    pub clip: String,
}

/// Where `id` is in the list; `or` when it is not there (clamped to the list).
pub fn at<'a>(ids: impl Iterator<Item = &'a String>, id: &str, or: usize) -> usize {
    let ids: Vec<&String> = ids.collect();
    ids.iter().position(|i| *i == id).unwrap_or(or).min(ids.len().saturating_sub(1))
}

impl Library {
    pub fn pane(&self) -> Pane {
        self.pane.unwrap_or(Pane::Projects)
    }

    pub fn project(&self) -> Option<&LibProject> {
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

    /// What the next read selects: `select` once, otherwise what is selected now.
    pub fn keep(&mut self) -> Selected {
        self.select.take().unwrap_or_else(|| self.selected())
    }

    /// The mag Clips and Details show: the highlighted mag found while the search lists
    /// them, otherwise the selected mag; with its name.
    pub fn shown(&self) -> Option<(MagState, String)> {
        if let Some(s) = self.search.as_ref().filter(|s| !s.typing) {
            // Nothing found: no mag.
            let h = s.hits.get(s.sel)?;
            let m = MagState { id: h.mag_id.clone(), folder: h.folder.clone(), status: h.status };
            return Some((m, h.name.clone()));
        }
        self.mag().map(|m| (m.clone(), self.name_of(m)))
    }

    /// No popup of the screen is open: it reads again by itself with the screen's refresh,
    /// so an export's state follows and an export made in another TUI shows.
    pub fn rereads(&self) -> bool {
        let typing = self.search.as_ref().is_some_and(|s| s.typing);
        self.naming.is_none() && self.picker.is_none() && !typing
    }

    /// A mag's name in the project; its folder without one.
    pub fn name_of(&self, m: &MagState) -> String {
        self.names.get(&m.id).unwrap_or(&m.folder).clone()
    }

    /// The project's mags by their state on the server: (warm, cold, pulling).
    /// A mag whose folder is gone is not warm: the last number.
    pub fn strip(&self) -> [usize; 4] {
        let n = |s: MagStatus| self.mags.iter().filter(|m| m.status == s).count();
        let online = self.mags.iter().filter(|m| m.status == MagStatus::Online);
        let missing = online.filter(|m| self.missing.contains(&m.id)).count();
        [n(MagStatus::Online) - missing, n(MagStatus::Cold), n(MagStatus::Pulling), missing]
    }

    /// `Space`: mark the selected mag, or take its mark away.
    pub fn mark(&mut self) {
        let Some(id) = self.mag().map(|m| m.id.clone()) else { return };
        if !self.marked.remove(&id) {
            self.marked.insert(id);
        }
        self.note = None;
    }

    /// `Shift+↑` / `Shift+↓`: mark the selected mag and the next one moved to. `true`:
    /// another mag is selected.
    pub fn mark_on(&mut self, d: i32) -> bool {
        self.marked.extend(self.mag().map(|m| m.id.clone()));
        let moved = self.move_sel(d);
        self.marked.extend(self.mag().map(|m| m.id.clone()));
        moved
    }

    /// The marked mags, in the list's order.
    pub fn marks(&self) -> Vec<String> {
        self.mags.iter().filter(|m| self.marked.contains(&m.id)).map(|m| m.id.clone()).collect()
    }

    /// The mags a key acts on, with their name: the marked ones (`4 mags`), or the selected
    /// one. Empty: the project has none.
    pub(super) fn acted_on(&self) -> (Vec<String>, String) {
        let marks = self.marks();
        match (marks.as_slice(), self.mag()) {
            ([], None) => (marks, String::new()),
            ([], Some(m)) => (vec![m.id.clone()], self.name_of(m)),
            ([one], _) => {
                let name = self.mags.iter().find(|m| m.id == *one).map(|m| self.name_of(m));
                (marks.clone(), name.unwrap_or_default())
            }
            (all, _) => {
                let name = format!("{} mags", all.len());
                (marks, name)
            }
        }
    }

    /// `e`: export the marked mags, or the selected one; the prompt offers its name (for
    /// several, the project's).
    pub fn export_mag(&mut self) {
        let (mags, what) = self.acted_on();
        let offer = match (mags.len(), self.project()) {
            (0, _) | (_, None) => {
                self.note = Some("no mag to export".into());
                return;
            }
            (1, _) => what.clone(),
            (_, Some(p)) => p.name.clone(),
        };
        self.ask_name(mags, &offer, what);
    }

    /// `E`: export every mag of the project; the prompt offers the project's name.
    pub fn export_project(&mut self) {
        let Some(p) = self.project() else { return };
        if self.mags.is_empty() {
            self.note = Some(format!("{} has no mags to export", p.label()));
            return;
        }
        let (name, what) = (p.name.clone(), format!("every mag of {} ({})", p.label(), self.mags.len()));
        self.ask_name(self.mags.iter().map(|m| m.id.clone()).collect(), &name, what);
    }

    fn ask_name(&mut self, mags: Vec<String>, offer: &str, what: String) {
        let mut input = TextInput::new("", crate::library::NAME_MAX);
        input.set(&crate::library::suggest_name(offer));
        self.naming = Some(Naming { input, mags, what });
        self.note = None;
    }

    /// This project's exports, by name (the name prompt offers them).
    pub fn project_exports(&self) -> Vec<&crate::library::ExportName> {
        let project = self.project().map(|p| p.id.as_str()).unwrap_or_default();
        self.exports.iter().filter(|e| e.project_id == project).collect()
    }

    /// Enter on the name: an export of this project by that name gets the mags (a mag on it
    /// already is checked and copied again if it must be); a new name is created by serve,
    /// then gets them. A name another project's export has is refused here, so nothing is
    /// sent.
    pub fn name_entered(&mut self) -> Option<Vec<Request>> {
        let n = self.naming.as_ref()?;
        let name = n.input.text().trim().to_string();
        if let Err(e) = crate::library::check_name(&name) {
            self.note = Some(e);
            return None;
        }
        let project = self.project()?.id.clone();
        let taken = self.exports.iter().find(|e| e.name == name).map(|e| (e.id.clone(), e.project_id == project));
        let mut reqs = Vec::new();
        let export = match taken {
            Some((_, false)) => {
                self.note = Some("another project's export has that name; pick another".into());
                return None;
            }
            Some((id, true)) => id,
            None => {
                let id = crate::util::uuid_v4().ok()?;
                reqs.push(Request::export_create(&id, &project, &name).ok()?);
                id
            }
        };
        let (first, also) = n.mags.split_first()?;
        reqs.push(Request::export_add(&export, first).ok()?.with_mags(also));
        self.naming = None;
        self.note = None;
        Some(reqs)
    }

    /// `m` / `c`: the project popup for the marked mags, or the selected one.
    pub fn pick(&mut self, sort: Sort) {
        let (mags, name) = self.acted_on();
        let name = crate::mag::shown::on_screen(&name);
        let from = match self.project() {
            Some(p) if !mags.is_empty() => p.id.clone(),
            _ => {
                self.note = Some("no mag to sort".into());
                return;
            }
        };
        self.picker = Some(Picker { sort, mags, name, from, filter: TextInput::new("", 40), sel: 0 });
        self.note = None;
    }

    /// The projects the popup offers: open, real or Unassigned, not the one browsed, whose
    /// name holds the filter (any case).
    pub fn targets(&self) -> Vec<&LibProject> {
        let Some(p) = &self.picker else { return Vec::new() };
        let f = p.filter.text().trim().to_lowercase();
        self.projects
            .iter()
            .filter(|t| t.status == crate::projects::store::ProjectStatus::Open)
            .filter(|t| t.kind != crate::projects::Kind::Temp && t.id != p.from)
            .filter(|t| titled(t).to_lowercase().contains(&f.replace('_', " ")))
            .collect()
    }

    /// A key in the project popup: typing filters, ↑↓ pick, Esc closes. Enter gives the
    /// question and its request (the popup closes).
    pub fn picker_key(&mut self, k: KeyEvent) -> Option<Question> {
        let n = self.targets().len();
        let p = self.picker.as_mut()?;
        match k.code {
            KeyCode::Esc => self.picker = None,
            c if nav::moves_beside_text(c) => p.sel = nav::step(c, p.sel, n),
            KeyCode::Enter => {
                let p = p.clone();
                let to = self.targets().get(p.sel).map(|t| (t.id.clone(), titled(t)))?;
                let from = self.projects.iter().find(|x| x.id == p.from).map(titled).unwrap_or_default();
                self.picker = None;
                let (mag, also) = p.mags.split_first()?;
                let stays = if also.is_empty() { "It stays in" } else { "They stay in" };
                let joins = if also.is_empty() { "joins" } else { "join" };
                return Some(match p.sort {
                    Sort::Move => Question {
                        text: vec![format!("Move {} from {from} to {}?", p.name, to.1)],
                        yes: if also.is_empty() { "move it" } else { "move them" },
                        reqs: vec![Request::mag_move(mag, &p.from, &to.0).ok()?.with_mags(also)],
                    },
                    Sort::Copy => Question {
                        text: vec![
                            format!("Copy {} to {}?", p.name, to.1),
                            format!("{stays} {from} and also {joins} {}.", to.1),
                        ],
                        yes: if also.is_empty() { "copy it" } else { "copy them" },
                        reqs: vec![Request::mag_copy(mag, &to.0).ok()?.with_mags(also)],
                    },
                });
            }
            _ => {
                p.filter.key(&k);
                p.sel = 0;
            }
        }
        None
    }

    /// `u`: the question to remove the marked mags, or the selected one, from the project
    /// browsed, and its request.
    pub fn remove_ask(&mut self) -> Option<Question> {
        let (mags, name) = self.acted_on();
        let name = crate::mag::shown::on_screen(&name);
        let (Some(p), Some((mag, also))) = (self.project(), mags.split_first()) else {
            self.note = Some("no mag to remove".into());
            return None;
        };
        let theirs: Vec<&str> = self.project_exports().iter().map(|e| e.name.as_str()).collect();
        // Known for the mag whose details are read.
        let on = self
            .detail
            .as_ref()
            .filter(|d| also.is_empty() && d.mag.id == *mag)
            .map(|d| d.exports.iter().filter(|x| theirs.contains(&x.name.as_str())).count());
        let copies = match on {
            Some(n) => format!("It is on {n} of this project's exports (their copies stay)."),
            None => "Copies on this project's exports stay.".into(),
        };
        let text = vec![
            format!("Remove {name} from {}?", titled(p)),
            copies,
            "A mag whose last project goes is in Unsorted.".into(),
        ];
        let yes = if also.is_empty() { "remove it" } else { "remove them" };
        Some(Question { text, yes, reqs: vec![Request::mag_remove(mag, &p.id).ok()?.with_mags(also)] })
    }

    /// `/`: type the search's words (the last ones kept).
    pub fn search_open(&mut self) {
        let input = self.search.take().map(|s| s.input).unwrap_or_else(|| TextInput::new("", 80));
        self.search = Some(Search { input, typing: true, hits: Vec::new(), sel: 0 });
        self.note = None;
    }

    /// A key while the search is open. `Some(true)`: read again (run the search, or open
    /// the mag found in its project); `Some(false)`: the key was the search's; `None`: it
    /// closed.
    pub fn search_key(&mut self, k: KeyEvent) -> Option<bool> {
        let s = self.search.as_mut()?;
        match (s.typing, k.code) {
            (_, KeyCode::Esc) => {
                self.search = None;
                return None;
            }
            (true, KeyCode::Enter) if crate::library::search::words(s.input.text()).is_empty() => {}
            (true, KeyCode::Enter) => {
                s.typing = false;
                return Some(true);
            }
            (true, _) => {
                s.input.key(&k);
            }
            (false, KeyCode::Char('/')) => s.typing = true,
            // Another mag found: Clips and Details follow it.
            (false, c) if nav::moves(c) => {
                let to = nav::step(c, s.sel, s.hits.len());
                let moved = to != s.sel;
                s.sel = to;
                return Some(moved);
            }
            (false, KeyCode::Enter) => {
                let h = s.hits.get(s.sel)?.clone();
                self.search = None;
                self.select = Some(Selected { project: h.project_id, mag: h.mag_id, clip: String::new() });
                self.pane = Some(Pane::Mags);
                return Some(true);
            }
            _ => {}
        }
        Some(false)
    }

    /// Tab / Shift-Tab, Left / Right, Enter: the next or previous pane, round.
    pub fn step_pane(&mut self, d: i32) {
        self.pane = Some(crate::tui::input::cycle_in(&PANES, self.pane(), d));
    }

    /// Up / Down in the pane. `true`: another project or mag is selected, so its lists are
    /// read again.
    pub fn move_sel(&mut self, d: i32) -> bool {
        let step = |at: usize, len: usize| nav::go(at, d, len);
        self.note = None;
        match self.pane() {
            Pane::Projects => {
                let i = step(self.psel, self.projects.len());
                let moved = i != self.psel;
                if moved {
                    (self.psel, self.msel, self.csel) = (i, 0, 0);
                    self.mags.clear();
                    self.marked.clear();
                    self.clips.clear();
                    self.detail = None;
                }
                moved
            }
            Pane::Mags => {
                let i = step(self.msel, self.mags.len());
                let moved = i != self.msel;
                if moved {
                    (self.msel, self.csel) = (i, 0);
                    self.clips.clear();
                    self.detail = None;
                }
                moved
            }
            Pane::Clips => {
                self.csel = step(self.csel, self.clips.len());
                false
            }
            Pane::Details => false,
        }
    }

    /// A key while the export's name is typed: Enter sends (unless `waiting` for serve's
    /// answer to an earlier request), Esc gives up.
    pub fn name_key(&mut self, k: KeyEvent, waiting: Waiting) -> Option<Vec<Request>> {
        match k.code {
            KeyCode::Esc => {
                self.naming = None;
                self.note = None;
            }
            KeyCode::Enter if waiting == Waiting::Yes => {}
            KeyCode::Enter => return self.name_entered(),
            _ => {
                self.naming.as_mut()?.input.key(&k);
            }
        }
        None
    }
}

/// Whether a request is still on its way to serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    Yes,
    No,
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! The screen on two projects, the first with a warm and a cold mag and three clips of
    //! the warm one.
    use super::*;
    use crate::projects::store::{Kind, ProjectStatus};

    pub const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    pub const WARM: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    pub const COLD: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    pub const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    pub fn clip_id(n: u8) -> String {
        format!("cce28b9f-0000-4000-8000-0000000000d{n}")
    }

    fn project(id: &str, name: &str, status: ProjectStatus) -> LibProject {
        LibProject { id: id.into(), name: name.into(), kind: Kind::Real, status }
    }

    fn facts(id: &str, folder: &str, number: i64, fps: &[&str], logged: i64, clips: i64) -> ProjectMag {
        ProjectMag {
            id: id.into(),
            folder: folder.into(),
            number,
            shoot_date: "2025-05-17".into(),
            camera_profile_id: Some("sony-fx6".into()),
            mixed_cameras: false,
            status: MagStatus::Online,
            fps: fps.iter().map(|f| f.to_string()).collect(),
            logged,
            clips,
            photos: 0,
        }
    }

    /// Bamba (open) and Karoo (closed); Bamba's warm and cold mags; the warm mag's clips.
    pub fn fill(l: &mut Library) {
        l.projects = vec![
            project(P, "Bamba_Cutaways", ProjectStatus::Open),
            project("cce28b9f-0000-4000-8000-0000000000a2", "Karoo", ProjectStatus::Closed),
        ];
        l.counts = [(P.to_string(), 2)].into();
        l.mags = vec![
            MagState { id: WARM.into(), folder: "20250517_0cd8e1".into(), status: MagStatus::Online },
            MagState { id: COLD.into(), folder: "20250412_55d0aa".into(), status: MagStatus::Cold },
        ];
        l.facts = [
            (WARM.to_string(), facts(WARM, "20250517_0cd8e1", 1, &["25", "50"], 2, 3)),
            (COLD.to_string(), facts(COLD, "20250412_55d0aa", 2, &["25"], 0, 9)),
        ]
        .into();
        l.clips = (1..=3).map(|n| ClipRow { id: clip_id(n), rel: format!("A001_C00{n}.mov") }).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::projects::store::ProjectStatus;
    use crate::projects::RequestAction;

    fn library() -> Library {
        let mut l = Library::default();
        fill(&mut l);
        l
    }

    fn actions(reqs: &[Request]) -> Vec<RequestAction> {
        reqs.iter().map(|r| r.action).collect()
    }

    #[test]
    fn e_offers_the_mags_name_then_creates_the_export_and_adds_the_mag() {
        let mut l = library();
        l.names.insert(WARM.into(), "2025_05_17_Bamba Cutaways_FX6_Mag01".into());
        l.export_mag();
        let n = l.naming.as_mut().unwrap();
        assert_eq!(n.input.text(), "2025_05_17_Bamba-Cutaways_FX6_Mag01", "offered, in a form the bins take");
        n.input.set("has space");
        assert_eq!(l.name_entered(), None);
        assert!(l.note.as_deref().unwrap().contains("' '"), "{:?}", l.note);
        l.naming.as_mut().unwrap().input.set("Bamba-Cutaways");
        let reqs = l.name_entered().unwrap();
        assert_eq!(actions(&reqs), [RequestAction::ExportCreate, RequestAction::ExportAdd]);
        let (create, add) = (reqs[0].library().unwrap(), reqs[1].library().unwrap());
        assert_eq!((create.name.as_str(), create.project.as_str()), ("Bamba-Cutaways", P));
        assert!(crate::util::uuid_ok(&create.export) && add.export == create.export);
        assert_eq!(add.mag, WARM, "the selected mag, whole");
        assert!(l.naming.is_none());
    }

    #[test]
    fn big_e_offers_the_projects_name_and_adds_every_mag() {
        let mut l = library();
        l.export_project();
        assert_eq!(l.naming.as_ref().unwrap().input.text(), "Bamba_Cutaways");
        assert!(l.naming.as_ref().unwrap().what.contains("every mag of Bamba_Cutaways (2)"));
        let reqs = l.name_entered().unwrap();
        assert_eq!(actions(&reqs), [RequestAction::ExportCreate, RequestAction::ExportAdd], "one request adds all");
        let mags: Vec<&str> = reqs[1].library().unwrap().mags().map(String::as_str).collect();
        assert_eq!(mags, [WARM, COLD]);
        l.mags.clear();
        l.export_project();
        assert!(l.naming.is_none() && l.note.as_deref().unwrap().contains("no mags"));
    }

    #[test]
    fn a_name_typed_again_adds_to_this_projects_export_and_another_projects_is_refused() {
        let mut l = library();
        let name = |id: &str, n: &str, p: &str| crate::library::ExportName {
            id: id.into(),
            name: n.into(),
            project_id: p.into(),
            removed: false,
        };
        l.exports =
            vec![name(X, "Bamba-Cutaways", P), name("other", "Karoo-Sel", "cce28b9f-0000-4000-8000-0000000000a2")];
        assert_eq!(l.project_exports(), [&l.exports[0]]);
        l.msel = 1;
        l.export_mag();
        l.naming.as_mut().unwrap().input.set("Karoo-Sel");
        assert_eq!(l.name_entered(), None, "nothing is sent");
        assert!(l.note.as_deref().unwrap().contains("another project"), "{:?}", l.note);
        l.naming.as_mut().unwrap().input.set("Bamba-Cutaways");
        let reqs = l.name_entered().unwrap();
        assert_eq!(actions(&reqs), [RequestAction::ExportAdd], "no create");
        assert_eq!((reqs[0].library().unwrap().export.as_str(), reqs[0].library().unwrap().mag.as_str()), (X, COLD));
    }

    #[test]
    fn a_search_is_typed_run_with_enter_and_opens_the_mag_found_in_its_project() {
        use ratatui::crossterm::event::KeyModifiers;
        let k = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
        let mut l = library();
        l.search_open();
        assert_eq!(l.search_key(k(KeyCode::Enter)), Some(false), "no words: nothing to run");
        for c in "lion".chars() {
            assert_eq!(l.search_key(k(KeyCode::Char(c))), Some(false));
        }
        assert_eq!(l.search_key(k(KeyCode::Enter)), Some(true), "run");
        assert_eq!(l.load_ask().search.as_deref(), Some("lion"));
        let hit = |mag: &str| crate::library::search::Hit {
            mag_id: mag.into(),
            folder: String::new(),
            status: MagStatus::Online,
            name: String::new(),
            project_id: "cce28b9f-0000-4000-8000-0000000000a2".into(),
            matched: 1,
            held: crate::cliplog::Held::of(2, 0),
        };
        l.search.as_mut().unwrap().hits = vec![hit(WARM), hit(COLD)];
        assert_eq!(l.shown().unwrap().0.id, WARM, "Clips and Details show the highlighted mag found");
        assert_eq!(l.search_key(k(KeyCode::Down)), Some(true), "another one: read again");
        assert_eq!(l.load_ask().hit, 1);
        assert_eq!(l.shown().unwrap().0.id, COLD);
        assert_eq!(l.search_key(k(KeyCode::Down)), Some(false), "the last: nothing to read");
        let found = std::mem::take(&mut l.search.as_mut().unwrap().hits);
        assert_eq!(l.shown(), None, "nothing found: no mag shown");
        l.search.as_mut().unwrap().hits = found;
        assert_eq!(l.search_key(k(KeyCode::Enter)), Some(true), "open");
        assert!(l.search.is_none() && l.pane() == Pane::Mags);
        assert_eq!(
            l.keep(),
            Selected { project: "cce28b9f-0000-4000-8000-0000000000a2".into(), mag: COLD.into(), clip: String::new() }
        );
        // After a mag was opened `/` starts with no words; Esc closes.
        l.search_open();
        assert_eq!(l.search.as_ref().unwrap().input.text(), "");
        assert_eq!(l.search_key(k(KeyCode::Esc)), None);
        assert!(l.search.is_none() && l.load_ask().search.is_none());
    }

    #[test]
    fn m_and_c_offer_open_projects_filtered_and_ask_with_their_request() {
        use ratatui::crossterm::event::KeyModifiers;
        let k = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
        let mut l = library();
        let more = |id: &str, name: &str, kind, status| LibProject { id: id.into(), name: name.into(), kind, status };
        use crate::projects::store::Kind;
        l.projects.insert(
            0,
            more(crate::projects::store::UNASSIGNED_ID, "Unassigned", Kind::Unassigned, ProjectStatus::Open),
        );
        l.projects.push(more("lions", "Lions_At_Home", Kind::Real, ProjectStatus::Open));
        l.projects.push(more("night", "Night", Kind::Temp, ProjectStatus::Open));
        l.psel = 1;
        l.names.insert(WARM.into(), "2025_05_17_Bamba_Cutaways_FX6_Mag01".into());
        l.pick(Sort::Move);
        let names: Vec<String> = l.targets().iter().map(|t| t.name.clone()).collect();
        assert_eq!(names, ["Unassigned", "Lions_At_Home"], "open, not temp, not closed, not this one");
        for c in "LION".chars() {
            assert_eq!(l.picker_key(k(KeyCode::Char(c))), None);
        }
        assert_eq!(l.targets().len(), 1, "filtered, any case");
        let Question { text, reqs, .. } = l.picker_key(k(KeyCode::Enter)).unwrap();
        assert_eq!(text, ["Move 17 May 2025 · Bamba Cutaways · FX6 · Mag 01 from Bamba Cutaways to Lions At Home?"]);
        let b = reqs[0].library().unwrap();
        assert_eq!(
            (reqs[0].action, b.mag.as_str(), b.project.as_str(), b.target.as_str()),
            (RequestAction::MagMove, WARM, P, "lions")
        );
        assert!(l.picker.is_none());
        l.pick(Sort::Copy);
        let Question { text, reqs, .. } = l.picker_key(k(KeyCode::Enter)).unwrap();
        assert!(
            text[0].starts_with("Copy ") && text[0].ends_with(" to Unsorted?") && text[1].contains("stays in Bamba")
        );
        assert_eq!(reqs[0].action, RequestAction::MagCopy);
        l.pick(Sort::Copy);
        assert_eq!(l.picker_key(k(KeyCode::Esc)), None);
        assert!(l.picker.is_none());
    }

    #[test]
    fn u_asks_with_the_projects_exports_the_mag_is_on() {
        let mut l = library();
        let Question { text, reqs, .. } = l.remove_ask().unwrap();
        assert_eq!(text[0], "Remove 20250517_0cd8e1 from Bamba Cutaways?");
        assert!(text[1].contains("exports stay") && text[2].contains("Unsorted"));
        let b = reqs[0].library().unwrap();
        assert_eq!((reqs[0].action, b.mag.as_str(), b.project.as_str()), (RequestAction::MagRemove, WARM, P));
        l.mags.clear();
        assert!(l.remove_ask().is_none() && l.note.is_some());
    }

    #[test]
    fn marked_mags_go_into_one_request_and_a_project_change_forgets_them() {
        use ratatui::crossterm::event::KeyModifiers;
        let mut l = library();
        l.pane = Some(Pane::Mags);
        l.mark();
        assert_eq!(l.marks(), [WARM]);
        l.mark();
        assert!(l.marks().is_empty(), "marked again: not marked");
        assert!(l.mark_on(1), "the next mag is selected");
        assert_eq!(l.marks(), [WARM, COLD]);
        let Question { text, reqs, .. } = l.remove_ask().unwrap();
        assert_eq!(text[0], "Remove 2 mags from Bamba Cutaways?");
        assert_eq!(reqs.len(), 1, "one request (D7)");
        assert_eq!(reqs[0].library().unwrap().mags().collect::<Vec<_>>(), [WARM, COLD]);
        l.export_mag();
        let n = l.naming.take().unwrap();
        assert_eq!((n.input.text(), n.what.as_str(), n.mags.len()), ("Bamba_Cutaways", "2 mags", 2));
        l.projects[1].status = ProjectStatus::Open;
        l.pick(Sort::Move);
        let Question { text, reqs, .. } = l.picker_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)).unwrap();
        assert_eq!(text, ["Move 2 mags from Bamba Cutaways to Karoo?"]);
        assert_eq!((reqs.len(), reqs[0].library().unwrap().also.len()), (1, 1));
        // One marked: named, whichever is selected.
        l.marked = [WARM.to_string()].into();
        assert!(l.remove_ask().unwrap().text[0].contains("20250517_0cd8e1"));
        l.pane = Some(Pane::Projects);
        l.move_sel(1);
        assert!(l.marked.is_empty());
    }

    #[test]
    fn the_strip_counts_the_projects_mags_by_their_state() {
        let mut l = library();
        assert_eq!(l.strip(), [1, 1, 0, 0]);
        l.missing = l.mags.iter().map(|m| m.id.clone()).collect();
        assert_eq!(l.strip(), [0, 1, 0, 1], "a folder that is gone is not warm");
        l.mags.clear();
        assert_eq!(l.strip(), [0; 4]);
    }

    #[test]
    fn a_selection_is_found_again_or_kept_in_the_list() {
        let ids = ["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(at(ids.iter(), "c", 0), 2);
        assert_eq!(at(ids.iter(), "gone", 1), 1);
        assert_eq!(at(ids.iter(), "gone", 9), 2, "clamped");
        assert_eq!(at([].iter(), "x", 3), 0);
    }
}
