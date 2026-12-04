//! `magvault encoder …` on the server (PLAN.md "Encoder module").

use super::args::Cli;
use crate::error::{Error, Result};
use crate::*;

/// One job line for `magvault encoder` (and its status).
fn job_line(j: &encoder::queue::Job) -> String {
    use encoder::queue::JobStatus;
    let what = match j.status {
        JobStatus::Running => format!(
            "running {:>3}%  {}/{} clip(s){}",
            j.progress,
            j.clips_done,
            j.clips_total,
            if j.cancel_requested { "  · cancelling" } else { "" }
        ),
        JobStatus::Queued => format!("waiting  prio {:+}  {} clip(s)", j.priority, j.clips_total),
        JobStatus::Failed => format!("FAILED   {}", j.error),
        st => format!("{st:<8} {}/{} clip(s)  {}", j.clips_done, j.clips_total, j.finished_at),
    };
    format!("{}  {:<6} {}  {}  {}  {what}", encoder::short(&j.id), j.kind, j.folder, util::esc(&j.project), j.profile)
}

/// Server `magvault encoder …` (PLAN.md "Encoder module"): the queue (read-only database), or
/// an admin request that serve applies (pause / resume, retry, cancel, re-queue, priority,
/// a new ad-hoc job to custom_encode/).
pub(super) fn server_encoder(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = match cli.take("--wait") {
        Some(w) => w.parse::<u64>().map_err(|_| Error::new(format!("--wait {w:?}: whole seconds")))?,
        None => 30,
    };
    let db = || db::Db::open_readonly(&cfg.paths.db_file());
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("status");
    let mut req = match sub {
        "status" => {
            cli.reject_unknown(&[])?;
            let db = db()?;
            let paused = encoder::paused(&db);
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
            for j in encoder::queue::jobs(&db, 10)? {
                println!("{}", job_line(&j));
            }
            return Ok(());
        }
        "pause" | "resume" => projects::Request::new(format!("encoder-{sub}").parse()?)?,
        "retry" | "cancel" | "requeue" | "priority" | "new" => projects::Request::new(format!("job-{sub}").parse()?)?,
        other => {
            bail!("unknown encoder action {other:?} (status, pause, resume, retry, cancel, requeue, priority, new)")
        }
    };
    let arg = |i: usize, what: &str| -> Result<String> {
        pos.get(i).cloned().ok_or_else(|| Error::new(format!("encoder {sub} needs {what}")))
    };
    match sub {
        "retry" | "cancel" | "requeue" => req.job = encoder::queue::find_job(&db()?, &arg(1, "a job")?)?,
        "priority" => {
            req.job = encoder::queue::find_job(&db()?, &arg(1, "a job")?)?;
            let p = arg(2, "a priority (-9 to 9)")?;
            req.priority = Some(
                p.parse::<i64>().map_err(|_| Error::new(format!("priority {p:?} must be a number from -9 to 9")))?,
            );
        }
        "new" => {
            req.mag = arg(1, "a mag (folder or UUID)")?;
            req.profile = cli.take("--profile").ok_or_else(|| Error::new("encoder new needs --profile <id>".into()))?;
            req.files = cli.take_all("--file");
        }
        _ => {}
    }
    if pos.len()
        > match sub {
            "priority" => 3,
            "pause" | "resume" => 1,
            _ => 2,
        }
    {
        bail!("encoder {sub}: too many arguments");
    }
    cli.reject_unknown(&[])?;
    let o = projects::run(cfg, &req, std::time::Duration::from_secs(wait))?;
    println!("{}", util::esc(&o.message));
    Ok(())
}
