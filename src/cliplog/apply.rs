//! serve's side of the Logging module: the Logging requests applied in serve's transaction
//! (PLAN.md "Logging module", "Logging on the mag card"). The database is the authority; the
//! mag card is rewritten from it, keeping the previous card as the single backup, and revert
//! reads that backup back.

use super::{ClipLog, MagLogging};
use crate::catalog;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::mag::store;
use crate::magcard::MagCard;
use crate::projects::{Applied, ApplyCtx};
use crate::projects::{Request, RequestAction};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Apply a Logging request: (serve's answer, the project it concerns).
///
/// # Errors
/// What makes serve refuse it: no such clip or mag, a card that cannot be written, no
/// backup to revert to; or a database error.
pub fn apply_tx(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    apply(cx.cfg, cx.db, r, cx.by, cx.now).map(|(message, project)| Applied::about(message, project))
}

fn apply(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    let b = r.logging()?;
    match r.action {
        RequestAction::LogClip => clip(db, r, by, now),
        RequestAction::LogCard => {
            let m = mag(db, &b.mag)?;
            write_card(cfg, db, &m)?;
            Ok((format!("the logging of {} is on its mag card", m.folder), m.project_id))
        }
        RequestAction::LogComplete | RequestAction::LogReopen => {
            let m = mag(db, &b.mag)?;
            let (state, word) = if r.action == RequestAction::LogComplete {
                (MagLogging::Complete, "complete")
            } else {
                (MagLogging::Open, "open again")
            };
            store::mark_logging(db, &m.id, state, now)?;
            if state == MagLogging::Complete {
                // For outside scripts, committed with the sign-off (PLAN.md D29).
                let f = [
                    ("mag", m.folder.clone()),
                    ("mag_id", m.id.clone()),
                    ("mag_path", cfg.paths.mags.join(&m.folder).display().to_string()),
                    ("by", by.to_string()),
                ];
                crate::events::record(db, crate::events::Event::MagLogged, &f)?;
            }
            Ok((format!("logging of {} marked {word}", m.folder), m.project_id))
        }
        RequestAction::LogRevert => revert(cfg, db, &b.mag, by, now),
        other => crate::bail!("{other} is not a Logging request"),
    }
}

/// The file work of a Logging request, run by serve once its transaction has committed: a
/// revert's card, written from the reverted database (so the card reverted from becomes
/// the backup). A failed COMMIT never leaves the card changed.
/// `log-card` writes the card and nothing else, so it stays in the request itself.
///
/// # Errors
/// The card cannot be written: serve logs it and says so; `magvault reconcile` repairs it.
pub fn after(cx: &ApplyCtx, r: &Request) -> Result<()> {
    if r.action != RequestAction::LogRevert {
        return Ok(());
    }
    write_card(cx.cfg, cx.db, &mag(cx.db, &r.logging()?.mag)?)
}

fn mag(db: &Db, id: &str) -> Result<store::Mag> {
    store::get(db, id)?.ok_or_else(|| Error::new(format!("no mag {id}")))
}

/// Store a clip's whole logging (its autosave).
fn clip(db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
    let b = r.logging()?;
    let place = store::clip_place(db, &b.clip)?.ok_or_else(|| Error::new(format!("no clip {}", b.clip)))?;
    let m = mag(db, &place.mag)?;
    let changed = store::save_clip_log(db, &b.clip, &b.log, by, now)?;
    let what = if changed.is_empty() { "no change".to_string() } else { format!("saved {}", changed.join(", ")) };
    Ok((format!("{} in {}: {what}", place.rel, m.folder), m.project_id))
}

/// Rewrite the mag's card from the database; the card it replaces becomes the backup.
fn write_card(cfg: &Config, db: &Db, m: &store::Mag) -> Result<()> {
    let rec = catalog::load_record(db, &m.id)?.ok_or_else(|| Error::new(format!("no mag {}", m.id)))?;
    crate::reconcile::rewrite_from_db(cfg, &cfg.paths.mags.join(&m.folder), &rec)
        .map_err(|e| Error::with(e.kind(), format!("the mag card of {} cannot be written: {}", m.folder, e.msg())))
}

/// The newest card backup in a mag folder (`.magvault/magcard.<stamp>.backup`).
pub fn card_backup(dir: &Path) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir.join(crate::reconcile::BACKUP_DIR)).ok()?;
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            n.starts_with("magcard.") && n.ends_with(".backup")
        })
        .max()
}

/// Revert (PLAN.md "Undo / revert"): every clip of the mag gets the logging its card backup
/// has (none for a clip the backup does not list), then the card is written from the
/// database, so the card reverted from becomes the backup and a second revert undoes it.
fn revert(cfg: &Config, db: &Db, mag_id: &str, by: &str, now: &str) -> Result<(String, String)> {
    let m = mag(db, mag_id)?;
    let Some(backup) = card_backup(&cfg.paths.mags.join(&m.folder)) else {
        crate::bail!("{} has no mag card backup to revert to", m.folder);
    };
    let text = std::fs::read_to_string(&backup).map_err(|e| {
        crate::error::Error::with(crate::error::ErrorKind::Io, format!("cannot read {}: {e}", backup.display()))
    })?;
    let card = MagCard::parse(&text).map_err(|e| Error::new(format!("{}: {e}", backup.display())))?;
    let mut from_card: BTreeMap<String, ClipLog> = BTreeMap::new();
    for row in &card.logging {
        from_card.insert(row.rel.clone(), ClipLog::from_row(row).map_err(Error::new)?);
    }
    let mut changed = 0;
    for (c, _) in store::mag_logs(db, &m.id)? {
        let target = from_card.get(&c.relative_path).cloned().unwrap_or_default();
        if !store::save_clip_log(db, &c.id, &target, by, now)?.is_empty() {
            changed += 1;
        }
    }
    // The card is written from the reverted database once it has committed ([`after`]).
    let stamp = backup
        .file_name()
        .map(|n| n.to_string_lossy().trim_start_matches("magcard.").trim_end_matches(".backup").to_string())
        .unwrap_or_default();
    Ok((
        format!("logging of {} reverted to its mag card of {stamp}: {changed} clip(s) changed", m.folder),
        m.project_id,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::ShotType;
    use crate::projects::Kind;
    use crate::testkit::{self, Server};

    /// As serve applies it: the transaction, then [`after`].
    fn run(cfg: &Config, db: &Db, r: &Request, by: &str, now: &str) -> Result<(String, String)> {
        let out = db.transaction(|db| apply(cfg, db, r, by, now))?;
        let log = crate::log::Log::new(&cfg.paths.logs);
        after(&ApplyCtx { cfg, db, log: &log, by, now }, r)?;
        Ok(out)
    }

    const P: &str = "cce28b9f-0000-4000-8000-0000000000d1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000d2";

    /// A mag on disk with two clips: (install, mag folder, clip ids by path).
    fn install(name: &str) -> (Server, PathBuf, Vec<String>) {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C1.XML", b"<x/>")]);
        let clips = store::clips_of(&s.db, M).unwrap().into_iter().map(|c| c.id).collect();
        (s, dir, clips)
    }

    fn req(action: RequestAction) -> Request {
        let mut r = Request::new(action).unwrap();
        r.logging_mut().mag = M.into();
        r
    }

    fn log_clip(s: &Server, clip: &str, log: ClipLog) -> Result<(String, String)> {
        let mut r = req(RequestAction::LogClip);
        (r.logging_mut().clip, r.logging_mut().log) = (clip.into(), log);
        run(&s.cfg, &s.db, &r, "op", "2026-12-08T10:00:00Z")
    }

    fn card(dir: &Path) -> MagCard {
        MagCard::parse(&std::fs::read_to_string(dir.join(crate::magcard::FILE_NAME)).unwrap()).unwrap()
    }

    fn stars(n: u8) -> ClipLog {
        ClipLog { rating: Some(n), tags: vec!["night".into()], ..Default::default() }
    }

    #[test]
    fn a_clips_autosave_stores_its_fields_and_says_what_changed() {
        let (s, _, clips) = install("log-apply-clip");
        let l = ClipLog { description: "Stage".into(), shot_type: Some(ShotType::Wide), ..stars(4) };
        let (msg, project) = log_clip(&s, &clips[0], l.clone()).unwrap();
        assert_eq!(project, P);
        assert!(
            msg.starts_with("A/C1.MP4 in ") && msg.ends_with("saved description, rating, shot_type, tags"),
            "{msg}"
        );
        assert!(log_clip(&s, &clips[0], l.clone()).unwrap().0.ends_with("no change"));
        assert_eq!(store::clip_log(&s.db, &clips[0]).unwrap(), Some(l));
        let gone = "cce28b9f-0000-4000-8000-0000000000ff";
        assert!(log_clip(&s, gone, stars(1)).unwrap_err().msg().contains("no clip"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_card_gets_the_logging_and_keeps_one_backup() {
        let (s, dir, clips) = install("log-apply-card");
        log_clip(&s, &clips[1], stars(3)).unwrap();
        run(&s.cfg, &s.db, &req(RequestAction::LogCard), "op", "t").unwrap();
        assert_eq!(card(&dir).logging, vec![stars(3).to_row("A/C2.MP4")]);
        assert!(card_backup(&dir).is_some(), "the card before it is the backup");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn revert_brings_back_the_card_backup_and_a_second_revert_undoes_it() {
        let (s, dir, clips) = install("log-apply-revert");
        let none = run(&s.cfg, &s.db, &req(RequestAction::LogRevert), "op", "t").unwrap_err();
        assert!(none.msg().contains("no mag card backup"), "{}", none.msg());
        let card_now = |s: &Server| run(&s.cfg, &s.db, &req(RequestAction::LogCard), "op", "t").unwrap();
        // First state on the card; then a second one on top (the first becomes the backup).
        log_clip(&s, &clips[0], stars(2)).unwrap();
        card_now(&s);
        log_clip(&s, &clips[0], stars(5)).unwrap();
        log_clip(&s, &clips[1], stars(1)).unwrap();
        card_now(&s);
        let (msg, _) = run(&s.cfg, &s.db, &req(RequestAction::LogRevert), "op", "t").unwrap();
        assert!(msg.contains("2 clip(s) changed"), "{msg}");
        assert_eq!(store::clip_log(&s.db, &clips[0]).unwrap(), Some(stars(2)));
        assert_eq!(store::clip_log(&s.db, &clips[1]).unwrap(), Some(ClipLog::default()), "not on the backup");
        assert_eq!(card(&dir).logging, vec![stars(2).to_row("A/C1.MP4")]);
        run(&s.cfg, &s.db, &req(RequestAction::LogRevert), "op", "t").unwrap();
        assert_eq!(store::clip_log(&s.db, &clips[0]).unwrap(), Some(stars(5)));
        assert_eq!(store::clip_log(&s.db, &clips[1]).unwrap(), Some(stars(1)));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_complete_sign_off_is_an_event_file_for_outside_scripts() {
        let (s, dir, _) = install("log-apply-event");
        run(&s.cfg, &s.db, &req(RequestAction::LogComplete), "op", "t").unwrap();
        run(&s.cfg, &s.db, &req(RequestAction::LogReopen), "op", "t").unwrap();
        let mut cfg = s.cfg.clone();
        let log = crate::log::Log::new(&cfg.paths.logs);
        let mut publisher = crate::events::Publisher::default();
        // No events folder: the recorded event is dropped, nothing is written.
        cfg.paths.events = None;
        assert_eq!(publisher.publish(&cfg, &s.db, &log), 0);
        assert!(s.db.query("SELECT seq FROM event_outbox", &[]).unwrap().is_empty());
        run(&s.cfg, &s.db, &req(RequestAction::LogComplete), "op", "t").unwrap();
        let events = s.root.join("events");
        std::fs::create_dir_all(&events).unwrap();
        cfg.paths.events = Some(events.clone());
        assert_eq!(publisher.publish(&cfg, &s.db, &log), 1, "reopening is no event");
        assert!(s.db.query("SELECT seq FROM event_outbox", &[]).unwrap().is_empty());
        let file = std::fs::read_dir(&events).unwrap().flatten().next().unwrap().path();
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with("-mag-logged.txt"), "{name}");
        let f: std::collections::BTreeMap<String, String> =
            crate::events::parse(&std::fs::read_to_string(&file).unwrap()).unwrap().into_iter().collect();
        assert_eq!(f["event"], "mag-logged");
        assert_eq!(f["mag_path"], dir.display().to_string());
        assert_eq!(f["by"], "op");
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o640);
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_mag_is_marked_complete_and_opened_again() {
        let (s, _, _) = install("log-apply-complete");
        let (msg, _) = run(&s.cfg, &s.db, &req(RequestAction::LogComplete), "op", "t").unwrap();
        assert!(msg.ends_with("marked complete"), "{msg}");
        assert!(store::log_mags(&s.db).unwrap()[0].complete);
        run(&s.cfg, &s.db, &req(RequestAction::LogReopen), "op", "t").unwrap();
        assert!(!store::log_mags(&s.db).unwrap()[0].complete);
        let mut other = req(RequestAction::LogComplete);
        other.logging_mut().mag = "cce28b9f-0000-4000-8000-0000000000ee".into();
        assert!(run(&s.cfg, &s.db, &other, "op", "t").unwrap_err().msg().contains("no mag"));
        let close = Request::on_project(RequestAction::Close, P).unwrap();
        let e = run(&s.cfg, &s.db, &close, "op", "t").unwrap_err();
        assert_eq!(e.msg(), "close is not a Logging request");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
