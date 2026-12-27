//! What the Export bins browser shows (PLAN.md "Export bins", "Export bins browser", D35):
//! the exports found by walking `bins/` and reading each `exportcard.txt` (the folders are
//! the record), each mag's and each export's status, and an export folder as it is on disk.
//! Read-only: nothing here writes.
//!
//! Status rules (PLAN.md "Status rules", for whole mags): a mag is `done` once copied and
//! checked, `copying` while it is, `failed` when its copy failed, otherwise `cold` when it is
//! not online (cold, or being pulled back) and `waiting` when it is. An export is `failed` if
//! any mag failed, then `cold` if any is cold, `done` when every mag is copied, `copying`
//! while some are copied or being copied, and `waiting` otherwise.
//!
//! What people did in the bins (D38, [`super::watch`]) is looked at in every read: a copied
//! mag that is missing or not as it was copied is `changed`, and so is its export; an export
//! whose folder is gone is `removed`, and stays listed from the database.

use super::card::{self, ExportCard};
use super::store::{self as exports, Export, ExportMag, ExportState};
use super::watch;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::mag::store::{self as mags, MagStatus};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

crate::text_enum! {
    /// A mag's or an export's status in the browser (waiting / cold / copying / done,
    /// and failed; changed and removed, D38).
    pub enum BinStatus {
        Waiting = "waiting",
        Cold = "cold",
        Copying = "copying",
        Done = "done",
        Failed = "failed",
        Changed = "changed",
        Removed = "removed",
    }
}

/// A mag of an export card, with its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinMag {
    pub folder: String,
    /// The mag's display name in the export's project (PLAN.md D1, D2); its folder for a mag
    /// the database does not know.
    pub name: String,
    pub status: BinStatus,
    /// Why its copy failed, or how it is changed (empty otherwise).
    pub error: String,
}

/// An export folder under `bins/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bin {
    /// The folder's name (the export's name).
    pub name: String,
    pub dir: PathBuf,
    /// `None`: no readable `exportcard.txt` (`problem` says which).
    pub card: Option<ExportCard>,
    pub problem: Option<String>,
    /// The export in the database (the Library opens it by this id); `None` for a folder
    /// the database does not know.
    pub export_id: Option<String>,
    /// Still being built: hidden as `bins/.exporting-<name>/` until every mag is in (D35).
    pub building: bool,
    /// How many of its mags still wait for the full check asked for.
    pub to_check: usize,
    pub mags: Vec<BinMag>,
}

impl Bin {
    /// The export's status; `None` without a card.
    pub fn status(&self) -> Option<BinStatus> {
        self.card.as_ref().map(|_| export_status(&self.mags))
    }

    /// Why the export failed or is changed: the first such mag's reason, with what to do.
    pub fn why(&self) -> Option<String> {
        if self.status() == Some(BinStatus::Removed) {
            return Some("its folder was deleted from the bins; export under this name again to bring it back".into());
        }
        if self.status() == Some(BinStatus::Changed) {
            let m = self.mags.iter().find(|m| m.status == BinStatus::Changed)?;
            return Some(format!("{}: {}; export the mag again to put it right", m.name, m.error));
        }
        let m = self.mags.iter().find(|m| m.status == BinStatus::Failed)?;
        // The reason of an export that cannot be shown says it itself.
        let next = if m.error.contains("add it again") { "" } else { "; add the mag again to retry" };
        let why = if m.error.is_empty() { "the log has the reason" } else { &m.error };
        Some(format!("{why}{next}"))
    }

    /// Why a hidden export is hidden: it failed, or it is still being built.
    pub fn hidden(&self) -> &'static str {
        if self.status() == Some(BinStatus::Failed) {
            "failed: hidden until it is whole"
        } else {
            "hidden until every mag is in"
        }
    }

    /// The card's `created` date (`2026-11-22`).
    pub fn date(&self) -> &str {
        self.card.as_ref().map(|c| c.created.get(..10).unwrap_or(&c.created)).unwrap_or("")
    }

    /// How many mags have each status, in the order done, copying, waiting, cold, failed,
    /// changed, removed.
    pub fn counts(&self) -> [(BinStatus, usize); 7] {
        use BinStatus::*;
        let n = |s: BinStatus| self.mags.iter().filter(|c| c.status == s).count();
        [Done, Copying, Waiting, Cold, Failed, Changed, Removed].map(|s| (s, n(s)))
    }
}

/// A mag's status from its copy and its state on the server (`None`: no such mag there).
pub fn mag_status(copy: ExportState, mag: Option<MagStatus>) -> BinStatus {
    match (copy, mag) {
        (ExportState::Done, _) => BinStatus::Done,
        // Checked or copied: being worked on either way.
        (ExportState::Checking | ExportState::Copying, _) => BinStatus::Copying,
        (ExportState::Failed, _) => BinStatus::Failed,
        (ExportState::Queued, Some(MagStatus::Online)) => BinStatus::Waiting,
        // Waiting for its pull, or not online.
        _ => BinStatus::Cold,
    }
}

/// An export's status from its mags' (PLAN.md "Status rules").
pub fn export_status(mags: &[BinMag]) -> BinStatus {
    let any = |s: BinStatus| mags.iter().any(|c| c.status == s);
    if any(BinStatus::Removed) {
        BinStatus::Removed
    } else if any(BinStatus::Failed) {
        BinStatus::Failed
    } else if any(BinStatus::Changed) {
        BinStatus::Changed
    } else if any(BinStatus::Cold) {
        BinStatus::Cold
    } else if !mags.is_empty() && mags.iter().all(|c| c.status == BinStatus::Done) {
        BinStatus::Done
    } else if any(BinStatus::Copying) || any(BinStatus::Done) {
        BinStatus::Copying
    } else {
        BinStatus::Waiting
    }
}

/// Every folder under `bins/`, and the exports whose folder is gone, newest card first
/// (folders without a card last, by name).
///
/// # Errors
/// The database cannot be read. An unreadable `bins/` is an empty list.
pub fn scan(cfg: &Config, db: &Db) -> Result<Vec<Bin>> {
    let states = mags::states_by_folder(db)?;
    let named = Named {
        names: crate::mag::names::Names::load(db, &crate::profiles::load_cameras(&cfg.paths.cameras).profiles)?,
        ids: mags::all(db)?.into_iter().map(|m| (m.folder, m.id)).collect(),
    };
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&cfg.paths.bins)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    dirs.sort();
    let mut out = Vec::new();
    for dir in dirs {
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // An export being built is hidden; only Magvault's own are listed, not other hidden
        // folders.
        let building = name.strip_prefix(super::export::BUILDING).map(str::to_string);
        match building {
            Some(n) if exports::by_name(db, &n)?.is_some() => {
                out.push(bin(cfg, db, &states, &named, (n, dir), true)?);
            }
            _ if name.starts_with('.') => {}
            _ => out.push(bin(cfg, db, &states, &named, (name, dir), false)?),
        }
    }
    for x in exports::names(db)? {
        let Some(e) = exports::get(db, &x.id)? else { continue };
        let mags = exports::mags(db, &e.id)?;
        if watch::gone(cfg, &e, &mags) {
            out.push(removed(cfg, db, &named, e, &mags)?);
        }
    }
    out.sort_by(|a, b| b.card.is_some().cmp(&a.card.is_some()).then(b.date().cmp(a.date())).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// The mags' display names, and their ids by folder (an export card names mags by folder).
struct Named {
    names: crate::mag::names::Names,
    ids: BTreeMap<String, String>,
}

impl Named {
    fn name(&self, folder: &str, project: &str) -> String {
        let id = self.ids.get(folder).map_or("", String::as_str);
        self.names.or_folder(id, folder, Some(project)).to_string()
    }
}

/// Why a card was not read: an old clip-list card (`magvault-exportcard/1`, before schema
/// 11) says so; otherwise it cannot be read.
fn unread(file: &std::path::Path) -> String {
    match std::fs::read_to_string(file) {
        Ok(t) if t.lines().any(|l| l.trim() == "format: magvault-exportcard/1") => {
            "an old clip-list card (magvault-exportcard/1, before D35): not an export".into()
        }
        Ok(_) => format!("{} is not an export card Magvault reads", card::FILE_NAME),
        Err(e) => format!("{} cannot be read: {e}", card::FILE_NAME),
    }
}

/// An export whose folder is gone: its card as the database has it.
fn removed(cfg: &Config, db: &Db, named: &Named, e: Export, mags: &[ExportMag]) -> Result<Bin> {
    let card = super::apply::card_of(db, &e, String::new())?;
    let mags = mags.iter().map(|m| BinMag {
        folder: m.folder.clone(),
        name: named.name(&m.folder, &e.project_id),
        status: BinStatus::Removed,
        error: String::new(),
    });
    Ok(Bin {
        dir: super::export::shown(cfg, &e.name),
        card: Some(card),
        problem: None,
        building: false,
        to_check: 0,
        mags: mags.collect(),
        name: e.name,
        export_id: Some(e.id),
    })
}

/// The folder `dir` of the export `name`, shown or still `building`.
fn bin(
    cfg: &Config,
    db: &Db,
    states: &BTreeMap<String, MagStatus>,
    named: &Named,
    (name, dir): (String, PathBuf),
    building: bool,
) -> Result<Bin> {
    let export = exports::by_name(db, &name)?;
    let mut b = Bin {
        name,
        card: None,
        problem: None,
        export_id: export.as_ref().map(|e| e.id.clone()),
        building,
        to_check: 0,
        mags: Vec::new(),
        dir,
    };
    if !b.dir.join(card::FILE_NAME).is_file() {
        b.problem = Some(format!("no {} in this folder", card::FILE_NAME));
        return Ok(b);
    }
    let Some(c) = ExportCard::read(&b.dir) else {
        b.problem = Some(unread(&b.dir.join(card::FILE_NAME)));
        return Ok(b);
    };
    // Each mag's copy state from the database; for a folder it does not know, the card's.
    let mut copies: BTreeMap<String, (ExportState, String)> = BTreeMap::new();
    // The copied mags that are not as they were copied, and how.
    let mut changed: BTreeMap<String, String> = BTreeMap::new();
    if let Some(e) = &export {
        for m in watch::mags(cfg, db, e)? {
            b.to_check += usize::from(m.check_asked);
            if !m.changed.is_empty() {
                changed.insert(m.folder.clone(), m.changed);
            }
            copies.insert(m.folder, (m.state, m.error));
        }
    }
    b.mags = c
        .mags
        .iter()
        .map(|k| {
            let on_card = || (k.state.parse().unwrap_or(ExportState::Queued), String::new());
            let (copy, error) = copies.get(&k.folder).cloned().unwrap_or_else(on_card);
            let (status, error) = match changed.remove(&k.folder) {
                Some(how) => (BinStatus::Changed, how),
                None => (mag_status(copy, states.get(&k.folder).copied()), error),
            };
            BinMag { folder: k.folder.clone(), name: named.name(&k.folder, &c.project_uuid), status, error }
        })
        .collect();
    b.card = Some(c);
    Ok(b)
}

/// A line of the On disk pane: how deep it is, its name (a folder ends with `/`), and a
/// note (`copying`, `no files yet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskLine {
    pub depth: usize,
    pub name: String,
    pub note: String,
}

/// The export folder as it is: its files, then each subfolder (a mag, as ingested) with the
/// files under it, then the card's mags that have no folder yet. A mag being copied is
/// marked; its hidden `.exporting-…` folder is not listed.
pub fn on_disk(b: &Bin) -> Vec<DiskLine> {
    let line = |depth, name: String, note: &str| DiskLine { depth, name, note: note.into() };
    let shown = b.dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| b.name.clone());
    if b.status() == Some(BinStatus::Removed) {
        return vec![line(0, format!("bins/{shown}/"), "deleted")];
    }
    let hidden = if b.building { b.hidden() } else { "" };
    let mut out = vec![line(0, format!("bins/{shown}/"), hidden)];
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    // A folder that is there but cannot be read says so: never an empty export folder.
    let entries = match std::fs::read_dir(&b.dir) {
        Ok(d) => Some(d),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            out.push(line(1, "(cannot be read)".into(), &e.to_string()));
            None
        }
    };
    for e in entries.into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if e.path().is_dir() {
            dirs.push(name);
        } else {
            files.push(name);
        }
    }
    files.sort();
    dirs.sort();
    out.extend(files.into_iter().map(|f| line(1, f, "")));
    for d in &dirs {
        let mut inner = Vec::new();
        walk(&b.dir.join(d), "", &mut inner);
        inner.sort();
        let empty = if inner.is_empty() { "no files yet" } else { "" };
        out.push(line(1, format!("{d}/"), empty));
        out.extend(inner.into_iter().map(|f| line(2, f, "")));
    }
    for m in b.mags.iter().filter(|m| !dirs.contains(&m.folder)) {
        let note = match m.status {
            BinStatus::Copying => "copying",
            BinStatus::Changed => "deleted",
            _ => "no files yet",
        };
        out.push(line(1, format!("{}/", m.folder), note));
    }
    out
}

/// The files under `dir`, as paths relative to it.
fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let rel = format!("{prefix}{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            walk(&e.path(), &format!("{rel}/"), out);
        } else {
            out.push(rel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Request;
    use crate::testkit;

    fn mag(status: BinStatus) -> BinMag {
        BinMag { folder: "m".into(), name: "m".into(), status, error: String::new() }
    }

    #[test]
    fn the_status_rules() {
        use BinStatus::*;
        assert_eq!(mag_status(ExportState::Done, Some(MagStatus::Cold)), Done, "copied: done wherever the mag is");
        assert_eq!(mag_status(ExportState::Copying, Some(MagStatus::Online)), Copying);
        assert_eq!(mag_status(ExportState::Queued, Some(MagStatus::Online)), Waiting);
        assert_eq!(mag_status(ExportState::Failed, Some(MagStatus::Online)), Failed);
        assert_eq!(mag_status(ExportState::Pulling, Some(MagStatus::Cold)), Cold);
        assert_eq!(mag_status(ExportState::Queued, Some(MagStatus::Pulling)), Cold, "not online yet");
        assert_eq!(mag_status(ExportState::Queued, None), Cold, "no such mag on the server");
        let e = |s: &[BinStatus]| export_status(&s.iter().map(|&s| mag(s)).collect::<Vec<_>>());
        assert_eq!(e(&[Done, Failed, Cold]), Failed, "any failed mag");
        assert_eq!(e(&[Done, Copying, Waiting, Cold]), Cold, "any cold mag");
        assert_eq!(e(&[Done, Done]), Done, "every mag copied");
        assert_eq!(e(&[Done, Waiting]), Copying);
        assert_eq!(e(&[Copying, Waiting]), Copying);
        assert_eq!(e(&[Waiting, Waiting]), Waiting);
        assert_eq!(e(&[]), Waiting, "an empty card");
        assert_eq!(e(&[Done, Changed, Cold]), Changed, "something to put right");
        assert_eq!(e(&[Changed, Failed]), Failed);
    }

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const WARM: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const COLD: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    #[test]
    fn an_old_clip_list_card_is_named_as_such() {
        let s = testkit::server("lib-bins-old-card");
        let old = s.cfg.paths.bins.join("P5-close");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join(card::FILE_NAME), "format: magvault-exportcard/1\nname: P5-close\n").unwrap();
        let odd = s.cfg.paths.bins.join("Odd");
        std::fs::create_dir_all(&odd).unwrap();
        std::fs::write(odd.join(card::FILE_NAME), "hello\n").unwrap();
        let list = scan(&s.cfg, &s.db).unwrap();
        let problem = |n: &str| list.iter().find(|b| b.name == n).unwrap().problem.clone().unwrap();
        assert_eq!(problem("P5-close"), "an old clip-list card (magvault-exportcard/1, before D35): not an export");
        assert_eq!(problem("Odd"), "exportcard.txt is not an export card Magvault reads");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn an_export_being_built_is_listed_as_building_and_other_hidden_folders_are_not() {
        let s = testkit::server("lib-bins-building");
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, WARM, P, &[("A/C1.MP4", b"one")]);
        let apply = |r: Request| {
            super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "2026-11-22T14:30:00Z").unwrap();
        };
        apply(Request::export_create(X, P, "Cuts").unwrap());
        apply(Request::export_add(X, WARM).unwrap());
        std::fs::create_dir_all(s.cfg.paths.bins.join(".exporting-Unknown")).unwrap();
        let list = scan(&s.cfg, &s.db).unwrap();
        assert_eq!(list.len(), 1, "a hidden folder the database does not know is not listed");
        let b = &list[0];
        assert_eq!((b.name.as_str(), b.building, b.export_id.as_deref()), ("Cuts", true, Some(X)));
        assert_eq!(b.mags.len(), 1);
        let top = &on_disk(b)[0];
        assert_eq!((top.name.as_str(), top.note.as_str()), ("bins/.exporting-Cuts/", "hidden until every mag is in"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_changed_mag_and_a_removed_export_are_seen_as_soon_as_the_bins_are_read() {
        let s = testkit::server("lib-bins-changed");
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag_on_disk(&s, WARM, P, &[("A/C1.MP4", b"one")]);
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        for r in [Request::export_create(X, P, "Cuts").unwrap(), Request::export_add(X, WARM).unwrap()] {
            crate::projects::apply(&s.cfg, &s.db, &log, &r, "op").unwrap();
        }
        super::super::export::drain(&s.cfg, &s.db, &log);
        let read = || scan(&s.cfg, &s.db).unwrap().remove(0);
        assert_eq!((read().status(), read().why()), (Some(BinStatus::Done), None));
        let dir = s.cfg.paths.bins.join("Cuts");
        std::fs::remove_file(dir.join(testkit::folder(WARM)).join("A/C1.MP4")).unwrap();
        let b = read();
        assert_eq!((b.status(), b.counts()[5]), (Some(BinStatus::Changed), (BinStatus::Changed, 1)));
        assert!(b.why().unwrap().contains("A/C1.MP4 is missing; export the mag again"), "{:?}", b.why());
        std::fs::remove_dir_all(dir.join(testkit::folder(WARM))).unwrap();
        assert!(on_disk(&read()).iter().any(|l| l.note == "deleted"));
        std::fs::remove_dir_all(&dir).unwrap();
        let b = read();
        assert_eq!((b.name.as_str(), b.status(), b.mags.len()), ("Cuts", Some(BinStatus::Removed), 1));
        assert!(b.why().unwrap().contains("export under this name again"));
        assert_eq!(on_disk(&b).len(), 1);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_bins_are_listed_from_their_cards_with_status_and_files() {
        let s = testkit::server("lib-bins-scan");
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, WARM, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        testkit::mag(&s.db, COLD, P, &[("B/C9.MP4", b"nine")]);
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[COLD.into()]).unwrap();
        let apply = |r: Request| {
            super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "2026-11-22T14:30:00Z").unwrap();
        };
        apply(Request::export_create(X, P, "Cuts").unwrap());
        apply(Request::export_add(X, WARM).unwrap());
        crate::library::export::show_for_test(&s.cfg, "Cuts").unwrap();
        // A folder without a card, a hidden one, and a file are not exports (the first is
        // listed with its problem).
        std::fs::create_dir_all(s.cfg.paths.bins.join("Loose")).unwrap();
        std::fs::create_dir_all(s.cfg.paths.bins.join(".tmp")).unwrap();
        std::fs::write(s.cfg.paths.bins.join("note.txt"), b"x").unwrap();

        let list = scan(&s.cfg, &s.db).unwrap();
        assert_eq!(list.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Cuts", "Loose"]);
        let b = &list[0];
        assert_eq!((b.status(), b.date(), b.export_id.as_deref()), (Some(BinStatus::Waiting), "2026-11-22", Some(X)));
        assert_eq!((list[1].status(), list[1].problem.is_some()), (None, true));
        // Each mag is named in the export's project (D1), not by its folder.
        let k = &b.mags[0];
        assert!(k.name.contains("_Bamba_") && k.name.ends_with("Mag01") && k.name != k.folder, "{k:?}");

        apply(Request::export_add(X, COLD).unwrap());
        let b = scan(&s.cfg, &s.db).unwrap().remove(0);
        assert_eq!(b.status(), Some(BinStatus::Cold));
        let counts = b.counts();
        assert_eq!((counts[2], counts[3]), ((BinStatus::Waiting, 1), (BinStatus::Cold, 1)));

        // The warm mag copied (the export copy sets it: by hand here); the cold one not yet.
        let warm = testkit::folder(WARM);
        exports::set_state(&s.db, X, WARM, ExportState::Done, None, "t").unwrap();
        let mag_dir = s.cfg.paths.bins.join("Cuts").join(&warm).join("A");
        std::fs::create_dir_all(&mag_dir).unwrap();
        std::fs::write(mag_dir.join("C1.MP4"), b"one").unwrap();
        std::fs::create_dir_all(s.cfg.paths.bins.join("Cuts").join(".exporting-x")).unwrap();
        let b = scan(&s.cfg, &s.db).unwrap().remove(0);
        let disk: Vec<(usize, String, String)> = on_disk(&b).into_iter().map(|l| (l.depth, l.name, l.note)).collect();
        assert_eq!(
            disk,
            [
                (0, "bins/Cuts/".to_string(), String::new()),
                (1, "exportcard.txt".into(), String::new()),
                (1, "exportcard.txt.backup".into(), String::new()),
                (1, format!("{warm}/"), String::new()),
                (2, "A/C1.MP4".into(), String::new()),
                (1, format!("{}/", testkit::folder(COLD)), "no files yet".into()),
            ]
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
