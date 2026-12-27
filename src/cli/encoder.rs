//! `magvault encoder …` on the server (PLAN.md "Encoder module").

use super::args::{confirmed, Cli};
use crate::error::{Error, Result};
use crate::{config, db, encoder, mag, projects, util};

/// Finished jobs `magvault encoder` lists without `--all`.
const STATUS_FINISHED: usize = 10;

/// One job line for `magvault encoder` (and its status).
fn job_line(j: &encoder::queue::Job) -> String {
    use encoder::queue::JobStatus;
    let what = match j.status {
        JobStatus::Running => format!(
            "running {:>3}%  {}/{clips}{}",
            j.progress,
            j.clips_done,
            if j.cancel_requested { "  · cancelling" } else { "" },
            clips = crate::util::count(j.clips_total, "clip")
        ),
        JobStatus::Queued => {
            format!("waiting  prio {:+}  {clips}", j.priority, clips = crate::util::count(j.clips_total, "clip"))
        }
        JobStatus::Failed => format!("FAILED   {}", j.error),
        st => format!(
            "{st:<8} {}/{clips}  {}",
            j.clips_done,
            j.finished_at,
            clips = crate::util::count(j.clips_total, "clip")
        ),
    };
    format!("{}  {:<6} {}  {}  {}  {what}", encoder::short(&j.id), j.kind, j.name, util::esc(&j.project), j.profile)
}

/// Server `magvault encoder …` (PLAN.md "Encoder module"): the queue (read-only database), or
/// an admin request that serve applies (pause / resume, retry, cancel, re-queue, priority,
/// a new ad-hoc job to custom_encode/).
pub(super) fn server_encoder(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let db = || db::Db::open_readonly(&cfg.paths.db_file());
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("status");
    let action: projects::RequestAction = match sub {
        "status" => {
            let all = cli.flag(&["--all"]);
            cli.reject_unknown(&["--all"])?;
            let db = db()?;
            let paused = encoder::paused(&db)?;
            // What the running serve uses (not the caller's reading of the config).
            let live = encoder::live(cfg, &db);
            if live.from_serve {
                println!("encoder  {}", live.backend);
            } else {
                println!("encoder  serve is not running; from magvault.conf: {}", live.backend);
            }
            if let Some(now) = &live.config_changed {
                println!("         magvault.conf changed since serve started ({now}); restart serve to use it");
            }
            if live.ffmpeg_missing {
                println!("WARNING  {}", encoder::FFMPEG_MISSING);
            }
            // §14 allowed: the queue's on-screen word (not paused), not a job state.
            println!("queue    {}", if paused { "PAUSED (p resumes)" } else { "running" });
            // The latest 10 finished jobs unless --all; the rest are counted, not hidden.
            let mut jobs = encoder::queue::jobs(&db, usize::MAX)?;
            use encoder::queue::JobStatus;
            let finished = |j: &encoder::queue::Job| matches!(j.status, JobStatus::Done | JobStatus::Cancelled);
            let older =
                if all { 0 } else { jobs.iter().filter(|j| finished(j)).count().saturating_sub(STATUS_FINISHED) };
            jobs.truncate(jobs.len() - older);
            encoder::name_jobs(cfg, &db, &mut jobs)?;
            for j in jobs {
                println!("{}", job_line(&j));
            }
            if older > 0 {
                println!(
                    "… {jobs}: magvault encoder status --all",
                    jobs = crate::util::count(older, "older finished job")
                );
            }
            return Ok(());
        }
        "show" => return job_show(cfg, &db()?, cli),
        "clips" => return mag_clips(cfg, &db()?, cli),
        "pause" | "resume" => format!("encoder-{sub}").parse()?,
        "retry" | "cancel" | "requeue" | "priority" | "new" => format!("job-{sub}").parse()?,
        other => {
            bail!(
                "unknown encoder action {other:?} (status, show, clips, pause, resume, retry, cancel, requeue, priority, new)"
            )
        }
    };
    let arg = |i: usize, what: &str| -> Result<String> {
        pos.get(i).cloned().ok_or_else(|| Error::new(format!("encoder {sub} needs {what}")))
    };
    use projects::Request;
    let every = sub == "requeue" && cli.flag(&["--all-320p"]);
    let req = match sub {
        "requeue" if every => {
            if pos.len() > 1 {
                bail!("encoder requeue takes a job or --all-320p, not both");
            }
            requeue_every_320p(&db()?, cli)?
        }
        "retry" | "cancel" | "requeue" => {
            Request::on_job(action, &encoder::queue::find_job(&db()?, &arg(1, "a job")?)?)?
        }
        "priority" => {
            let job = encoder::queue::find_job(&db()?, &arg(1, "a job")?)?;
            let p = arg(2, "a priority (-9 to 9)")?;
            let p =
                p.parse::<i64>().map_err(|_| Error::new(format!("priority {p:?} must be a number from -9 to 9")))?;
            Request::job_priority(&job, p)?
        }
        "new" => {
            // The request names the folder; the operator may give a display name (D3).
            let mag = folder_of(cfg, &db()?, &arg(1, "a mag (name, folder or UUID)")?)?;
            let profile = cli.take("--profile").ok_or_else(|| Error::new("encoder new needs --profile <id>".into()))?;
            Request::job_new(&mag, &profile, cli.take_all("--file"), None)?
        }
        _ => Request::bare(action)?, // pause, resume
    };
    if pos.len()
        > match sub {
            "priority" => 3,
            "pause" | "resume" => 1,
            _ => 2,
        }
    {
        bail!("encoder {sub}: too many arguments");
    }
    cli.reject_unknown(if every { &["--all-320p", "--yes", "-y"] } else { &[] })?;
    let o = projects::run(cfg, &req, wait)?;
    println!("{}", util::esc(&o.message));
    Ok(())
}

/// `encoder requeue --all-320p` (PLAN.md D53): asks first, with how many jobs and clips.
fn requeue_every_320p(db: &db::Db, cli: &Cli) -> Result<projects::Request> {
    let every = encoder::queue::every_320p(db)?;
    let left: String = every.left().into_iter().map(|l| format!("; {l}")).collect();
    if !every.jobs.is_empty() {
        confirmed(cli.yes(), &format!("{}: every proxy is encoded again{left}", every.count()))?;
    }
    projects::Request::bare(projects::RequestAction::JobRequeueAll)
}

/// The one argument of `encoder show` / `encoder clips`.
fn one_arg(cli: &mut Cli, what: &str) -> Result<String> {
    let sub = cli.positional.first().cloned().unwrap_or_default();
    let key = cli.positional.get(1).cloned().ok_or_else(|| Error::new(format!("encoder {sub} needs {what}")))?;
    if cli.positional.len() > 2 {
        bail!("encoder {sub}: too many arguments");
    }
    cli.reject_unknown(&[])?;
    Ok(key)
}

/// `magvault encoder show <job>`: the Encoder screen's job details (rulebook §20, parity gap
/// G5).
fn job_show(cfg: &config::Config, db: &db::Db, cli: &mut Cli) -> Result<()> {
    let key = one_arg(cli, "a job")?;
    let id = encoder::queue::find_job(db, &key)?;
    let mut j =
        encoder::queue::job(db, &id)?.ok_or_else(|| Error::new(format!("no encoder job {key} (its mag is gone)")))?;
    encoder::name_jobs(cfg, db, std::slice::from_mut(&mut j))?;
    for line in job_lines(&j) {
        println!("{line}");
    }
    Ok(())
}

fn job_lines(j: &encoder::queue::Job) -> Vec<String> {
    use encoder::queue::{JobStatus, JobType};
    let status = match j.status {
        JobStatus::Running => {
            format!("running · {}%{}", j.progress, if j.cancel_requested { " · cancelling" } else { "" })
        }
        st => st.to_string(),
    };
    let mut l = vec![
        format!("{} job {}", j.kind, encoder::short(&j.id)),
        format!("  mag       {}", j.name),
        format!("  folder    {}", j.folder),
        format!("  project   {}", util::esc(&j.project)),
        format!("  profile   {}", j.profile),
        format!("  clips     {} of {}", j.clips_done, j.clips_total),
        format!("  status    {status}"),
        format!("  priority  {:+}", j.priority),
        format!("  output    {}/", j.output_root),
    ];
    if j.attempts > 1 {
        l.push(format!("  runs      {}", j.attempts));
    }
    if !j.error.is_empty() {
        l.push(format!("  error     {}", util::esc(&j.error)));
    }
    for (what, at) in [("created ", &j.created_at), ("started ", &j.started_at), ("finished", &j.finished_at)] {
        if !at.is_empty() {
            l.push(format!("  {what}  {at}"));
        }
    }
    l.push(format!("  uuid      {}", j.id));
    if j.kind == JobType::Custom {
        l.push("  not a Magvault proxy; not logged as an asset".into());
    }
    l
}

/// `magvault encoder clips <mag>`: a mag's clips (relative paths), the ones an ad-hoc job
/// can name with --file (rulebook §20, parity gap G6).
fn mag_clips(cfg: &config::Config, db: &db::Db, cli: &mut Cli) -> Result<()> {
    let key = one_arg(cli, "a mag (name, folder or UUID)")?;
    for path in clip_paths(db, &folder_of(cfg, db, &key)?)? {
        println!("{}", util::esc(&path));
    }
    Ok(())
}

/// The folder of a mag named by display name, folder or UUID (PLAN.md D3).
fn folder_of(cfg: &config::Config, db: &db::Db, key: &str) -> Result<String> {
    let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
    let id = crate::catalog::find_mag(db, &cams, key)?.ok_or_else(|| Error::new(format!("no mag {key:?}")))?;
    let m = mag::store::get(db, &id)?.ok_or_else(|| Error::new(format!("no mag {key:?}")))?;
    Ok(m.folder)
}

/// The clips of a mag named by folder or UUID.
fn clip_paths(db: &db::Db, key: &str) -> Result<Vec<String>> {
    let m = mag::store::by_id_or_folder(db, key)?.ok_or_else(|| Error::new(format!("no mag {key:?}")))?;
    Ok(mag::store::clips_of(db, &m.id)?.into_iter().map(|c| c.relative_path).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use encoder::queue::{Job, JobStatus, JobType};

    #[test]
    fn a_jobs_details_name_its_mag_profile_clips_state_and_output() {
        let j = Job {
            id: "4bfb9afb-0000-4000-8000-000000000001".into(),
            kind: JobType::Custom,
            status: JobStatus::Running,
            folder: "20261201_a".into(),
            mag_id: "cce28b9f-0000-4000-8000-0000000000c1".into(),
            name: "2026_12_01_Night_FX6_Mag01".into(),
            project: "Night".into(),
            profile: "hevc-hq".into(),
            priority: 2,
            clips_total: 3,
            clips_done: 1,
            progress: 40,
            attempts: 2,
            cancel_requested: true,
            error: String::new(),
            created_at: "2026-12-01T10:00:00Z".into(),
            started_at: "2026-12-01T10:05:00Z".into(),
            finished_at: String::new(),
            output_root: "/srv/magvault/custom_encode/20261201_a/hevc-hq".into(),
        };
        assert_eq!(
            job_lines(&j),
            [
                "custom job 4bfb9afb",
                "  mag       2026_12_01_Night_FX6_Mag01",
                "  folder    20261201_a",
                "  project   Night",
                "  profile   hevc-hq",
                "  clips     1 of 3",
                "  status    running · 40% · cancelling",
                "  priority  +2",
                "  output    /srv/magvault/custom_encode/20261201_a/hevc-hq/",
                "  runs      2",
                "  created   2026-12-01T10:00:00Z",
                "  started   2026-12-01T10:05:00Z",
                "  uuid      4bfb9afb-0000-4000-8000-000000000001",
                "  not a Magvault proxy; not logged as an asset",
            ]
        );
        let failed = Job {
            kind: JobType::P320,
            status: JobStatus::Failed,
            error: "ffmpeg exit 1: bad".into(),
            attempts: 1,
            ..j
        };
        let l = job_lines(&failed);
        assert_eq!(l[6], "  status    failed");
        assert!(l.contains(&"  error     ffmpeg exit 1: bad".to_string()) && !l.iter().any(|x| x.contains("runs")));
        assert!(!l.iter().any(|x| x.contains("not a Magvault proxy")), "a 320p job is the proxy");
    }

    #[test]
    fn a_mags_clips_are_its_media_files_by_folder_or_uuid() {
        use crate::testkit;
        let s = testkit::server("cli-encoder-clips");
        let id = "cce28b9f-0000-4000-8000-0000000000c1";
        testkit::project(&s.db, "cce28b9f-0000-4000-8000-000000000001", "Night", projects::store::Kind::Real, Some(25));
        testkit::mag(
            &s.db,
            id,
            "cce28b9f-0000-4000-8000-000000000001",
            &[("A/C0001.MP4", b"one"), ("A/C0001M01.XML", b"<x/>"), ("A/C0002.MP4", b"two")],
        );
        let mut by_folder = clip_paths(&s.db, &testkit::folder(id)).unwrap();
        by_folder.sort();
        assert_eq!(by_folder, ["A/C0001.MP4", "A/C0002.MP4"], "clips only, not the sidecar");
        assert_eq!(clip_paths(&s.db, id).unwrap().len(), 2, "by UUID too");
        assert_eq!(clip_paths(&s.db, "nope").unwrap_err().msg(), "no mag \"nope\"");
        // `encoder new` and `encoder clips` take a mag's display name too (D3).
        assert_eq!(folder_of(&s.cfg, &s.db, "2026_12_01_Night_FS5_Mag01").unwrap(), testkit::folder(id));
        assert_eq!(folder_of(&s.cfg, &s.db, id).unwrap(), testkit::folder(id));
        assert!(folder_of(&s.cfg, &s.db, "2026_12_01_Night_FS5_Mag02").is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
