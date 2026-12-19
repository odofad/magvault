//! One constructor per request action, so a writer (the TUI, the CLI, the gate, serve's
//! own helpers) names what it means: `Request::zmag_copy(mag_id, zmag)`, not
//! `r.mag = …; r.name = …`. Each fills only the fields its action carries
//! ([`RequestAction::keys`]); a field meant for another action no longer compiles
//! (maintainability audit 2026-12-19, A11, D8).
//!
//! Each returns `Err` only when no request id can be made (no random source).

use super::action::{RequestAction, Slot};
use super::request::Request;
use crate::cardinfo::Requirements;
use crate::cliplog::ClipLog;
use crate::error::{Error, Result};

/// A request of `action`, which must carry exactly `slots` (a writer that names the action
/// at run time, as the CLI's `encoder pause` does).
fn of(action: RequestAction, slots: &[Slot]) -> Result<Request> {
    if action.keys() != slots {
        return Err(Error::new(format!("{action} is not a request of this kind")));
    }
    Request::new(action)
}

impl Request {
    // ---- Project manager ---------------------------------------------------------------

    /// `create`: a new real project (serve refuses it without a frame rate).
    pub fn create(name: &str, requirements: Option<Requirements>, notes: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::Create)?;
        (r.name, r.requirements, r.notes) = (name.into(), requirements, notes.into());
        Ok(r)
    }

    /// `merge`: temp project `temp` into the real project `into`.
    pub fn merge(temp: &str, into: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::Merge)?;
        (r.project, r.target) = (temp.into(), into.into());
        Ok(r)
    }

    /// `approve` (a temp becomes real; an empty `name` keeps its name) or `rename`.
    pub fn named(action: RequestAction, project: &str, name: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Project, Slot::Name])?;
        (r.project, r.name) = (project.into(), name.into());
        Ok(r)
    }

    /// `requirements`: a project's new requirements (the Project manager, or a Job card).
    pub fn requirements(project: &str, requirements: Requirements) -> Result<Request> {
        let mut r = Request::new(RequestAction::Requirements)?;
        (r.project, r.requirements) = (project.into(), Some(requirements));
        Ok(r)
    }

    /// `close` or `reopen`.
    pub fn on_project(action: RequestAction, project: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Project])?;
        r.project = project.into();
        Ok(r)
    }

    // ---- Encoder -----------------------------------------------------------------------

    /// An action with no fields: `encoder-open`, `encoder-pause`, `encoder-resume`.
    pub fn bare(action: RequestAction) -> Result<Request> {
        of(action, &[])
    }

    /// `job-retry`, `job-cancel` or `job-requeue`.
    pub fn on_job(action: RequestAction, job: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Job])?;
        r.job = job.into();
        Ok(r)
    }

    /// `job-priority`.
    pub fn job_priority(job: &str, priority: i64) -> Result<Request> {
        let mut r = Request::new(RequestAction::JobPriority)?;
        (r.job, r.priority) = (job.into(), Some(priority));
        Ok(r)
    }

    /// `job-new`: an ad-hoc job of `mag` (its folder or its id; serve takes either) with
    /// `profile`, for `files` (none: the whole mag).
    pub fn job_new(mag: &str, profile: &str, files: Vec<String>, priority: Option<i64>) -> Result<Request> {
        let mut r = Request::new(RequestAction::JobNew)?;
        (r.mag, r.profile, r.files, r.priority) = (mag.into(), profile.into(), files, priority);
        Ok(r)
    }

    // ---- Logging and the mags ----------------------------------------------------------

    /// `log-clip`: a clip's whole logging.
    pub fn log_clip(clip: &str, log: ClipLog) -> Result<Request> {
        let mut r = Request::new(RequestAction::LogClip)?;
        (r.clip, r.log) = (clip.into(), log);
        Ok(r)
    }

    /// An action on one mag, by its id: `log-card`, `log-complete`, `log-reopen`,
    /// `log-revert`, `mag-evict`, `mag-unevict`, `mag-purge`.
    pub fn on_mag(action: RequestAction, mag_id: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Mag])?;
        r.mag = mag_id.into();
        Ok(r)
    }

    // ---- Library -----------------------------------------------------------------------

    /// `export-create`: export `export` (a new id), named `name`, of `project`.
    pub fn export_create(export: &str, project: &str, name: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::ExportCreate)?;
        (r.export, r.project, r.name) = (export.into(), project.into(), name.into());
        Ok(r)
    }

    /// `export-add`: a clip, by its id.
    pub fn export_add(export: &str, clip: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::ExportAdd)?;
        (r.export, r.clip) = (export.into(), clip.into());
        Ok(r)
    }

    /// `export-start`.
    pub fn export_start(export: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::ExportStart)?;
        r.export = export.into();
        Ok(r)
    }

    // ---- Settings, keys, zmags ---------------------------------------------------------

    /// `settings-save`: the changed `path.conf` roots, (key, value).
    pub fn settings_save(changes: Vec<(String, String)>) -> Result<Request> {
        let mut r = Request::new(RequestAction::SettingsSave)?;
        r.settings = changes;
        Ok(r)
    }

    /// `key-add`: client `label` with its public key line.
    pub fn key_add(label: &str, public_key: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::KeyAdd)?;
        (r.name, r.public_key) = (label.into(), public_key.into());
        Ok(r)
    }

    /// `key-revoke`.
    pub fn key_revoke(label: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::KeyRevoke)?;
        r.name = label.into();
        Ok(r)
    }

    /// `zmag-copy`: mag `mag_id` to zmag `zmag`.
    pub fn zmag_copy(mag_id: &str, zmag: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::ZmagCopy)?;
        (r.mag, r.name) = (mag_id.into(), zmag.into());
        Ok(r)
    }

    /// `zmag-auto`: auto-backup on or off.
    pub fn zmag_auto(auto: crate::zmag::Auto) -> Result<Request> {
        let mut r = Request::new(RequestAction::ZmagAuto)?;
        r.name = auto.word().into();
        Ok(r)
    }

    /// `zmag-forget`.
    pub fn zmag_forget(zmag: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::ZmagForget)?;
        r.name = zmag.into();
        Ok(r)
    }

    /// `drive-failing`: the drive's serial, and what the helper said (one line, cut to 300).
    pub fn drive_failing(serial: &str, said: &str) -> Result<Request> {
        let mut r = Request::new(RequestAction::DriveFailing)?;
        (r.name, r.notes) = (serial.into(), said.chars().take(300).collect());
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_constructor_fills_only_its_actions_fields() {
        const U: &str = "cce28b9f-0000-4000-8000-0000000000a1";
        let fps = || Requirements::parse("fps=25");
        let made = [
            Request::create("Night", Some(fps()), "").unwrap(),
            Request::merge(U, U).unwrap(),
            Request::named(RequestAction::Approve, U, "").unwrap(),
            Request::requirements(U, fps()).unwrap(),
            Request::on_project(RequestAction::Close, U).unwrap(),
            Request::bare(RequestAction::EncoderPause).unwrap(),
            Request::on_job(RequestAction::JobRetry, U).unwrap(),
            Request::job_priority(U, 2).unwrap(),
            Request::job_new("20250410_11ab90", "320p", vec!["A/C1.MP4".into()], None).unwrap(),
            Request::log_clip(U, ClipLog { rating: Some(3), ..ClipLog::default() }).unwrap(),
            Request::on_mag(RequestAction::MagEvict, U).unwrap(),
            Request::export_create(U, U, "night-select").unwrap(),
            Request::export_add(U, U).unwrap(),
            Request::export_start(U).unwrap(),
            Request::settings_save(vec![("bins".into(), "/srv/bins".into())]).unwrap(),
            Request::key_add("cart-p", crate::keys::fixtures::ED_B).unwrap(),
            Request::key_revoke("cart-p").unwrap(),
            Request::zmag_copy(U, "zmag-01").unwrap(),
            Request::zmag_auto(crate::zmag::Auto::On).unwrap(),
            Request::zmag_forget("zmag-01").unwrap(),
            Request::drive_failing("Z1Z91EMK", &"x".repeat(400)).unwrap(),
        ];
        for r in made {
            // What serve reads back is what was made: only the action's own fields.
            let back = Request::parse(&r.render()).unwrap_or_else(|e| panic!("{}: {}", r.action, e.msg()));
            assert_eq!(back, r, "{}", r.action);
        }
        // An action of another kind is refused, not filled wrongly.
        let e = Request::on_mag(RequestAction::ZmagCopy, U).unwrap_err();
        assert_eq!(e.msg(), "zmag-copy is not a request of this kind");
        assert!(Request::bare(RequestAction::JobRetry).is_err());
        assert_eq!(Request::drive_failing("Z1Z91EMK", &"x".repeat(400)).unwrap().notes.len(), 300);
    }
}
