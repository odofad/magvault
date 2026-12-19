//! Where the Library reads from (maintainability audit 2026-12-19, B4): the server's
//! database, or the gate. The CLI (`magvault mags`, `exports`) and both Library screens
//! read through a [`Source`]; Phase 8 adds the client's catalogue copy (D41) as a third.
//!
//! The database side reads the same texts the gate sends a client (`library::gate`), so the
//! server's screen, its CLI and a client see one answer.

use super::gate::{self as lg, LibClip, LibMag};
use super::{ExportName, ExportView};
use crate::client::Transport;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::projects::store::Project;

/// What the Library reads.
pub trait Source {
    /// Every project, open and closed.
    fn projects(&self) -> Result<Vec<Project>>;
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

impl Source for Database<'_> {
    fn projects(&self) -> Result<Vec<Project>> {
        Ok(lg::parse_projects(&lg::projects_text(&self.db)?))
    }
    fn mags(&self, project: &str) -> Result<Vec<LibMag>> {
        Ok(lg::parse_mags(&lg::mags_text(&self.db, &self.cfg.paths.mags, project)?))
    }
    fn clips(&self, mag: &str) -> Result<Vec<LibClip>> {
        Ok(lg::parse_clips(&lg::clips_text(&self.db, &self.cfg.paths.proxies, mag)?))
    }
    fn exports(&self) -> Result<Vec<ExportName>> {
        Ok(lg::parse_exports(&lg::exports_text(&self.db)?))
    }
    fn export(&self, id: &str) -> Result<Option<ExportView>> {
        Ok(lg::parse_export(&lg::export_text(self.cfg, &self.db, id)?))
    }
}

/// A client: the gate's Library verbs.
impl Source for Transport {
    fn projects(&self) -> Result<Vec<Project>> {
        self.library_projects()
    }
    fn mags(&self, project: &str) -> Result<Vec<LibMag>> {
        self.library_mags(project)
    }
    fn clips(&self, mag: &str) -> Result<Vec<LibClip>> {
        self.library_clips(mag)
    }
    fn exports(&self) -> Result<Vec<ExportName>> {
        self.library_exports()
    }
    fn export(&self, id: &str) -> Result<Option<ExportView>> {
        self.library_export(id)
    }
}
