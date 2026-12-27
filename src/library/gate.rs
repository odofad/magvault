//! What the gate answers a client's Library (PLAN.md "Library module", client): every
//! project, a project's mags with their state, a mag's clips with their proxy state, and an
//! export; and the export requests a client queues for serve. Each answer has a version
//! line (rulebook §17); the client reads it with the parser beside its writer here.
//!
//! These verbs read the server's database (read-only) and the export cards, so the gate
//! needs the server config: `--config <dir>` on the key's command line.

use super::store as exports;
use super::ExportView;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mag::store::{self as mags, MagState, MagStatus, ProxyStatus};
use crate::projects::store::ProjectStatus;
use crate::projects::Kind;
use crate::projects::RequestAction;
use crate::textfile::{version_line, versioned};
use std::path::Path;

pub const PROJECTS_FORMAT: &str = "magvault-library-projects/1";
pub const MAGS_FORMAT: &str = "magvault-library-mags/3";
/// The answer before mags had display names (read too: an older server's).
const MAGS_FORMAT_2: &str = "magvault-library-mags/2";
pub const CLIPS_FORMAT: &str = "magvault-library-clips/2";
/// The answer before clips had their frame rate (read too: an older server's).
const CLIPS_FORMAT_1: &str = "magvault-library-clips/1";
pub const EXPORT_FORMAT: &str = "magvault-library-export/2";
pub const EXPORTS_FORMAT: &str = "magvault-library-exports/1";
const SEP: &str = " | ";

crate::text_enum! {
    /// The gate's Library verbs that read (the export requests are the request actions).
    pub enum LibraryVerb {
        /// Every project, open and closed.
        Projects = "library-projects",
        /// `library-mags <project uuid>`.
        Mags = "library-mags",
        /// `library-clips <mag uuid>`.
        Clips = "library-clips",
        /// `library-export <export uuid>`.
        Export = "library-export",
        /// Every export's name and project (the name prompt reopens one by name).
        Exports = "library-exports",
    }
}

/// The gate's Library verbs: the reply, or `None` when `words` is not one of them. `cfg`
/// loads the server config, only for these verbs. An export request is refused.
pub fn gate_verb(words: &[&str], cfg: &dyn Fn() -> Result<Config>) -> Option<Result<String>> {
    let (first, args) = words.split_first()?;
    if let Ok(v) = first.parse::<LibraryVerb>() {
        return Some(cfg().and_then(|cfg| read_verb(&cfg, v, args)));
    }
    // Exports are the server admin's (D35): a client's export request is refused, said
    // plainly rather than as an unknown command.
    let action = first.parse::<RequestAction>().ok().filter(|a| a.group() == crate::projects::Group::Library)?;
    Some(Err(Error::with(
        crate::error::ErrorKind::Refused,
        format!("{action}: exports are the server admin's; nothing was sent"),
    )))
}

fn read_verb(cfg: &Config, v: LibraryVerb, args: &[&str]) -> Result<String> {
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    let id = |args: &[&str]| match args {
        [id] if crate::util::uuid_ok(id) => Ok(id.to_string()),
        _ => Err(Error::new(format!("{v} needs one UUID"))),
    };
    match v {
        LibraryVerb::Projects => projects_text(&db),
        LibraryVerb::Mags => mags_text(&db, cfg, &id(args)?),
        LibraryVerb::Clips => clips_text(&db, &cfg.paths.proxies, &id(args)?),
        LibraryVerb::Export => export_text(&db, &id(args)?),
        LibraryVerb::Exports => exports_text(&db),
    }
}

/// `uuid | status | kind | name` (the name last: it may hold the separator).
pub fn projects_text(db: &Db) -> Result<String> {
    let mut out = version_line(PROJECTS_FORMAT);
    // Unassigned first, then open, then closed (PLAN.md D35).
    for p in crate::projects::store::list(db)? {
        out.push_str(&format!("{}{SEP}{}{SEP}{}{SEP}{}\n", p.id, p.status().as_str(), p.kind.as_str(), p.name));
    }
    Ok(out)
}

/// A project as the Library lists it (`library-projects`): only what the Library shows,
/// so it is never taken for a stored project with blank fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibProject {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub status: ProjectStatus,
}

impl LibProject {
    /// The name, `(T)` after a temp's.
    pub fn label(&self) -> String {
        format!("{}{}", self.name, self.kind.suffix())
    }
}

/// Any status word but `open` reads as closed.
pub fn parse_projects(text: &str) -> Vec<LibProject> {
    let Ok(text) = versioned(text, PROJECTS_FORMAT) else { return Vec::new() };
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(4, SEP);
            let (id, status, kind, name) = (f.next()?, f.next()?, f.next()?, f.next()?);
            let status =
                if status == ProjectStatus::Open.as_str() { ProjectStatus::Open } else { ProjectStatus::Closed };
            Some(LibProject { id: id.into(), name: name.into(), kind: Kind::parse(kind)?, status })
        })
        .collect()
}

/// A mag as the client's Library sees it: its state, and whether its folder is on the
/// server (a cold one that is is "warm & cold").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibMag {
    pub mag: MagState,
    /// Its display name in the project asked about (PLAN.md D1, D2); its folder in an
    /// answer from before names (`/2`).
    pub name: String,
    pub on_server: bool,
}

/// `uuid | state | on server (yes/no) | name | folder`, newest folder first; the name is the
/// mag's in `project` (D1: the project in context).
///
/// # Errors
/// A database error, or a mag folder that cannot be looked at (not a missing one): a
/// wrong answer ("no") would hide a missing permission.
pub fn mags_text(db: &Db, cfg: &crate::config::Config, project: &str) -> Result<String> {
    let names = crate::mag::names::Names::load(db, &crate::profiles::load_cameras(&cfg.paths.cameras).profiles)?;
    let mut out = version_line(MAGS_FORMAT);
    for m in mags::states_of_project(db, project)? {
        let here = if crate::mag::on_server(&cfg.paths.mags, &m.folder)? { "yes" } else { "no" };
        let name = names.or_folder(&m.id, &m.folder, Some(project));
        out.push_str(&format!("{}{SEP}{}{SEP}{here}{SEP}{name}{SEP}{}\n", m.id, m.status, m.folder));
    }
    Ok(out)
}

/// The mags of a `/3` answer, or of a `/2` one (no names: each named by its folder).
pub fn parse_mags(text: &str) -> Vec<LibMag> {
    let (text, named) = match (versioned(text, MAGS_FORMAT), versioned(text, MAGS_FORMAT_2)) {
        (Ok(t), _) => (t, true),
        (_, Ok(t)) => (t, false),
        _ => return Vec::new(),
    };
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(if named { 5 } else { 4 }, SEP);
            let (id, status, here) = (f.next()?, f.next()?, f.next()?);
            let name = if named { f.next()? } else { "" };
            let folder = f.next()?;
            let mag = MagState { id: id.into(), status: status.parse().ok()?, folder: folder.into() };
            let name = if named { name.to_string() } else { folder.to_string() };
            Some(LibMag { mag, name, on_server: here == "yes" })
        })
        .collect()
}

/// A clip as the client's Library sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibClip {
    pub id: String,
    pub rel: String,
    /// The server's 320p proxy.
    pub proxy: ProxyStatus,
    /// The proxy file's extension on the server (`mp4`), empty when there is no file.
    pub proxy_ext: String,
    /// The frame rate as stored (`25/1i`), empty when not known (or from a `/1` answer).
    pub fps: String,
}

impl LibClip {
    /// The proxy's path under its mag folder in `proxies/db/` (and in the client's cache).
    pub fn proxy_rel(&self) -> Option<String> {
        (!self.proxy_ext.is_empty()).then(|| format!("{}.{}", self.rel, self.proxy_ext))
    }
}

/// `uuid | proxy state | proxy extension or - | frame rate or - | path`, by path. The extension is the one
/// of the file in `proxies/db/<folder>/` (the encoder writes `<path>.<container>`).
///
/// # Errors
/// A database error, or a proxy folder that is there but cannot be read.
pub fn clips_text(db: &Db, proxies: &Path, mag: &str) -> Result<String> {
    let mut out = version_line(CLIPS_FORMAT);
    let Some(m) = mags::get(db, mag)? else { return Ok(out) };
    let dir = proxies.join("db").join(&m.folder);
    for c in mags::clips_of(db, mag)? {
        let ext = proxy_ext(&dir, &c.relative_path)
            .map_err(|e| unreadable(&format!("the proxies of {} in proxies/db", c.relative_path), &e))?
            .unwrap_or_else(|| "-".into());
        let fps = c.fps.as_deref().filter(|f| !f.is_empty()).unwrap_or("-");
        out.push_str(&format!("{}{SEP}{}{SEP}{ext}{SEP}{fps}{SEP}{}\n", c.id, c.proxy_status, c.relative_path));
    }
    Ok(out)
}

/// The extension of `<dir>/<rel>.<ext>`, a file. `None` when there is none, or no folder
/// for it yet; an error when the folder is there but cannot be read.
pub(crate) fn proxy_ext(dir: &Path, rel: &str) -> std::io::Result<Option<String>> {
    let path = dir.join(rel);
    let (Some(name), Some(parent)) = (path.file_name().and_then(|n| n.to_str()), path.parent()) else {
        return Ok(None);
    };
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(entries.flatten().find_map(|e| {
        let n = e.file_name().into_string().ok()?;
        let ext = proxy_ext_of(&n, name)?;
        e.file_type().ok()?.is_file().then(|| ext.to_string())
    }))
}

/// The extension when `entry` is the name of clip file `clip`'s proxy (`C1.MP4.mp4` for
/// `C1.MP4`: the encoder writes `<clip>.<container>`).
pub fn proxy_ext_of<'a>(entry: &'a str, clip: &str) -> Option<&'a str> {
    let ext = entry.strip_prefix(clip)?.strip_prefix('.')?;
    (!ext.is_empty() && !ext.contains('.')).then_some(ext)
}

/// A file or folder the reader has no access to: named, with the system's reason.
fn unreadable(what: &str, e: &std::io::Error) -> crate::error::Error {
    crate::error::Error::new(format!("cannot read {what}: {e}"))
}

pub fn parse_clips(text: &str) -> Vec<LibClip> {
    let (text, rated) = match (versioned(text, CLIPS_FORMAT), versioned(text, CLIPS_FORMAT_1)) {
        (Ok(t), _) => (t, true),
        (_, Ok(t)) => (t, false),
        _ => return Vec::new(),
    };
    let word = |v: &str| if v == "-" { String::new() } else { v.to_string() };
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(if rated { 5 } else { 4 }, SEP);
            let (id, proxy, ext) = (f.next()?, f.next()?, f.next()?);
            let fps = if rated { word(f.next()?) } else { String::new() };
            let rel = f.next()?;
            Some(LibClip { id: id.into(), proxy: proxy.parse().ok()?, proxy_ext: word(ext), fps, rel: rel.into() })
        })
        .collect()
}

/// `id:`, `name:`, `project:`, then `mag: uuid | mag state | copy state | folder` (the folder
/// last), `why: mag uuid | reason` after a mag whose copy failed, and `pull: mag uuid | state`
/// lines, each with `held: mag uuid | zmag-02 or zmag-05` after it where a zmag has the mag.
pub fn export_text(db: &Db, export: &str) -> Result<String> {
    let mut out = version_line(EXPORT_FORMAT);
    let Some(e) = exports::get(db, export)? else { return Ok(out) };
    out.push_str(&format!("id: {}\nname: {}\nproject: {}\n", e.id, e.name, e.project_id));
    for m in exports::mags(db, export)? {
        let f = [m.mag_id.as_str(), m.mag_status.as_str(), m.state.as_str(), &m.folder];
        out.push_str(&format!("mag: {}\n", f.join(SEP)));
        if !m.error.is_empty() {
            out.push_str(&format!("why: {}{SEP}{}\n", m.mag_id, crate::util::esc(&m.error)));
        }
    }
    for p in exports::pulls_of(db, export)? {
        out.push_str(&format!("pull: {}{SEP}{}\n", p.mag_id, p.status));
        if !p.held_by.is_empty() {
            out.push_str(&format!("held: {}{SEP}{}\n", p.mag_id, p.held_by));
        }
    }
    Ok(out)
}

/// `uuid | project uuid or - | name` (the name last), by name.
pub fn exports_text(db: &Db) -> Result<String> {
    let mut out = version_line(EXPORTS_FORMAT);
    for e in exports::names(db)? {
        let project = if e.project_id.is_empty() { "-" } else { e.project_id.as_str() };
        out.push_str(&format!("{}{SEP}{project}{SEP}{}\n", e.id, e.name));
    }
    Ok(out)
}

pub fn parse_exports(text: &str) -> Vec<super::ExportName> {
    let Ok(text) = versioned(text, EXPORTS_FORMAT) else { return Vec::new() };
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, SEP);
            let (id, project, name) = (f.next()?, f.next()?, f.next()?);
            let project_id = if project == "-" { String::new() } else { project.into() };
            Some(super::ExportName { id: id.into(), name: name.into(), project_id, removed: false })
        })
        .collect()
}

/// The export, or `None` when the server has no such export.
pub fn parse_export(text: &str) -> Option<ExportView> {
    let text = versioned(text, EXPORT_FORMAT).ok()?;
    let mut e = ExportView::default();
    for l in text.lines() {
        let (k, v) = l.split_once(": ").unwrap_or((l.trim_end_matches(':'), ""));
        match k {
            "id" => e.id = v.into(),
            "name" => e.name = v.into(),
            "project" => e.project_id = v.into(),
            "mag" => e.mags.extend(export_mag(v)),
            "why" => {
                let (mag, why) = v.split_once(SEP).unwrap_or((v, ""));
                if let Some(m) = e.mags.iter_mut().find(|m| m.mag_id == mag) {
                    m.error = why.into();
                }
            }
            "pull" => e.pulls.extend(pull(v, &e.id)),
            "held" => {
                let (mag, zmags) = v.split_once(SEP).unwrap_or((v, ""));
                for p in e.pulls.iter_mut().filter(|p| p.mag_id == mag) {
                    p.held_by = zmags.into();
                }
            }
            _ => {}
        }
    }
    (!e.id.is_empty()).then_some(e)
}

fn export_mag(v: &str) -> Option<exports::ExportMag> {
    let mut f = v.splitn(4, SEP);
    let (mag, status, state, folder) = (f.next()?, f.next()?, f.next()?, f.next()?);
    Some(exports::ExportMag {
        mag_id: mag.into(),
        folder: folder.into(),
        mag_status: status.parse::<MagStatus>().ok()?,
        state: state.parse().ok()?,
        error: String::new(),
        added_at: String::new(),
        done_at: String::new(),
        changed: String::new(),
        hash_error: String::new(),
        check_asked: false,
    })
}

fn pull(v: &str, export: &str) -> Option<exports::ColdPull> {
    let (mag, state) = v.split_once(SEP)?;
    Some(exports::ColdPull {
        id: String::new(),
        mag_id: mag.into(),
        export_id: export.into(),
        status: state.parse().ok()?,
        held_by: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Request;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    #[test]
    fn the_answers_read_back_on_the_client() {
        let s = testkit::server("lib-gate-text");
        testkit::project(&s.db, P, "Bamba Cuts", Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[M.into()]).unwrap();
        let ps = parse_projects(&projects_text(&s.db).unwrap());
        assert_eq!((ps[0].name.as_str(), ps[0].kind), ("Unassigned", Kind::Unassigned), "first (D35)");
        assert_eq!(
            (ps[1].id.as_str(), ps[1].name.as_str(), ps[1].status, ps[1].kind),
            (P, "Bamba Cuts", ProjectStatus::Open, Kind::Real)
        );
        let ms = parse_mags(&mags_text(&s.db, &s.cfg, P).unwrap());
        assert_eq!((ms[0].mag.id.as_str(), ms[0].mag.status, ms[0].on_server), (M, MagStatus::Cold, false));
        assert_eq!(ms[0].name, "2026_12_01_Bamba_Cuts_FS5_Mag01", "its name in the project asked about (D1)");
        // An older server's answer (/2) still reads, each mag named by its folder.
        let old = format!("format: magvault-library-mags/2\n{M} | cold | no | {}\n", ms[0].mag.folder);
        assert_eq!(parse_mags(&old)[0].name, ms[0].mag.folder);
        let folder = mags::get(&s.db, M).unwrap().unwrap().folder;
        std::fs::create_dir_all(s.cfg.paths.mags.join(&folder)).unwrap();
        assert!(parse_mags(&mags_text(&s.db, &s.cfg, P).unwrap())[0].on_server, "warm & cold");
        let px = s.cfg.paths.proxies.join("db").join(&folder).join("A");
        std::fs::create_dir_all(&px).unwrap();
        std::fs::write(px.join("C1.MP4.mp4"), b"p").unwrap();
        std::fs::write(px.join("C1.MP4.mp4.part"), b"p").unwrap();
        s.db.execute("UPDATE clips SET proxy_status = 'ready' WHERE relative_path = 'A/C1.MP4'", &[]).unwrap();
        let cs = parse_clips(&clips_text(&s.db, &s.cfg.paths.proxies, M).unwrap());
        let got: Vec<_> = cs.iter().map(|c| (c.rel.as_str(), c.proxy, c.proxy_rel())).collect();
        assert_eq!(
            got,
            [("A/C1.MP4", ProxyStatus::Ready, Some("A/C1.MP4.mp4".to_string())), ("A/C2.MP4", ProxyStatus::None, None)]
        );
        assert_eq!(cs[0].fps, "25", "the frame rate as stored");
        let old = parse_clips("format: magvault-library-clips/1\nc1 | ready | mp4 | A/C1.MP4\n");
        assert_eq!((old[0].rel.as_str(), old[0].fps.as_str()), ("A/C1.MP4", ""), "an older server's answer");
        assert_eq!(parse_export(&export_text(&s.db, X).unwrap()), None, "no such export");
        for r in [Request::export_create(X, P, "Cuts").unwrap(), Request::export_add(X, M).unwrap()] {
            super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "t").unwrap();
        }
        let e = parse_export(&export_text(&s.db, X).unwrap()).unwrap();
        assert_eq!((e.name.as_str(), e.project_id.as_str()), ("Cuts", P));
        assert_eq!(
            (e.mags.len(), e.mags[0].mag_status, e.mags[0].state, e.mags[0].folder.as_str()),
            (1, MagStatus::Cold, exports::ExportState::Pulling, folder.as_str())
        );
        assert_eq!((e.pulls.len(), e.pulls[0].status), (1, exports::PullStatus::Pending));
        assert_eq!(e.pulls[0].held_by, "", "no zmag has it");
        let held =
            format!("format: {EXPORT_FORMAT}\nid: {X}\npull: {M} | dock_needed\nheld: {M} | zmag-02 or zmag-05\n");
        assert_eq!(parse_export(&held).unwrap().pulls[0].held_by, "zmag-02 or zmag-05");
        let names = parse_exports(&exports_text(&s.db).unwrap());
        assert_eq!(
            names,
            [super::super::ExportName { id: X.into(), name: "Cuts".into(), project_id: P.into(), removed: false }]
        );
        // Another version is not read.
        assert!(parse_mags("format: magvault-library-mags/1\nx | online | y\n").is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_read_that_fails_is_an_error_naming_what_not_a_wrong_answer() {
        let s = testkit::server("lib-gate-unreadable");
        testkit::project(&s.db, P, "Bamba Cuts", Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one")]);
        let folder = mags::get(&s.db, M).unwrap().unwrap().folder;
        // A file where a folder should be stands in for a missing permission (the tests may
        // run as root, who reads everything): the error is not "not found".
        let mags_file = s.root.join("mags-file");
        std::fs::write(&mags_file, b"x").unwrap();
        let mut cfg = s.cfg.clone();
        cfg.paths.mags = mags_file;
        let e = mags_text(&s.db, &cfg, P).unwrap_err().to_string();
        assert!(e.starts_with(&format!("cannot read the mag folder {folder} in mags: ")), "{e}");
        let px = s.cfg.paths.proxies.join("db").join(&folder);
        std::fs::create_dir_all(&px).unwrap();
        std::fs::write(px.join("A"), b"x").unwrap();
        let e = clips_text(&s.db, &s.cfg.paths.proxies, M).unwrap_err().to_string();
        assert!(e.starts_with("cannot read the proxies of A/C1.MP4 in proxies/db: "), "{e}");
        std::fs::remove_file(px.join("A")).unwrap();
        assert!(clips_text(&s.db, &s.cfg.paths.proxies, M).unwrap().contains(" | - | 25 | A/C1.MP4"), "no proxy yet");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
