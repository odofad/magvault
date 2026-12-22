//! One read of the Library screen from the server's database (opened read-only): the
//! projects, mags and clips through the gate's texts (what a client and `magvault mags`
//! see), and the facts and details only the screen shows.

use super::{at, Library, Selected};
use crate::library::gate::{LibClip, LibProject};
use crate::library::source::{Database, MagDetail, Source};
use crate::library::ExportName;
use crate::mag::store::{MagState, MagStatus, ProjectMag};
use std::collections::{BTreeMap, BTreeSet};

/// What to read: the selection to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadAsk {
    pub keep: Selected,
    pub psel: usize,
    /// The search's words, once typed.
    pub search: Option<String>,
}

/// One read.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub projects: Vec<LibProject>,
    pub psel: usize,
    pub mags: Vec<MagState>,
    /// Cold mags still on the server ("hot & cold"), by id.
    pub hot: BTreeSet<String>,
    /// Each mag's display name in the project (PLAN.md D1, D2), by id.
    pub names: BTreeMap<String, String>,
    pub facts: BTreeMap<String, ProjectMag>,
    pub msel: usize,
    pub detail: Option<MagDetail>,
    pub clips: Vec<LibClip>,
    pub csel: usize,
    pub exports: Vec<ExportName>,
    /// The search's words, when it is to run; the mags it found.
    pub hits: Option<Vec<crate::library::search::Hit>>,
}

/// Read every project (Unassigned, open, closed), the selected project's mags with their
/// facts, the selected mag's details and clips, and every export's name, keeping the
/// selection.
pub fn load(src: &Database, ask: &LoadAsk) -> crate::error::Result<Loaded> {
    let mut l = Loaded { projects: src.projects()?, ..Loaded::default() };
    l.psel = at(l.projects.iter().map(|p| &p.id), &ask.keep.project, ask.psel);
    if let Some(p) = l.projects.get(l.psel) {
        // By display name, as `magvault mags` lists them: day, then camera and number.
        let mut mags = src.mags(&p.id)?;
        mags.sort_by(|a, b| a.name.cmp(&b.name));
        let hot = mags.iter().filter(|m| m.on_server && m.mag.status == MagStatus::Cold);
        l.hot = hot.map(|m| m.mag.id.clone()).collect();
        l.names = mags.iter().map(|m| (m.mag.id.clone(), m.name.clone())).collect();
        l.mags = mags.into_iter().map(|m| m.mag).collect();
        l.facts = src.facts(&p.id)?.into_iter().map(|f| (f.id.clone(), f)).collect();
    }
    l.msel = at(l.mags.iter().map(|m| &m.id), &ask.keep.mag, 0);
    if let Some(m) = l.mags.get(l.msel) {
        l.clips = src.clips(&m.id)?;
        l.detail = src.detail(&m.id)?;
    }
    l.csel = at(l.clips.iter().map(|c| &c.id), &ask.keep.clip, 0);
    l.exports = src.exports()?;
    if let Some(q) = &ask.search {
        l.hits = Some(src.search(q)?);
    }
    Ok(l)
}

impl Library {
    /// What to read next, keeping the selection.
    pub fn load_ask(&mut self) -> LoadAsk {
        let search = self.search.as_ref().filter(|s| !s.typing).map(|s| s.input.text().to_string());
        LoadAsk { keep: self.keep(), psel: self.psel, search }
    }

    /// Take a read's lists. The clips come back: the screen makes its rows from them.
    pub fn take(&mut self, l: Loaded) -> Vec<LibClip> {
        self.error = None;
        (self.projects, self.psel, self.mags, self.msel, self.csel) = (l.projects, l.psel, l.mags, l.msel, l.csel);
        (self.exports, self.hot, self.names, self.facts, self.detail) = (l.exports, l.hot, l.names, l.facts, l.detail);
        if let (Some(s), Some(hits)) = (self.search.as_mut(), l.hits) {
            s.sel = s.sel.min(hits.len().saturating_sub(1));
            s.hits = hits;
        }
        l.clips
    }
}
