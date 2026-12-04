//! What the server TUI shows, read from the database (read-only) and serve's files.

use super::*;

/// Read everything the screens show (read-only database).
pub fn gather(cfg: &Config) -> Data {
    let mut d = Data { serve: crate::gate::serve_state(&projects::results_dir(cfg)), ..Default::default() };
    let r = (|| -> Result<()> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        d.projects = projects::store::list(&db)?;
        for p in &d.projects {
            d.logs.insert(p.id.clone(), projects::store::log_lines(&db, &p.id, 8)?);
        }
        d.jobs = crate::encoder::queue::jobs(&db, 8)?;
        d.paused = crate::encoder::paused(&db);
        // Online mags with clips, of real projects (the ad-hoc job's first step).
        let real: std::collections::BTreeMap<&str, &Project> =
            d.projects.iter().filter(|p| p.kind == Kind::Real).map(|p| (p.id.as_str(), p)).collect();
        d.mags = crate::mag::store::online_with_clips(&db)?
            .into_iter()
            .filter_map(|(m, n)| real.get(m.project_id.as_str()).map(|p| (m.id, m.folder, p.label(), n)))
            .collect();
        d.counts = Counts {
            open_real: d.projects.iter().filter(|p| p.open && p.kind == Kind::Real).count(),
            temps: d.projects.iter().filter(|p| p.open && p.kind == Kind::Temp).count(),
            temp_mags: d.projects.iter().filter(|p| p.open && p.kind == Kind::Temp).map(|p| p.mags).sum(),
            closed: d.projects.iter().filter(|p| !p.open).count(),
            queued_jobs: crate::encoder::queue::count_queued(&db)?,
        };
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
pub fn mag_clips(cfg: &Config, mag_id: &str) -> Vec<String> {
    Db::open_readonly(&cfg.paths.db_file())
        .and_then(|db| crate::mag::store::clips_of(&db, mag_id))
        .map(|clips| clips.into_iter().map(|c| c.relative_path).collect())
        .unwrap_or_default()
}
