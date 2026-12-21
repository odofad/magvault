//! One read of the Library screen, from any [`Source`] (the server's database or the gate):
//! both TUIs read the same way.

use super::{at, Library, Selected};
use crate::library::gate::LibClip;
use crate::library::gate::LibProject;
use crate::library::source::Source;
use crate::library::{ExportName, ExportView};
use crate::mag::store::{MagState, MagStatus};
use std::collections::BTreeSet;

/// What to read: the selection to keep, and the export being built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadAsk {
    /// The read's number: an older read's answer is dropped (the client reads on a thread).
    pub gen: u64,
    pub keep: Selected,
    pub psel: usize,
    pub export_id: String,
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
    pub names: std::collections::BTreeMap<String, String>,
    pub msel: usize,
    pub clips: Vec<LibClip>,
    pub csel: usize,
    pub export: Option<ExportView>,
    pub exports: Vec<ExportName>,
}

/// Read every project, the selected project's mags, the selected mag's clips, every
/// export's name and the export being built, keeping the selection.
pub fn load(src: &dyn Source, ask: &LoadAsk) -> crate::error::Result<Loaded> {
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
    }
    l.msel = at(l.mags.iter().map(|m| &m.id), &ask.keep.mag, 0);
    if let Some(m) = l.mags.get(l.msel) {
        l.clips = src.clips(&m.id)?;
    }
    l.csel = at(l.clips.iter().map(|c| &c.id), &ask.keep.clip, 0);
    l.exports = src.exports()?;
    if !ask.export_id.is_empty() {
        l.export = src.export(&ask.export_id)?;
    }
    Ok(l)
}

impl Library {
    /// What to read next, keeping the selection.
    pub fn load_ask(&mut self, gen: u64) -> LoadAsk {
        LoadAsk { gen, keep: self.keep(), psel: self.psel, export_id: self.export_id.clone() }
    }

    /// Take a read's lists. The clips come back: each side makes its rows from them.
    pub fn take(&mut self, l: Loaded) -> Vec<LibClip> {
        self.error = None;
        (self.projects, self.psel, self.mags, self.msel, self.csel) = (l.projects, l.psel, l.mags, l.msel, l.csel);
        (self.export, self.exports, self.hot, self.names) = (l.export, l.exports, l.hot, l.names);
        l.clips
    }
}
