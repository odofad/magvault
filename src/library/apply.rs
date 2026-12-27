//! serve's side of the Library (PLAN.md "Library module", "Export bins", D35): the export
//! requests, applied in serve's transaction. An export is a folder in the bins of whole mags,
//! as ingested; `export-add` puts a mag on it and queues its copy (a cold mag is pulled back
//! first). The card in `bins/<name>/` is rewritten from the database at every change, the
//! card before kept as its backup. Exports are the admin's.

use super::card::{CardMag, ExportCard};
use super::export;
use super::store::{self, Export, ExportState};
use super::watch;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mag::store::{self as mags, MagStatus};
use crate::projects::{Applied, ApplyCtx, Request, RequestAction};

/// Why another account may not ask for an export (D35).
pub const NOT_ADMIN: &str =
    "exports are the admin's (the account serve runs as); this account cannot make or change them";

/// Apply a Library request: (serve's answer, the project it concerns).
///
/// # Errors
/// What makes serve refuse it (a name taken, a mag not in the export's project or already on
/// it), or a file or database error.
pub fn apply_tx(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    match r.action {
        RequestAction::MagMove | RequestAction::MagCopy | RequestAction::MagRemove => super::sort::apply_tx(cx, r),
        _ => apply(cx.cfg, cx.db, r, cx.by, cx.now).map(|(message, project)| Applied::about(message, project)),
    }
}

fn apply(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    match r.action {
        RequestAction::ExportCreate => create(cfg, db, r, by, now),
        RequestAction::ExportAdd => add(cfg, db, r, by, now),
        RequestAction::ExportCheck => check(cfg, db, r),
        other => crate::bail!("{other} is not a Library request"),
    }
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
    if let Some(e) = store::by_name(db, &b.name)? {
        // One whose folder people deleted is brought back, empty (D38).
        if e.project_id == p.id && watch::bring_back(cfg, db, &e, now)? {
            return Ok((
                format!("export {} brought back for {}: it was removed from the bins", e.name, p.label()),
                p.id,
            ));
        }
        crate::bail!("an export is already named {}", b.name);
    }
    let e = Export {
        id: b.export.clone(),
        name: b.name.clone(),
        project_id: p.id.clone(),
        created_by: by.to_string(),
        created_at: now.to_string(),
        updated_at: now.to_string(),
        removed_at: String::new(),
    };
    for dir in [export::shown(cfg, &e.name), export::hidden(cfg, &e.name)] {
        if dir.exists() {
            crate::bail!("{} already exists in the bins", dir.display());
        }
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
    files(cfg, db, r)?;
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
    match r.action {
        RequestAction::ExportCreate | RequestAction::ExportAdd => files(cx.cfg, cx.db, r),
        // A mag's card is rewritten by `projects::apply` (`Applied::cards`).
        _ => Ok(()),
    }
}

fn files(cfg: &Config, db: &Db, r: &Request) -> Result<()> {
    let b = r.library()?;
    let e = match r.action {
        // By its name: one brought back keeps its id.
        RequestAction::ExportCreate => {
            store::by_name(db, &b.name)?.ok_or_else(|| Error::new(format!("no export {}", b.name)))?
        }
        _ => export(db, &b.export)?,
    };
    // New, or brought back: hidden until every mag on it is copied and checked (D35, D38).
    if !export::home(cfg, &e.name).is_dir() {
        export::make_dir(&export::hidden(cfg, &e.name))?;
    }
    write_card(cfg, db, &e)
}

/// `export-check`: read every file's hash of the export's copied mags (serve's export worker
/// does it when it has nothing to copy).
fn check(cfg: &Config, db: &Db, r: &Request) -> Result<(String, String)> {
    let e = export(db, &r.library()?.export)?;
    if !export::shown(cfg, &e.name).is_dir() {
        crate::bail!("{} is not in the bins: nothing to check", e.name);
    }
    let n = store::ask_check(db, &e.id)?;
    if n == 0 {
        crate::bail!("no mag is copied into {} yet: nothing to check", e.name);
    }
    Ok((
        format!(
            "full check of {} queued: {mags}, every file's hash; Export bins says how it went",
            e.name,
            mags = crate::util::count(n, "mag")
        ),
        e.project_id,
    ))
}

/// Whole mags onto the export, in one transaction: all of them, or none. So the worker
/// never finds the export complete with only the first of them on it.
fn add(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    let b = r.library()?;
    let e = export(db, &b.export)?;
    // Deleted from the bins: it comes back with the mags exported now (D38).
    watch::bring_back(cfg, db, &e, now)?;
    let mut said = Vec::new();
    for mag in b.mags() {
        said.push(add_one(cfg, db, &e, mag, by, now).map_err(|err| match b.also.len() {
            0 => err,
            n => Error::with(err.kind(), format!("{}; none of the {} mags was added", err.msg(), n + 1)),
        })?);
    }
    let on = store::mags(db, &e.id)?.len();
    let msg = match said.as_slice() {
        [one] => format!(
            "{} {} {} ({mags}); {}",
            one.folder,
            one.done,
            e.name,
            one.how,
            mags = crate::util::count(on, "mag")
        ),
        // Counted, not named: a whole project may be hundreds of mags.
        all => {
            let mut kinds: Vec<(String, usize)> = Vec::new();
            for a in all {
                let kind = format!("{} {}; {}", a.done, e.name, a.how);
                match kinds.iter_mut().find(|(k, _)| *k == kind) {
                    Some((_, n)) => *n += 1,
                    None => kinds.push((kind, 1)),
                }
            }
            let line = |(k, n): &(String, usize)| match k.rsplit_once("; its copy is ") {
                Some((done, state)) if *n > 1 => format!("{n} {done}; their copies are {state}"),
                _ => format!("{n} {k}"),
            };
            let kinds: Vec<String> = kinds.iter().map(line).collect();
            format!("{} mags, {on} on the export now: {}", all.len(), kinds.join(" · "))
        }
    };
    Ok((msg, e.project_id))
}

/// What an `export-add` did with one mag, in the words of the answer.
struct Added {
    folder: String,
    /// `added to`, `added again to`, `is already on`.
    done: &'static str,
    /// What comes next: its copy, or a cold pull first.
    how: String,
}

/// A whole mag onto the export: one of the export's project, once; added again, its copy
/// is queued again. Its copy is queued; a cold mag gets a cold-pull request for the Zmag
/// manager first (once per mag and export).
fn add_one(cfg: &Config, db: &Db, e: &Export, mag: &str, by: &str, now: &str) -> Result<Added> {
    let m = mags::get(db, mag)?.ok_or_else(|| Error::new(format!("no mag {mag}")))?;
    if !mags::projects_of(db, &m.id)?.iter().any(|p| p.project_id == e.project_id) {
        crate::bail!("{} is not in the project of {}", m.folder, e.name);
    }
    // A mag whose copy failed is added again: its copy is queued once more.
    // A mag on the export already: done or failed, it is queued again (checked, and copied
    // again if it must be: people may delete from the drop folder, D38); waiting or being
    // copied, nothing changes.
    let again = match store::mags(db, &e.id)?.into_iter().find(|x| x.mag_id == m.id) {
        Some(x) if matches!(x.state, ExportState::Done | ExportState::Failed) => true,
        Some(x) => {
            let how = format!("its copy is {}", x.state.as_str());
            return Ok(Added { folder: m.folder, done: "is already on", how });
        }
        None => false,
    };
    let cold = m.status == MagStatus::Cold;
    let open = store::pulls_of(db, &e.id)?.into_iter().any(|p| p.mag_id == m.id && p.status.open());
    if cold && !open {
        store::request_pull(db, &crate::util::uuid_v4()?, &m.id, &e.id, by, now)?;
    }
    let state = if cold { ExportState::Pulling } else { ExportState::Queued };
    if again {
        store::set_state(db, &e.id, &m.id, state, None, now)?;
    } else {
        store::add_mag(db, &e.id, &m.id, state, now)?;
    }
    // For outside scripts, committed with the first add (PLAN.md D29). Added again, the mag
    // is only checked unless something is missing: the worker says so if it copies.
    let f = [
        ("export", e.name.clone()),
        ("export_id", e.id.clone()),
        ("export_path", export::shown(cfg, &e.name).display().to_string()),
        ("mag", m.folder.clone()),
        ("clips", mags::clips_of(db, &m.id)?.len().to_string()),
        ("cold_pulls", u8::from(cold).to_string()),
        ("by", by.to_string()),
    ];
    if !again {
        crate::events::record(db, crate::events::Event::ExportStarted, &f)?;
    }
    let how = if cold { "cold: a pull request for the Zmag manager first" } else { "its copy is queued" };
    let done = if again { "added again to" } else { "added to" };
    Ok(Added { folder: m.folder, done, how: how.to_string() })
}

/// Rewrite the export's card from the database, in the export's folder as it is now (hidden
/// or shown).
///
/// # Errors
/// The old card is there but cannot be read: refused, never rewritten without its `notes`
/// line.
pub(super) fn write_card(cfg: &Config, db: &Db, e: &Export) -> Result<()> {
    let _held = export::held(cfg);
    let dir = export::home(cfg, &e.name);
    let old = ExportCard::load(&dir)
        .map_err(|err| {
            crate::error::Error::with(
                crate::error::ErrorKind::Io,
                format!("cannot read the export card of {}: {err}", e.name),
            )
        })?
        .unwrap_or_default();
    card_of(db, e, old.notes)?.write(&dir)?;
    // Read only for the bins group by its own entry, as the mags' files (D38).
    let files = [super::card::FILE_NAME, super::card::BACKUP_NAME].map(|n| dir.join(n));
    let there: Vec<_> = files.into_iter().filter(|f| f.is_file()).collect();
    super::grant::read_only(&dir, &there)
}

/// The export's card as the database has it now.
///
/// # Errors
/// A database error.
pub(super) fn card_of(db: &Db, e: &Export, notes: String) -> Result<ExportCard> {
    let p = crate::projects::store::by_id(db, &e.project_id)?;
    let mags = store::mags(db, &e.id)?
        .into_iter()
        .map(|m| CardMag { folder: m.folder, state: m.state.as_str().to_string() })
        .collect();
    Ok(ExportCard {
        name: e.name.clone(),
        project_uuid: e.project_id.clone(),
        project_name: p.map(|p| p.name).unwrap_or_default(),
        created: e.created_at.clone(),
        created_by: e.created_by.clone(),
        updated: store::get(db, &e.id)?.map(|x| x.updated_at).unwrap_or_default(),
        notes,
        mags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::store::PullStatus;
    use crate::projects::Kind;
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
        files(&s.cfg, &s.db, &r)?;
        Ok(out)
    }

    fn create(s: &Server) {
        req(s, RequestAction::ExportCreate, |r| {
            (r.library_mut().name, r.library_mut().project) = ("Bamba-Cutaways".into(), P.into())
        })
        .unwrap();
    }

    fn add(s: &Server, mag: &str) -> Result<(String, String)> {
        req(s, RequestAction::ExportAdd, |r| r.library_mut().mag = mag.into())
    }

    fn card(s: &Server) -> ExportCard {
        ExportCard::read(&export::home(&s.cfg, "Bamba-Cutaways")).unwrap()
    }

    #[test]
    fn an_export_is_a_bins_folder_of_whole_mags_whose_card_follows_every_add() {
        let s = install("lib-apply-add");
        create(&s);
        let c = card(&s);
        assert_eq!(
            (c.name.as_str(), c.project_name.as_str(), c.created_by.as_str()),
            ("Bamba-Cutaways", "Bamba", "odofad")
        );
        assert!(c.mags.is_empty());
        let (msg, project) = add(&s, WARM).unwrap();
        let warm = testkit::folder(WARM);
        assert_eq!(msg, format!("{warm} added to Bamba-Cutaways (1 mag); its copy is queued"));
        assert_eq!(project, P);
        assert!(store::pulls_of(&s.db, X).unwrap().is_empty(), "a warm mag needs no pull");
        let (msg, _) = add(&s, COLD).unwrap();
        assert!(msg.ends_with("(2 mags); cold: a pull request for the Zmag manager first"), "{msg}");
        let pulls = store::pulls_of(&s.db, X).unwrap();
        assert_eq!((pulls.len(), pulls[0].mag_id.as_str(), pulls[0].status), (1, COLD, PullStatus::Pending));
        let c = card(&s);
        let got: Vec<(&str, &str)> = c.mags.iter().map(|m| (m.folder.as_str(), m.state.as_str())).collect();
        let cold = testkit::folder(COLD);
        let mut want = vec![(warm.as_str(), "queued"), (cold.as_str(), "pulling")];
        want.sort();
        assert_eq!(got, want);
        let backup =
            std::fs::read_to_string(export::hidden(&s.cfg, "Bamba-Cutaways").join(super::super::card::BACKUP_NAME));
        assert_eq!(ExportCard::parse(&backup.unwrap()).unwrap().mags.len(), 1, "the card before");
        let started = s.db.query("SELECT seq FROM event_outbox WHERE event = 'export-started'", &[]).unwrap();
        assert_eq!(started.len(), 2, "one per mag added");
        // Twice: nothing changes while it waits; once copied, it is checked again.
        let (msg, _) = add(&s, WARM).unwrap();
        assert!(msg.ends_with("is already on Bamba-Cutaways (2 mags); its copy is queued"), "{msg}");
        store::set_state(&s.db, X, WARM, ExportState::Done, None, "t").unwrap();
        let (msg, _) = add(&s, WARM).unwrap();
        assert!(msg.contains("added again to Bamba-Cutaways"), "{msg}");
        assert_eq!(
            store::mags(&s.db, X).unwrap().iter().find(|m| m.mag_id == WARM).unwrap().state,
            ExportState::Queued
        );
        // Refused: another project's mag, a taken name.
        assert!(add(&s, OTHER).unwrap_err().msg().contains("is not in the project of Bamba-Cutaways"));
        let again = req(&s, RequestAction::ExportCreate, |r| {
            (r.library_mut().export, r.library_mut().name, r.library_mut().project) =
                ("cce28b9f-0000-4000-8000-0000000000c2".into(), "Bamba-Cutaways".into(), P.into())
        });
        assert!(again.unwrap_err().msg().contains("already named"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn several_mags_are_added_in_one_request_all_or_none() {
        let s = install("lib-apply-several");
        create(&s);
        let several = |also: &[&str]| {
            let also: Vec<String> = also.iter().map(|m| m.to_string()).collect();
            let r = Request::export_add(X, WARM).unwrap().with_mags(&also);
            apply_for_test(&s.cfg, &s.db, &r, "odofad", "t").map(|(msg, _)| msg).map_err(|e| e.into_msg())
        };
        let e = several(&[COLD, OTHER]).unwrap_err();
        assert!(e.ends_with("is not in the project of Bamba-Cutaways; none of the 3 mags was added"), "{e}");
        assert!(store::mags(&s.db, X).unwrap().is_empty() && card(&s).mags.is_empty(), "the first two neither");
        let msg = several(&[COLD]).unwrap();
        assert_eq!(
            msg,
            "2 mags, 2 on the export now: 1 added to Bamba-Cutaways; its copy is queued · \
             1 added to Bamba-Cutaways; cold: a pull request for the Zmag manager first"
        );
        assert_eq!(card(&s).mags.len(), 2);
        let started = s.db.query("SELECT seq FROM event_outbox WHERE event = 'export-started'", &[]).unwrap();
        assert_eq!(started.len(), 2, "one per mag, none of the refused request");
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
        assert!(!export::hidden(&s.cfg, "Bamba-Cutaways").exists(), "no folder without the row");
        apply_for_test(&s.cfg, &s.db, &r, "odofad", "t").unwrap();
        assert!(card(&s).mags.is_empty(), "sent again: created, with its card");
        // When the files cannot be written after the commit, serve says so in its answer.
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        let add = Request::export_add(X, WARM).unwrap();
        let card_file = export::hidden(&s.cfg, "Bamba-Cutaways").join(super::super::card::FILE_NAME);
        std::fs::remove_file(&card_file).unwrap();
        std::fs::create_dir(&card_file).unwrap();
        let (msg, _) = crate::projects::apply(&s.cfg, &s.db, &log, &add, "odofad").unwrap();
        assert!(
            msg.contains("added to Bamba-Cutaways (1 mag); its copy is queued; but its files were not written: "),
            "{msg}"
        );
        assert!(testkit::log_text(&s.cfg.paths.logs).contains("ERROR  library   export-add: done, but its files"));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
