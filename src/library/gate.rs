//! What the gate answers a client's Library (PLAN.md "Library module", client): every
//! project, a project's mags with their state, a mag's clips with their proxy state, and an
//! export; and the export requests a client queues for serve. Each answer has a version
//! line (rulebook §17); the client reads it with the parser beside its writer here.
//!
//! These verbs read the server's database (read-only) and the export cards, so the gate
//! needs the server config: `--config <dir>` on the key's command line.

use super::card::ExportCard;
use super::store as exports;
use super::ExportView;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mag::store::{self as mags, MagState, MagStatus, ProxyStatus};
use crate::projects::store::ProjectStatus;
use crate::projects::Kind;
use crate::projects::{Request, RequestAction};
use crate::textfile::{version_line, versioned};
use std::path::Path;
use std::time::Duration;

pub const PROJECTS_FORMAT: &str = "magvault-library-projects/1";
pub const MAGS_FORMAT: &str = "magvault-library-mags/3";
/// The answer before mags had display names (read too: an older server's).
const MAGS_FORMAT_2: &str = "magvault-library-mags/2";
pub const CLIPS_FORMAT: &str = "magvault-library-clips/2";
/// The answer before clips had their frame rate (read too: an older server's).
const CLIPS_FORMAT_1: &str = "magvault-library-clips/1";
pub const EXPORT_FORMAT: &str = "magvault-library-export/1";
pub const EXPORTS_FORMAT: &str = "magvault-library-exports/1";
const SEP: &str = " | ";
/// How long the gate waits for serve to answer an export request.
const ANSWER_WAIT: Duration = Duration::from_secs(30);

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
/// loads the server config, only for these verbs.
pub fn gate_verb(
    words: &[&str],
    cfg: &dyn Fn() -> Result<Config>,
    mine: &Path,
    results: &Path,
    client: &str,
) -> Option<Result<String>> {
    let (first, args) = words.split_first()?;
    if let Ok(v) = first.parse::<LibraryVerb>() {
        return Some(cfg().and_then(|cfg| read_verb(&cfg, v, args)));
    }
    let action = first.parse::<RequestAction>().ok().filter(|a| a.group() == crate::projects::Group::Library)?;
    Some(request_verb(action, args, mine, results, client))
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
        LibraryVerb::Export => export_text(cfg, &db, &id(args)?),
        LibraryVerb::Exports => exports_text(&db),
    }
}

/// `export-create <export> <project> <name>`, `export-add <export> <clip>`,
/// `export-start <export>`: queued in the client's `library/` folder with its sequence
/// number (D2); serve's answer is the reply, `ok <message>`.
fn request_verb(action: RequestAction, args: &[&str], mine: &Path, results: &Path, client: &str) -> Result<String> {
    let uuid = |s: &str| if crate::util::uuid_ok(s) { Ok(s.to_string()) } else { crate::bail!("{s:?} is not a UUID") };
    let r = match (action, args) {
        (RequestAction::ExportCreate, [export, project, name]) => {
            super::check_name(name).map_err(Error::new)?;
            Request::export_create(&uuid(export)?, &uuid(project)?, name)?
        }
        (RequestAction::ExportAdd, [export, clip]) => Request::export_add(&uuid(export)?, &uuid(clip)?)?,
        (RequestAction::ExportStart, [export]) => Request::export_start(&uuid(export)?)?,
        _ => crate::bail!("{action}: wrong arguments"),
    };
    if let Err(st) = crate::gate::serve_state(results).alive() {
        crate::bail!("{st}; nothing was sent");
    }
    let o =
        crate::projects::gate_request(mine, results, client, r, crate::layout::LIBRARY, ANSWER_WAIT)?.into_result()?;
    Ok(format!("ok {}\n", o.message))
}

/// `uuid | status | kind | name` (the name last: it may hold the separator).
pub fn projects_text(db: &Db) -> Result<String> {
    let mut out = version_line(PROJECTS_FORMAT);
    // Unassigned holds no mags until they can be sorted (PLAN.md D4, Phase 8a): not listed.
    for p in crate::projects::store::list(db)?.into_iter().filter(|p| p.kind != Kind::Unassigned) {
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
/// server (a cold one that is is "hot & cold").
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

/// Where clip `c` of mag `folder` has its proxy.
pub fn proxy_of(
    cache: &std::path::Path,
    folder: &str,
    c: &LibClip,
    pulling: &std::collections::BTreeSet<String>,
) -> ClipProxy {
    match c.proxy_rel() {
        None => ClipProxy::NotMade,
        Some(rel) if cache.join("db").join(folder).join(&rel).is_file() => ClipProxy::Local,
        Some(_) if pulling.contains(folder) => ClipProxy::Pulling,
        Some(_) => ClipProxy::Missing,
    }
}

/// The gate words of an export request after its verb, as the client sends them;
/// [`request_verb`] reads them back on the server: `export-create <export> <project>
/// <name>`, `export-add <export> <clip>`, `export-start <export>`.
pub fn request_words(r: &Request) -> Vec<String> {
    let Ok(b) = r.library() else { return Vec::new() };
    match r.action {
        RequestAction::ExportCreate => vec![b.export.clone(), b.project.clone(), b.name.clone()],
        RequestAction::ExportAdd => vec![b.export.clone(), b.clip.clone()],
        _ => vec![b.export.clone()],
    }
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
fn proxy_ext(dir: &Path, rel: &str) -> std::io::Result<Option<String>> {
    let path = dir.join(rel);
    let (Some(name), Some(parent)) = (path.file_name().and_then(|n| n.to_str()), path.parent()) else {
        return Ok(None);
    };
    let name = format!("{name}.");
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(entries.flatten().find_map(|e| {
        let n = e.file_name().into_string().ok()?;
        let ext = n.strip_prefix(&name)?;
        (!ext.is_empty() && !ext.contains('.') && e.file_type().ok()?.is_file()).then(|| ext.to_string())
    }))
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

/// `id:`, `name:`, `project:`, `started:`, then `clip: uuid | mag uuid | mag state | mag
/// folder | file name` and `pull: mag uuid | state` lines.
pub fn export_text(cfg: &Config, db: &Db, export: &str) -> Result<String> {
    let mut out = version_line(EXPORT_FORMAT);
    let Some(e) = exports::get(db, export)? else { return Ok(out) };
    let card = ExportCard::load(&cfg.paths.bins.join(&e.name))
        .map_err(|err| unreadable(&format!("the export card of {} in bins", e.name), &err))?;
    let started = card.map(|c| c.started).unwrap_or_default();
    out.push_str(&format!("id: {}\nname: {}\nproject: {}\nstarted: {started}\n", e.id, e.name, e.project_id));
    for c in exports::clips(db, export)? {
        let f = [c.clip_id.as_str(), &c.mag_id, c.mag_status.as_str(), &c.mag_folder, &c.original_filename];
        out.push_str(&format!("clip: {}\n", f.join(SEP)));
    }
    for p in exports::pulls_of(db, export)? {
        out.push_str(&format!("pull: {}{SEP}{}\n", p.mag_id, p.status));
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
            Some(super::ExportName { id: id.into(), name: name.into(), project_id })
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
            "started" => e.started = v.into(),
            "clip" => e.clips.extend(export_clip(v)),
            "pull" => e.pulls.extend(pull(v, &e.id)),
            _ => {}
        }
    }
    (!e.id.is_empty()).then_some(e)
}

fn export_clip(v: &str) -> Option<exports::ExportClip> {
    let mut f = v.splitn(5, SEP);
    let (clip, mag, state, folder, name) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
    Some(exports::ExportClip {
        clip_id: clip.into(),
        mag_id: mag.into(),
        mag_status: state.parse::<MagStatus>().ok()?,
        mag_folder: folder.into(),
        rel: name.into(),
        original_filename: name.into(),
        in_point: String::new(),
        out_point: String::new(),
        copy_status: exports::CopyStatus::Pending,
    })
}

fn pull(v: &str, export: &str) -> Option<exports::ColdPull> {
    let (mag, state) = v.split_once(SEP)?;
    Some(exports::ColdPull {
        id: String::new(),
        mag_id: mag.into(),
        export_id: export.into(),
        status: state.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!(
            (ps[0].id.as_str(), ps[0].name.as_str(), ps[0].status, ps[0].kind),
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
        assert!(parse_mags(&mags_text(&s.db, &s.cfg, P).unwrap())[0].on_server, "hot & cold");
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
        assert_eq!(parse_export(&export_text(&s.cfg, &s.db, X).unwrap()), None, "no such export");
        let apply = |action, fill: &dyn Fn(&mut Request)| {
            let mut r = Request::new(action).unwrap();
            r.library_mut().export = X.into();
            fill(&mut r);
            super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "t").unwrap();
        };
        apply(RequestAction::ExportCreate, &|r| {
            (r.library_mut().name, r.library_mut().project) = ("Cuts".into(), P.into())
        });
        apply(RequestAction::ExportAdd, &|r| r.library_mut().clip = testkit::clip_id(M, 1));
        apply(RequestAction::ExportStart, &|_| {});
        let e = parse_export(&export_text(&s.cfg, &s.db, X).unwrap()).unwrap();
        assert_eq!((e.name.as_str(), e.project_id.as_str(), e.started.as_str()), ("Cuts", P, "t"));
        assert_eq!(
            (e.clips.len(), e.clips[0].mag_status, e.clips[0].original_filename.as_str()),
            (1, MagStatus::Cold, "C2.MP4")
        );
        assert_eq!((e.pulls.len(), e.pulls[0].status), (1, exports::PullStatus::Pending));
        let names = parse_exports(&exports_text(&s.db).unwrap());
        assert_eq!(names, [super::super::ExportName { id: X.into(), name: "Cuts".into(), project_id: P.into() }]);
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
        let mut r = Request::new(RequestAction::ExportCreate).unwrap();
        (r.library_mut().export, r.library_mut().name, r.library_mut().project) = (X.into(), "Cuts".into(), P.into());
        super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "t").unwrap();
        let card = s.cfg.paths.bins.join("Cuts").join(super::super::card::FILE_NAME);
        std::fs::remove_file(&card).unwrap();
        assert!(parse_export(&export_text(&s.cfg, &s.db, X).unwrap()).is_some(), "no card: not started");
        std::fs::create_dir(&card).unwrap();
        let e = export_text(&s.cfg, &s.db, X).unwrap_err().to_string();
        assert!(e.starts_with("cannot read the export card of Cuts in bins: "), "{e}");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
