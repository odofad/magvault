//! The Library screen both TUIs show (PLAN.md "Library module": "Available on both server
//! and client"; docs/mockups/library.md): Projects → Mags → Clips → the Player and the
//! export list. The export list is the export card: `a` adds the selected clip (the first
//! `a` asks for the export's name, and serve creates it), `e` starts the export (serve asks
//! the Zmag manager to pull its cold mags). Every change is a request to serve.
//!
//! This module holds the state and its keys' effects, and draws the panes ([`view`]). The
//! server reads its database (`tui::server::library`); the client asks the gate, and shows
//! where each clip's 320p proxy is (`tui::client::library`).

use crate::library::ExportView;
use crate::mag::store::{MagState, MagStatus};
use crate::projects::store::Project;
use crate::projects::{Request, RequestAction};
use crate::tui::input::TextInput;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

pub mod view;
pub use view::draw;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Projects,
    Mags,
    Clips,
    Export,
}

const PANES: [Pane; 4] = [Pane::Projects, Pane::Mags, Pane::Clips, Pane::Export];

/// Where a clip's 320p proxy is, as the client's Clips pane shows it (PLAN.md: "local /
/// missing / pulling").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipProxy {
    /// In the client's proxy cache.
    Local,
    /// On the server, not here: `p` pulls it.
    Missing,
    /// Being pulled.
    Pulling,
    /// The server has not made it yet (nothing to pull).
    NotMade,
}

impl ClipProxy {
    pub fn word(self) -> &'static str {
        match self {
            ClipProxy::Local => "local",
            ClipProxy::Missing => "missing",
            ClipProxy::Pulling => "pulling",
            ClipProxy::NotMade => "not made",
        }
    }
}

/// A clip in the Clips pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipRow {
    pub id: String,
    pub rel: String,
    /// The client's proxy state (`None` on the server).
    pub proxy: Option<ClipProxy>,
}

/// Which TUI shows the screen: the client's shows where each clip's proxy is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Server,
    Client,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    pub side: Side,
    pub projects: Vec<Project>,
    pub psel: usize,
    pub mags: Vec<MagState>,
    /// Cold mags whose folder is still on the server ("hot & cold"), by id.
    pub hot: std::collections::BTreeSet<String>,
    pub msel: usize,
    pub clips: Vec<ClipRow>,
    pub csel: usize,
    pub pane: Option<Pane>,
    /// The export this screen builds (its id once `a` named it).
    pub export_id: String,
    pub export: Option<ExportView>,
    /// Every export's name and project: a name typed again reopens that export.
    pub exports: Vec<crate::library::ExportName>,
    /// The first `a`: the export's name being typed, and the clip it adds.
    pub naming: Option<TextInput>,
    pub naming_clip: String,
    /// Why the name was not taken, or a key's refusal.
    pub note: Option<String>,
    pub error: Option<String>,
    /// The client is reading from the server.
    pub loading: bool,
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

    /// What the next read selects: `select` once, otherwise what is selected now.
    pub fn keep(&mut self) -> Selected {
        self.select.take().unwrap_or_else(|| self.selected())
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

    /// The browsed mag's clips by where their proxy is: (local, missing, pulling); `None`
    /// on the server.
    pub fn proxy_strip(&self) -> Option<(usize, usize, usize)> {
        let n = |s: ClipProxy| self.clips.iter().filter(|c| c.proxy == Some(s)).count();
        (self.side == Side::Client).then(|| (n(ClipProxy::Local), n(ClipProxy::Missing), n(ClipProxy::Pulling)))
    }

    fn request(&self, action: RequestAction) -> Option<Request> {
        let mut r = Request::new(action).ok()?;
        r.export = self.export_id.clone();
        Some(r)
    }

    /// `a`: the selected clip onto the export; the first time, ask for the export's name.
    pub fn add(&mut self) -> Option<Vec<Request>> {
        let clip = self.clip()?.clone();
        self.note = None;
        if self.listed(&clip.id) {
            self.note = Some(format!("{} is on the export list already", clip.rel));
            return None;
        }
        // An export belongs to one project: in another project `a` closes it (its name
        // reopens it later) and asks for one of this project's.
        let other = |e: &ExportView| self.project().is_some_and(|p| p.id != e.project_id);
        if self.export.as_ref().is_none_or(other) {
            (self.export, self.export_id) = (None, String::new());
            self.naming = Some(TextInput::new("", crate::library::NAME_MAX));
            self.naming_clip = clip.id;
            return None;
        }
        let mut r = self.request(RequestAction::ExportAdd)?;
        r.clip = clip.id;
        Some(vec![r])
    }

    /// This project's exports, by name (the name prompt offers them).
    pub fn project_exports(&self) -> Vec<&str> {
        let project = self.project().map(|p| p.id.as_str()).unwrap_or_default();
        self.exports.iter().filter(|e| e.project_id == project).map(|e| e.name.as_str()).collect()
    }

    /// Enter on the name: an export of this project by that name is reopened and gets the
    /// clip; a new name is created by serve, then gets the clip. A name another project's
    /// export has is refused here, so nothing is sent.
    pub fn name_entered(&mut self) -> Option<Vec<Request>> {
        let name = self.naming.as_ref()?.text().trim().to_string();
        if let Err(e) = crate::library::check_name(&name) {
            self.note = Some(e);
            return None;
        }
        let project = self.project()?.id.clone();
        let taken = self.exports.iter().find(|e| e.name == name).map(|e| (e.id.clone(), e.project_id == project));
        let mut reqs = Vec::new();
        match taken {
            Some((_, false)) => {
                self.note = Some("another project's export has that name; pick another".into());
                return None;
            }
            Some((id, true)) => self.export_id = id,
            None => {
                self.export_id = crate::util::uuid_v4().ok()?;
                let mut create = self.request(RequestAction::ExportCreate)?;
                (create.name, create.project) = (name, project);
                reqs.push(create);
            }
        }
        let mut add = self.request(RequestAction::ExportAdd)?;
        add.clip = std::mem::take(&mut self.naming_clip);
        reqs.push(add);
        self.naming = None;
        self.note = None;
        Some(reqs)
    }

    /// `e`: start the export.
    pub fn start(&mut self) -> Option<Vec<Request>> {
        if self.export.is_none() {
            self.note = Some("nothing to export yet: a adds the selected clip".into());
            return None;
        }
        Some(vec![self.request(RequestAction::ExportStart)?])
    }

    /// Tab / Shift-Tab, Left / Right, Enter: the next or previous pane, round.
    pub fn step_pane(&mut self, d: i32) {
        let i = PANES.iter().position(|&p| p == self.pane()).unwrap_or(0) as i32;
        self.pane = Some(PANES[(i + d).rem_euclid(PANES.len() as i32) as usize]);
    }

    /// Up / Down in the pane. `true`: another project or mag is selected, so its lists are
    /// read again.
    pub fn move_sel(&mut self, d: i32) -> bool {
        let step = |at: usize, len: usize| (at as i32 + d).clamp(0, len.saturating_sub(1) as i32) as usize;
        self.note = None;
        match self.pane() {
            Pane::Projects => {
                let i = step(self.psel, self.projects.len());
                let moved = i != self.psel;
                if moved {
                    (self.psel, self.msel, self.csel) = (i, 0, 0);
                    self.mags.clear();
                    self.clips.clear();
                }
                moved
            }
            Pane::Mags => {
                let i = step(self.msel, self.mags.len());
                let moved = i != self.msel;
                if moved {
                    (self.msel, self.csel) = (i, 0);
                    self.clips.clear();
                }
                moved
            }
            Pane::Clips => {
                self.csel = step(self.csel, self.clips.len());
                false
            }
            Pane::Export => false,
        }
    }

    /// A key while the export's name is typed: Enter creates it (unless `waiting` for
    /// serve's answer to an earlier request), Esc gives up.
    pub fn name_key(&mut self, k: KeyEvent, waiting: Waiting) -> Option<Vec<Request>> {
        match k.code {
            KeyCode::Esc => {
                self.naming = None;
                self.note = None;
            }
            KeyCode::Enter if waiting == Waiting::Yes => {}
            KeyCode::Enter => return self.name_entered(),
            _ => {
                self.naming.as_mut()?.key(&k);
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
    //! the warm one; an export of two of its clips. Both TUIs' tests use them.
    use super::*;
    use crate::library::store::{ColdPull, CopyStatus, ExportClip, PullStatus};
    use crate::projects::store::{Kind, ProjectStatus};

    pub const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    pub const WARM: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    pub const COLD: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    pub const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    pub fn clip_id(n: u8) -> String {
        format!("cce28b9f-0000-4000-8000-0000000000d{n}")
    }

    fn project(id: &str, name: &str, status: ProjectStatus) -> Project {
        Project {
            id: id.into(),
            name: name.into(),
            kind: Kind::Real,
            open: status == ProjectStatus::Open,
            requirements: Default::default(),
            notes: String::new(),
            created_at: String::new(),
            approved_at: String::new(),
            approved_by: String::new(),
            mags: 2,
        }
    }

    /// Bamba (open) and Karoo (closed); Bamba's warm and cold mags; the warm mag's clips.
    pub fn fill(l: &mut Library) {
        l.projects = vec![
            project(P, "Bamba_Cutaways", ProjectStatus::Open),
            project("cce28b9f-0000-4000-8000-0000000000a2", "Karoo", ProjectStatus::Closed),
        ];
        l.mags = vec![
            MagState { id: WARM.into(), folder: "20250517_0cd8e1".into(), status: MagStatus::Online },
            MagState { id: COLD.into(), folder: "20250412_55d0aa".into(), status: MagStatus::Cold },
        ];
        l.clips = (1..=3).map(|n| ClipRow { id: clip_id(n), rel: format!("A001_C00{n}.mov"), proxy: None }).collect();
    }

    fn export_clip(clip: String, mag: &str, folder: &str, status: MagStatus, name: &str) -> ExportClip {
        ExportClip {
            clip_id: clip,
            mag_id: mag.into(),
            mag_folder: folder.into(),
            mag_status: status,
            rel: name.into(),
            original_filename: name.into(),
            in_point: String::new(),
            out_point: String::new(),
            copy_status: CopyStatus::Pending,
        }
    }

    /// The export Bamba-Cutaways with the warm mag's second clip and a clip of the cold mag.
    pub fn with_export(l: &mut Library) {
        l.export_id = X.into();
        l.export = Some(ExportView {
            id: X.into(),
            name: "Bamba-Cutaways".into(),
            project_id: P.into(),
            started: String::new(),
            clips: vec![
                export_clip(clip_id(2), WARM, "20250517_0cd8e1", MagStatus::Online, "A001_C002.mov"),
                export_clip(clip_id(9), COLD, "20250412_55d0aa", MagStatus::Cold, "B002_C010.mov"),
            ],
            pulls: Vec::new(),
        });
    }

    /// The export started: its cold mag's pull requested.
    pub fn started(l: &mut Library) {
        if let Some(e) = l.export.as_mut() {
            e.started = "2026-12-08T21:00:00Z".into();
            e.pulls = vec![ColdPull {
                id: "p".into(),
                mag_id: COLD.into(),
                export_id: X.into(),
                status: PullStatus::Pending,
            }];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    fn library() -> Library {
        let mut l = Library::default();
        fill(&mut l);
        l
    }

    #[test]
    fn the_first_add_asks_for_a_name_then_creates_the_export_and_adds_the_clip() {
        let mut l = library();
        l.csel = 1;
        assert_eq!(l.add(), None);
        assert!(l.naming.is_some());
        l.naming.as_mut().unwrap().set("has space");
        assert_eq!(l.name_entered(), None);
        assert!(l.note.as_deref().unwrap().contains("' '"), "{:?}", l.note);
        l.naming.as_mut().unwrap().set("Bamba-Cutaways");
        let reqs = l.name_entered().unwrap();
        assert_eq!(
            reqs.iter().map(|r| r.action).collect::<Vec<_>>(),
            [RequestAction::ExportCreate, RequestAction::ExportAdd]
        );
        assert_eq!((reqs[0].name.as_str(), reqs[0].project.as_str()), ("Bamba-Cutaways", P));
        assert!(crate::util::uuid_ok(&reqs[0].export) && reqs[1].export == reqs[0].export);
        assert_eq!(reqs[1].clip, clip_id(2));
        assert!(l.naming.is_none() && l.export_id == reqs[0].export);
    }

    #[test]
    fn a_name_typed_again_reopens_this_projects_export_and_another_projects_is_refused() {
        let mut l = library();
        let name = |id: &str, n: &str, p: &str| crate::library::ExportName {
            id: id.into(),
            name: n.into(),
            project_id: p.into(),
        };
        l.exports =
            vec![name(X, "Bamba-Cutaways", P), name("other", "Karoo-Sel", "cce28b9f-0000-4000-8000-0000000000a2")];
        assert_eq!(l.project_exports(), ["Bamba-Cutaways"]);
        l.add();
        l.naming.as_mut().unwrap().set("Karoo-Sel");
        assert_eq!(l.name_entered(), None, "nothing is sent");
        assert!(l.note.as_deref().unwrap().contains("another project"), "{:?}", l.note);
        l.naming.as_mut().unwrap().set("Bamba-Cutaways");
        let reqs = l.name_entered().unwrap();
        assert_eq!((reqs.len(), reqs[0].action, reqs[0].export.as_str()), (1, RequestAction::ExportAdd, X));
        assert_eq!((reqs[0].clip.clone(), l.export_id.as_str()), (clip_id(1), X));
    }

    #[test]
    fn later_adds_go_to_the_export_once_and_for_its_project_only() {
        let mut l = library();
        with_export(&mut l);
        let reqs = l.add().unwrap();
        assert_eq!(
            (reqs[0].action, reqs[0].export.as_str(), reqs[0].clip.clone()),
            (RequestAction::ExportAdd, X, clip_id(1))
        );
        l.csel = 1;
        assert_eq!(l.add(), None);
        assert!(l.note.as_deref().unwrap().contains("already"));
        // In another project `a` closes this export and asks for a name.
        (l.psel, l.csel) = (1, 0);
        assert_eq!(l.add(), None);
        assert!(l.naming.is_some() && l.export.is_none() && l.export_id.is_empty());
    }

    #[test]
    fn export_needs_a_list_and_the_strip_counts_its_clips() {
        let mut l = library();
        assert_eq!(l.start(), None);
        assert!(l.note.as_deref().unwrap().contains("nothing to export"));
        assert_eq!(l.strip(), (0, 0, 0));
        with_export(&mut l);
        assert_eq!(l.strip(), (1, 1, 0));
        let reqs = l.start().unwrap();
        assert_eq!((reqs[0].action, reqs[0].export.as_str()), (RequestAction::ExportStart, X));
    }

    #[test]
    fn the_proxy_strip_counts_the_clients_clips_only() {
        let mut l = library();
        assert_eq!(l.proxy_strip(), None, "the server shows no proxy counts");
        l.side = Side::Client;
        for (c, p) in l.clips.iter_mut().zip([ClipProxy::Local, ClipProxy::Missing, ClipProxy::NotMade]) {
            c.proxy = Some(p);
        }
        assert_eq!(l.proxy_strip(), Some((1, 1, 0)));
        l.clips.clear();
        assert_eq!(l.proxy_strip(), Some((0, 0, 0)));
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
