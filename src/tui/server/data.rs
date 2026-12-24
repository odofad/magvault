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
/// The lists pickers offer (D37, D39); one that cannot be read is the screen's error.
fn read_lists(cfg: &Config, d: &mut Data) {
    match (crate::lists::locations(cfg), crate::lists::people(cfg)) {
        (Ok(l), Ok(p)) => (d.locations, d.people) = (l, p),
        (Err(e), _) | (_, Err(e)) => d.error = Some(e.into_msg()),
    }
}

/// Online mags with clips, of real projects (the ad-hoc job's first step), in display-name
/// order as every list of mags (PLAN.md D2).
fn job_mags(db: &Db, projects: &[Project], names: &crate::mag::names::Names) -> Result<Vec<super::app::JobMag>> {
    let real: std::collections::BTreeMap<&str, &Project> =
        projects.iter().filter(|p| p.kind == Kind::Real).map(|p| (p.id.as_str(), p)).collect();
    let mut mags: Vec<super::app::JobMag> = crate::mag::store::online_with_clips(db)?
        .into_iter()
        .filter_map(|(m, n)| {
            let p = real.get(m.project_id.as_str())?;
            let name = names.or_folder(&m.id, &m.folder, None).to_string();
            Some(super::app::JobMag { id: m.id, folder: m.folder, name, project: p.label(), clips: n })
        })
        .collect();
    mags.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(mags)
}

/// The mags asked back from a zmag, for the Dashboard: which, who asked, what to dock.
fn pulls(db: &Db, names: &crate::mag::names::Names) -> Result<Vec<String>> {
    let line = |p: &crate::library::store::OpenPull| {
        format!("{} {}: {}", names.or_folder(&p.mag_id, &p.folder, None), p.asked(), p.waits_for())
    };
    Ok(crate::library::store::open_pulls(db)?.iter().map(line).collect())
}

pub fn gather(cfg: &Config) -> Data {
    let mut d = Data {
        serve: Some(crate::gate::serve_state(&crate::layout::PRODUCER_ANSWERS.at(cfg))),
        health: Some(crate::health::read(&crate::health::path(), crate::time::now_secs())),
        snapshots: crate::snapshots::read(cfg),
        ..Default::default()
    };
    let r = (|| -> Result<()> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        d.projects = projects::store::list(&db)?;
        for p in &d.projects {
            d.logs.insert(p.id.clone(), projects::store::log_lines(&db, &p.id, 8)?);
            d.log_totals.insert(p.id.clone(), projects::store::log_count(&db, &p.id)?);
        }
        d.jobs = crate::encoder::queue::jobs(&db, 8)?;
        crate::encoder::name_jobs(cfg, &db, &mut d.jobs)?;
        d.every_320p = crate::encoder::queue::every_320p(&db)?;
        let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
        let names = crate::mag::names::Names::load(&db, &cams)?;
        d.pulls = pulls(&db, &names)?;
        d.paused = crate::encoder::paused(&db)?;
        d.project_mags = project_mags(&db, &d.projects, &cams, &names)?;
        d.mags = job_mags(&db, &d.projects, &names)?;
        d.counts = Counts::of(&d.projects, crate::encoder::queue::count_queued(&db)?);
        Ok(())
    })();
    if let Err(e) = r {
        d.error = Some(e.into_msg());
    }
    read_lists(cfg, &mut d);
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

/// Each project's mags as the Project manager's right pane lists them (PLAN.md D6).
fn project_mags(
    db: &Db,
    projects: &[Project],
    cams: &[crate::profiles::CameraProfile],
    names: &crate::mag::names::Names,
) -> Result<std::collections::BTreeMap<String, Vec<super::app::ProjectMagRow>>> {
    use crate::mag::names::{camera_part, short_names, Camera};
    use crate::mag::store::MagStatus;
    let shorts = short_names(cams);
    let mut out = std::collections::BTreeMap::new();
    for p in projects {
        let rows = crate::mag::store::project_mags(db, &p.id)?
            .into_iter()
            .map(|m| {
                let cam = match m.camera_profile_id.as_deref() {
                    _ if m.mixed_cameras => Camera::Mixed,
                    Some(id) => Camera::Profile(id),
                    None => Camera::Unknown,
                };
                super::app::ProjectMagRow {
                    name: names.or_folder(&m.id, &m.folder, Some(&p.id)).to_string(),
                    camera: camera_part(cam, &shorts),
                    fps: fps_text(&m.fps),
                    state: if m.status == MagStatus::Online { String::new() } else { m.status.as_str().to_string() },
                    id: m.id,
                    shoot_date: m.shoot_date,
                    logged: m.logged,
                    clips: m.clips,
                }
            })
            .collect();
        out.insert(p.id.clone(), rows);
    }
    Ok(out)
}

/// A mag's frame rates as people say them (`25 fps`, `25/50 fps`, `25i`), not as stored
/// (`25/1i`), each once, slowest first.
fn fps_text(stored: &[String]) -> String {
    let mut labels: Vec<String> = stored.iter().filter_map(|f| crate::cliplog::view::fps_label(f)).collect();
    let rate = |l: &str| l.trim_end_matches('i').parse::<f64>().unwrap_or(0.0);
    labels.sort_by(|a, b| rate(a).total_cmp(&rate(b)));
    labels.dedup();
    if labels.is_empty() {
        String::new()
    } else if labels.iter().all(|l| l.ends_with('i')) {
        labels.join("/")
    } else {
        format!("{} fps", labels.join("/"))
    }
}

/// The clips (relative paths) of a mag, for the new-job screen.
///
/// # Errors
/// A database error: never "no clips", which offered "whole mag (0 clip(s))".
pub fn mag_clips(cfg: &Config, mag_id: &str) -> Result<Vec<String>> {
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    Ok(crate::mag::store::clips_of(&db, mag_id)?.into_iter().map(|c| c.relative_path).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    #[test]
    fn frame_rates_read_as_people_say_them() {
        let f = |v: &[&str]| fps_text(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(f(&["25/1i", "25/1", "50/1"]), "25i/25/50 fps");
        assert_eq!(f(&["50/1", "25/1", "25"]), "25/50 fps");
        assert_eq!(f(&["30000/1001"]), "29.97 fps");
        assert_eq!(f(&["25/1i"]), "25i");
        assert_eq!(f(&[]), "");
    }

    #[test]
    fn the_project_manager_reads_each_projects_mags_with_their_names() {
        let s = testkit::server("tui-data-pm");
        let (p, m) = ("cce28b9f-0000-4000-8000-0000000000e1", "cce28b9f-0000-4000-8000-0000000000e2");
        testkit::project(&s.db, p, "Lions At Home", Kind::Real, Some(25));
        testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
        let d = gather(&s.cfg);
        assert_eq!(d.error, None);
        let rows = &d.project_mags[p];
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!(
            (r.name.as_str(), r.camera.as_str(), r.shoot_date.as_str(), r.logged, r.clips, r.state.as_str()),
            ("2026_12_01_Lions_At_Home_FS5_Mag01", "FS5", "2026-12-01", 0, 1, "")
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
