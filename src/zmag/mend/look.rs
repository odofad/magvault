//! Comparing a mag's files with its two lists (PLAN.md D66): the catalogue's SHA-256 and the
//! C4 of the ASC MHL in the mag's folder. A file is read once for both. Nothing is changed.

use super::store::{FileDamage, Kind, MagCopy, State, What};
use crate::db::Db;
use crate::error::{Context, Error, ErrorKind, Result};
use crate::hash::{hash_file, FileHashes};
use crate::mag::store::MagSize;
use crate::mhl;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A copy of the mag that can be read now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub kind: Kind,
    pub name: String,
    /// The mag's folder in it.
    pub dir: PathBuf,
    pub taken_at: String,
}

/// What the card held, by the two lists made in its first read.
pub struct Lists {
    /// Size and SHA-256.
    catalogue: BTreeMap<String, (u64, String)>,
    /// C4; `None`: no list can be read, here or in a copy, so nothing can be called good.
    card: Option<BTreeMap<String, String>>,
}

/// Which of the two lists a file matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Matches {
    catalogue: bool,
    card: bool,
}

impl Matches {
    const NEITHER: Matches = Matches { catalogue: false, card: false };
    const BOTH: Matches = Matches { catalogue: true, card: true };
    /// The file is good and its record is wrong.
    const CARD: Matches = Matches { catalogue: false, card: true };
}

impl Lists {
    /// The catalogue's list and the card's own: the one in the mag's folder, else the first
    /// copy's that can be read. With what is wrong with the one in the folder.
    ///
    /// # Errors
    /// A database error.
    pub fn read(db: &Db, m: &MagSize, dir: &Path, sources: &[Source]) -> Result<(Lists, Option<FileDamage>)> {
        let files = crate::mag::store::files_of(db, &m.id)?;
        let catalogue = files.into_iter().map(|f| (f.rel, (f.size, f.sha256))).collect();
        let own = mhl::read(dir);
        let what = if dir.join(mhl::DIR).is_dir() { What::Differs } else { What::Missing };
        let wrong = own.is_err().then(|| FileDamage { rel: mhl::DIR.into(), what });
        let card = own.ok().or_else(|| sources.iter().find_map(|s| mhl::read(&s.dir).ok()));
        Ok((Lists { catalogue, card }, wrong))
    }

    fn compare(&self, rel: &str, h: &FileHashes) -> Matches {
        Matches {
            catalogue: self.catalogue.get(rel).is_some_and(|(size, sha)| *size == h.bytes && *sha == h.sha256),
            card: self.card.as_ref().is_some_and(|c| c.get(rel).is_some() && c.get(rel) == h.c4.as_ref()),
        }
    }

    /// The file is as the card had it, and the catalogue says otherwise.
    pub fn only_the_record_is_wrong(&self, rel: &str, h: &FileHashes) -> bool {
        self.compare(rel, h) == Matches::CARD
    }

    /// Every file either list names.
    fn names(&self) -> BTreeSet<&str> {
        let card = self.card.iter().flat_map(|c| c.keys());
        self.catalogue.keys().chain(card).map(String::as_str).collect()
    }

    /// Bytes of these files, by the catalogue.
    pub fn size_of<'a>(&self, rels: impl Iterator<Item = &'a str>) -> u64 {
        rels.filter_map(|r| self.catalogue.get(r)).map(|(size, _)| size).sum()
    }
}

/// How far the reading is, written to the mag's row every two seconds.
pub struct Meter<'a> {
    db: &'a Db,
    mag: &'a str,
    total: u64,
    done: u64,
    last: Instant,
}

impl<'a> Meter<'a> {
    pub fn new(db: &'a Db, mag: &'a str, total: u64) -> Meter<'a> {
        Meter { db, mag, total, done: 0, last: Instant::now() }
    }

    fn add(&mut self, n: u64) {
        self.done += n;
        if self.last.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last = Instant::now();
        let percent = i64::try_from(self.done.saturating_mul(100) / self.total.max(1)).unwrap_or(100).min(99);
        if let Err(e) = super::store::set_percent(self.db, self.mag, percent) {
            crate::log::dbg("mend", &format!("progress not written: {}", e.msg()));
        }
    }
}

/// One file read for both hashes. `Ok(None)`: it cannot be read.
///
/// # Errors
/// serve is stopping.
fn read(path: &Path, meter: &mut Meter) -> Result<Option<FileHashes>> {
    let read = hash_file(path, true, &mut |n| {
        meter.add(n);
        !crate::interrupt::requested()
    });
    crate::interrupt::check()?;
    if let Err(e) = &read {
        crate::log::dbg("mend", &format!("cannot read {}: {e}", path.display()));
    }
    Ok(read.ok())
}

/// The files below `dir` by name, without Magvault's own; none when the folder is gone.
///
/// # Errors
/// The folder cannot be listed.
fn on_disk(dir: &Path) -> Result<BTreeMap<String, PathBuf>> {
    if !dir.is_dir() {
        return Ok(BTreeMap::new());
    }
    let files = crate::probe::walk(dir)?;
    Ok(files.into_iter().filter(|f| !crate::reconcile::internal(&f.rel)).map(|f| (f.rel, f.abs)).collect())
}

/// What is wrong with the mag's files on the server.
///
/// # Errors
/// The folder cannot be listed, or serve is stopping.
pub fn server(dir: &Path, lists: &Lists, meter: &mut Meter) -> Result<Vec<FileDamage>> {
    let disk = on_disk(dir)?;
    let mut found = Vec::new();
    let names = lists.names();
    for rel in &names {
        let what = match disk.get(*rel) {
            None => Some(What::Missing),
            Some(path) => match read(path, meter)? {
                None => Some(What::Unreadable),
                Some(h) => match lists.compare(rel, &h) {
                    Matches::BOTH => None,
                    Matches::CARD => Some(What::CatalogueWrong),
                    // Without any card list the catalogue alone says nothing is wrong here;
                    // that the list is gone is said of the list.
                    Matches { catalogue: true, .. } => lists.card.is_some().then_some(What::ListWrong),
                    _ => Some(What::Differs),
                },
            },
        };
        found.extend(what.map(|what| FileDamage { rel: rel.to_string(), what }));
    }
    found.extend(not_from_card(&disk, &names));
    Ok(found)
}

fn not_from_card<'a>(
    disk: &'a BTreeMap<String, PathBuf>,
    names: &'a BTreeSet<&str>,
) -> impl Iterator<Item = FileDamage> + 'a {
    let strangers = disk.keys().filter(|r| !names.contains(r.as_str()));
    strangers.map(|rel| FileDamage { rel: rel.clone(), what: What::NotFromCard })
}

/// The files in the mag's folder that neither list names, by name alone.
///
/// # Errors
/// The folder cannot be listed.
pub fn strangers(dir: &Path, lists: &Lists) -> Result<Vec<FileDamage>> {
    Ok(not_from_card(&on_disk(dir)?, &lists.names()).collect())
}

/// Files already read, by what a snapshot shares with the file it was taken of: the same
/// inode, unchanged since, has the same blocks, so it is not read again.
type Read = HashMap<(u64, i64, i64, u64), Matches>;

fn key(path: &Path) -> Option<(u64, i64, i64, u64)> {
    // One that cannot be looked at is read like any other, and fails there.
    let Ok(m) = std::fs::symlink_metadata(path) else { return None };
    Some((m.ino(), m.ctime(), m.ctime_nsec(), m.size()))
}

/// How the copies compare, for the damaged files only: the snapshots newest first, up to the
/// first where all of them are good, then every zmag.
pub struct Copies<'a> {
    lists: &'a Lists,
    /// The files to mend, by name.
    pub want: Vec<&'a str>,
    /// Those of them that are good on the server, with a wrong record.
    records: BTreeSet<&'a str>,
    seen: Read,
}

impl<'a> Copies<'a> {
    /// `dir`: the mag on the server, whose damaged files are known to be bad.
    pub fn new(lists: &'a Lists, damaged: &'a [FileDamage], dir: &Path) -> Copies<'a> {
        let want: Vec<&str> = damaged.iter().filter(|f| f.what.mendable()).map(|f| f.rel.as_str()).collect();
        let wrong = damaged.iter().filter(|f| f.what == What::CatalogueWrong);
        let records: BTreeSet<&str> = wrong.map(|f| f.rel.as_str()).collect();
        let known = |r: &str| if records.contains(r) { Matches::CARD } else { Matches::NEITHER };
        let seen = want.iter().filter_map(|r| Some((key(&dir.join(r))?, known(r)))).collect();
        Copies { lists, want, records, seen }
    }

    /// The files to mend that are good in `s`: they match both lists, and one whose record is
    /// wrong matches the card's.
    ///
    /// # Errors
    /// serve is stopping.
    pub fn good_in(&mut self, s: &Source, meter: &mut Meter) -> Result<Vec<&'a str>> {
        // A folder that cannot be listed holds nothing good.
        let there = on_disk(&s.dir).unwrap_or_default();
        let mut good = Vec::new();
        for rel in self.want.clone() {
            let fine = if rel == mhl::DIR {
                mhl::read(&s.dir).is_ok_and(|l| Some(&l) == self.lists.card.as_ref())
            } else {
                match there.get(rel) {
                    None => false,
                    // A snapshot has the server's own file, not a second one that agrees.
                    Some(_) if s.kind == Kind::Snapshot && self.records.contains(rel) => false,
                    Some(path) => {
                        let good = if self.records.contains(rel) { Matches::CARD } else { Matches::BOTH };
                        self.compare(s, rel, path, meter)? == good
                    }
                }
            };
            if fine {
                good.push(rel);
            }
        }
        Ok(good)
    }

    fn compare(&mut self, s: &Source, rel: &str, path: &Path, meter: &mut Meter) -> Result<Matches> {
        // Only a snapshot shares its files with the server.
        let k = if s.kind == Kind::Snapshot { key(path) } else { None };
        if let Some(m) = k.and_then(|k| self.seen.get(&k)) {
            return Ok(*m);
        }
        let m = read(path, meter)?.map_or(Matches::NEITHER, |h| self.lists.compare(rel, &h));
        if let Some(k) = k {
            self.seen.insert(k, m);
        }
        Ok(m)
    }

    /// One copy, compared now.
    ///
    /// # Errors
    /// serve is stopping.
    pub fn look(&mut self, s: &Source, meter: &mut Meter, now: &str) -> Result<MagCopy> {
        let good = self.good_in(s, meter)?.len();
        let state = match good {
            0 => State::Bad,
            n if n == self.want.len() => State::Good,
            _ => State::Partly,
        };
        Ok(MagCopy {
            kind: s.kind,
            source: s.name.clone(),
            state,
            good: good as i64,
            checked_at: now.to_string(),
            taken_at: s.taken_at.clone(),
        })
    }

    /// Every copy at hand.
    ///
    /// # Errors
    /// serve is stopping.
    pub fn all(&mut self, sources: &[Source], meter: &mut Meter, now: &str) -> Result<Vec<MagCopy>> {
        let mut out: Vec<MagCopy> = Vec::new();
        let only_records = self.want.iter().all(|r| self.records.contains(r));
        for s in sources.iter().filter(|s| !only_records || s.kind == Kind::Zmag) {
            let enough = s.kind == Kind::Snapshot && out.iter().any(|c| c.state == State::Good);
            if !enough {
                out.push(self.look(s, meter, now)?);
            }
        }
        Ok(out)
    }
}

/// The sum of the ways `reconcile` finds a mag not whole beside its files' hashes, first one.
///
/// # Errors
/// A database error, or the card cannot be read.
pub fn otherwise_wrong(cfg: &crate::config::Config, db: &Db, mag: &str) -> Result<Option<String>> {
    let Some(rec) = crate::catalog::load_record(db, &crate::cliplog::Lists::load(cfg)?, mag)? else {
        return Err(Error::with(ErrorKind::NotFound, "the mag is not in the database"));
    };
    let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
    let rep = crate::reconcile::check_one(cfg, &rec, crate::reconcile::camera_of(&rec, &cams), false)
        .ctx("the mag card was not checked")?;
    Ok(rep.integrity.into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{Bench, FILES};
    use super::super::store::{Kind, State, What};
    use crate::testkit::write_list;

    #[test]
    fn a_copy_is_good_only_when_both_lists_say_so() {
        let b = Bench::new("mend-lists");
        // The zmag was damaged in the same file before; the snapshot has the damage too.
        b.damage("A/C1.MP4", b"0ne");
        b.at_hand(b.copy(Kind::Snapshot, "auto-a"));
        b.at_hand(b.copy(Kind::Zmag, "zmag-01"));
        b.found();
        b.pass();
        assert_eq!(b.copies(), [("auto-a".into(), State::Bad, 0), ("zmag-01".into(), State::Bad, 0)]);
        assert!(b.ask("auto-a").unwrap_err().msg().contains("no good copy"));
        let placed = crate::zmag::store::placements(&b.s.db).unwrap();
        assert_eq!(placed[0].status, crate::zmag::store::PlacementStatus::Suspect, "it no longer counts");
    }

    #[test]
    fn a_list_that_is_wrong_is_said_and_no_file_is_touched() {
        let b = Bench::new("mend-wrong-list");
        b.at_hand(b.copy(Kind::Snapshot, "auto-a"));
        // The catalogue says something else of C1; the card's own list of C2.
        b.s.db.execute("UPDATE files SET sha256 = ?1 WHERE relative_path = 'A/C1.MP4'", &["00".into()]).unwrap();
        std::fs::remove_dir_all(b.mag.join("ascmhl")).unwrap();
        write_list(&b.mag, &[FILES[0], ("A/C2.MP4", b"2wo"), FILES[2]]);
        std::fs::write(b.mag.join("A/notes.txt"), b"mine").unwrap();
        b.found();
        b.pass();
        assert_eq!(
            b.files(),
            [
                ("A/C1.MP4".into(), What::CatalogueWrong),
                ("A/C2.MP4".into(), What::ListWrong),
                ("A/notes.txt".into(), What::NotFromCard)
            ]
        );
        assert_eq!(b.copies(), [], "a snapshot is no second copy, and there is nothing to put back");
        assert!(b.ask("auto-a").is_err() && b.whole());
        assert!(b.mag.join("A/notes.txt").is_file(), "named and left");
    }
}
