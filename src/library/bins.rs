//! What the Export bins browser shows (PLAN.md "Export bins", "Export bins browser"):
//! the exports found by walking `bins/` and reading each `exportcard.txt` (the folders
//! are the record), each clip's and each export's status, and an export folder as it is on
//! disk. Read-only: nothing here writes.
//!
//! Status rules (PLAN.md "Status rules"): a clip is `done` once copied, `copying` while it
//! is, otherwise `cold` when its mag is not online (cold, or being pulled back) and `warm`
//! when it is. An export is `cold` if any clip is cold, `done` when every clip is copied,
//! `copying` while some are copied or being copied, and `warm` otherwise. "Copied" is the
//! database's `copy_status: done`, which the copy step (a later pass) sets once a file is
//! copied and checked; nothing sets it yet, so today an export is warm or cold.

use super::card::{self, ExportCard};
use super::store::{self as exports, CopyStatus};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::mag::store::{self as mags, MagStatus};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

crate::text_enum! {
    /// A clip's or an export's status in the browser (PLAN.md: warm / cold / copying /
    /// done).
    pub enum BinStatus {
        Warm = "warm",
        Cold = "cold",
        Copying = "copying",
        Done = "done",
    }
}

/// A clip of an export card, with its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinClip {
    pub mag_folder: String,
    /// The mag's display name in the export's project (PLAN.md D1, D2); its folder for a mag
    /// the database does not know.
    pub mag_name: String,
    pub original_filename: String,
    pub in_point: String,
    pub out_point: String,
    pub status: BinStatus,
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
    pub clips: Vec<BinClip>,
}

impl Bin {
    /// The export's status; `None` without a card.
    pub fn status(&self) -> Option<BinStatus> {
        self.card.as_ref().map(|_| export_status(&self.clips))
    }

    /// The card's `created` date (`2026-11-22`).
    pub fn date(&self) -> &str {
        self.card.as_ref().map(|c| c.created.get(..10).unwrap_or(&c.created)).unwrap_or("")
    }

    /// How many clips have each status, in the order done, copying, warm, cold.
    pub fn counts(&self) -> [(BinStatus, usize); 4] {
        let n = |s: BinStatus| self.clips.iter().filter(|c| c.status == s).count();
        [BinStatus::Done, BinStatus::Copying, BinStatus::Warm, BinStatus::Cold].map(|s| (s, n(s)))
    }
}

/// A clip's status from its copy and its mag's state (`None`: no such mag on the server).
pub fn clip_status(copy: CopyStatus, mag: Option<MagStatus>) -> BinStatus {
    match (copy, mag) {
        (CopyStatus::Done, _) => BinStatus::Done,
        (CopyStatus::Copying, _) => BinStatus::Copying,
        // A failed copy is copied again from where the mag is.
        (_, Some(MagStatus::Online)) => BinStatus::Warm,
        _ => BinStatus::Cold,
    }
}

/// An export's status from its clips' (PLAN.md "Status rules").
pub fn export_status(clips: &[BinClip]) -> BinStatus {
    let any = |s: BinStatus| clips.iter().any(|c| c.status == s);
    if any(BinStatus::Cold) {
        BinStatus::Cold
    } else if !clips.is_empty() && clips.iter().all(|c| c.status == BinStatus::Done) {
        BinStatus::Done
    } else if any(BinStatus::Copying) || any(BinStatus::Done) {
        BinStatus::Copying
    } else {
        BinStatus::Warm
    }
}

/// Every folder under `bins/`, newest card first (folders without a card last, by name).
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
        if name.starts_with('.') {
            continue;
        }
        out.push(bin(db, &states, &named, name, dir)?);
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

fn bin(db: &Db, states: &BTreeMap<String, MagStatus>, named: &Named, name: String, dir: PathBuf) -> Result<Bin> {
    let export = exports::by_name(db, &name)?;
    let mut b = Bin {
        name,
        card: None,
        problem: None,
        export_id: export.as_ref().map(|e| e.id.clone()),
        clips: Vec::new(),
        dir,
    };
    if !b.dir.join(card::FILE_NAME).is_file() {
        b.problem = Some(format!("no {} in this folder", card::FILE_NAME));
        return Ok(b);
    }
    let Some(c) = ExportCard::read(&b.dir) else {
        b.problem = Some(format!("{} cannot be read", card::FILE_NAME));
        return Ok(b);
    };
    // The copy state of each clip, from the database (a folder it does not know: none copied).
    let copies: BTreeMap<(String, String), CopyStatus> = match &export {
        Some(e) => exports::clips(db, &e.id)?
            .into_iter()
            .map(|x| ((x.mag_folder, x.original_filename), x.copy_status))
            .collect(),
        None => BTreeMap::new(),
    };
    b.clips = c
        .clips
        .iter()
        .map(|k| {
            let copy = copies.get(&(k.mag_folder.clone(), k.original_filename.clone())).copied();
            BinClip {
                mag_folder: k.mag_folder.clone(),
                mag_name: named.name(&k.mag_folder, &c.project_uuid),
                original_filename: k.original_filename.clone(),
                in_point: k.in_point.clone(),
                out_point: k.out_point.clone(),
                status: clip_status(copy.unwrap_or(CopyStatus::Pending), states.get(&k.mag_folder).copied()),
            }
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

/// The export folder as it is: its files, then each subfolder (a source mag) with the
/// files under it (clips and sidecars, as named on the mag), then the card's mags that
/// have no folder yet. Files being copied are marked.
pub fn on_disk(b: &Bin) -> Vec<DiskLine> {
    let line = |depth, name: String, note: &str| DiskLine { depth, name, note: note.into() };
    let mut out = vec![line(0, format!("bins/{}/", b.name), "")];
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
        if e.path().is_dir() {
            dirs.push(name);
        } else {
            files.push(name);
        }
    }
    files.sort();
    dirs.sort();
    out.extend(files.into_iter().map(|f| line(1, f, "")));
    // A clip is named by its file name on the card; the copy may keep the mag's subfolders.
    let copying = |folder: &str, rel: &str| {
        let name = Path::new(rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        b.clips.iter().any(|c| c.status == BinStatus::Copying && c.mag_folder == folder && c.original_filename == name)
    };
    for d in &dirs {
        let mut inner = Vec::new();
        walk(&b.dir.join(d), "", &mut inner);
        inner.sort();
        let empty = if inner.is_empty() { "no files yet" } else { "" };
        out.push(line(1, format!("{d}/"), empty));
        out.extend(inner.into_iter().map(|f| {
            let note = if copying(d, &f) { BinStatus::Copying.as_str() } else { "" };
            line(2, f, note)
        }));
    }
    let mut missing: Vec<&str> =
        b.clips.iter().map(|c| c.mag_folder.as_str()).filter(|f| !dirs.iter().any(|d| d == f)).collect();
    missing.dedup();
    out.extend(missing.into_iter().map(|f| line(1, format!("{f}/"), "no files yet")));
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
    use crate::projects::{Request, RequestAction};
    use crate::testkit;

    fn clip(status: BinStatus) -> BinClip {
        BinClip {
            mag_folder: "m".into(),
            mag_name: "m".into(),
            original_filename: "c".into(),
            in_point: String::new(),
            out_point: String::new(),
            status,
        }
    }

    #[test]
    fn the_status_rules() {
        use BinStatus::*;
        assert_eq!(clip_status(CopyStatus::Done, Some(MagStatus::Cold)), Done, "copied: done wherever the mag is");
        assert_eq!(clip_status(CopyStatus::Copying, Some(MagStatus::Online)), Copying);
        assert_eq!(clip_status(CopyStatus::Pending, Some(MagStatus::Online)), Warm);
        assert_eq!(clip_status(CopyStatus::Failed, Some(MagStatus::Online)), Warm, "copied again");
        assert_eq!(clip_status(CopyStatus::Pending, Some(MagStatus::Cold)), Cold);
        assert_eq!(clip_status(CopyStatus::Pending, Some(MagStatus::Pulling)), Cold, "not online yet");
        assert_eq!(clip_status(CopyStatus::Pending, None), Cold, "no such mag on the server");
        let e = |s: &[BinStatus]| export_status(&s.iter().map(|&s| clip(s)).collect::<Vec<_>>());
        assert_eq!(e(&[Done, Copying, Warm, Cold]), Cold, "any cold clip");
        assert_eq!(e(&[Done, Done]), Done, "every clip copied");
        assert_eq!(e(&[Done, Warm]), Copying);
        assert_eq!(e(&[Copying, Warm]), Copying);
        assert_eq!(e(&[Warm, Warm]), Warm);
        assert_eq!(e(&[]), Warm, "an empty card");
    }

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const WARM: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const COLD: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    #[test]
    fn the_bins_are_listed_from_their_cards_with_status_and_files() {
        let s = testkit::server("lib-bins-scan");
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, WARM, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        testkit::mag(&s.db, COLD, P, &[("B/C9.MP4", b"nine")]);
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[COLD.into()]).unwrap();
        let apply = |action, fill: &dyn Fn(&mut Request)| {
            let mut r = Request::new(action).unwrap();
            r.library_mut().export = X.into();
            fill(&mut r);
            super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "2026-11-22T14:30:00Z").unwrap();
        };
        apply(RequestAction::ExportCreate, &|r| {
            (r.library_mut().name, r.library_mut().project) = ("Cuts".into(), P.into())
        });
        apply(RequestAction::ExportAdd, &|r| r.library_mut().clip = testkit::clip_id(WARM, 0));
        // A folder without a card, a hidden one, and a file are not exports (the first is
        // listed with its problem).
        std::fs::create_dir_all(s.cfg.paths.bins.join("Loose")).unwrap();
        std::fs::create_dir_all(s.cfg.paths.bins.join(".tmp")).unwrap();
        std::fs::write(s.cfg.paths.bins.join("note.txt"), b"x").unwrap();

        let list = scan(&s.cfg, &s.db).unwrap();
        assert_eq!(list.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Cuts", "Loose"]);
        let b = &list[0];
        assert_eq!((b.status(), b.date(), b.export_id.as_deref()), (Some(BinStatus::Warm), "2026-11-22", Some(X)));
        assert_eq!((list[1].status(), list[1].problem.is_some()), (None, true));
        // Each clip names its mag in the export's project (D1), not by its folder.
        let k = &b.clips[0];
        assert!(k.mag_name.contains("_Bamba_") && k.mag_name.ends_with("Mag01") && k.mag_name != k.mag_folder, "{k:?}");

        apply(RequestAction::ExportAdd, &|r| r.library_mut().clip = testkit::clip_id(COLD, 0));
        let b = scan(&s.cfg, &s.db).unwrap().remove(0);
        assert_eq!(b.status(), Some(BinStatus::Cold));
        assert_eq!(
            b.counts(),
            [(BinStatus::Done, 0), (BinStatus::Copying, 0), (BinStatus::Warm, 1), (BinStatus::Cold, 1)]
        );

        // A copy in progress (the copy step is a later pass: set by hand here).
        let warm_folder = b.clips.iter().find(|c| c.status == BinStatus::Warm).unwrap().mag_folder.clone();
        s.db.execute(
            "UPDATE export_clips SET copy_status = 'copying' WHERE clip_id = ?1",
            &[testkit::clip_id(WARM, 0).into()],
        )
        .unwrap();
        let mag_dir = s.cfg.paths.bins.join("Cuts").join(&warm_folder).join("A");
        std::fs::create_dir_all(&mag_dir).unwrap();
        std::fs::write(mag_dir.join("C1.MP4"), b"part").unwrap();
        let b = scan(&s.cfg, &s.db).unwrap().remove(0);
        let disk: Vec<(usize, String, String)> = on_disk(&b).into_iter().map(|l| (l.depth, l.name, l.note)).collect();
        let cold_folder = b.clips.iter().find(|c| c.status == BinStatus::Cold).unwrap().mag_folder.clone();
        assert_eq!(
            disk,
            [
                (0, "bins/Cuts/".to_string(), String::new()),
                (1, "exportcard.txt".into(), String::new()),
                (1, "exportcard.txt.backup".into(), String::new()),
                (1, format!("{warm_folder}/"), String::new()),
                (2, "A/C1.MP4".into(), "copying".into()),
                (1, format!("{cold_folder}/"), "no files yet".into()),
            ]
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
