//! One constructor per request action, so a writer (the TUI, the CLI, the gate, serve's
//! own helpers) names what it means: `Request::zmag_copy(mag_id, zmag)`, not
//! `r.mag = …; r.name = …`. Each fills only the fields its action carries
//! ([`RequestAction::keys`]); a field meant for another action no longer compiles.
//!
//! Each returns `Err` only when no request id can be made (no random source).

use super::action::{Group, RequestAction, Slot};
use super::body::{
    Body, EncoderBody, KeyBody, LibraryBody, ListBody, LogBody, ProfileBody, ProjectBody, SettingsBody, ZmagBody,
};
use super::request::Request;
use crate::cardinfo::Requirements;
use crate::cliplog::Value;
use crate::error::{Error, Result};
use crate::imports::apply::Shown;
use crate::shared::access_rules::User;

/// A request of `action`, which must carry exactly `slots` (a writer that names the action
/// at run time, as the CLI's `encoder pause` does).
fn of(action: RequestAction, slots: &[Slot]) -> Result<Request> {
    if action.keys() != slots {
        return Err(Error::new(format!("{action} is not a request of this kind")));
    }
    Request::new(action)
}

/// A request of `action` with this body.
fn with(action: RequestAction, body: Body) -> Result<Request> {
    let mut r = Request::new(action)?;
    r.body = body;
    Ok(r)
}

impl Request {
    // ---- Project manager ---------------------------------------------------------------

    /// `create`: a new real project (with no frame rate, its first card with video sets it).
    pub fn create(name: &str, requirements: Option<Requirements>, notes: &str) -> Result<Request> {
        let b = ProjectBody { name: name.into(), requirements, notes: notes.into(), ..ProjectBody::default() };
        with(RequestAction::Create, Body::Project(b))
    }

    /// `merge`: temp project `temp` into the real project `into`.
    pub fn merge(temp: &str, into: &str) -> Result<Request> {
        let b = ProjectBody { project: temp.into(), target: into.into(), ..ProjectBody::default() };
        with(RequestAction::Merge, Body::Project(b))
    }

    /// `approve` (a temp becomes real; an empty `name` keeps its name) or `rename`.
    pub fn named(action: RequestAction, project: &str, name: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Project, Slot::Name])?;
        r.body = Body::Project(ProjectBody { project: project.into(), name: name.into(), ..ProjectBody::default() });
        Ok(r)
    }

    /// `requirements`: a project's new requirements (the Project manager, or a Job card).
    pub fn requirements(project: &str, requirements: Requirements) -> Result<Request> {
        let b = ProjectBody { project: project.into(), requirements: Some(requirements), ..ProjectBody::default() };
        with(RequestAction::Requirements, Body::Project(b))
    }

    /// `close` or `reopen`.
    pub fn on_project(action: RequestAction, project: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Project])?;
        r.body = Body::Project(ProjectBody { project: project.into(), ..ProjectBody::default() });
        Ok(r)
    }

    // ---- Encoder -----------------------------------------------------------------------

    /// An action with no fields: `encoder-open`, `encoder-pause`, `encoder-resume`,
    /// `job-requeue-320p`.
    pub fn bare(action: RequestAction) -> Result<Request> {
        of(action, &[])
    }

    /// `job-retry`, `job-cancel` or `job-requeue`.
    pub fn on_job(action: RequestAction, job: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Job])?;
        r.body = Body::Encoder(EncoderBody { job: job.into(), ..EncoderBody::default() });
        Ok(r)
    }

    /// `job-priority`.
    pub fn job_priority(job: &str, priority: i64) -> Result<Request> {
        let b = EncoderBody { job: job.into(), priority: Some(priority), ..EncoderBody::default() };
        with(RequestAction::JobPriority, Body::Encoder(b))
    }

    /// `job-new`: an ad-hoc job of `mag` (its folder or its id; serve takes either) with
    /// `profile`, for `files` (none: the whole mag).
    pub fn job_new(mag: &str, profile: &str, files: Vec<String>, priority: Option<i64>) -> Result<Request> {
        let b = EncoderBody { mag: mag.into(), profile: profile.into(), files, priority, ..EncoderBody::default() };
        with(RequestAction::JobNew, Body::Encoder(b))
    }

    // ---- Logging and the mags ----------------------------------------------------------

    /// `log-items`: these clips of one mag get these values; their other fields stay.
    pub fn log_items(items: Vec<String>, values: Vec<Value>) -> Result<Request> {
        with(RequestAction::LogItems, Body::Logging(LogBody { items, values, ..LogBody::default() }))
    }

    /// `note-add` on a clip.
    pub fn note_on_clip(clip: &str, text: &str) -> Result<Request> {
        let b = LogBody { items: vec![clip.into()], text: text.into(), ..LogBody::default() };
        with(RequestAction::NoteAdd, Body::Logging(b))
    }

    /// `proxy-fault`: a clip's proxy does not play, though it was fetched again.
    pub fn proxy_fault(clip: &str, why: &str) -> Result<Request> {
        let b = LogBody { items: vec![clip.into()], text: why.into(), ..LogBody::default() };
        with(RequestAction::ProxyFault, Body::Logging(b))
    }

    /// `note-add` on a whole mag.
    pub fn note_on_mag(mag: &str, text: &str) -> Result<Request> {
        with(
            RequestAction::NoteAdd,
            Body::Logging(LogBody { mag: mag.into(), text: text.into(), ..LogBody::default() }),
        )
    }

    /// `log-mag`: the mag's camera operator, a person's id; empty for none.
    pub fn log_mag(mag: &str, operator: &str) -> Result<Request> {
        let b = LogBody { mag: mag.into(), operator: operator.into(), ..LogBody::default() };
        with(RequestAction::LogMag, Body::Logging(b))
    }

    /// `log-import`: what an import offers, taken for these clips of a mag.
    pub fn log_import(mag: &str, items: Vec<String>, import: Shown) -> Result<Request> {
        let b = LogBody { mag: mag.into(), items, import: Some(import), ..LogBody::default() };
        with(RequestAction::LogImport, Body::Logging(b))
    }

    /// `mag-pull`: a program asks for the cold mag `mag` (its folder or its id).
    pub fn mag_pull(mag: &str, reason: &str) -> Result<Request> {
        // A line break would end the value: refused here, before the text is made.
        crate::textfile::check_card_field("mag", mag)?;
        crate::textfile::check_card_field("the reason", reason)?;
        let b = ZmagBody { mag: mag.into(), reason: reason.into(), ..ZmagBody::default() };
        with(RequestAction::MagPull, Body::Zmag(b))
    }

    /// `pull-cancel`: the waiting cold pull `id`.
    pub fn pull_cancel(id: &str) -> Result<Request> {
        with(RequestAction::PullCancel, Body::Zmag(ZmagBody { pull: id.into(), ..ZmagBody::default() }))
    }

    /// An action on one mag, by its id: `log-card`, `log-complete`, `log-reopen`
    /// (Logging); `mag-evict`, `mag-unevict`, `mag-purge`, `mag-look` (Zmag manager).
    pub fn on_mag(action: RequestAction, mag_id: &str) -> Result<Request> {
        let mut r = of(action, &[Slot::Mag])?;
        r.body = match action.group() {
            Group::Logging => Body::Logging(LogBody { mag: mag_id.into(), ..LogBody::default() }),
            _ => Body::Zmag(ZmagBody { mag: mag_id.into(), ..ZmagBody::default() }),
        };
        Ok(r)
    }

    // ---- Library -----------------------------------------------------------------------

    /// `export-create`: export `export` (a new id), named `name`, of `project`.
    pub fn export_create(export: &str, project: &str, name: &str) -> Result<Request> {
        let b =
            LibraryBody { export: export.into(), project: project.into(), name: name.into(), ..LibraryBody::default() };
        with(RequestAction::ExportCreate, Body::Library(b))
    }

    /// `export-add`: a whole mag, by its id; serve queues its copy (PLAN.md D35).
    pub fn export_add(export: &str, mag: &str) -> Result<Request> {
        let b = LibraryBody { export: export.into(), mag: mag.into(), ..LibraryBody::default() };
        with(RequestAction::ExportAdd, Body::Library(b))
    }

    /// `export-check`: every file's hash of the export's copies in the bins (PLAN.md D38).
    pub fn export_check(export: &str) -> Result<Request> {
        let b = LibraryBody { export: export.into(), ..LibraryBody::default() };
        with(RequestAction::ExportCheck, Body::Library(b))
    }

    /// `mag-move`: a mag out of `from` into `to` (the Library's `m`, PLAN.md D7).
    pub fn mag_move(mag: &str, from: &str, to: &str) -> Result<Request> {
        let b = LibraryBody { mag: mag.into(), project: from.into(), target: to.into(), ..LibraryBody::default() };
        with(RequestAction::MagMove, Body::Library(b))
    }

    /// `mag-copy`: a mag into `to` as well (`c`).
    pub fn mag_copy(mag: &str, to: &str) -> Result<Request> {
        let b = LibraryBody { mag: mag.into(), target: to.into(), ..LibraryBody::default() };
        with(RequestAction::MagCopy, Body::Library(b))
    }

    /// `mag-remove`: a mag out of `project`; its last project gone, it is in Unassigned (`x`).
    pub fn mag_remove(mag: &str, project: &str) -> Result<Request> {
        let b = LibraryBody { mag: mag.into(), project: project.into(), ..LibraryBody::default() };
        with(RequestAction::MagRemove, Body::Library(b))
    }

    /// `export-add`, `mag-move`, `mag-copy`, `mag-remove` or `zmag-copy` about these mags too, as one
    /// request: all of them or none (PLAN.md D7).
    pub fn with_mags(mut self, also: &[String]) -> Request {
        match &mut self.body {
            Body::Library(b) => b.also = also.to_vec(),
            Body::Zmag(b) => b.also = also.to_vec(),
            other => panic!("{} carries {other:?}, not mags", self.action),
        }
        self
    }

    // ---- Settings, keys, zmags ---------------------------------------------------------

    /// `settings-save`: the changed `path.conf` roots, (key, value).
    /// `profile-save`: the draft's fields, as the Profile editor has them (PLAN.md D51).
    pub fn profile_save(d: &crate::profile_edit::Draft) -> Result<Request> {
        let b = ProfileBody {
            kind: d.kind,
            id: d.id(),
            new: d.new,
            from: d.from.clone().unwrap_or_default(),
            values: d.values.clone(),
        };
        with(RequestAction::ProfileSave, Body::Profiles(b))
    }

    /// `profile-delete`: the profile `id` of type `kind`.
    pub fn profile_delete(kind: crate::profile_edit::ProfileKind, id: &str) -> Result<Request> {
        with(
            RequestAction::ProfileDelete,
            Body::Profiles(ProfileBody { kind, id: id.into(), ..ProfileBody::default() }),
        )
    }

    pub fn settings_save(changes: Vec<(String, String)>) -> Result<Request> {
        with(RequestAction::SettingsSave, Body::Settings(SettingsBody { roots: changes }))
    }

    /// `key-add`: client `label` with its public key line.
    pub fn key_add(label: &str, public_key: &str) -> Result<Request> {
        with(
            RequestAction::KeyAdd,
            Body::Keys(KeyBody { label: label.into(), public_key: public_key.into(), ..KeyBody::default() }),
        )
    }

    /// `reader-key-add`: a key for a program on another machine, and what it may read.
    pub fn reader_key_add(label: &str, public_key: &str, reads: crate::keys::reader::Reads) -> Result<Request> {
        let b =
            KeyBody { label: label.into(), public_key: public_key.into(), reads: Some(reads), ..KeyBody::default() };
        with(RequestAction::ReaderKeyAdd, Body::Keys(b))
    }

    /// The request that adds a key: a client's, or a reader's with what it may read.
    pub fn new_key(label: &str, public_key: &str, reads: Option<crate::keys::reader::Reads>) -> Result<Request> {
        match reads {
            Some(r) => Request::reader_key_add(label, public_key, r),
            None => Request::key_add(label, public_key),
        }
    }

    /// `reader-key-set`: what the reader key `label` may read from now on.
    pub fn reader_key_set(label: &str, reads: crate::keys::reader::Reads) -> Result<Request> {
        let b = KeyBody { label: label.into(), reads: Some(reads), ..KeyBody::default() };
        with(RequestAction::ReaderKeySet, Body::Keys(b))
    }

    /// `key-revoke`.
    pub fn key_revoke(label: &str) -> Result<Request> {
        with(RequestAction::KeyRevoke, Body::Keys(KeyBody { label: label.into(), ..KeyBody::default() }))
    }

    /// `access-keep`: this person or shared computer has access, as here.
    pub fn access_keep(user: &User) -> Result<Request> {
        with(RequestAction::AccessKeep, Body::Keys(KeyBody { user: Some(user.clone()), ..KeyBody::default() }))
    }

    /// `access-end`: every key of `account` goes; the name and the number stay taken.
    pub fn access_end(account: &str) -> Result<Request> {
        with(RequestAction::AccessEnd, Body::Keys(KeyBody { account: account.into(), ..KeyBody::default() }))
    }

    /// `computer-add`: the computer `label` of `account`, with the public key it made.
    pub fn computer_add(account: &str, label: &str, public_key: &str) -> Result<Request> {
        let (account, label, public_key) = (account.into(), label.into(), public_key.into());
        with(RequestAction::ComputerAdd, Body::Keys(KeyBody { account, label, public_key, ..KeyBody::default() }))
    }

    /// `zmag-copy`: mag `mag_id` to zmag `zmag`.
    pub fn zmag_copy(mag_id: &str, zmag: &str) -> Result<Request> {
        let b = ZmagBody { mag: mag_id.into(), zmag: zmag.into(), ..ZmagBody::default() };
        with(RequestAction::ZmagCopy, Body::Zmag(b))
    }

    /// `mag-mend`: the damaged files of `mag_id` put back from `copy`, a zmag or a snapshot.
    pub fn mag_mend(mag_id: &str, copy: &str) -> Result<Request> {
        let b = ZmagBody { mag: mag_id.into(), zmag: copy.into(), ..ZmagBody::default() };
        with(RequestAction::MagMend, Body::Zmag(b))
    }

    /// `zmag-check`: every file's hash of these mags' copies on `zmag`; of all of them when
    /// none is named.
    pub fn zmag_check(zmag: &str, mags: &[String]) -> Result<Request> {
        let mag = mags.first().cloned().unwrap_or_default();
        let also = mags.iter().skip(1).cloned().collect();
        with(RequestAction::ZmagCheck, Body::Zmag(ZmagBody { mag, also, zmag: zmag.into(), ..ZmagBody::default() }))
    }

    /// `zmag-check-stop`: the checks of `zmag` still to come are not wanted any more.
    pub fn zmag_check_stop(zmag: &str) -> Result<Request> {
        with(RequestAction::ZmagCheckStop, Body::Zmag(ZmagBody { zmag: zmag.into(), ..ZmagBody::default() }))
    }

    /// `location-add`: a location joins the list (PLAN.md D37), as typed; serve puts it in
    /// folder form and checks it.
    pub fn location_add(name: &str) -> Result<Request> {
        with(RequestAction::LocationAdd, Body::Lists(ListBody { name: name.into(), ..ListBody::default() }))
    }

    /// `location-retire`: a location leaves the pickers; mags that have it keep it.
    pub fn location_retire(name: &str) -> Result<Request> {
        with(RequestAction::LocationRetire, Body::Lists(ListBody { name: name.into(), ..ListBody::default() }))
    }

    /// `location-confirm`: a place from the field stays on the list.
    pub fn location_confirm(name: &str) -> Result<Request> {
        with(RequestAction::LocationConfirm, Body::Lists(ListBody { name: name.into(), ..ListBody::default() }))
    }

    /// `location-merge`: a place from the field is `into`, a place of the list.
    pub fn location_merge(name: &str, into: &str) -> Result<Request> {
        let b = ListBody { name: name.into(), into: into.into(), ..ListBody::default() };
        with(RequestAction::LocationMerge, Body::Lists(b))
    }

    /// `person-add`: a person joins the people list (PLAN.md D39), as typed; serve gives them
    /// an id and checks the name.
    pub fn person_add(name: &str) -> Result<Request> {
        with(RequestAction::PersonAdd, Body::Lists(ListBody { name: name.into(), ..ListBody::default() }))
    }

    /// `person-rename`: the person `id` gets a corrected name, everywhere it is shown.
    pub fn person_rename(id: &str, name: &str) -> Result<Request> {
        with(
            RequestAction::PersonRename,
            Body::Lists(ListBody { person: id.into(), name: name.into(), ..ListBody::default() }),
        )
    }

    /// `zmag-forget`.
    pub fn zmag_forget(zmag: &str) -> Result<Request> {
        with(RequestAction::ZmagForget, Body::Zmag(ZmagBody { zmag: zmag.into(), ..ZmagBody::default() }))
    }

    /// `drive-failing`: the drive's serial, and what the helper said (one line, cut to 300).
    pub fn drive_failing(serial: &str, said: &str) -> Result<Request> {
        let b = ZmagBody { serial: serial.into(), said: said.chars().take(300).collect(), ..ZmagBody::default() };
        with(RequestAction::DriveFailing, Body::Zmag(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_constructor_fills_only_its_actions_fields() {
        const U: &str = "cce28b9f-0000-4000-8000-0000000000a1";
        const V: &str = "cce28b9f-0000-4000-8000-0000000000a2";
        let fps = || Requirements::parse("fps=25");
        let reads = || crate::keys::reader::Reads::parse("mags,proxies", "").unwrap();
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
            Request::log_items(vec![U.into(), V.into()], vec![Value::Rating(Some(3))]).unwrap(),
            Request::note_on_clip(U, "who is this?").unwrap(),
            Request::note_on_mag(U, "wind all day").unwrap(),
            Request::log_mag(U, "").unwrap(),
            Request::log_import(
                U,
                vec![V.into()],
                Shown::parse(&format!("speciesnet {} 0.80", "ab".repeat(32))).unwrap(),
            )
            .unwrap(),
            Request::on_mag(RequestAction::MagEvict, U).unwrap(),
            Request::on_mag(RequestAction::MagLook, U).unwrap(),
            Request::mag_mend(U, "auto-20261224").unwrap(),
            Request::mag_pull("20261201_x", "species run").unwrap(),
            Request::pull_cancel(U).unwrap(),
            Request::export_create(U, U, "night-select").unwrap(),
            Request::export_add(U, U).unwrap().with_mags(&[V.into()]),
            Request::export_check(U).unwrap(),
            Request::mag_move(U, U, U).unwrap().with_mags(&[V.into()]),
            Request::zmag_copy(U, "zmag-01").unwrap().with_mags(&[V.into()]),
            Request::settings_save(vec![("bins".into(), "/srv/bins".into())]).unwrap(),
            Request::key_add("cart-p", crate::keys::fixtures::ED_B).unwrap(),
            Request::key_revoke("cart-p").unwrap(),
            Request::reader_key_add("cuda", crate::keys::fixtures::ED_B, reads()).unwrap(),
            Request::reader_key_set("cuda", reads()).unwrap(),
            Request::zmag_copy(U, "zmag-01").unwrap(),
            Request::zmag_forget("zmag-01").unwrap(),
            Request::zmag_check("zmag-01", &[]).unwrap(),
            Request::zmag_check("zmag-01", &[U.into(), V.into()]).unwrap(),
            Request::zmag_check_stop("zmag-01").unwrap(),
            Request::drive_failing("Z1Z91EMK", &"x".repeat(400)).unwrap(),
        ];
        for r in made {
            // What serve reads back is what was made: only the action's own fields.
            let back = Request::parse(&r.render()).unwrap_or_else(|e| panic!("{}: {}", r.action, e.msg()));
            assert_eq!(back, r, "{}", r.action);
        }
        // An action about one mag refuses a second, never applied to the first alone.
        let mut two = Request::zmag_copy(U, "zmag-01").unwrap().with_mags(&[V.into()]);
        two.action = RequestAction::MagEvict;
        two.zmag_mut().zmag.clear();
        assert_eq!(Request::parse(&two.render()).unwrap_err().msg(), "mag-evict takes one mag, not 2");
        // An action of another kind is refused, not filled wrongly.
        let e = Request::on_mag(RequestAction::ZmagCopy, U).unwrap_err();
        assert_eq!(e.msg(), "zmag-copy is not a request of this kind");
        assert!(Request::bare(RequestAction::JobRetry).is_err());
        assert_eq!(Request::drive_failing("Z1Z91EMK", &"x".repeat(400)).unwrap().zmag().unwrap().said.len(), 300);
    }
}
