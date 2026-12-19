//! serve's side of the Library (PLAN.md "Library module", "Export bins"): the export
//! requests, applied in serve's transaction. The card in `bins/<name>/` is rewritten from the
//! database at every change, the card before kept as its backup.

use super::card::{CardClip, ExportCard};
use super::store::{self, Export};
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::log::Log;
use crate::mag::store::{self as mags, MagStatus};
use crate::projects::{Applied, ApplyCtx, Outcome, Request, RequestAction};
use std::path::{Path, PathBuf};

/// The folder a client's Library requests wait in: `<spool>/<label>/library/`.
pub const CLIENT_DIR: &str = "library";

/// serve: the Library requests clients sent through the gate (PLAN.md "Library module",
/// client: "Export creates a request on the server"), in the order sent (D2). Only the
/// Library's actions; applied as the server's own, logged with the key's label. The answer
/// goes to `<results>/<label>/library-<id>.result`, where the gate waits for it.
pub fn apply_client_requests(cfg: &Config, db: &Db, log: &Log, spool: &Path, results: &Path) -> usize {
    let Ok(clients) = std::fs::read_dir(spool) else { return 0 };
    let mut n = 0;
    for c in clients.flatten() {
        let label = c.file_name().to_string_lossy().into_owned();
        if !crate::gate::valid_client(&label) {
            continue;
        }
        for path in crate::projects::queued(&c.path().join(CLIENT_DIR)) {
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let outcome =
                client_request(cfg, db, log, &label, &stem, &std::fs::read_to_string(&path).unwrap_or_default());
            crate::projects::answer_client(results, &label, CLIENT_DIR, &stem, &outcome);
            let _ = std::fs::remove_file(&path); // Answered; a leftover is answered again, the same.
            n += 1;
        }
    }
    n
}

fn client_request(cfg: &Config, db: &Db, log: &Log, label: &str, stem: &str, text: &str) -> Outcome {
    let by = format!("client key {label}");
    let refused = |message: String| Outcome { ok: false, message, project: String::new() };
    let r = match Request::parse(text) {
        Err(e) => return refused(format!("bad request: {e}")),
        Ok(r) if r.id != stem => return refused("request_id does not match the file name".into()),
        Ok(r) if r.action.group() != crate::projects::Group::Library => {
            return refused("a client's Library queue takes export requests only".into())
        }
        Ok(r) => r,
    };
    match crate::projects::apply(cfg, db, log, &r, &by) {
        Ok((message, project)) => {
            log.info("library", &format!("{} by {by}: {message}", r.action));
            Outcome { ok: true, message, project }
        }
        Err(e) => {
            log.warn("library", &format!("{} by {by} refused: {}", r.action, e.msg()));
            Outcome { ok: false, message: e.into_msg(), project: String::new() }
        }
    }
}

/// Apply a Library request: (serve's answer, the project it concerns).
///
/// # Errors
/// What makes serve refuse it (a name taken, a clip of another project or already on the
/// export, nothing to export), or a file or database error.
pub fn apply_tx(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    apply(cx.cfg, cx.db, r, cx.by, cx.now).map(|(message, project)| Applied::about(message, project))
}

fn apply(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    match r.action {
        RequestAction::ExportCreate => create(cfg, db, r, by, now),
        RequestAction::ExportAdd => add(db, r, now),
        RequestAction::ExportStart => start(cfg, db, r, by, now),
        other => crate::bail!("{other} is not a Library request"),
    }
}

fn folder(cfg: &Config, e: &Export) -> PathBuf {
    cfg.paths.bins.join(&e.name)
}

fn export(db: &Db, id: &str) -> Result<Export> {
    store::get(db, id)?.ok_or_else(|| Error::new(format!("no export {id}")))
}

/// A new export: its folder in the bins and an empty card.
fn create(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    let b = r.library()?;
    super::check_name(&b.name).map_err(Error::new)?;
    let p = crate::projects::store::by_id(db, &b.project)?
        .ok_or_else(|| Error::new(format!("no project {}", b.project)))?;
    if store::by_name(db, &b.name)?.is_some() {
        crate::bail!("an export is already named {}", b.name);
    }
    let e = Export {
        id: b.export.clone(),
        name: b.name.clone(),
        project_id: p.id.clone(),
        created_by: by.to_string(),
        created_at: now.to_string(),
        updated_at: now.to_string(),
    };
    let dir = folder(cfg, &e);
    if dir.exists() {
        crate::bail!("{} already exists in the bins", dir.display());
    }
    store::create(db, &e)?;
    // The folder and its card are made once the database has committed ([`after`]).
    Ok((format!("export {} created for {}", e.name, p.label()), p.id))
}

/// A Library request as serve applies it, in tests: the transaction, then [`after`].
///
/// # Errors
/// As [`apply_tx`] and [`after`].
#[cfg(test)]
pub fn apply_for_test(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    let out = db.transaction(|db| apply(cfg, db, r, by, now))?;
    files(cfg, db, r, now)?;
    Ok(out)
}

/// The file work of a Library request, run by serve once its transaction has committed:
/// a new export's folder, and the card rewritten from the database. A failed COMMIT
/// therefore never leaves a folder or card behind (a retried create would then be refused
/// for good; maintainability audit 2026-12-19, C3).
///
/// # Errors
/// The folder or card cannot be written: serve logs it and says so in its answer.
pub fn after(cx: &ApplyCtx, r: &Request) -> Result<()> {
    files(cx.cfg, cx.db, r, cx.now)
}

fn files(cfg: &Config, db: &Db, r: &Request, now: &str) -> Result<()> {
    let b = r.library()?;
    let started = match r.action {
        RequestAction::ExportCreate | RequestAction::ExportAdd => None,
        RequestAction::ExportStart => Some(now),
        _ => return Ok(()),
    };
    let e = export(db, &b.export)?;
    if r.action == RequestAction::ExportCreate {
        let dir = folder(cfg, &e);
        std::fs::create_dir_all(&dir).map_err(|err| Error::new(format!("cannot create {}: {err}", dir.display())))?;
    }
    write_card(cfg, db, &e, started)
}

/// A clip onto the export: of the export's project, once.
fn add(db: &Db, r: &Request, now: &str) -> Result<(String, String)> {
    let b = r.library()?;
    let e = export(db, &b.export)?;
    let place = mags::clip_place(db, &b.clip)?.ok_or_else(|| Error::new(format!("no clip {}", b.clip)))?;
    let m = mags::get(db, &place.mag)?.ok_or_else(|| Error::new(format!("no mag {}", place.mag)))?;
    if m.project_id != e.project_id {
        let theirs = crate::projects::store::by_id(db, &m.project_id)?.map(|p| p.label()).unwrap_or_default();
        crate::bail!("{} is in {theirs}; {} is an export of another project", place.rel, e.name);
    }
    if store::clips(db, &e.id)?.iter().any(|c| c.clip_id == b.clip) {
        crate::bail!("{} is on {} already", place.rel, e.name);
    }
    store::add_clip(db, &e.id, &b.clip, now)?;
    let n = store::clips(db, &e.id)?.len();
    Ok((format!("{} added to {} ({n} clip(s))", place.rel, e.name), e.project_id))
}

/// `e`: the cold mags on the export get a cold-pull request each (once per export); the card
/// says when the export started. The media copy comes in a later pass.
fn start(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    let b = r.library()?;
    let e = export(db, &b.export)?;
    let clips = store::clips(db, &e.id)?;
    if clips.is_empty() {
        crate::bail!("nothing on {} yet", e.name);
    }
    let open: Vec<String> =
        store::pulls_of(db, &e.id)?.into_iter().filter(|p| p.status.open()).map(|p| p.mag_id).collect();
    let mut cold: Vec<&str> =
        clips.iter().filter(|c| c.mag_status == MagStatus::Cold).map(|c| c.mag_id.as_str()).collect();
    cold.dedup();
    let mut asked = 0;
    for mag in cold.iter().filter(|m| !open.iter().any(|o| o == *m)) {
        store::request_pull(db, &crate::util::uuid_v4()?, mag, &e.id, by, now)?;
        asked += 1;
    }
    store::touch(db, &e.id, now)?;
    // For outside scripts, committed with the start (PLAN.md D29).
    let f = [
        ("export", e.name.clone()),
        ("export_id", e.id.clone()),
        ("export_path", folder(cfg, &e).display().to_string()),
        ("clips", clips.len().to_string()),
        ("cold_pulls", (asked + open.len()).to_string()),
        ("by", by.to_string()),
    ];
    crate::events::record(db, crate::events::Event::ExportStarted, &f)?;
    let warm = clips.iter().filter(|c| c.mag_status == MagStatus::Online).count();
    let mut msg = format!("export {} started: {warm} warm clip(s) (the media copy comes later)", e.name);
    if asked > 0 || !open.is_empty() {
        msg.push_str(&format!("; cold mag(s): {asked} pull request(s) for the Zmag manager"));
        if !open.is_empty() {
            msg.push_str(&format!(", {} asked before", open.len()));
        }
    }
    Ok((msg, e.project_id))
}

/// Rewrite the export's card from the database (`started` given, or kept from the card).
///
/// # Errors
/// The old card is there but cannot be read: refused, never rewritten without its
/// `started` and `notes` lines (maintainability audit 2026-12-19, A2).
fn write_card(cfg: &Config, db: &Db, e: &Export, started: Option<&str>) -> Result<()> {
    let dir = folder(cfg, e);
    let old = ExportCard::load(&dir)
        .map_err(|err| Error::new(format!("cannot read the export card of {}: {err}", e.name)))?
        .unwrap_or_default();
    let p = crate::projects::store::by_id(db, &e.project_id)?;
    let clips = store::clips(db, &e.id)?
        .into_iter()
        .map(|c| CardClip {
            source_path: cfg.paths.mags.join(&c.mag_folder).join(&c.rel).display().to_string(),
            mag_folder: c.mag_folder,
            original_filename: c.original_filename,
            in_point: c.in_point,
            out_point: c.out_point,
        })
        .collect();
    let card = ExportCard {
        name: e.name.clone(),
        project_uuid: e.project_id.clone(),
        project_name: p.map(|p| p.name).unwrap_or_default(),
        created: e.created_at.clone(),
        created_by: e.created_by.clone(),
        updated: store::get(db, &e.id)?.map(|x| x.updated_at).unwrap_or_default(),
        started: started.map(str::to_string).unwrap_or(old.started),
        notes: old.notes,
        clips,
    };
    card.write(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::Kind;
    use crate::library::store::PullStatus;
    use crate::testkit::{self, Server};

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const Q: &str = "cce28b9f-0000-4000-8000-0000000000a2";
    const WARM: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const COLD: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    const OTHER: &str = "cce28b9f-0000-4000-8000-0000000000b3";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    /// Project P with a warm and a cold mag, project Q with one mag.
    fn install(name: &str) -> Server {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::project(&s.db, Q, "Karoo", Kind::Real, Some(25));
        testkit::mag(&s.db, WARM, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        testkit::mag(&s.db, COLD, P, &[("B/C10.MP4", b"ten")]);
        testkit::mag(&s.db, OTHER, Q, &[("C/C1.MP4", b"x")]);
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[COLD.into()]).unwrap();
        s
    }

    fn req(s: &Server, action: RequestAction, fill: impl FnOnce(&mut Request)) -> Result<(String, String)> {
        let mut r = Request::new(action).unwrap();
        r.library_mut().export = X.into();
        fill(&mut r);
        let now = "2026-12-08T20:00:00Z";
        let out = s.db.transaction(|db| apply(&s.cfg, db, &r, "odofad", now))?;
        files(&s.cfg, &s.db, &r, now)?;
        Ok(out)
    }

    fn create(s: &Server) {
        req(s, RequestAction::ExportCreate, |r| {
            (r.library_mut().name, r.library_mut().project) = ("Bamba-Cutaways".into(), P.into())
        })
        .unwrap();
    }

    fn add(s: &Server, clip: String) -> Result<(String, String)> {
        req(s, RequestAction::ExportAdd, |r| r.library_mut().clip = clip)
    }

    fn card(s: &Server) -> ExportCard {
        ExportCard::read(&s.cfg.paths.bins.join("Bamba-Cutaways")).unwrap()
    }

    #[test]
    fn an_export_is_a_bins_folder_whose_card_follows_every_add() {
        let s = install("lib-apply-add");
        create(&s);
        let c = card(&s);
        assert_eq!(
            (c.name.as_str(), c.project_name.as_str(), c.created_by.as_str()),
            ("Bamba-Cutaways", "Bamba", "odofad")
        );
        assert!(c.clips.is_empty());
        let (msg, project) = add(&s, testkit::clip_id(WARM, 1)).unwrap();
        assert_eq!((msg.as_str(), project.as_str()), ("A/C2.MP4 added to Bamba-Cutaways (1 clip(s))", P));
        add(&s, testkit::clip_id(COLD, 0)).unwrap();
        let c = card(&s);
        assert_eq!(c.clips.iter().map(|c| c.original_filename.as_str()).collect::<Vec<_>>(), ["C2.MP4", "C10.MP4"]);
        assert!(c.clips[1].source_path.ends_with(&format!("{}/B/C10.MP4", testkit::folder(COLD))));
        let backup =
            std::fs::read_to_string(s.cfg.paths.bins.join("Bamba-Cutaways").join(super::super::card::BACKUP_NAME));
        assert_eq!(ExportCard::parse(&backup.unwrap()).unwrap().clips.len(), 1, "the card before");
        // Refused: twice, another project's clip, a taken name.
        assert!(add(&s, testkit::clip_id(WARM, 1)).unwrap_err().msg().contains("already"));
        assert!(add(&s, testkit::clip_id(OTHER, 0)).unwrap_err().msg().contains("is in Karoo"));
        let again = req(&s, RequestAction::ExportCreate, |r| {
            (r.library_mut().export, r.library_mut().name, r.library_mut().project) =
                ("cce28b9f-0000-4000-8000-0000000000c2".into(), "Bamba-Cutaways".into(), P.into())
        });
        assert!(again.unwrap_err().msg().contains("already named"));
        // A card that is there but cannot be read (a folder in its place) is not rewritten
        // without its started and notes lines: the add is refused.
        let card_file = s.cfg.paths.bins.join("Bamba-Cutaways").join(super::super::card::FILE_NAME);
        std::fs::remove_file(&card_file).unwrap();
        std::fs::create_dir(&card_file).unwrap();
        let e = add(&s, testkit::clip_id(WARM, 0)).unwrap_err().into_msg();
        assert!(e.starts_with("cannot read the export card of Bamba-Cutaways: "), "{e}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_create_that_does_not_commit_leaves_no_folder_and_can_be_sent_again() {
        let s = install("lib-apply-rollback");
        let mut r = Request::new(RequestAction::ExportCreate).unwrap();
        (r.library_mut().export, r.library_mut().name, r.library_mut().project) =
            (X.into(), "Bamba-Cutaways".into(), P.into());
        // The request applies, then the COMMIT fails (a busy database, in a test).
        let failed: Result<()> = s.db.transaction(|db| {
            apply(&s.cfg, db, &r, "odofad", "t")?;
            crate::bail!("database is locked")
        });
        assert!(failed.is_err());
        assert!(!s.cfg.paths.bins.join("Bamba-Cutaways").exists(), "no folder without the row");
        apply_for_test(&s.cfg, &s.db, &r, "odofad", "t").unwrap();
        assert!(card(&s).clips.is_empty(), "sent again: created, with its card");
        // When the files cannot be written after the commit, serve says so in its answer.
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        let mut add = Request::new(RequestAction::ExportAdd).unwrap();
        (add.library_mut().export, add.library_mut().clip) = (X.into(), testkit::clip_id(WARM, 0));
        let card_file = s.cfg.paths.bins.join("Bamba-Cutaways").join(super::super::card::FILE_NAME);
        std::fs::remove_file(&card_file).unwrap();
        std::fs::create_dir(&card_file).unwrap();
        let (msg, _) = crate::projects::apply(&s.cfg, &s.db, &log, &add, "odofad").unwrap();
        assert!(msg.contains("added to Bamba-Cutaways (1 clip(s)); but its files were not written: "), "{msg}");
        assert!(testkit::log_text(&s.cfg.paths.logs).contains("ERROR  library   export-add: done, but its files"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn export_start_asks_the_zmag_manager_once_per_cold_mag() {
        let s = install("lib-apply-start");
        create(&s);
        assert!(req(&s, RequestAction::ExportStart, |_| {}).unwrap_err().msg().contains("nothing on"));
        add(&s, testkit::clip_id(WARM, 0)).unwrap();
        add(&s, testkit::clip_id(WARM, 1)).unwrap();
        let (msg, _) = req(&s, RequestAction::ExportStart, |_| {}).unwrap();
        assert!(msg.ends_with("2 warm clip(s) (the media copy comes later)"), "no cold mag, no pull: {msg}");
        assert!(store::pulls_of(&s.db, X).unwrap().is_empty());
        assert_eq!(card(&s).started, "2026-12-08T20:00:00Z");
        add(&s, testkit::clip_id(COLD, 0)).unwrap();
        assert_eq!(card(&s).started, "2026-12-08T20:00:00Z", "an add keeps the start");
        let (msg, _) = req(&s, RequestAction::ExportStart, |_| {}).unwrap();
        assert!(msg.contains("cold mag(s): 1 pull request(s)"), "{msg}");
        let pulls = store::pulls_of(&s.db, X).unwrap();
        assert_eq!((pulls.len(), pulls[0].mag_id.as_str(), pulls[0].status), (1, COLD, PullStatus::Pending));
        let (msg, _) = req(&s, RequestAction::ExportStart, |_| {}).unwrap();
        assert!(msg.contains("0 pull request(s) for the Zmag manager, 1 asked before"), "{msg}");
        assert_eq!(store::pulls_of(&s.db, X).unwrap().len(), 1, "once per mag and export");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
