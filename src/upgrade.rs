//! Bringing an older server up to date (PLAN.md D68; issue 34, journey 3): the part that the
//! archive's own account does. The root helper runs each step as that account through
//! `magvault upgrade <step>`; its own part (the program, the service) is in the helper's
//! `upgrade.rs`. Each step looks first whether it is done, and none touches a mag.

use crate::cmd::{self, Cmd};
use crate::config::Config;
use crate::db::{backups, Db, SCHEMA_VERSION};
use crate::error::{Context, Error, ErrorKind, Result};
use crate::profile_edit::{Draft, ProfileKind};
use crate::projects::{self, Request, RequestAction};
use std::path::Path;
use std::time::Duration;

/// Before this schema the proxies were made without a sound stream per channel (D53).
const PROXIES_SINCE: i64 = 13;
/// The 320p profiles' sound per channel, and what older versions shipped.
const SOUND: &str = "48k";
const SOUND_BEFORE: [&str; 2] = ["", "128k"];
const DAY: i64 = 86_400;

/// What a step did: a line each for the log, and the answer to show.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Did {
    pub steps: Vec<String>,
    pub said: String,
}

impl Did {
    fn nothing(said: &str) -> Did {
        Did { steps: Vec::new(), said: said.into() }
    }
}

/// Can this server be brought up to date? The folders whose snapshots are taken, one a line:
/// `mags<TAB><path>`; only those that are a dataset of their own.
///
/// # Errors
/// A folder that is not on ZFS (D17), no database, or one that a newer Magvault wrote.
pub fn look(cfg: &Config) -> Result<Did> {
    let p = &cfg.paths;
    let db = p.db_file();
    let folder = db.parent().unwrap_or(&db).to_path_buf();
    let kept = [("mags", &p.mags), ("proxies", &p.proxies), ("db", &folder)];
    for (name, at) in kept {
        if crate::zmag::zfs::dataset_of(at).is_none() {
            crate::bail!(
                "the {name} folder, {}, is not on ZFS, and Magvault keeps its archive on ZFS only; nothing was changed",
                at.display()
            );
        }
    }
    backups::check(&db)?;
    let own = |(name, at): (&str, &std::path::PathBuf)| {
        crate::zmag::zfs::dataset_at(at).ok().map(|_| format!("{name}\t{}", at.display()))
    };
    Ok(Did::nothing(&kept.into_iter().filter_map(own).collect::<Vec<_>>().join("\n")))
}

/// Copy the database, and try the upgrade on a second copy.
///
/// # Errors
/// The upgrade does not work on this database: which is then as it was.
pub fn try_database(cfg: &Config) -> Result<Did> {
    let file = cfg.paths.db_file();
    let db = Db::open_readonly(&file)?;
    let from = db.schema_version()?;
    if from == SCHEMA_VERSION {
        return Ok(Did::nothing("it is up to date already"));
    }
    let dir = file.parent().unwrap_or(Path::new(".")).join(backups::DIR);
    let copy = backups::make(&db, &dir, backups::Why::Upgrade(from), crate::time::now_secs())?;
    let mut steps = vec![format!("the database is copied to {}", copy.display())];
    let trial = crate::textfile::temp_name(&copy)?;
    let tried = (|| {
        std::fs::copy(&copy, &trial)?;
        crate::db::ensure_schema_of_copy(&Db::open_existing(&trial)?)?;
        backups::check(&trial)
    })();
    if let Err(e) = std::fs::remove_file(&trial) {
        steps.push(format!("{} stays: {e}", trial.display()));
    }
    tried.ctx("the update was tried on a copy of the database and did not work; the database is as it was")?;
    steps.push(format!("the update from schema {from} to {SCHEMA_VERSION} was tried on a copy and works"));
    Ok(Did { steps, said: "it works".into() })
}

/// The settings that this version needs otherwise than an older one wrote them. The service
/// is stopped meanwhile.
///
/// # Errors
/// A file cannot be read or written.
pub fn settings(cfg: &Config) -> Result<Did> {
    let mut steps = Vec::new();
    for (old, new) in crate::keys::rename_roles(&cfg.dir)? {
        steps.push(format!("the client key {old} is called {new} now: {old} is a role on the server"));
    }
    for id in ["default-320p", "default-320p-gpu"] {
        if sound(&cfg.paths.encoders.join(format!("{id}.enc")))? {
            steps.push(format!("{id}: the sound is {SOUND} for each channel"));
        }
    }
    if close_database(&cfg.paths.db_file())? {
        steps.push(format!("{} may not read the database any more", crate::keys::CLIENT_USER));
    }
    let said = match steps.len() {
        0 => "nothing to change".into(),
        n => format!("{n} changed"),
    };
    Ok(Did { steps, said })
}

/// The clients' account needed to read the database before they had a copy of the catalogue.
/// Take that back; whether it had it.
fn close_database(file: &Path) -> Result<bool> {
    let mut had = false;
    for at in file.parent().into_iter().chain([file]) {
        if !open_to_clients(Cmd::new("getfacl").args(["-p", "-c"]).arg(at).timeout(cmd::QUICK).run())? {
            continue;
        }
        let who = format!("u:{}", crate::keys::CLIENT_USER);
        let folder = at.is_dir().then(|| ["-x".to_string(), format!("d:{who}")]);
        let args = folder.into_iter().flatten().chain(["-x".to_string(), who]);
        Cmd::new("setfacl").args(args).arg(at).timeout(cmd::QUICK).run()?;
        had = true;
    }
    Ok(had)
}

/// Whether what `getfacl` says lets them in; a look that failed is no answer.
fn open_to_clients(said: Result<String>) -> Result<bool> {
    match said {
        Ok(acl) => Ok(gives_clients(&acl)),
        // Without the tool nobody was given anything with it.
        Err(e) if e.kind() == ErrorKind::ToolMissing => Ok(false),
        Err(e) => Err(e).ctx(format!("cannot see whether {} may read the database", crate::keys::CLIENT_USER)),
    }
}

fn gives_clients(acl: &str) -> bool {
    let entry = format!("user:{}:", crate::keys::CLIENT_USER);
    acl.lines().any(|l| l.trim_start_matches("default:").starts_with(&entry))
}

/// Give a shipped 320p profile the sound of D53; whether it changed. A profile that is not
/// there, or that somebody gave another number, is left alone.
fn sound(path: &Path) -> Result<bool> {
    if !path.exists() {
        return Ok(false);
    }
    let mut d = Draft::open(ProfileKind::Encoder, path)?;
    if !SOUND_BEFORE.contains(&d.value("audio_bitrate")) {
        return Ok(false);
    }
    d.set("audio_bitrate", SOUND).map_err(Error::new)?;
    crate::textfile::atomic_write_mode(path, d.text().as_bytes(), crate::layout::SHARED_FILE)?;
    Ok(true)
}

/// Have every proxy made again when this server's are of before D53. serve runs by now.
///
/// # Errors
/// serve does not answer, or refuses.
pub fn proxies(cfg: &Config) -> Result<Did> {
    let file = cfg.paths.db_file();
    let copies = backups::list(&file.parent().unwrap_or(Path::new(".")).join(backups::DIR))?;
    if !of_before(&copies, crate::time::now_secs()) {
        return Ok(Did::nothing("they are as this version makes them"));
    }
    if crate::encoder::queue::every_320p(&Db::open_readonly(&file)?)?.jobs.is_empty() {
        return Ok(Did::nothing("there are none yet"));
    }
    projects::run(cfg, &Request::bare(RequestAction::JobRequeueAll)?, Duration::from_secs(60))?;
    Ok(Did::nothing("made again in the background"))
}

/// The database was upgraded today from a version that made other proxies: its own copies say
/// so.
fn of_before(copies: &[backups::Copy], now: i64) -> bool {
    let today = |c: &&backups::Copy| c.taken.is_some_and(|t| now - t < DAY);
    let old = |c: &backups::Copy| matches!(c.why, backups::Why::Upgrade(v) if v < PROXIES_SINCE);
    copies.iter().filter(today).any(old)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_as_a_label_and_the_old_sound_are_put_right_once() {
        let s = crate::testkit::server("upgrade-settings");
        let dir = &s.cfg.paths.encoders;
        std::fs::create_dir_all(dir).unwrap();
        let shipped = include_str!("../share/encoders/default-320p.enc");
        let old = shipped.replace("audio_bitrate: 48k", "audio_bitrate: 128k");
        assert_ne!(old, shipped);
        std::fs::write(dir.join("default-320p.enc"), &old).unwrap();
        std::fs::write(dir.join("default-320p-gpu.enc"), old.replace("128k", "96k")).unwrap();
        let key = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPNnjo2Ka8K1D4xD5jBq4pRaR4jSXhXvZ8bZ2qO6mM3x";
        std::fs::write(crate::keys::path(&s.cfg.dir), format!("format: magvault-client-keys/1\nadmin {key}\n"))
            .unwrap();
        assert_eq!(settings(&s.cfg).unwrap().said, "2 changed");
        assert_eq!(crate::keys::read(&s.cfg.dir).unwrap()[0].label, "admin-client");
        let now = |id: &str| std::fs::read_to_string(dir.join(id)).unwrap();
        assert!(now("default-320p.enc").contains("audio_bitrate: 48k"));
        assert!(now("default-320p-gpu.enc").contains("audio_bitrate: 96k"), "somebody's own number stays");
        assert_eq!(settings(&s.cfg).unwrap().said, "nothing to change");
    }

    #[test]
    fn what_the_clients_could_read_of_the_database_is_seen_in_its_acl() {
        assert!(gives_clients("user::rwx\nuser:magvaultclient:--x\ngroup::r-x\n"));
        assert!(gives_clients("user::rwx\ndefault:user:magvaultclient:r--\n"));
        assert!(!gives_clients("user::rwx\nuser:magvaultreader:r-x\ngroup::r-x\n"));
        let s = crate::testkit::server("upgrade-acl");
        assert!(!close_database(&s.cfg.paths.db_file()).unwrap(), "nothing to take back");
        let of = |kind| Err(Error::with(kind, "getfacl"));
        assert!(!open_to_clients(of(ErrorKind::ToolMissing)).unwrap());
        assert!(open_to_clients(of(ErrorKind::ToolFailed)).is_err(), "not seen is not the same as closed");
    }

    #[test]
    fn a_folder_outside_zfs_is_said_and_nothing_is_done() {
        let s = crate::testkit::server("upgrade-look");
        let why = look(&s.cfg).unwrap_err();
        assert!(why.msg().contains("is not on ZFS") && why.msg().ends_with("nothing was changed"), "{}", why.msg());
        assert_eq!(try_database(&s.cfg).unwrap().said, "it is up to date already");
    }

    #[test]
    fn proxies_are_made_again_only_after_an_upgrade_from_before_their_change() {
        let copy =
            |v: i64, taken: i64| backups::Copy { path: "x".into(), taken: Some(taken), why: backups::Why::Upgrade(v) };
        assert!(of_before(&[copy(9, 1000)], 2000));
        assert!(!of_before(&[copy(9, 1000)], 1000 + DAY) && !of_before(&[copy(13, 1000)], 2000));
        assert!(!of_before(&[], 2000));
    }
}
