//! Conflict handling (PLAN.md "Conflict handling", tech spec §9.3):
//!
//! - Database is authoritative for metadata. If `magcard.txt` differs from the database
//!   (header fields, `# projects` or `# logging` section), the old card is copied to
//!   `.magvault/magcard.YYYYMMDD-HHMMSS.backup` (UTC) and a fresh card is written from
//!   the database. Only the newest backup is kept ("single .magvault/magcard.*.backup",
//!   PLAN.md "Logging on the mag card").
//! - The manifest is fixed at ingest. A manifest difference (card vs database vs files on
//!   disk) is an integrity error: it is reported and nothing is rewritten.

use crate::catalog::{self, card_from_record, MagRecord, COMPARED_KEYS};
use crate::config::Config;
use crate::db::{self, Db};
use crate::error::{Context, Result};
use crate::hash;
use crate::log::Log;
use crate::magcard::{self, MagCard, HEADER_KEYS};
use crate::mhl;
use crate::probe;
use crate::profiles::{self, CameraProfile};
use crate::textfile::atomic_write;
use crate::time;
use std::collections::BTreeMap;
use std::path::Path;

pub const BACKUP_DIR: &str = ".magvault";

#[derive(Debug, Default)]
pub struct Report {
    pub folder: String,
    pub rewritten: Vec<String>,
    pub integrity: Vec<String>,
    pub notes: Vec<String>,
}

pub fn run(cfg: &Config, targets: &[String], all: bool, verify_hashes: bool) -> Result<Vec<Report>> {
    let db = Db::open_existing(&cfg.paths.db_file())?;
    let log = Log::new(&cfg.paths.logs);
    db::ensure_schema_logged(&db, &log)?;
    let cams = profiles::load_cameras(&cfg.paths.cameras).profiles;

    let mut ids = Vec::new();
    if all {
        for m in crate::mag::store::with_status(&db, crate::mag::store::MagStatus::Online)? {
            ids.push(m.id);
        }
    }
    for t in targets {
        match catalog::find_mag(&db, &cams, t)? {
            Some(id) => ids.push(id),
            None => crate::bail!("no mag with UUID, folder or name {t:?} in the database"),
        }
    }
    let lists = crate::cliplog::Lists::load(cfg)?;
    let mut reports = Vec::new();
    for id in ids {
        let rec = catalog::load_record(&db, &lists, &id)?.expect("id came from the database");
        // One mag that cannot be checked does not keep the others from it.
        let mut rep = check_one(cfg, &rec, camera_of(&rec, &cams), verify_hashes).unwrap_or_else(|e| Report {
            folder: rec.folder.clone(),
            integrity: vec![format!("could not be checked: {}", e.msg())],
            ..Default::default()
        });
        let whole = rep.integrity.is_empty() && cfg.paths.mags.join(&rep.folder).is_dir();
        if whole {
            rep.notes.extend(missing_proxies(cfg, &db, &id, &rep.folder)?);
        }
        if whole && verify_hashes {
            db.record_verified(&rep.folder, &time::iso_utc(time::now_secs()))?;
        }
        if !rep.integrity.is_empty() {
            log.error("system", &format!("Integrity problem in mag {}", rep.folder), &rep.integrity);
            integrity_event(&db, &log, cfg, &rep, &format!("integrity problem in mag {}", rep.folder));
        }
        if !rep.rewritten.is_empty() {
            log.info(
                "system",
                &format!("magcard.txt of {} rewritten from database ({})", rep.folder, rep.rewritten.join(", ")),
            );
        }
        for n in &rep.notes {
            log.warn("system", &format!("{}: {n}", rep.folder));
        }
        reports.push(rep);
    }
    if all {
        for rep in orphan_folders(cfg, &db)? {
            log.error("system", &format!("Folder in mags/ with no database record: {}", rep.folder), &rep.integrity);
            integrity_event(&db, &log, cfg, &rep, &format!("folder in mags/ with no database record: {}", rep.folder));
            reports.push(rep);
        }
    }
    Ok(reports)
}

/// Clips whose proxy is done and whose file is gone: said, and made again. A proxies folder
/// that is not there at all is another matter (an unmounted dataset): nothing is queued.
fn missing_proxies(cfg: &Config, db: &Db, mag: &str, folder: &str) -> Result<Option<String>> {
    use crate::mag::store::ProxyStatus;
    let root = cfg.paths.proxies.join("db");
    if !root.is_dir() {
        return Ok(Some(format!("{} is missing: its proxies were not looked at", root.display())));
    }
    let mut gone = Vec::new();
    for c in crate::mag::store::clips_of(db, mag)?.into_iter().filter(|c| c.proxy_status == ProxyStatus::Ready) {
        let there = crate::library::gate::proxy_ext(&root.join(folder), &c.relative_path);
        if there.ctx(format!("cannot read the proxies of {folder}"))?.is_none() {
            gone.push(c);
        }
    }
    let Some(first) = gone.first().map(|c| c.relative_path.clone()) else { return Ok(None) };
    let ids: Vec<String> = gone.into_iter().map(|c| c.id).collect();
    let queued = crate::encoder::queue::proxies_again(db, mag, &ids, &time::iso_utc(time::now_secs()))?;
    let then =
        if queued { "the encoder makes them again" } else { "no finished encoder job is there to make them again" };
    Ok(Some(format!("{files} missing ({first}): {then}", files = crate::util::count(ids.len(), "proxy file"))))
}

/// A `problem` event for outside scripts (PLAN.md D29): what, and the first finding.
fn integrity_event(db: &Db, log: &Log, cfg: &Config, rep: &Report, what: &str) {
    let first = rep.integrity.first().map(String::as_str).unwrap_or("");
    let place = [("mag", rep.folder.clone()), ("mag_path", cfg.paths.mags.join(&rep.folder).display().to_string())];
    crate::events::problem(db, log, crate::events::Problem::Integrity, &format!("{what}: {first}"), &place);
}

/// Folders in `mags/` that the database does not know (for example after a crash between
/// the rename into `mags/` and the database commit). Hidden entries such as `.incoming` are
/// skipped. Reported as integrity problems; never adopted, moved or deleted (PLAN.md
/// Threat model: "Mismatches reported, never auto-resolved").
fn orphan_folders(cfg: &Config, db: &Db) -> Result<Vec<Report>> {
    let known: std::collections::BTreeSet<String> = crate::mag::store::all(db)?.into_iter().map(|m| m.folder).collect();
    let mut found = Vec::new();
    let rd = std::fs::read_dir(&cfg.paths.mags).ctx(format!("cannot list {}", cfg.paths.mags.display()))?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if !known.contains(&name) {
            found.push(Report {
                folder: name,
                integrity: vec!["folder in mags/ has no database record (left as is: not adopted, not deleted)".into()],
                ..Default::default()
            });
        }
    }
    found.sort_by(|a, b| a.folder.cmp(&b.folder));
    Ok(found)
}

/// Magvault's own files in a mag folder: they did not come from the card.
pub fn internal(rel: &str) -> bool {
    rel == magcard::FILE_NAME
        || rel == mhl::DIR
        || rel.starts_with(&format!("{}/", mhl::DIR))
        || rel.starts_with(&format!("{BACKUP_DIR}/"))
}

/// The mag's camera profile, when it is installed.
pub fn camera_of<'a>(rec: &MagRecord, cams: &'a [CameraProfile]) -> Option<&'a CameraProfile> {
    rec.camera_profile_id.as_ref().and_then(|p| cams.iter().find(|c| &c.id == p))
}

/// Check one mag against the database. `camera` is its installed camera profile; without
/// one the card's camera model and the camera in its names are not compared.
pub fn check_one(cfg: &Config, rec: &MagRecord, camera: Option<&CameraProfile>, verify_hashes: bool) -> Result<Report> {
    let mut rep = Report { folder: rec.folder.clone(), ..Default::default() };
    let dir = cfg.paths.mags.join(&rec.folder);
    if !dir.is_dir() {
        if rec.status == "online" {
            rep.integrity.push(format!("mag folder {} is missing but the database says online", dir.display()));
        } else {
            rep.notes.push(format!("status {} — not on the server, nothing to check", rec.status));
        }
        return Ok(rep);
    }

    // Files on disk vs database manifest.
    let db_files: BTreeMap<&str, &magcard::ManifestRow> = rec.manifest.iter().map(|m| (m.rel.as_str(), m)).collect();
    match probe::walk(&dir) {
        Err(e) => rep.integrity.push(format!("cannot list folder: {e}")),
        Ok(disk) => {
            let disk: Vec<_> = disk.into_iter().filter(|f| !internal(&f.rel)).collect();
            let on_disk: BTreeMap<&str, &probe::ProbedFile> = disk.iter().map(|f| (f.rel.as_str(), f)).collect();
            for rel in db_files.keys().filter(|r| !on_disk.contains_key(*r)) {
                rep.integrity.push(format!("file missing on disk: {rel}"));
            }
            for rel in on_disk.keys().filter(|r| !db_files.contains_key(*r)) {
                rep.integrity.push(format!("file on disk is not in the manifest: {rel}"));
            }
            for (rel, f) in &on_disk {
                let Some(m) = db_files.get(rel) else { continue };
                if f.size != m.size {
                    rep.integrity.push(format!("size differs from manifest: {rel} ({} vs {} bytes)", f.size, m.size));
                } else if verify_hashes {
                    match hash::hash_file(&f.abs, false, &mut |_| true) {
                        Ok(h) if h.sha256 == m.sha256 => {}
                        Ok(_) => rep.integrity.push(format!("SHA-256 differs from manifest: {rel}")),
                        Err(e) => rep.integrity.push(format!("cannot read {rel}: {e}")),
                    }
                }
            }
        }
    }

    // The list made in the first read of the card: without it a damaged file cannot be told
    // from a wrong record (PLAN.md D66).
    if let Err(e) = mhl::read(&dir) {
        rep.integrity.push(format!("the card's own list ({}/) is missing or damaged: {e}", mhl::DIR));
    }

    // Card vs database.
    let card_path = dir.join(magcard::FILE_NAME);
    let expected = card_from_record(rec, camera);
    let existing = match read_card(&card_path, &mut rep)? {
        Card::Read(c) => Some(c),
        Card::Missing => None,
        Card::Unreadable => {
            if rep.integrity.is_empty() {
                write_card(&dir, &card_path, rec, camera, None, true)?;
                rep.rewritten.push("unreadable card".into());
            }
            return Ok(rep);
        }
        Card::Newer => return Ok(rep),
    };
    let Some(card) = existing else {
        if rep.integrity.is_empty() {
            write_card(&dir, &card_path, rec, camera, None, false)?;
            rep.rewritten.push("card was missing".into());
        }
        return Ok(rep);
    };

    if card.manifest != rec.manifest {
        let n_card = card.manifest.len();
        let n_db = rec.manifest.len();
        rep.integrity.push(format!(
            "magcard manifest differs from the database manifest ({n_card} vs {n_db} entries); manifests are fixed at ingest and are not rewritten"
        ));
    }
    let differs = differences(&card, &expected, camera);
    if differs.is_empty() {
        return Ok(rep);
    }
    if !rep.integrity.is_empty() {
        rep.notes.push(format!(
            "metadata differs ({}) but the card is left as is until the integrity problem is resolved",
            differs.join(", ")
        ));
        return Ok(rep);
    }
    write_card(&dir, &card_path, rec, camera, Some(&card), true)?;
    rep.rewritten = differs;
    Ok(rep)
}

/// What the card says otherwise than the database, by name; the manifest is not looked at.
fn differences(card: &MagCard, expected: &MagCard, camera: Option<&CameraProfile>) -> Vec<String> {
    let mut differs: Vec<String> = COMPARED_KEYS
        .iter()
        .filter(|k| card.get(k).unwrap_or("") != expected.get(k).unwrap_or(""))
        .map(|k| k.to_string())
        .collect();
    if let Some(c) = camera {
        if card.get("camera_model").unwrap_or("") != c.name {
            differs.push("camera_model".into());
        }
    }
    if !same_projects(&card.projects, &expected.projects, camera) {
        differs.push("projects".into());
    }
    if card.logging != expected.logging {
        differs.push("logging".into());
    }
    if card.notes != expected.notes {
        differs.push("clip and mag notes".into());
    }
    differs
}

/// The card's projects are the database's: the same projects in the same order with the
/// same numbers, and the same names when the camera profile is installed (D2: a name is
/// never stale; without the profile the camera in a name is not known).
fn same_projects(card: &[magcard::CardProject], db: &[magcard::CardProject], camera: Option<&CameraProfile>) -> bool {
    let names = camera.is_some();
    card.len() == db.len()
        && card.iter().zip(db).all(|(c, d)| {
            (&c.uuid, &c.name, c.number) == (&d.uuid, &d.name, d.number) && (!names || c.display_name == d.display_name)
        })
}

/// What [`check_one`] found where the card should be.
enum Card {
    Read(MagCard),
    Missing,
    /// It does not parse: replaced from the database (said in the report's notes).
    Unreadable,
    /// A newer version: never replaced (said in the report as a problem).
    Newer,
}

/// The mag card at `card_path`, with what is to be said about it added to `rep`.
fn read_card(card_path: &Path, rep: &mut Report) -> Result<Card> {
    let text = match std::fs::read_to_string(card_path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Card::Missing),
        Err(e) => crate::bail!("cannot read {}: {e}", card_path.display()),
    };
    Ok(match MagCard::parse(&text) {
        Ok(c) => Card::Read(c),
        // The version guard (PLAN.md D3): never replaced, so nothing a newer build wrote is
        // lost; said, as a problem, until this machine runs that build.
        Err(e) if magcard::newer(&text).is_some() => {
            rep.integrity.push(e);
            Card::Newer
        }
        Err(e) => {
            rep.notes.push(format!("magcard.txt cannot be parsed ({e}); it is replaced from the database"));
            Card::Unreadable
        }
    })
}

/// After a Project manager change (merge, approve, rename): rewrite the mag's card from the
/// database (PLAN.md "Assignment pull-back": previous card backed up, folder unchanged).
/// Keys the database does not manage are kept, except the new-temp keys
/// (`project_requirements`, `project_notes`) once the project is real. The camera profiles
/// are read from `cfg` for the names on the card (D2). A card that says it all already stays
/// as it is: no new backup in place of the one before.
pub fn rewrite_from_db(cfg: &Config, dir: &Path, rec: &MagRecord) -> Result<()> {
    let card_path = dir.join(magcard::FILE_NAME);
    let text = match std::fs::read_to_string(&card_path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        // Damaged text is not a card: replaced below, and kept as the backup.
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => None,
        Err(e) => crate::bail!("cannot read {}, so it is not written again: {e}", card_path.display()),
    };
    if let Some(named) = text.as_deref().and_then(magcard::newer) {
        crate::bail!("{}", crate::textfile::newer_refusal(&card_path.display().to_string(), &named, magcard::FORMAT));
    }
    let mut old = text.as_deref().and_then(|t| MagCard::parse(t).ok());
    if crate::projects::Kind::parse(&rec.project_kind) == Some(crate::projects::Kind::Real) {
        if let Some(o) = old.as_mut() {
            o.header.retain(|(k, _)| k != "project_requirements" && k != "project_notes");
        }
    }
    let cams = profiles::load_cameras(&cfg.paths.cameras).profiles;
    let camera = camera_of(rec, &cams);
    let undated = |t: &str| t.lines().filter(|l| !l.starts_with("updated_at:")).map(String::from).collect::<Vec<_>>();
    if let Some(text) = &text {
        if undated(text) == undated(&fresh_card(rec, camera, old.as_ref(), time::now_secs())?) {
            return Ok(());
        }
    }
    write_card(dir, &card_path, rec, camera, old.as_ref(), true)
}

/// The card's text from the database, with what `old` has that the database does not manage.
fn fresh_card(rec: &MagRecord, camera: Option<&CameraProfile>, old: Option<&MagCard>, now: i64) -> Result<String> {
    let mut card = card_from_record(rec, camera);
    card.set("updated_at", time::iso_utc(now));
    if let Some(old) = old {
        if camera.is_none() {
            card.set("camera_model", old.get("camera_model").unwrap_or(""));
        }
        for (k, v) in &old.header {
            if !HEADER_KEYS.contains(&k.as_str()) {
                card.set(k, v.clone());
            }
        }
    }
    card.render()
}

/// Back up the current card (if any) and write a fresh one from the database.
fn write_card(
    dir: &Path,
    card_path: &Path,
    rec: &MagRecord,
    camera: Option<&CameraProfile>,
    old: Option<&MagCard>,
    backup: bool,
) -> Result<()> {
    let bdir = dir.join(BACKUP_DIR);
    // serve's own: no reading program sees the old cards (D36).
    crate::event_folder::mkdir_mode(&bdir, 0o700)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(bdir.join("magcard.lock"))
        .ctx("cannot open card lock")?;
    lock.lock().ctx("cannot lock magcard")?;

    let now = time::now_secs();
    let text = fresh_card(rec, camera, old, now)?;
    if backup && card_path.exists() {
        let name = format!("magcard.{}.backup", time::backup_stamp(now));
        let target = bdir.join(&name);
        let bytes = std::fs::read(card_path).ctx(format!("cannot read {}", card_path.display()))?;
        atomic_write(&target, &bytes)?;
        // Keep a single backup: remove older ones.
        if let Ok(rd) = std::fs::read_dir(&bdir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.starts_with("magcard.") && n.ends_with(".backup") && n != name {
                    // Pruning older card backups; one left behind is harmless.
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
    atomic_write(card_path, text.as_bytes())?;
    // Closing the file releases the lock anyway.
    let _ = lock.unlock();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::testkit::{self, Server};

    const P: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b2";

    /// An install with one real project and one mag on disk whose card matches the database.
    fn install(name: &str) -> (Server, std::path::PathBuf, MagRecord) {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        let dir = testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C1.XML", b"<x/>")]);
        let rec = catalog::load_record(&s.db, &crate::cliplog::Lists::load(&s.cfg).unwrap(), M).unwrap().unwrap();
        (s, dir, rec)
    }

    fn card_of(dir: &Path) -> MagCard {
        MagCard::parse(&std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap()).unwrap()
    }

    fn write_card_text(dir: &Path, card: &MagCard) {
        std::fs::write(dir.join(magcard::FILE_NAME), card.render().unwrap()).unwrap();
    }

    fn backups(dir: &Path) -> usize {
        std::fs::read_dir(dir.join(BACKUP_DIR))
            .map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".backup")).count())
            .unwrap_or(0)
    }

    #[test]
    fn a_mag_that_matches_its_record_reports_nothing_and_keeps_its_card() {
        let (s, dir, rec) = install("rec-ok");
        let before = std::fs::read(dir.join(magcard::FILE_NAME)).unwrap();
        let rep = check_one(&s.cfg, &rec, None, true).unwrap();
        assert!(rep.integrity.is_empty() && rep.rewritten.is_empty() && rep.notes.is_empty(), "{rep:?}");
        assert_eq!(std::fs::read(dir.join(magcard::FILE_NAME)).unwrap(), before);
        std::fs::remove_dir_all(dir.join(mhl::DIR)).unwrap();
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert!(rep.integrity.len() == 1 && rep.integrity[0].starts_with("the card's own list"), "{rep:?}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn files_that_differ_from_the_manifest_are_integrity_problems_and_nothing_is_rewritten() {
        let (s, dir, rec) = install("rec-files");
        std::fs::write(dir.join("A/C1.XML"), b"<y/>").unwrap();
        assert!(
            check_one(&s.cfg, &rec, None, false).unwrap().integrity.is_empty(),
            "same size: only the hash shows it"
        );
        assert_eq!(check_one(&s.cfg, &rec, None, true).unwrap().integrity.len(), 1, "SHA-256 differs");
        std::fs::write(dir.join("A/C1.XML"), b"<longer/>").unwrap();
        std::fs::write(dir.join("EXTRA.TXT"), b"x").unwrap();
        std::fs::remove_file(dir.join("A/C1.MP4")).unwrap();
        let mut card = card_of(&dir);
        card.set("notes", "edited on the card");
        write_card_text(&dir, &card);
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert_eq!(rep.integrity.len(), 3, "size differs, not in the manifest, missing: {rep:?}");
        assert!(rep.rewritten.is_empty(), "the card waits until the files are resolved");
        assert_eq!(rep.notes.len(), 1, "the metadata difference is noted");
        assert_eq!(card_of(&dir).get("notes"), Some("edited on the card"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_proxy_file_that_is_gone_is_made_again_and_a_whole_check_is_recorded() {
        use crate::encoder::queue;
        use crate::mag::store::ProxyStatus;
        let (s, _, rec) = install("rec-proxies");
        let all = |hashes| run(&s.cfg, &[], true, hashes).unwrap();
        let clip = crate::mag::store::clips_of(&s.db, M).unwrap()[0].clone();
        let state = || crate::mag::store::clips_of(&s.db, M).unwrap()[0].proxy_status;
        crate::mag::store::set_proxy_status(&s.db, &clip.id, ProxyStatus::Ready, "t").unwrap();
        let ids = [clip.id.clone()];
        assert!(all(false)[0].notes[0].contains("no finished encoder job is there"));
        assert_eq!(state(), ProxyStatus::Ready);
        let job = queue::create_proxy_job(&s.db, M, &rec.folder, "default-320p", "op", "t", &ids).unwrap();
        queue::set_clip(&s.db, &job, &clip.id, queue::JobClipStatus::Done, None).unwrap();
        queue::mark_done(&s.db, &job, 1, "t").unwrap();
        let proxy = s.cfg.paths.proxies.join("db").join(&rec.folder).join("A/C1.MP4.mp4");
        std::fs::create_dir_all(proxy.parent().unwrap()).unwrap();
        std::fs::write(&proxy, b"proxy").unwrap();
        assert!(all(false)[0].notes.is_empty());
        assert!(s.db.take_verified().unwrap().is_empty(), "sizes only: not recorded");
        assert!(all(true)[0].integrity.is_empty());
        assert_eq!(s.db.take_verified().unwrap()[0].0, rec.folder);
        std::fs::remove_file(&proxy).unwrap();
        let note = &all(false)[0].notes[0];
        assert!(note.contains("1 proxy file missing (A/C1.MP4): the encoder makes them again"), "{note}");
        assert_eq!(state(), ProxyStatus::Pending);
        assert_eq!(queue::next_queued(&s.db).unwrap(), Some(job.clone()));
        assert_eq!(queue::clips_to_do(&s.db, &job).unwrap().len(), 1);
        assert!(all(false)[0].notes.is_empty(), "said once: it waits now");
        std::fs::remove_dir_all(s.cfg.paths.proxies.join("db")).unwrap();
        assert!(all(false)[0].notes[0].contains("its proxies were not looked at"));
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_card_that_differs_from_the_database_is_rewritten_with_one_backup_kept() {
        let (s, dir, rec) = install("rec-meta");
        let mut card = card_of(&dir);
        card.set("notes", "edited on the card");
        card.set("camera_model_hint", "PXW-FS5 (live media)");
        write_card_text(&dir, &card);
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert_eq!(rep.rewritten, ["notes"]);
        assert!(rep.integrity.is_empty());
        let now = card_of(&dir);
        assert_eq!(now.get("notes"), Some(""), "the database wins");
        assert_eq!(
            now.get("camera_model_hint"),
            Some("PXW-FS5 (live media)"),
            "keys the database has no column for stay"
        );
        assert_eq!(backups(&dir), 1);
        let mut card = card_of(&dir);
        card.set("gamma", "Rec.709");
        write_card_text(&dir, &card);
        std::thread::sleep(std::time::Duration::from_millis(1100)); // backups are named by the second
        assert_eq!(check_one(&s.cfg, &rec, None, false).unwrap().rewritten, ["gamma"]);
        assert_eq!(backups(&dir), 1, "only the newest backup is kept");
        let mut card = card_of(&dir);
        card.notes.push(magcard::NoteRow { at: "t".into(), by: "x".into(), rel: String::new(), text: "rain".into() });
        write_card_text(&dir, &card);
        assert_eq!(check_one(&s.cfg, &rec, None, false).unwrap().rewritten, ["clip and mag notes"]);
        assert!(card_of(&dir).notes.is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_missing_card_is_written_from_the_database_and_an_unreadable_one_replaced() {
        let (s, dir, rec) = install("rec-card");
        std::fs::remove_file(dir.join(magcard::FILE_NAME)).unwrap();
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert_eq!(rep.rewritten.len(), 1);
        assert_eq!(card_of(&dir).get("mag_uuid"), Some(M));
        assert_eq!(backups(&dir), 0, "nothing to back up");
        std::fs::write(dir.join(magcard::FILE_NAME), "not a magcard\n").unwrap();
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert_eq!((rep.rewritten.len(), rep.notes.len()), (1, 1));
        assert_eq!(card_of(&dir).get("mag_uuid"), Some(M));
        assert_eq!(backups(&dir), 1, "the unreadable card is kept as the backup");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_newer_card_is_said_and_never_replaced_or_rewritten() {
        // The version guard (PLAN.md D3): a newer card an updated machine wrote is kept as it is.
        let (s, dir, rec) = install("rec-newer");
        let newer = std::fs::read_to_string(dir.join(magcard::FILE_NAME))
            .unwrap()
            .replace("format: magvault-magcard/3", "format: magvault-magcard/4")
            + "\n# places\nx | y\n";
        std::fs::write(dir.join(magcard::FILE_NAME), &newer).unwrap();
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert!(rep.rewritten.is_empty(), "{rep:?}");
        assert!(rep.integrity.iter().any(|p| p.contains("magvault-magcard/4, newer than this build")), "{rep:?}");
        let e = rewrite_from_db(&s.cfg, &dir, &rec).unwrap_err();
        assert!(e.msg().contains("update Magvault on this machine"), "{}", e.msg());
        assert_eq!(std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap(), newer);
        assert_eq!(backups(&dir), 0);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_card_that_cannot_be_read_is_not_written_again() {
        let (s, dir, rec) = install("rec-unread");
        let card = dir.join(magcard::FILE_NAME);
        std::fs::remove_file(&card).unwrap();
        // A folder in its place: a read error root gets too.
        std::fs::create_dir(&card).unwrap();
        let e = rewrite_from_db(&s.cfg, &dir, &rec).unwrap_err();
        assert!(e.msg().contains("not written again"), "{}", e.msg());
        assert!(card.is_dir() && backups(&dir) == 0);
    }

    #[test]
    fn a_card_manifest_that_differs_is_an_integrity_problem_and_never_rewritten() {
        let (s, dir, rec) = install("rec-manifest");
        let mut card = card_of(&dir);
        card.manifest.pop();
        write_card_text(&dir, &card);
        let before = std::fs::read(dir.join(magcard::FILE_NAME)).unwrap();
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert_eq!(rep.integrity.len(), 1, "{rep:?}");
        assert!(rep.rewritten.is_empty());
        assert_eq!(std::fs::read(dir.join(magcard::FILE_NAME)).unwrap(), before);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_reported_and_the_other_mags_are_checked() {
        const N: &str = "cce28b9f-0000-4000-8000-0000000000b3";
        let (s, dir, _) = install("rec-unreadable");
        testkit::mag_on_disk(&s, N, P, &[("A/C1.MP4", b"two"), ("A/C2.MP4", b"three")]);
        testkit::unreadable(Some(&dir.join("A/C1.MP4")));
        let reports = run(&s.cfg, &[], true, true);
        testkit::unreadable(None);
        let reports = reports.unwrap();
        let of = |id: &str| reports.iter().find(|r| r.folder == testkit::folder(id)).unwrap();
        assert_eq!(of(M).integrity.len(), 1, "{:?}", of(M));
        assert!(of(M).integrity[0].starts_with("cannot read A/C1.MP4: "), "{:?}", of(M));
        assert!(of(N).integrity.is_empty());
        let right = s.db.take_verified().unwrap();
        assert_eq!(right.len(), 1, "only the mag that was read whole: {right:?}");
        // A mag that cannot be checked at all does not stop the others either.
        std::fs::remove_file(dir.join(magcard::FILE_NAME)).unwrap();
        std::fs::create_dir(dir.join(magcard::FILE_NAME)).unwrap();
        let reports = run(&s.cfg, &[], true, false).unwrap();
        assert_eq!(reports.len(), 2, "{reports:?}");
        assert!(!reports.iter().find(|r| r.folder == testkit::folder(M)).unwrap().integrity.is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_missing_folder_is_a_problem_only_for_a_mag_the_database_says_is_online() {
        let (s, dir, mut rec) = install("rec-missing");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(check_one(&s.cfg, &rec, None, false).unwrap().integrity.len(), 1);
        rec.status = catalog::MagStatus::Cold.as_str().into();
        let rep = check_one(&s.cfg, &rec, None, false).unwrap();
        assert!(rep.integrity.is_empty());
        assert_eq!(rep.notes.len(), 1);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_camera_model_from_the_profile_is_part_of_the_comparison() {
        let (s, dir, rec) = install("rec-model");
        let fs5 = crate::testkit::camera(&s, "sony-pxw-fs5");
        // The card was written without the profile: its model was empty and its name had the
        // profile's id where the short name goes.
        assert_eq!(check_one(&s.cfg, &rec, Some(&fs5), false).unwrap().rewritten, ["camera_model", "projects"]);
        let card = card_of(&dir);
        assert_eq!(card.get("camera_model"), Some("Sony PXW-FS5"));
        assert!(card.projects[0].display_name.contains("_FS5_Mag01"), "{:?}", card.projects);
        assert!(check_one(&s.cfg, &rec, Some(&fs5), false).unwrap().rewritten.is_empty(), "settled");
        assert!(check_one(&s.cfg, &rec, None, false).unwrap().rewritten.is_empty(), "no profile: names not compared");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_card_is_rewritten_when_its_projects_are_not_the_databases_and_a_version_1_card_becomes_3() {
        let (s, dir, _) = install("rec-projects");
        let other = "cce28b9f-0000-4000-8000-0000000000d1";
        crate::testkit::project(&s.db, other, "Lions", Kind::Real, Some(25));
        crate::mag::store::link_mag(&s.db, M, other, "2026-12-02T00:00:00Z", "op").unwrap();
        let rec = catalog::load_record(&s.db, &crate::cliplog::Lists::load(&s.cfg).unwrap(), M).unwrap().unwrap();
        assert_eq!(check_one(&s.cfg, &rec, None, false).unwrap().rewritten, ["projects"]);
        let names: Vec<_> = card_of(&dir).projects.iter().map(|p| (p.name.clone(), p.number)).collect();
        assert_eq!(names, [("Night".to_string(), Some(1)), ("Lions".to_string(), Some(1))]);
        // A /1 card (one project, no number) is read and written again as /3.
        let p = &rec.projects[0];
        let v1 = std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap();
        let v1 = v1.replace("format: magvault-magcard/3", "format: magvault-magcard/1");
        let (head, rest) = v1.split_once("\n# projects\n").unwrap();
        let rest = rest.split_once("\n# manifest\n").unwrap().1;
        let v1 = format!("{head}\nproject_uuid: {}\nproject_name: {}\n\n# manifest\n{rest}", p.uuid, p.name);
        std::fs::write(dir.join(magcard::FILE_NAME), &v1).unwrap();
        assert_eq!(check_one(&s.cfg, &rec, None, false).unwrap().rewritten, ["format", "projects"]);
        let text = std::fs::read_to_string(dir.join(magcard::FILE_NAME)).unwrap();
        assert!(text.starts_with("format: magvault-magcard/3\n") && !text.contains("project_uuid:"), "{text}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_card_rewritten_after_assignment_drops_the_new_temp_keys_once_the_project_is_real() {
        let (s, dir, mut rec) = install("rec-assign");
        let mut card = card_of(&dir);
        card.set("project_requirements", "fps=25");
        card.set("project_notes", "B cam");
        card.set("camera_model_hint", "PXW-FS5");
        write_card_text(&dir, &card);
        rec.project_kind = Kind::Temp.as_str().into();
        rewrite_from_db(&s.cfg, &dir, &rec).unwrap();
        assert_eq!(card_of(&dir).get("project_notes"), Some("B cam"), "still a temp: kept");
        rec.project_kind = Kind::Real.as_str().into();
        rewrite_from_db(&s.cfg, &dir, &rec).unwrap();
        let now = card_of(&dir);
        assert_eq!((now.get("project_requirements"), now.get("project_notes")), (None, None));
        assert_eq!(now.get("camera_model_hint"), Some("PXW-FS5"));
        assert_eq!(backups(&dir), 1);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn reconcile_reports_orphan_folders_and_never_touches_them() {
        let (s, _dir, _rec) = install("rec-orphan");
        let orphan = s.cfg.paths.mags.join("20261127_cce28b9f-0000-4000-8000-0000000000ff");
        std::fs::create_dir_all(&orphan).unwrap();
        std::fs::write(orphan.join("C1.MP4"), b"x").unwrap();
        std::fs::write(s.cfg.paths.mags.join("stray-file.txt"), b"x").unwrap();
        let found = orphan_folders(&s.cfg, &s.db).unwrap();
        assert_eq!(
            found.iter().map(|r| r.folder.as_str()).collect::<Vec<_>>(),
            [orphan.file_name().unwrap().to_str().unwrap()]
        );
        assert_eq!(found[0].integrity.len(), 1);
        let reports = run(&s.cfg, &[], true, true).unwrap();
        assert_eq!(reports.len(), 2, "the mag and the orphan");
        assert!(orphan.join("C1.MP4").is_file(), "not adopted, moved or deleted");
        let text = testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(text.lines().filter(|l| l.contains("  ERROR  system ")).count(), 1, "{text}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn reconcile_by_name_finds_a_mag_by_uuid_or_folder_and_refuses_an_unknown_one() {
        let (s, _dir, rec) = install("rec-target");
        assert_eq!(run(&s.cfg, &[M.into()], false, false).unwrap().len(), 1);
        assert_eq!(run(&s.cfg, &[format!("/srv/mags/{}/", rec.folder)], false, false).unwrap().len(), 1);
        assert!(run(&s.cfg, &["20261201_unknown".into()], false, false).is_err());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
