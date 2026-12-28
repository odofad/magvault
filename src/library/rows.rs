//! What the Library shows, read from the server's database: the projects, a project's mags, a
//! mag's clips and an export. A client reads the same rows from its copy of the catalogue
//! ([`super::source::Copy`]).

use super::store as exports;
use super::ExportView;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::mag::store::{self as mags, MagState, ProxyStatus};
use crate::projects::store::ProjectStatus;
use crate::projects::Kind;
use std::path::Path;

/// A project as the Library lists it: only what the Library shows,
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

/// Every project: Unassigned first, then the open ones, then the closed (PLAN.md D35).
///
/// # Errors
/// A database error.
pub fn projects(db: &Db) -> Result<Vec<LibProject>> {
    let of =
        |p: crate::projects::store::Project| LibProject { status: p.status(), id: p.id, name: p.name, kind: p.kind };
    Ok(crate::projects::store::list(db)?.into_iter().map(of).collect())
}

/// A mag as the Library lists it: its state, and whether its folder is on the
/// server (a cold one that is is "warm & cold").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibMag {
    pub mag: MagState,
    /// Its display name in the project asked about (PLAN.md D1, D2).
    pub name: String,
    pub on_server: bool,
}

/// A project's mags, newest folder first, each with its name there (D1: the project in
/// context).
///
/// # Errors
/// A database error, or a mag folder that cannot be looked at (not a missing one): a
/// wrong answer ("no") would hide a missing permission.
pub fn mags(db: &Db, cfg: &Config, project: &str) -> Result<Vec<LibMag>> {
    let names = crate::mag::names::Names::load(db, &crate::profiles::load_cameras(&cfg.paths.cameras).profiles)?;
    let of = |mag: MagState| {
        Ok(LibMag {
            name: names.or_folder(&mag.id, &mag.folder, Some(project)).to_string(),
            on_server: crate::mag::on_server(&cfg.paths.mags, &mag.folder)?,
            mag,
        })
    };
    mags::states_of_project(db, project)?.into_iter().map(of).collect()
}

/// A clip as the Library lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibClip {
    pub id: String,
    pub rel: String,
    /// The server's 320p proxy.
    pub proxy: ProxyStatus,
    /// The proxy file's extension on the server (`mp4`), empty when there is no file.
    pub proxy_ext: String,
    /// The frame rate as stored (`25/1i`), empty when not known.
    pub fps: String,
}

impl LibClip {
    /// The proxy's path under its mag folder in `proxies/db/` (and in the client's cache).
    pub fn proxy_rel(&self) -> Option<String> {
        (!self.proxy_ext.is_empty()).then(|| format!("{}.{}", self.rel, self.proxy_ext))
    }

    /// A clip with the extension of its proxy's file, where there is one.
    pub fn of(c: mags::Clip, ext: Option<String>) -> LibClip {
        LibClip {
            id: c.id,
            rel: c.relative_path,
            proxy: c.proxy_status,
            proxy_ext: ext.unwrap_or_default(),
            fps: c.fps.unwrap_or_default(),
        }
    }
}

/// A mag's clips by path, each with its proxy's file in `proxies/db/<folder>/` (the encoder
/// writes `<path>.<container>`).
///
/// # Errors
/// A database error, or a proxy folder that is there but cannot be read.
pub fn clips(db: &Db, proxies: &Path, mag: &str) -> Result<Vec<LibClip>> {
    let Some(m) = mags::get(db, mag)? else { return Ok(Vec::new()) };
    let dir = proxies.join("db").join(&m.folder);
    let of = |c: mags::Clip| {
        let ext = proxy_ext(&dir, &c.relative_path)
            .map_err(|e| unreadable(&format!("the proxies of {} in proxies/db", c.relative_path), &e))?;
        Ok(LibClip::of(c, ext))
    };
    mags::clips_of(db, mag)?.into_iter().map(of).collect()
}

/// An export with its mags and what it waits for; `None` when there is none by that id.
///
/// # Errors
/// A database error.
pub fn export(db: &Db, id: &str) -> Result<Option<ExportView>> {
    let Some(e) = exports::get(db, id)? else { return Ok(None) };
    let (mags, pulls) = (exports::mags(db, id)?, exports::pulls_of(db, id)?);
    Ok(Some(ExportView { id: e.id, name: e.name, project_id: e.project_id, mags, pulls }))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mag::store::MagStatus;
    use crate::projects::Request;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    #[test]
    fn the_rows_say_what_the_server_holds() {
        let s = testkit::server("lib-gate-text");
        testkit::project(&s.db, P, "Bamba Cuts", Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[M.into()]).unwrap();
        let ps = projects(&s.db).unwrap();
        assert_eq!((ps[0].name.as_str(), ps[0].kind), ("Unassigned", Kind::Unassigned), "first (D35)");
        assert_eq!(
            (ps[1].id.as_str(), ps[1].name.as_str(), ps[1].status, ps[1].kind),
            (P, "Bamba Cuts", ProjectStatus::Open, Kind::Real)
        );
        let ms = super::mags(&s.db, &s.cfg, P).unwrap();
        assert_eq!((ms[0].mag.id.as_str(), ms[0].mag.status, ms[0].on_server), (M, MagStatus::Cold, false));
        assert_eq!(ms[0].name, "2026_12_01_Bamba_Cuts_FS5_Mag01", "its name in the project asked about (D1)");
        let folder = mags::get(&s.db, M).unwrap().unwrap().folder;
        std::fs::create_dir_all(s.cfg.paths.mags.join(&folder)).unwrap();
        assert!(super::mags(&s.db, &s.cfg, P).unwrap()[0].on_server, "warm & cold");
        let px = s.cfg.paths.proxies.join("db").join(&folder).join("A");
        std::fs::create_dir_all(&px).unwrap();
        std::fs::write(px.join("C1.MP4.mp4"), b"p").unwrap();
        std::fs::write(px.join("C1.MP4.mp4.part"), b"p").unwrap();
        s.db.execute("UPDATE clips SET proxy_status = 'ready' WHERE relative_path = 'A/C1.MP4'", &[]).unwrap();
        let cs = clips(&s.db, &s.cfg.paths.proxies, M).unwrap();
        let got: Vec<_> = cs.iter().map(|c| (c.rel.as_str(), c.proxy, c.proxy_rel())).collect();
        assert_eq!(
            got,
            [("A/C1.MP4", ProxyStatus::Ready, Some("A/C1.MP4.mp4".to_string())), ("A/C2.MP4", ProxyStatus::None, None)]
        );
        assert_eq!(cs[0].fps, "25", "the frame rate as stored");
        assert_eq!(export(&s.db, X).unwrap(), None, "no such export");
        for r in [Request::export_create(X, P, "Cuts").unwrap(), Request::export_add(X, M).unwrap()] {
            super::super::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "t").unwrap();
        }
        let e = export(&s.db, X).unwrap().unwrap();
        assert_eq!((e.name.as_str(), e.project_id.as_str()), ("Cuts", P));
        assert_eq!(
            (e.mags.len(), e.mags[0].mag_status, e.mags[0].state, e.mags[0].folder.as_str()),
            (1, MagStatus::Cold, exports::ExportState::Pulling, folder.as_str())
        );
        assert_eq!((e.pulls.len(), e.pulls[0].status), (1, exports::PullStatus::Pending));
        assert_eq!(e.pulls[0].held_by, "", "no zmag has it");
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
        let e = super::mags(&s.db, &cfg, P).unwrap_err().to_string();
        assert!(e.starts_with(&format!("cannot read the mag folder {folder} in mags: ")), "{e}");
        let px = s.cfg.paths.proxies.join("db").join(&folder);
        std::fs::create_dir_all(&px).unwrap();
        std::fs::write(px.join("A"), b"x").unwrap();
        let e = clips(&s.db, &s.cfg.paths.proxies, M).unwrap_err().to_string();
        assert!(e.starts_with("cannot read the proxies of A/C1.MP4 in proxies/db: "), "{e}");
        std::fs::remove_file(px.join("A")).unwrap();
        let c = clips(&s.db, &s.cfg.paths.proxies, M).unwrap();
        assert_eq!((c[0].proxy_ext.as_str(), c[0].fps.as_str()), ("", "25"), "no proxy yet");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
