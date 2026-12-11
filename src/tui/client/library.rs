//! The client's Library screen (PLAN.md "Library module", client; docs/mockups/library.md):
//! the shared screen (`tui::library`) read from the server through the gate, on a thread
//! (`run`), with where each clip's 320p proxy is: in the local proxy cache, missing (on the
//! server, `p` pulls it), being pulled, or not made on the server yet. The export requests
//! (`a`, `e`) go through the gate into this key's queue; serve applies them and the gate
//! hands back its answer. Playback comes later.

use super::app::{Action, App, Screen};
use crate::library::gate::LibClip;
use crate::library::ExportView;
use crate::mag::store::MagState;
use crate::projects::store::Project;
use crate::projects::{Request, RequestAction};
use crate::tui::library::{at, ClipProxy, ClipRow, Library, Selected, Side, Waiting};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The client's Library: the shared screen and what it was read from.
#[derive(Debug, Clone)]
pub struct ClientLib {
    pub lib: Library,
    /// The browsed mag's clips as the server listed them, and that mag's folder.
    pub src: Vec<LibClip>,
    pub folder: String,
    /// Mag folders whose proxies are being pulled.
    pub pulling: BTreeSet<String>,
    /// Export requests are on their way to serve (one batch at a time).
    pub sending: bool,
    /// The number of the latest read: an older read's answer is dropped.
    pub gen: u64,
    /// `proxy_cache` from path.conf.
    pub cache: PathBuf,
}

impl Default for ClientLib {
    fn default() -> Self {
        ClientLib {
            lib: Library { side: Side::Client, ..Library::default() },
            src: Vec::new(),
            folder: String::new(),
            pulling: BTreeSet::new(),
            sending: false,
            gen: 0,
            cache: PathBuf::new(),
        }
    }
}

/// What to read: the selection to keep, and the export being built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadAsk {
    pub gen: u64,
    pub keep: Selected,
    pub psel: usize,
    pub export_id: String,
}

/// One read from the server.
#[derive(Debug, Clone, Default)]
pub struct Loaded {
    pub projects: Vec<Project>,
    pub psel: usize,
    pub mags: Vec<MagState>,
    /// Cold mags still on the server ("hot & cold"), by id.
    pub hot: BTreeSet<String>,
    pub msel: usize,
    pub clips: Vec<LibClip>,
    pub csel: usize,
    pub export: Option<ExportView>,
    pub exports: Vec<crate::library::ExportName>,
}

/// Read every project, the selected project's mags, the selected mag's clips, every
/// export's name and the export being built through the gate (five calls), keeping the
/// selection.
pub fn load(t: &crate::client::Transport, ask: &LoadAsk) -> crate::error::Result<Loaded> {
    let mut l = Loaded { projects: t.library_projects()?, ..Loaded::default() };
    l.psel = at(l.projects.iter().map(|p| &p.id), &ask.keep.project, ask.psel);
    if let Some(p) = l.projects.get(l.psel) {
        let mags = t.library_mags(&p.id)?;
        let hot = mags.iter().filter(|m| m.on_server && m.mag.status == crate::mag::store::MagStatus::Cold);
        l.hot = hot.map(|m| m.mag.id.clone()).collect();
        l.mags = mags.into_iter().map(|m| m.mag).collect();
    }
    l.msel = at(l.mags.iter().map(|m| &m.id), &ask.keep.mag, 0);
    if let Some(m) = l.mags.get(l.msel) {
        l.clips = t.library_clips(&m.id)?;
    }
    l.csel = at(l.clips.iter().map(|c| &c.id), &ask.keep.clip, 0);
    l.exports = t.library_exports()?;
    if !ask.export_id.is_empty() {
        l.export = t.library_export(&ask.export_id)?;
    }
    Ok(l)
}

/// Where clip `c` of mag `folder` has its proxy.
pub fn proxy_of(cache: &Path, folder: &str, c: &LibClip, pulling: &BTreeSet<String>) -> ClipProxy {
    match c.proxy_rel() {
        None => ClipProxy::NotMade,
        Some(rel) if cache.join("db").join(folder).join(&rel).is_file() => ClipProxy::Local,
        Some(_) if pulling.contains(folder) => ClipProxy::Pulling,
        Some(_) => ClipProxy::Missing,
    }
}

/// The gate words of an export request after its verb: `export-create <export> <project>
/// <name>`, `export-add <export> <clip>`, `export-start <export>`.
pub fn gate_args(r: &Request) -> Vec<String> {
    match r.action {
        RequestAction::ExportCreate => vec![r.export.clone(), r.project.clone(), r.name.clone()],
        RequestAction::ExportAdd => vec![r.export.clone(), r.clip.clone()],
        _ => vec![r.export.clone()],
    }
}

impl ClientLib {
    /// The Clips pane's rows from the server's list and the cache.
    fn rows(&mut self) {
        let (cache, folder, pulling) = (&self.cache, &self.folder, &self.pulling);
        self.lib.clips = self
            .src
            .iter()
            .map(|c| ClipRow { id: c.id.clone(), rel: c.rel.clone(), proxy: Some(proxy_of(cache, folder, c, pulling)) })
            .collect();
    }

    /// A new read: the lists of a project or mag no longer selected are cleared.
    pub fn ask(&mut self) -> LoadAsk {
        self.gen += 1;
        self.lib.loading = true;
        if self.lib.mag().is_none_or(|m| m.folder != self.folder) {
            self.src.clear();
            self.folder.clear();
        }
        LoadAsk { gen: self.gen, keep: self.lib.keep(), psel: self.lib.psel, export_id: self.lib.export_id.clone() }
    }

    /// The answer of read `gen`.
    pub fn loaded(&mut self, gen: u64, r: Result<Loaded, String>) {
        if gen != self.gen {
            return;
        }
        let l = &mut self.lib;
        l.loading = false;
        match r {
            Err(e) => l.error = Some(e),
            Ok(n) => {
                l.error = None;
                (l.projects, l.psel, l.mags, l.msel, l.csel) = (n.projects, n.psel, n.mags, n.msel, n.csel);
                (l.export, l.exports, l.hot) = (n.export, n.exports, n.hot);
                self.folder = l.mag().map(|m| m.folder.clone()).unwrap_or_default();
                self.src = n.clips;
                self.rows();
            }
        }
    }

    /// `p`: the browsed mag's missing proxies, to pull.
    pub fn pull(&mut self) -> Option<Action> {
        let l = &mut self.lib;
        if self.folder.is_empty() || l.loading {
            l.note = Some("pick a mag first".into());
            return None;
        }
        if self.pulling.contains(&self.folder) {
            l.note = Some("this mag's proxies are being pulled".into());
            return None;
        }
        let rels: Vec<String> = self
            .src
            .iter()
            .filter(|c| proxy_of(&self.cache, &self.folder, c, &self.pulling) == ClipProxy::Missing)
            .filter_map(LibClip::proxy_rel)
            .collect();
        if rels.is_empty() {
            let not_made = l.clips.iter().filter(|c| c.proxy == Some(ClipProxy::NotMade)).count();
            l.note = Some(match not_made {
                0 => "every proxy of this mag is here".into(),
                n => format!("nothing to pull: {n} proxies are not made on the server yet"),
            });
            return None;
        }
        l.note = None;
        self.pulling.insert(self.folder.clone());
        self.rows();
        Some(Action::LibPull { folder: self.folder.clone(), rels })
    }

    /// A pull ended.
    pub fn pulled(&mut self, folder: &str, r: Result<usize, String>) {
        self.pulling.remove(folder);
        self.lib.note = Some(match r {
            Ok(n) => format!("pulled {n} proxies of {folder}"),
            Err(e) => e,
        });
        self.rows();
    }

    /// serve answered the export requests (or one was refused, and the rest not sent).
    pub fn answered(&mut self, r: Result<String, String>) {
        self.sending = false;
        if let Err(e) = r {
            self.lib.note = Some(e);
        }
    }

    fn send(&mut self, reqs: Option<Vec<Request>>) -> Option<Action> {
        let reqs = reqs?;
        self.sending = true;
        Some(Action::LibSend(reqs))
    }
}

impl App {
    /// The Library from the dashboard (`l`): a fresh screen, read from the server.
    pub fn open_library(&mut self) -> Option<Action> {
        let cache = std::mem::take(&mut self.lib.cache);
        self.lib = ClientLib { cache, ..ClientLib::default() };
        self.screen = Screen::Library;
        Some(Action::LibLoad)
    }

    /// A key on the Library screen (no popup open).
    pub fn library_key(&mut self, k: KeyEvent) -> Option<Action> {
        let c = &mut self.lib;
        if c.lib.naming.is_some() {
            let waiting = if c.sending { Waiting::Yes } else { Waiting::No };
            let reqs = c.lib.name_key(k, waiting);
            return c.send(reqs);
        }
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            KeyCode::Char('d') => {
                self.show_tech = !self.show_tech;
                None
            }
            KeyCode::Tab | KeyCode::Right | KeyCode::Enter => {
                c.lib.step_pane(1);
                None
            }
            KeyCode::BackTab | KeyCode::Left => {
                c.lib.step_pane(-1);
                None
            }
            // Another project or mag is read from the server.
            KeyCode::Up => c.lib.move_sel(-1).then_some(Action::LibLoad),
            KeyCode::Down => c.lib.move_sel(1).then_some(Action::LibLoad),
            KeyCode::Char('r') => Some(Action::LibLoad),
            KeyCode::Char('p') => c.pull(),
            // A request: one batch at a time.
            KeyCode::Char('a' | 'e') if c.sending => None,
            KeyCode::Char('a') => {
                let reqs = c.lib.add();
                c.send(reqs)
            }
            KeyCode::Char('e') => {
                let reqs = c.lib.start();
                c.send(reqs)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mag::store::ProxyStatus;
    use crate::tui::client::tests::{ch, key, press, screen, snapshot};
    use crate::tui::library::fixtures::{self, clip_id, P, WARM, X};

    /// The Library open on the fixtures, the warm mag's three clips as the server listed
    /// them: the first proxy in the cache, the second on the server only, the third not
    /// made.
    fn library(name: &str) -> (App, PathBuf) {
        let cache = crate::testkit::scratch(name);
        let mut a = App::new(snapshot(), Vec::new());
        a.lib.cache = cache.clone();
        assert!(matches!(press(&mut a, &[ch('l')]).as_slice(), [Action::LibLoad]));
        let ask = a.lib.ask();
        let mut n = Loaded::default();
        let mut l = Library::default();
        fixtures::fill(&mut l);
        (n.projects, n.mags) = (l.projects, l.mags);
        n.clips = (1..=3)
            .map(|i| LibClip {
                id: clip_id(i),
                rel: format!("A001_C00{i}.mov"),
                proxy: if i < 3 { ProxyStatus::Ready } else { ProxyStatus::Pending },
                proxy_ext: if i < 3 { "mp4".into() } else { String::new() },
            })
            .collect();
        let here = cache.join("db/20250517_0cd8e1");
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(here.join("A001_C001.mov.mp4"), b"p").unwrap();
        a.lib.loaded(ask.gen, Ok(n));
        (a, cache)
    }

    fn proxies(a: &App) -> Vec<Option<ClipProxy>> {
        a.lib.lib.clips.iter().map(|c| c.proxy).collect()
    }

    #[test]
    fn the_library_opens_from_the_dashboard_with_each_clips_proxy() {
        let (a, cache) = library("tui-client-lib-open");
        assert_eq!(a.screen, Screen::Library);
        assert_eq!(proxies(&a), [Some(ClipProxy::Local), Some(ClipProxy::Missing), Some(ClipProxy::NotMade)]);
        assert_eq!(a.lib.lib.proxy_strip(), Some((1, 1, 0)));
        let s = screen(&a, 150, 42, "client-library");
        for want in ["MAGVAULT  ·  Library", "3 Clips", "missing", "not made", "p pull proxies", "Proxies   local 1"] {
            assert!(s.contains(want), "{want}\n{s}");
        }
        let _ = std::fs::remove_dir_all(cache);
    }

    #[test]
    fn p_pulls_the_missing_proxies_of_the_mag_once() {
        let (mut a, cache) = library("tui-client-lib-pull");
        let acts = press(&mut a, &[ch('p')]);
        let [Action::LibPull { folder, rels }] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (folder.as_str(), rels.as_slice()),
            ("20250517_0cd8e1", ["A001_C002.mov.mp4".to_string()].as_slice())
        );
        assert_eq!(proxies(&a)[1], Some(ClipProxy::Pulling));
        assert_eq!(a.lib.lib.proxy_strip(), Some((1, 0, 1)));
        assert!(press(&mut a, &[ch('p')]).is_empty(), "once");
        std::fs::write(cache.join("db/20250517_0cd8e1/A001_C002.mov.mp4"), b"p").unwrap();
        a.lib.pulled("20250517_0cd8e1", Ok(1));
        assert_eq!(proxies(&a)[1], Some(ClipProxy::Local));
        assert!(press(&mut a, &[ch('p')]).is_empty());
        assert!(a.lib.lib.note.as_deref().unwrap().contains("not made on the server yet"), "{:?}", a.lib.lib.note);
        let _ = std::fs::remove_dir_all(cache);
    }

    #[test]
    fn export_requests_go_to_the_gate_one_batch_at_a_time() {
        let (mut a, cache) = library("tui-client-lib-send");
        a.lib.lib.csel = 1;
        press(&mut a, &[ch('a'), ch('C'), ch('u'), ch('t'), ch('s')]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::LibSend(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(gate_args(&reqs[0]), [reqs[0].export.clone(), P.to_string(), "Cuts".to_string()]);
        assert_eq!(gate_args(&reqs[1]), [reqs[0].export.clone(), clip_id(2)]);
        assert!(press(&mut a, &[ch('e')]).is_empty(), "waits for the answer");
        a.lib.answered(Err("refused by serve: an export named Cuts exists".into()));
        assert!(a.lib.lib.note.as_deref().unwrap().contains("exists"));
        fixtures::with_export(&mut a.lib.lib);
        let acts = press(&mut a, &[ch('e')]);
        let [Action::LibSend(reqs)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(gate_args(&reqs[0]), [X]);
        let _ = std::fs::remove_dir_all(cache);
    }

    #[test]
    fn a_read_keeps_the_selection_an_old_answer_is_dropped_and_esc_goes_back() {
        let (mut a, cache) = library("tui-client-lib-read");
        press(&mut a, &[key(KeyCode::Tab)]);
        assert!(matches!(press(&mut a, &[key(KeyCode::Down)]).as_slice(), [Action::LibLoad]));
        let ask = a.lib.ask();
        assert_eq!(ask.keep.mag, fixtures::COLD);
        assert!(a.lib.src.is_empty() && a.lib.lib.loading, "the warm mag's clips are gone");
        a.lib.loaded(ask.gen - 1, Err("old".into()));
        assert!(a.lib.lib.error.is_none() && a.lib.lib.loading, "an older read is dropped");
        a.lib.loaded(ask.gen, Err("cannot reach the server: timeout".into()));
        assert_eq!(a.lib.lib.error.as_deref(), Some("cannot reach the server: timeout"));
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert_eq!(a.screen, Screen::Dashboard);
        assert_eq!(a.lib.lib.mags[0].id, WARM, "the screen keeps its lists until opened again");
        let _ = std::fs::remove_dir_all(cache);
    }
}
