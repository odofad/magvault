//! One read of the Library screen from the server's database (opened read-only): the
//! projects, mags and clips through the gate's texts (what a client and `magvault mags`
//! see), and the facts and details only the screen shows.

use super::{at, Library, Selected};
use crate::library::gate::{LibClip, LibProject};
use crate::library::source::{Database, MagDetail, Source};
use crate::library::store::OpenPull;
use crate::library::ExportName;
use crate::mag::store::{MagState, MagStatus, ProjectMag};
use std::collections::{BTreeMap, BTreeSet};

/// What to read: the selection to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadAsk {
    pub keep: Selected,
    pub psel: usize,
    /// The search's words, once typed, and the mag found that is highlighted.
    pub search: Option<String>,
    pub hit: usize,
}

/// One read.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub projects: Vec<LibProject>,
    /// How many mags each project holds; one without any is not in it.
    pub counts: BTreeMap<String, i64>,
    pub psel: usize,
    pub mags: Vec<MagState>,
    /// Cold mags still on the server ("warm & cold"), by id.
    pub hot: BTreeSet<String>,
    /// Online mags whose folder is not on the server, by id.
    pub missing: BTreeSet<String>,
    /// Each mag's display name in the project (PLAN.md D1, D2), by id.
    pub names: BTreeMap<String, String>,
    pub facts: BTreeMap<String, ProjectMag>,
    /// The mags asked back from a zmag, by id.
    pub pulls: BTreeMap<String, OpenPull>,
    pub msel: usize,
    pub detail: Option<MagDetail>,
    pub clips: Vec<LibClip>,
    pub csel: usize,
    pub exports: Vec<ExportName>,
    /// The search's words, when it is to run; the mags it found.
    pub hits: Option<Vec<crate::library::search::Hit>>,
}

/// Read every project (in the order they are listed), the selected project's mags with their
/// facts, the selected mag's details and clips, and every export's name, keeping the
/// selection.
pub fn load(src: &Database, ask: &LoadAsk) -> crate::error::Result<Loaded> {
    let mut l = Loaded { projects: src.projects()?, counts: src.counts()?, ..Loaded::default() };
    l.projects
        .sort_by_key(|p| crate::tui::projects::place(p.kind, p.status, l.counts.get(&p.id).copied().unwrap_or(0)));
    l.psel = at(l.projects.iter().map(|p| &p.id), &ask.keep.project, ask.psel);
    if let Some(p) = l.projects.get(l.psel) {
        // By display name, as `magvault mags` lists them: day, then camera and number.
        let mut mags = src.mags(&p.id)?;
        mags.sort_by(|a, b| a.name.cmp(&b.name));
        let ids = |status, here| {
            let those = mags.iter().filter(move |m| m.on_server == here && m.mag.status == status);
            those.map(|m| m.mag.id.clone()).collect()
        };
        l.hot = ids(MagStatus::Cold, true);
        l.missing = ids(MagStatus::Online, false);
        l.names = mags.iter().map(|m| (m.mag.id.clone(), m.name.clone())).collect();
        l.mags = mags.into_iter().map(|m| m.mag).collect();
        l.facts = src.facts(&p.id)?.into_iter().map(|f| (f.id.clone(), f)).collect();
    }
    l.msel = at(l.mags.iter().map(|m| &m.id), &ask.keep.mag, 0);
    l.pulls = src.pulls()?;
    l.exports = src.exports()?;
    if let Some(q) = &ask.search {
        l.hits = Some(src.search(q)?);
    }
    // Clips and Details show the mag found that is highlighted while the search lists
    // them, otherwise the selected mag.
    // A search that found nothing shows no mag.
    let focus = match l.hits.as_deref() {
        Some([]) => None,
        Some(h) => Some(h[ask.hit.min(h.len() - 1)].mag_id.clone()),
        None => l.mags.get(l.msel).map(|m| m.id.clone()),
    };
    if let Some(id) = focus {
        l.clips = src.clips(&id)?;
        l.detail = src.detail(&id)?;
    }
    l.csel = at(l.clips.iter().map(|c| &c.id), &ask.keep.clip, 0);
    Ok(l)
}

impl Library {
    /// What to read next, keeping the selection.
    pub fn load_ask(&mut self) -> LoadAsk {
        let open = self.search.as_ref().filter(|s| !s.typing);
        let (search, hit) = (open.map(|s| s.input.text().to_string()), open.map_or(0, |s| s.sel));
        LoadAsk { keep: self.keep(), psel: self.psel, search, hit }
    }

    /// Take a read's lists. The clips come back: the screen makes its rows from them.
    pub fn take(&mut self, l: Loaded) -> Vec<LibClip> {
        self.error = None;
        (self.projects, self.psel, self.mags, self.msel, self.csel) = (l.projects, l.psel, l.mags, l.msel, l.csel);
        (self.missing, self.pulls, self.counts) = (l.missing, l.pulls, l.counts);
        // A mag no longer in the project (moved, removed) loses its mark.
        let here: BTreeSet<&str> = self.mags.iter().map(|m| m.id.as_str()).collect();
        self.marked.retain(|id| here.contains(id.as_str()));
        (self.exports, self.hot, self.names, self.facts, self.detail) = (l.exports, l.hot, l.names, l.facts, l.detail);
        if let (Some(s), Some(hits)) = (self.search.as_mut(), l.hits) {
            s.sel = s.sel.min(hits.len().saturating_sub(1));
            s.hits = hits;
        }
        l.clips
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_replaces_the_lists_and_hands_back_the_clips() {
        let mut lib = Library { error: Some("no answer".into()), ..Library::default() };
        lib.missing.insert("old".into());
        lib.marked.insert("moved-away".into());
        let l =
            Loaded { hot: ["a".to_string()].into(), missing: ["b".to_string()].into(), msel: 3, ..Loaded::default() };
        assert!(lib.take(l).is_empty());
        assert!(lib.error.is_none() && lib.hot.contains("a") && lib.msel == 3);
        assert!(lib.marked.is_empty(), "a mag no longer listed is not marked");
        assert_eq!(lib.missing.into_iter().collect::<Vec<_>>(), ["b"]);
    }
}
