//! Imports into Logging (PLAN.md D31): what an outside tool, such as SpeciesNet, offers for a
//! mag, for a person to take or leave. The tool writes a file ([`file`]) into the event
//! folder's `imports/`. serve checks it ([`Watch`]) and holds what it offers in the database
//! ([`store`]). A person takes a clip's animals (`y`: ordinary logging) or a whole mag's at
//! once ([`apply`]), and then the file goes.

use crate::cliplog::Lists;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::lists::species;
use crate::log::Log;
use crate::mag::store as mags;
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub mod apply;
pub mod file;
pub mod store;
pub use file::Confidence;

/// What is offered when nobody says how sure it must be: 0.80 and over.
pub const SURE: u8 = 80;
/// Files nobody applied, and refused ones, are kept this long.
const KEEP: i64 = 30 * 86_400;
const REFUSED: &str = ".refused";

/// What one file offers for its mag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Import {
    pub source: String,
    pub created: String,
    /// The file's: an apply names the file it was shown.
    pub sha256: String,
    pub offers: Vec<Offer>,
}

/// An animal seen in a clip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub clip: String,
    /// Its id on the species list.
    pub animal: String,
    pub confidence: Confidence,
}

impl Offer {
    /// Sure enough. One that does not say how sure it is always is.
    pub fn reaches(&self, least: u8) -> bool {
        self.confidence.is_none_or(|c| c >= least)
    }
}

impl Import {
    /// The clips something is offered for, in order.
    pub fn clips(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for o in &self.offers {
            if !out.contains(&o.clip.as_str()) {
                out.push(&o.clip);
            }
        }
        out
    }

    /// What a clip that has the animals `has` would gain.
    pub fn adds<'a>(&'a self, clip: &'a str, has: &'a [String], least: u8) -> impl Iterator<Item = &'a Offer> {
        self.offers.iter().filter(move |o| o.clip == clip && o.reaches(least) && !has.contains(&o.animal))
    }

    /// `143 values for 37 items`.
    pub fn said(&self) -> String {
        format!(
            "{values} for {items}",
            values = crate::util::count(self.offers.len(), "value"),
            items = crate::util::count(self.clips().len(), "item")
        )
    }
}

/// The imports folder; `None` without an event folder, where nothing is imported.
pub fn folder(cfg: &Config) -> Option<PathBuf> {
    Some(cfg.paths.event_folder.as_ref()?.join(crate::layout::IMPORTS))
}

/// A file read safely: a plain file with one link, opened without following one.
///
/// # Errors
/// It is no such file, is too large, or cannot be read.
fn read(path: &Path) -> Result<String> {
    use std::io::Read;
    let f = crate::sys::open_no_link(path).ctx("it cannot be read")?;
    let m = f.metadata().ctx("it cannot be read")?;
    if !m.is_file() || m.nlink() != 1 {
        crate::bail!("it is not a plain file");
    }
    let mut text = String::new();
    f.take(file::FILE_MAX + 1).read_to_string(&mut text).ctx("it cannot be read")?;
    if text.len() as u64 > file::FILE_MAX {
        crate::bail!("it is larger than {} bytes", file::FILE_MAX);
    }
    Ok(text)
}

/// A mag's clips and photos by the files that name them.
struct Named {
    by_path: BTreeMap<String, String>,
    /// The photos made of a RAW and a JPEG, without their extension: a tool may have looked at
    /// either file.
    pairs: BTreeMap<String, String>,
}

impl Named {
    fn of(clips: Vec<mags::Clip>) -> Named {
        let pairs = clips.iter().filter(|c| c.photo.as_ref().is_some_and(|p| p.files.contains(" + ")));
        Named {
            pairs: pairs.map(|c| (stem(&c.relative_path), c.id.clone())).collect(),
            by_path: clips.into_iter().map(|c| (c.relative_path, c.id)).collect(),
        }
    }

    fn id(&self, path: &str) -> Option<&String> {
        let photo = || self.pairs.get(&stem(path)).filter(|_| crate::probe::is_photo_path(path));
        self.by_path.get(path).or_else(photo)
    }
}

/// The path without its extension, in lower case.
fn stem(path: &str) -> String {
    Path::new(path).with_extension("").to_string_lossy().to_lowercase()
}

/// A file that was read and checked.
struct Checked {
    mag: mags::Mag,
    import: Import,
    /// Animals on no list of ours, and how many lines name one.
    unknown: (Vec<String>, usize),
}

/// Read the file `name` and look up what it names. An animal that is not on the species list
/// is passed over: a tool knows more animals than the list has.
///
/// # Errors
/// What is wrong with the file.
fn check(db: &Db, lists: &Lists, dir: &Path, name: &str) -> Result<Checked> {
    let text = read(&dir.join(name))?;
    let f = file::parse(name, &text).map_err(Error::new)?;
    let mag = mags::by_id_or_folder(db, &f.mag)?
        .filter(|m| m.folder == f.mag)
        .ok_or_else(|| Error::new(format!("no mag {}", f.mag)))?;
    let clips = Named::of(mags::clips_of(db, &mag.id)?);
    let mut offers: Vec<Offer> = Vec::new();
    let (mut names, mut passed) = (Vec::new(), 0);
    for l in f.lines {
        let clip = clips.id(&l.path).ok_or_else(|| Error::new(format!("{} is no clip of the mag", l.path)))?;
        let Some(s) = species::find(&lists.species, &l.animal).filter(|s| s.is_picked()) else {
            passed += 1;
            if !names.contains(&l.animal) {
                names.push(l.animal);
            }
            continue;
        };
        // Two ids may mean one animal: the surer one counts.
        match offers.iter_mut().find(|o| o.clip == *clip && o.animal == s.id) {
            Some(o) => o.confidence = o.confidence.max(l.confidence),
            None => offers.push(Offer { clip: clip.clone(), animal: s.id.into(), confidence: l.confidence }),
        }
    }
    let sha256 = crate::hash::sha256_hex(text.as_bytes());
    let import = Import { source: f.source, created: f.created, sha256, offers };
    Ok(Checked { mag, import, unknown: (names, passed) })
}

/// A file as last seen; another stamp: look again.
type Stamp = (u64, i64, i64, u64);

/// serve's look at the imports folder, once a pass.
#[derive(Debug, Default)]
pub struct Watch {
    seen: BTreeMap<String, Stamp>,
    /// Why the folder could not be looked at, said once.
    failed: Option<String>,
}

impl Watch {
    pub fn look(&mut self, cfg: &Config, db: &Db, log: &Log) {
        let Some(dir) = folder(cfg) else { return };
        let failed = self.pass(cfg, db, log, &dir).err().map(Error::into_msg);
        if let Some(why) = failed.as_ref().filter(|w| Some(*w) != self.failed.as_ref()) {
            log.warn("logging", &format!("imports are not looked at: {why}"));
        }
        self.failed = failed;
    }

    fn pass(&mut self, cfg: &Config, db: &Db, log: &Log, dir: &Path) -> Result<()> {
        let there = files(dir)?;
        for h in store::held(db)?.into_iter().filter(|h| !there.contains_key(&h.file)) {
            db.transaction(|db| store::remove(db, &h.file))?;
        }
        self.seen.retain(|name, _| there.contains_key(name));
        let new: Vec<(&String, &Stamp)> = there.iter().filter(|(n, s)| self.seen.get(*n) != Some(s)).collect();
        if new.is_empty() {
            return Ok(());
        }
        let lists = Lists::load(cfg)?;
        for (name, stamp) in new {
            match check(db, &lists, dir, name) {
                Ok(c) => hold(db, log, name, &c)?,
                // The database is busy: again at the next pass.
                Err(e) if e.kind() == ErrorKind::Busy => return Err(e),
                Err(e) => refuse(db, log, dir, name, e.msg())?,
            }
            self.seen.insert(name.clone(), *stamp);
        }
        Ok(())
    }
}

/// The import files waiting in `dir`. Names with a dot in front are being written.
fn files(dir: &Path) -> Result<BTreeMap<String, Stamp>> {
    let mut out = BTreeMap::new();
    for e in std::fs::read_dir(dir).ctx(format!("cannot read {}", dir.display()))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        // One that went meanwhile is not there.
        let Ok(m) = e.metadata() else { continue };
        if !name.starts_with('.') && name.ends_with(".txt") {
            out.insert(name, (m.ino(), m.mtime(), m.mtime_nsec(), m.size()));
        }
    }
    Ok(out)
}

fn hold(db: &Db, log: &Log, name: &str, c: &Checked) -> Result<()> {
    let i = &c.import;
    if store::held(db)?.iter().any(|h| h.file == name && h.sha256 == i.sha256) {
        return Ok(());
    }
    db.transaction(|db| store::put(db, name, &c.mag.id, i))?;
    let passed = match &c.unknown {
        (_, 0) => String::new(),
        (names, n) => {
            let some: Vec<&str> = names.iter().take(5).map(String::as_str).collect();
            let more = if names.len() > some.len() { ", …" } else { "" };
            format!("; {n} passed over, not on the species list: {}{more}", some.join(", "))
        }
    };
    log.info("logging", &format!("import {} for {}: {}{passed}", i.source, c.mag.folder, i.said()));
    Ok(())
}

fn refuse(db: &Db, log: &Log, dir: &Path, name: &str, why: &str) -> Result<()> {
    db.transaction(|db| store::remove(db, name))?;
    let moved = std::fs::rename(dir.join(name), dir.join(format!("{name}{REFUSED}")));
    let kept = match moved {
        Ok(()) => format!("it is {name}{REFUSED} now"),
        Err(e) => format!("and it cannot be renamed: {e}"),
    };
    log.warn("logging", &format!("import {name} refused: {why}; {kept}"));
    Ok(())
}

/// Once a day: files nobody applied, and refused ones, go after 30 days.
pub fn prune(cfg: &Config, now: i64) {
    let Some(dir) = folder(cfg) else { return };
    crate::textfile::remove_old(&dir, KEEP, now, |n| n.ends_with(".txt") || n.ends_with(REFUSED));
}

#[cfg(test)]
pub mod fixtures {
    use super::{file, folder};
    use crate::projects::Kind;
    use crate::testkit::{self, Server};
    use std::path::{Path, PathBuf};

    const P: &str = "cce28b9f-0000-4000-8000-0000000000d1";
    pub const M: &str = "cce28b9f-0000-4000-8000-0000000000d2";

    /// A server with a mag of two clips, and its imports folder.
    pub fn install(name: &str) -> (Server, PathBuf) {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C1.XML", b"<x/>")]);
        let dir = folder(&s.cfg).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        (s, dir)
    }

    /// Write an import file for the mag; its name.
    pub fn offer(dir: &Path, source: &str, body: &str) -> String {
        let mag = testkit::folder(M);
        let name = file::name_of(source, &mag);
        let head = format!("format: {}\nsource: {source}\nmag: {mag}\ncreated: 2026-12-26T10:00:00Z\n", file::FORMAT);
        std::fs::write(dir.join(&name), head + body).unwrap();
        name
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{install, offer, M};
    use super::*;
    use crate::testkit::{self, animal, lists};

    #[test]
    fn a_checked_file_is_held_while_it_is_there() {
        let (s, dir) = install("imports-watch");
        let (lion, bird) = (animal(&lists(), "Lion"), animal(&lists(), "Bird"));
        let body =
            format!("A/C1.MP4\tanimal\tBird\t0.40\nA/C1.MP4\tanimal\t{lion}\t0.97\nA/C2.MP4\tanimal\tKoala\t0.90\n");
        let name = offer(&dir, "speciesnet", &body);
        std::fs::write(dir.join(".speciesnet--x.txt"), "half").unwrap();
        let mut w = Watch::default();
        w.look(&s.cfg, &s.db, &s.log);
        w.look(&s.cfg, &s.db, &s.log);
        let got = store::of_mag(&s.db, M).unwrap();
        let clip = testkit::clip_id(M, 0);
        assert_eq!((got.len(), got[0].said().as_str()), (1, "2 values for 1 item"));
        assert_eq!((got[0].offers[0].animal.clone(), got[0].offers[0].confidence), (lion.clone(), Some(97)));
        assert_eq!(got[0].adds(&clip, &[], SURE).count(), 1);
        assert_eq!(got[0].adds(&clip, &[lion], 0).map(|o| o.animal.clone()).collect::<Vec<_>>(), [bird]);
        let log = testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(log.matches("import speciesnet for").count(), 1, "said once: {log}");
        assert!(log.contains("1 passed over, not on the species list: Koala"), "{log}");
        // A newer file replaces it; without the file nothing is offered.
        offer(&dir, "speciesnet", "A/C2.MP4\tanimal\tLion\t-\n");
        w.look(&s.cfg, &s.db, &s.log);
        assert_eq!(store::of_mag(&s.db, M).unwrap()[0].offers[0].clip, testkit::clip_id(M, 1));
        std::fs::remove_file(dir.join(name)).unwrap();
        w.look(&s.cfg, &s.db, &s.log);
        assert!(store::of_mag(&s.db, M).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_photo_is_known_by_either_file_of_its_pair() {
        let clip = |rel: &str, files: &str| mags::Clip {
            id: rel.into(),
            relative_path: rel.into(),
            number: 1,
            duration_ms: None,
            recorded_fps: None,
            fps: None,
            width: None,
            height: None,
            proxy_status: mags::ProxyStatus::None,
            photo: Some(mags::Photo { files: files.into(), ..Default::default() }),
        };
        let n = Named::of(vec![clip("DCIM/A1.ARW", "RAW + JPEG"), clip("DCIM/A2.ARW", "RAW")]);
        assert_eq!(n.id("DCIM/A1.JPG").map(String::as_str), Some("DCIM/A1.ARW"));
        assert_eq!(n.id("DCIM/A1.ARW").map(String::as_str), Some("DCIM/A1.ARW"));
        assert_eq!((n.id("DCIM/A2.JPG"), n.id("DCIM/A1.WAV"), n.id("DCIM/B/A1.JPG")), (None, None, None));
    }

    #[test]
    fn a_wrong_file_is_put_aside_and_offers_nothing() {
        let (s, dir) = install("imports-refused");
        let mut w = Watch::default();
        offer(&dir, "speciesnet", "A/C1.MP4\tanimal\tLion\t0.97\n");
        w.look(&s.cfg, &s.db, &s.log);
        let name = offer(&dir, "speciesnet", "A/C1.XML\tanimal\tLion\t0.97\n");
        std::os::unix::fs::symlink("/etc/hostname", dir.join("speciesnet--link.txt")).unwrap();
        w.look(&s.cfg, &s.db, &s.log);
        assert!(store::of_mag(&s.db, M).unwrap().is_empty(), "what it offered before goes too");
        assert!(dir.join(format!("{name}{REFUSED}")).exists() && !dir.join(&name).exists());
        assert!(!dir.join("speciesnet--link.txt").exists());
        let log = testkit::log_text(&s.cfg.paths.logs);
        assert!(log.contains("A/C1.XML is no clip of the mag"), "{log}");
        prune(&s.cfg, crate::time::now_secs() + KEEP + 60);
        assert!(!dir.join(format!("{name}{REFUSED}")).exists());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
