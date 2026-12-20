//! What the server TUI shows, read from the database (read-only) and serve's files.

use super::Data;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::projects;
use crate::projects::store::Project;
use crate::projects::Counts;
use crate::projects::Kind;

/// Read everything the screens show (read-only database).
pub fn gather(cfg: &Config) -> Data {
    let mut d = Data {
        serve: Some(crate::gate::serve_state(&crate::layout::PRODUCER_ANSWERS.at(cfg))),
        health: Some(crate::health::read(&crate::health::path(), crate::time::now_secs())),
        ..Default::default()
    };
    let r = (|| -> Result<()> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        d.projects = projects::store::list(&db)?;
        for p in &d.projects {
            d.logs.insert(p.id.clone(), projects::store::log_lines(&db, &p.id, 8)?);
        }
        d.jobs = crate::encoder::queue::jobs(&db, 8)?;
        crate::encoder::name_jobs(cfg, &db, &mut d.jobs)?;
        let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
        let names = crate::mag::names::Names::load(&db, &cams)?;
        d.paused = crate::encoder::paused(&db)?;
        // Online mags with clips, of real projects (the ad-hoc job's first step).
        let real: std::collections::BTreeMap<&str, &Project> =
            d.projects.iter().filter(|p| p.kind == Kind::Real).map(|p| (p.id.as_str(), p)).collect();
        d.mags = crate::mag::store::online_with_clips(&db)?
            .into_iter()
            .filter_map(|(m, n)| {
                let p = real.get(m.project_id.as_str())?;
                let name = names.or_folder(&m.id, &m.folder, None).to_string();
                Some(super::app::JobMag { id: m.id, folder: m.folder, name, project: p.label(), clips: n })
            })
            .collect();
        d.counts = Counts::of(&d.projects, crate::encoder::queue::count_queued(&db)?);
        Ok(())
    })();
    if let Err(e) = r {
        d.error = Some(e.into_msg());
    }
    let encs = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
    d.profiles = encs.iter().map(|e| (e.id.clone(), e.kind.clone(), e.summary())).collect();
    if let Ok(db) = Db::open_readonly(&cfg.paths.db_file()) {
        // What the running serve uses, not this account's reading of the config.
        let live = crate::encoder::live(cfg, &db);
        d.backend = if live.from_serve {
            live.backend
        } else {
            format!("serve not running; from magvault.conf: {}", live.backend)
        };
        if let Some(now) = live.config_changed {
            d.backend = format!("{} · magvault.conf changed ({now}): restart serve to use it", d.backend);
        }
        if live.ffmpeg_missing {
            d.backend = format!("{} · ffmpeg not found: jobs stay queued", d.backend);
        }
    }
    if let Ok(s) = crate::encoder::settings(cfg) {
        d.defaults = vec![format!("320p CPU  {}", s.cpu_profile), format!("320p GPU  {}", s.gpu_profile)];
    }
    d
}

/// The clips (relative paths) of a mag, for the new-job screen.
///
/// # Errors
/// A database error: never "no clips", which offered "whole mag (0 clip(s))".
pub fn mag_clips(cfg: &Config, mag_id: &str) -> Result<Vec<String>> {
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    Ok(crate::mag::store::clips_of(&db, mag_id)?.into_iter().map(|c| c.relative_path).collect())
}
