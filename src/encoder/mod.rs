//! The encoder (PLAN.md "Encoder module", "Encoder backend", "Encoder profiles", "Proxies").
//!
//! A worker thread inside `magvault serve` runs queued jobs one at a time (priority, then
//! age): `320p` library proxies into `proxies/db/<mag>/` and ad-hoc `custom` jobs into
//! `custom_encode/<mag>/<profile>/`. Each clip is one ffmpeg run under the locked proxy rules:
//! the shape it is shown in (even width, square pixels), the source's frame rate, constant, a
//! keyframe every second, every audio channel a mono stream of its own (no downmix). Output
//! is written to a temporary name and renamed. A photo of the mag gets a preview in the same job
//! (`photo`).
//!
//! Backend (`magvault.conf`): `encoder: gpu|cpu` (default gpu), `default_profile_320p` (CPU),
//! `default_profile_320p_gpu`, `vaapi_device`. With `gpu`, 320p jobs use the GPU profile
//! (AMD VAAPI: decode, `scale_vaapi` and encode on the card). A render device that is not
//! usable at start means the CPU profile, with one WARN. Per clip, a format the card cannot
//! decode is decoded on the CPU and still encoded on the GPU; a clip the card cannot take at
//! all runs on the CPU profile; a device that cannot be opened sends the rest of the job
//! there (worker.rs).
//!
//! Every change to the queue (pause, retry, cancel, re-queue, priority, new ad-hoc job) is an
//! admin request applied by serve (`projects::apply_spool`), like the Project manager.
//!
//! Files: `settings` (settings, backend, what the running serve uses), `args` (one
//! clip's command line), `photo` (a photo's preview), `ffmpeg` (where it is, one run), `worker` (the job loop in serve), `queue` (the job
//! tables); the admin requests ([`apply_tx`]) and the words shared by them are here.

use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::log::Log;

mod args;
mod ffmpeg;
mod photo;
pub mod queue;
mod settings;
mod worker;
use queue::{JobStatus, JobType};

pub use args::{even_width, ffmpeg_args, Colour, Decode, Scan, Source};
pub use ffmpeg::{configure_ffmpeg, ffmpeg_path, output_rel, FFMPEG_MISSING};
pub use settings::{
    backend, backend_line, device_usable, live, record_live, settings, Backend, Live, Settings, DEFAULT_DEVICE,
};
pub use worker::{start, Worker};

/// serve's answer to an encoder request that is not the admin's. Encoder actions are the
/// admin's only; `encoder-open` is sent by the server TUI when the producer presses `t`, so
/// that serve refuses and logs it like any other encoder action from the producer.
pub const NOT_ADMIN: &str =
    "Encoder actions are for the admin (the account serve runs as); the producer has Projects only";
/// The gate's and the client's answer: client keys never reach the Encoder.
pub const NOT_CLIENT: &str = "the Encoder is on the server, for the admin; client keys (producer or not) cannot use it";

/// A failed write of the encoder's state (jobs, job clips, proxy status, serve's live values:
/// its backend line, whether it finds ffmpeg, the settings it read at start) is logged as an
/// ERROR naming the change, never ignored: an ignored failure could leave a job "running"
/// with no log line until serve restarted.
pub(super) fn logged(log: &Log, what: &str, r: Result<()>) {
    if let Err(e) = r {
        log.error("encoder", &format!("could not record {what}: {}", e.msg()), &[]);
    }
}

pub fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

/// Is the encoder queue paused?
///
/// # Errors
/// The database cannot be read: never "not paused", or the worker would start a job the
/// admin paused.
pub fn paused(db: &Db) -> Result<bool> {
    db.encoder_paused()
}

// ---- admin requests (applied by serve) --------------------------------------------------------

/// Apply one encoder request inside serve's transaction.
pub fn apply_tx(cx: &crate::projects::ApplyCtx, r: &crate::projects::Request) -> Result<crate::projects::Applied> {
    apply(cx.cfg, cx.db, r, cx.by, cx.now).map(crate::projects::Applied::said)
}

fn apply(cfg: &Config, db: &Db, r: &crate::projects::Request, by: &str, now: &str) -> Result<String> {
    let b = r.encoder()?;
    use crate::projects::RequestAction as A;
    match r.action {
        A::EncoderOpen => Ok("the Encoder is open to the admin".into()),
        A::EncoderPause => {
            if paused(db)? {
                crate::bail!("the encoder queue is already paused");
            }
            db.pause_encoder()?;
            Ok("encoder queue paused (a running job finishes; no new job starts)".into())
        }
        A::EncoderResume => {
            if !paused(db)? {
                crate::bail!("the encoder queue is not paused");
            }
            db.resume_encoder()?;
            Ok("encoder queue resumed".into())
        }
        A::JobRetry => {
            let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &b.job)?;
            if !matches!(st, JobStatus::Failed | JobStatus::Cancelled) {
                crate::bail!("job {} is {st}; only a failed or cancelled job is retried", short(&b.job));
            }
            queue::retry(db, &b.job, kind, now)?;
            Ok(format!("{kind} job {} for {folder} queued again (clips already done are kept)", short(&b.job)))
        }
        A::JobCancel => job_cancel(db, r, now),
        A::JobRequeue => {
            let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &b.job)?;
            if matches!(st, JobStatus::Running | JobStatus::Queued) {
                crate::bail!("job {} is {st}; re-queue is for a finished, failed or cancelled job", short(&b.job));
            }
            queue::requeue(db, &b.job, kind, now)?;
            Ok(format!("{kind} job {} for {folder} re-queued (every clip is encoded again)", short(&b.job)))
        }
        A::JobRequeueAll => {
            let every = queue::every_320p(db)?;
            if every.jobs.is_empty() {
                crate::bail!("there is no 320p job to queue again{}", with_left(&every));
            }
            queue::requeue_every_320p(db, &every, now)?;
            Ok(format!("{} queued again, after every other job{}", every.count(), with_left(&every)))
        }
        A::JobPriority => {
            let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &b.job)?;
            if !matches!(st, JobStatus::Queued | JobStatus::Running) {
                crate::bail!("job {} is {st}; priority only matters for a waiting job", short(&b.job));
            }
            let p = b.priority.ok_or_else(|| Error::new("job-priority needs a priority".into()))?;
            if !(-9..=9).contains(&p) {
                crate::bail!("priority {p} must be between -9 and 9 (0 is normal)");
            }
            queue::set_priority(db, &b.job, p)?;
            Ok(format!("{kind} job {} for {folder}: priority {p}", short(&b.job)))
        }
        A::JobNew => job_new(cfg, db, r, by, now),
        a => Err(Error::new(format!("unknown encoder action {:?}", a.as_str()))),
    }
}

/// `; ` and what [`queue::Every320p`] leaves as it is.
fn with_left(e: &queue::Every320p) -> String {
    e.left().into_iter().map(|l| format!("; {l}")).collect()
}

/// Cancel a job: a waiting one at once, the running one at its next clip.
fn job_cancel(db: &Db, r: &crate::projects::Request, now: &str) -> Result<String> {
    let b = r.encoder()?;
    let queue::JobRef { status: st, kind, folder } = queue::job_ref(db, &b.job)?;
    match st {
        JobStatus::Queued => {
            queue::mark_cancelled(db, &b.job, now)?;
            Ok(format!("{kind} job {} for {folder} cancelled", short(&b.job)))
        }
        JobStatus::Running => {
            queue::request_cancel(db, &b.job)?;
            Ok(format!("{kind} job {} for {folder}: cancel requested (the running clip stops)", short(&b.job)))
        }
        _ => Err(Error::new(format!("job {} is {st}; only a queued or running job is cancelled", short(&b.job)))),
    }
}

/// A new ad-hoc job: the whole mag or some of its clips, to `custom_encode/` (not a proxy).
fn job_new(cfg: &Config, db: &Db, r: &crate::projects::Request, by: &str, now: &str) -> Result<String> {
    let b = r.encoder()?;
    let mag = crate::mag::store::by_id_or_folder(db, &b.mag)?.ok_or_else(|| Error::new(format!("no mag {}", b.mag)))?;
    let (mag_id, folder) = (mag.id, mag.folder);
    if mag.status != crate::mag::store::MagStatus::Online {
        crate::bail!("mag {folder} is {}; ad-hoc jobs are for online mags", mag.status);
    }
    // Hardware test 2026-12-03: temp-project mags are not offered (as for 320p jobs).
    let project = crate::projects::store::by_id(db, &mag.project_id)?;
    if project.as_ref().map(|p| p.kind) != Some(crate::projects::store::Kind::Real) {
        let of_approved = "jobs by hand are for mags of approved projects.";
        match project.filter(|p| p.kind == crate::projects::store::Kind::Temp) {
            Some(p) => crate::bail!(
                "{folder} is in {name}, a project from the field. Approve or merge {name} first; {of_approved}",
                name = p.name
            ),
            None => crate::bail!("{folder} is in no project yet. Move it into one first; {of_approved}"),
        }
    }
    let profiles = crate::profiles::load_encoders(&cfg.paths.encoders);
    let p = profiles.profiles.iter().find(|e| e.id == b.profile).ok_or_else(|| {
        Error::new(format!("no valid encoder profile {:?}{}", b.profile, profiles.why_refused(&b.profile)))
    })?;
    let chosen = chosen_clips(db, &mag_id, &folder, &b.files)?;
    if chosen.is_empty() {
        crate::bail!("mag {folder} has no clips to encode");
    }
    let id = queue::create(
        db,
        &queue::NewJob {
            kind: JobType::Custom,
            mag_id: &mag_id,
            profile: &p.id,
            priority: b.priority.unwrap_or(0),
            output_root: format!("custom_encode/{folder}/{}", p.id),
            requested_by: by,
            now,
            clip_ids: &chosen,
        },
    )?;
    // The destination names the profile: it is not said twice (the line fits a status row).
    Ok(format!(
        "custom job {} for {folder} queued: {clips} to custom_encode/{folder}/{}/ (not a proxy)",
        short(&id),
        p.id,
        clips = crate::util::count(chosen.len(), "clip")
    ))
}

/// The clips of an ad-hoc job, by id: the files named, or every clip of the mag.
fn chosen_clips(db: &Db, mag_id: &str, folder: &str, files: &[String]) -> Result<Vec<String>> {
    // A profile encodes video: the photos of a mag are left out.
    let clips: Vec<(String, String)> = crate::mag::store::clips_of(db, mag_id)?
        .into_iter()
        .filter(|c| c.photo.is_none())
        .map(|c| (c.id, c.relative_path))
        .collect();
    if files.is_empty() {
        return Ok(clips.into_iter().map(|c| c.0).collect());
    }
    files
        .iter()
        .map(|f| {
            clips
                .iter()
                .find(|c| &c.1 == f)
                .map(|c| c.0.clone())
                .ok_or_else(|| Error::new(format!("{f} is not a clip of mag {folder}")))
        })
        .collect()
}

/// Put each job's mag display name in (PLAN.md D1, D2: in its first project), from the
/// links and the camera profiles.
///
/// # Errors
/// A database error.
pub fn name_jobs(cfg: &crate::config::Config, db: &crate::db::Db, jobs: &mut [queue::Job]) -> Result<()> {
    let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
    let names = crate::mag::names::Names::load(db, &cams)?;
    for j in jobs {
        j.name = names.or_folder(&j.mag_id, &j.folder, None).to_string();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_state_write_is_logged_as_an_error() {
        // Regression (D4): job-state writes ignored their errors, so a failed update could
        // leave a job "running" with no log line until serve restarted.
        let dir = std::env::temp_dir().join(format!("magvault-d4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        let log = Log::new(&dir.join("logs"));
        logged(&log, "job 1a2b3c4d done", queue::mark_done(&db, "1a2b3c4d", 1, "t"));
        assert!(!dir.join("logs").exists(), "a write that works logs nothing");
        // A database without the schema: the write fails.
        let bare = Db::open(&dir.join("bare.sqlite")).unwrap();
        logged(&log, "job 1a2b3c4d done", queue::mark_done(&bare, "1a2b3c4d", 1, "t"));
        let text: String = std::fs::read_dir(dir.join("logs"))
            .unwrap()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap())
            .collect();
        assert!(text.contains("  ERROR  encoder   could not record job 1a2b3c4d done: "), "{text}");
        assert!(text.contains("no such table"), "the database's own reason is kept: {text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_jobs_mag_is_shown_by_its_display_name() {
        let s = crate::testkit::server("queue-names");
        let p = "cce28b9f-0000-4000-8000-0000000000a1";
        crate::testkit::project(&s.db, p, "Lions At Home", crate::projects::Kind::Real, Some(25));
        let m = "cce28b9f-0000-4000-8000-0000000000c1";
        crate::testkit::mag(&s.db, m, p, &[]);
        queue::create_proxy_job(&s.db, m, &crate::testkit::folder(m), "default-320p", "op", "t", &[]).unwrap();
        let mut list = queue::jobs(&s.db, 10).unwrap();
        assert_eq!(list[0].name, list[0].folder, "the folder until it is named");
        name_jobs(&s.cfg, &s.db, &mut list).unwrap();
        assert_eq!(list[0].name, "2026_12_01_Lions_At_Home_FS5_Mag01");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
