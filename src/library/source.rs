//! Where the Library reads from: the server's database, or a client's copy of the published
//! catalogue (PLAN.md D41). The CLI (`magvault mags`, `exports`) and the server's Library
//! screen read through a [`Source`]; both sides give the same rows ([`super::rows`]).

use super::rows::{self, LibClip, LibMag, LibProject};
use super::store::ExportState;
use super::{ExportName, ExportView};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;

/// What the Library reads.
pub trait Source {
    /// Every project, open and closed.
    fn projects(&self) -> Result<Vec<LibProject>>;
    /// A project's mags, with whether each folder is on the server.
    fn mags(&self, project: &str) -> Result<Vec<LibMag>>;
    /// A mag's clips, with their proxies.
    fn clips(&self, mag: &str) -> Result<Vec<LibClip>>;
    /// Every export's name and project.
    fn exports(&self) -> Result<Vec<ExportName>>;
    /// One export, once serve has made it.
    fn export(&self, id: &str) -> Result<Option<ExportView>>;
}

/// The server's database, opened read-only.
pub struct Database<'a> {
    cfg: &'a Config,
    db: Db,
}

impl<'a> Database<'a> {
    /// # Errors
    /// The database cannot be opened.
    pub fn open(cfg: &'a Config) -> Result<Database<'a>> {
        Ok(Database { cfg, db: Db::open_readonly(&cfg.paths.db_file())? })
    }
}

/// A mag as the Library's details show it: its record, its size, and the exports it is on.
#[derive(Debug, Clone, PartialEq)]
pub struct MagDetail {
    pub mag: crate::mag::store::Mag,
    pub files: usize,
    pub bytes: u64,
    pub exports: Vec<super::store::OnExport>,
    /// Every project it is in, with its number there (a mag copied with `c` is in several).
    pub projects: Vec<(String, i64)>,
    /// Its copies on zmags, whole and good: the zmag, its role, and when it was last checked.
    pub copies: Vec<(String, crate::zmag::Role, String)>,
    /// Why it did not come back from a zmag the last time it was asked for; empty otherwise.
    pub not_back: String,
}

/// What only the server's Library screen reads, straight from the database.
impl Database<'_> {
    /// A project's mags with their number, day, camera, frame rates and logged count.
    ///
    /// # Errors
    /// A database error.
    pub fn facts(&self, project: &str) -> Result<Vec<crate::mag::store::ProjectMag>> {
        crate::mag::store::project_mags(&self.db, project)
    }

    /// How many mags each project holds; one without any is not in it.
    ///
    /// # Errors
    /// A database error.
    pub fn counts(&self) -> Result<std::collections::BTreeMap<String, i64>> {
        crate::mag::store::count_by_project(&self.db)
    }

    /// The basic search (D35): the mags found, each with its count of matching clips.
    ///
    /// # Errors
    /// A database error.
    pub fn search(&self, query: &str) -> Result<Vec<super::search::Hit>> {
        let cams = crate::profiles::load_cameras(&self.cfg.paths.cameras).profiles;
        super::search::run(&self.db, &cams, &crate::cliplog::Lists::load(self.cfg)?, query)
    }

    /// One mag's details; `None` for a mag that is not there.
    ///
    /// # Errors
    /// A database error.
    pub fn detail(&self, mag: &str) -> Result<Option<MagDetail>> {
        let Some(m) = crate::mag::store::get(&self.db, mag)? else { return Ok(None) };
        let files = crate::mag::store::files_of(&self.db, mag)?;
        Ok(Some(MagDetail {
            files: files.len(),
            bytes: files.iter().map(|f| f.size).sum(),
            exports: super::store::exports_of_mag(&self.db, mag)?,
            projects: {
                // In the order it joined them, Unassigned last (as `magvault mags show`).
                let mut ps = crate::mag::store::projects_of(&self.db, mag)?;
                ps.sort_by_key(|p| p.project_id == crate::projects::store::UNASSIGNED_ID);
                ps.into_iter().map(|p| (p.project_name, p.mag_number)).collect()
            },
            copies: self.copies(mag)?,
            not_back: super::store::last_failure(&self.db, mag)?,
            mag: m,
        }))
    }

    /// The zmags with a whole copy of `mag`, the one to dock first at the head.
    fn copies(&self, mag: &str) -> Result<Vec<(String, crate::zmag::Role, String)>> {
        use crate::zmag::store as zmags;
        let (known, all) = (zmags::zmags(&self.db)?, zmags::placements(&self.db)?);
        let of = |id: String| {
            let z = known.iter().find(|z| z.id == id)?;
            let p = all.iter().find(|p| p.zmag_id == id && p.mag_id == mag)?;
            Some((id, z.role, p.verified_at.clone()))
        };
        Ok(crate::zmag::asks::holders(&self.db, mag)?.into_iter().filter_map(of).collect())
    }

    /// The mags asked back from a zmag, by id; of several requests for one mag, a person's.
    ///
    /// # Errors
    /// A database error.
    pub fn pulls(&self) -> Result<std::collections::BTreeMap<String, super::store::OpenPull>> {
        let mut all = super::store::open_pulls(&self.db)?;
        all.sort_by_key(|p| p.asker() == super::store::Asker::Person);
        Ok(all.into_iter().map(|p| (p.mag_id.clone(), p)).collect())
    }
}

impl Source for Database<'_> {
    fn projects(&self) -> Result<Vec<LibProject>> {
        rows::projects(&self.db)
    }
    fn mags(&self, project: &str) -> Result<Vec<LibMag>> {
        rows::mags(&self.db, self.cfg, project)
    }
    fn clips(&self, mag: &str) -> Result<Vec<LibClip>> {
        rows::clips(&self.db, &self.cfg.paths.proxies, mag)
    }
    fn exports(&self) -> Result<Vec<ExportName>> {
        super::watch::names(self.cfg, &self.db)
    }
    fn export(&self, id: &str) -> Result<Option<ExportView>> {
        let mut v = rows::export(&self.db, id)?;
        // How each copy differs now (D38): a look at the bins.
        if let (Some(v), Some(e)) = (&mut v, super::store::get(&self.db, id)?) {
            for now in super::watch::mags(self.cfg, &self.db, &e)? {
                if let Some(m) = v.mags.iter_mut().find(|m| m.mag_id == now.mag_id) {
                    m.changed = now.changed;
                }
            }
            for m in v.mags.iter_mut().filter(|m| m.state == ExportState::Queued) {
                if let Some(why) = crate::zmag::mend::store::held(&self.db, &m.mag_id)? {
                    m.changed = format!("waits: {why}");
                }
            }
        }
        Ok(v)
    }
}

/// A client: its copy of the server's catalogue. It holds the mags that have arrived, and no
/// more of the exports than which mags are on them: those are the server admin's (D35).
pub struct Copy(Db);

impl Copy {
    /// # Errors
    /// No copy yet, or one of another version.
    pub fn open(path: &std::path::Path) -> Result<Copy> {
        crate::catalogue::copy::open(path).map(Copy)
    }

    /// When the server made it, by its clock.
    ///
    /// # Errors
    /// A database error.
    pub fn built_at(&self) -> Result<i64> {
        crate::catalogue::copy::built_at(&self.0)
    }
}

fn on_the_server<T>() -> Result<T> {
    crate::bail!("exports are made on the server, by its administrator")
}

impl Source for Copy {
    fn projects(&self) -> Result<Vec<LibProject>> {
        rows::projects(&self.0)
    }
    fn mags(&self, project: &str) -> Result<Vec<LibMag>> {
        crate::catalogue::copy::mags_of(&self.0, project)
    }
    fn clips(&self, mag: &str) -> Result<Vec<LibClip>> {
        let proxies = crate::catalogue::copy::proxies(&self.0, mag)?;
        let ext = |id: &str| Some(proxies.get(id)?.rsplit_once('.')?.1.to_string());
        let clips = crate::mag::store::clips_of(&self.0, mag)?;
        Ok(clips.into_iter().map(|c| (ext(&c.id), c)).map(|(ext, c)| LibClip::of(c, ext)).collect())
    }
    fn exports(&self) -> Result<Vec<ExportName>> {
        on_the_server()
    }
    fn export(&self, _: &str) -> Result<Option<ExportView>> {
        on_the_server()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";

    #[test]
    fn the_database_gives_a_projects_mag_facts_and_one_mags_details() {
        let s = testkit::server("lib-source");
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one"), ("A/C2.XML", b"sidecar")]);
        let src = Database::open(&s.cfg).unwrap();
        let facts = src.facts(P).unwrap();
        assert_eq!((facts.len(), facts[0].number, facts[0].clips, facts[0].logged), (1, 1, 1, 0));
        let d = src.detail(M).unwrap().unwrap();
        assert_eq!((d.mag.id.as_str(), d.files, d.bytes, d.exports.len()), (M, 2, 10, 0));
        assert_eq!(d.projects, [("Bamba".to_string(), 1)]);
        // In Unassigned first, then in Bamba too: Unassigned is listed last.
        let m2 = "cce28b9f-0000-4000-8000-0000000000b2";
        testkit::mag(&s.db, m2, crate::projects::store::UNASSIGNED_ID, &[("B/C1.MP4", b"two")]);
        crate::mag::store::link_mag(&s.db, m2, P, "2099-01-01T00:00:00Z", "op").unwrap();
        let names: Vec<String> = src.detail(m2).unwrap().unwrap().projects.into_iter().map(|p| p.0).collect();
        assert_eq!(names, ["Bamba", "Unassigned"]);
        assert_eq!(src.detail("cce28b9f-0000-4000-8000-0000000000ff").unwrap(), None);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
