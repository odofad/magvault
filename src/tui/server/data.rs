//! What the server TUI shows, read from the database (read-only) and serve's files.

use super::Data;
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::library::store::PullStatus;
use crate::projects;
use crate::projects::store::Project;
use crate::projects::Counts;
use std::collections::BTreeSet;

/// Read everything the screens show (read-only database).
/// The lists pickers offer (D37, D39); one that cannot be read is the screen's error.
fn read_lists(cfg: &Config, d: &mut Data) {
    match (crate::lists::locations(cfg), crate::lists::people(cfg)) {
        (Ok(mut l), Ok(p)) => {
            // The ones that wait for an answer first.
            l.sort_by_key(|l| l.state != crate::lists::State::FromField);
            (d.locations, d.people) = (l, p);
        }
        (Err(e), _) | (_, Err(e)) => d.error = Some(e.into_msg()),
    }
}

/// The mags on their way back from a zmag, for the Dashboard: one line for each thing they
/// wait for (`2 mags wait to come back · dock zmag-03 or zmag-07`), the oldest first.
fn pulls(db: &Db) -> Result<Vec<String>> {
    let mut waits: Vec<(bool, String, BTreeSet<String>)> = Vec::new();
    for p in crate::library::store::open_pulls(db)? {
        let (now, what) = (p.status == PullStatus::Pulling, p.waits_for());
        match waits.iter_mut().find(|w| w.1 == what) {
            Some(w) => drop(w.2.insert(p.mag_id)),
            None => waits.push((now, what, [p.mag_id].into())),
        }
    }
    let line = |(now, what, mags): (bool, String, BTreeSet<String>)| match (mags.len(), now) {
        (_, true) => format!("1 mag is coming {what}"),
        (1, _) => format!("1 mag waits to come back · {what}"),
        (n, _) => format!("{n} mags wait to come back · {what}"),
    };
    Ok(waits.into_iter().map(line).collect())
}

pub fn gather(cfg: &Config) -> Data {
    let mut d = Data {
        serve: Some(crate::gate::serve_state(&crate::layout::PRODUCER_ANSWERS.at(cfg))),
        health: Some(crate::health::read(&crate::health::path(), crate::time::now_secs())),
        snapshots: crate::snapshots::read(cfg),
        storage: crate::storage::read(cfg),
        ..Default::default()
    };
    let r = (|| -> Result<()> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        d.projects = projects::store::list(&db)?;
        d.projects.sort_by_key(|p| crate::tui::projects::place(p.kind, p.status(), p.mags));
        for p in &d.projects {
            d.logs.insert(p.id.clone(), projects::store::log_lines(&db, &p.id, 8)?);
            d.log_totals.insert(p.id.clone(), projects::store::log_count(&db, &p.id)?);
        }
        d.jobs = crate::encoder::queue::jobs(&db, 8)?;
        crate::encoder::name_jobs(cfg, &db, &mut d.jobs)?;
        let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
        let names = crate::mag::names::Names::load(&db, &cams)?;
        d.pulls = pulls(&db)?;
        d.damaged = crate::zmag::mend::shown::read(cfg, &db, &names)?;
        d.paused = crate::encoder::paused(&db)?;
        d.project_mags = project_mags(&db, &d.projects, &names)?;
        d.counts = Counts::of(&d.projects, crate::encoder::queue::count_queued(&db)?);
        Ok(())
    })();
    if let Err(e) = r {
        d.error = Some(e.into_msg());
    }
    // The mags in the health lines by their names, as everywhere on a screen; a damaged one
    // is found by its folder and has its own line.
    if let Some(crate::health::Check::Problems(lines)) = &mut d.health {
        let named = |l: &String| crate::mag::names::in_answer(cfg, l, crate::mag::shown::on_screen);
        for l in lines.iter_mut().filter(|l| !l.starts_with(crate::health::IN_MAG)) {
            *l = named(l);
        }
    }
    read_lists(cfg, &mut d);
    if let Ok(db) = Db::open_readonly(&cfg.paths.db_file()) {
        // What the running serve uses, not this account's reading of the config.
        let live = crate::encoder::live(cfg, &db);
        d.backend =
            if live.from_serve { live.backend } else { format!("the server is stopped; set: {}", live.backend) };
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
    names: &crate::mag::names::Names,
) -> Result<std::collections::BTreeMap<String, Vec<super::app::ProjectMagRow>>> {
    use crate::mag::store::MagStatus;
    let mut out = std::collections::BTreeMap::new();
    for p in projects {
        let rows = crate::mag::store::project_mags(db, &p.id)?
            .into_iter()
            .map(|m| super::app::ProjectMagRow {
                name: names.or_folder(&m.id, &m.folder, Some(&p.id)).to_string(),
                fps: fps_text(&m.fps),
                state: if m.status == MagStatus::Online { String::new() } else { m.status.as_str().to_string() },
                id: m.id,
                logged: m.logged,
                clips: m.clips,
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
        testkit::project(&s.db, p, "Lions At Home", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, m, p, &[("A/C1.MP4", b"one")]);
        let d = gather(&s.cfg);
        assert_eq!(d.error, None);
        let rows = &d.project_mags[p];
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!(
            (r.name.as_str(), r.logged, r.clips, r.state.as_str()),
            ("2026_12_01_Lions_At_Home_FS5_Mag01", 0, 1, "")
        );
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
