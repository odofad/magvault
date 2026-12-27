//! What is known of the damaged mags, as the screen and `magvault damaged` say it.

use super::store::{self, Damage, FileDamage, Kind, MagCopy, State, Step, What};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::zmag::zfs;

/// A damaged mag, or one that was mended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damaged {
    pub id: String,
    pub folder: String,
    /// Its display name.
    pub name: String,
    /// How many files came from its card.
    pub all: usize,
    pub damage: Damage,
    pub files: Vec<FileDamage>,
    pub copies: Vec<MagCopy>,
    /// Zmags with a copy that is still to be read whole after the mag was mended.
    pub to_check: Vec<String>,
}

/// What is wrong with the server's own drives; `None`: nothing, or it is not on ZFS.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    pub mags: Vec<Damaged>,
    pub drives: Option<String>,
}

impl View {
    /// The mags to do something about, or that Magvault is busy with.
    pub fn open(&self) -> impl Iterator<Item = &Damaged> {
        self.mags.iter().filter(|m| !m.is_mended())
    }
}

/// Every damaged mag, and the ones mended whose other copies are still to be checked.
///
/// # Errors
/// A database error.
pub fn read(cfg: &Config, db: &Db, names: &crate::mag::names::Names) -> Result<View> {
    let mut v = View::default();
    let rows = store::all(db)?;
    if rows.is_empty() {
        return Ok(v);
    }
    let sizes = crate::mag::store::sizes(db)?;
    let placed = crate::zmag::store::placements(db)?;
    for d in rows {
        let Some(m) = sizes.iter().find(|m| m.id == d.mag_id) else { continue };
        let to_check = placed.iter().filter(|p| p.mag_id == m.id && p.check_asked).map(|p| p.zmag_id.clone());
        v.mags.push(Damaged {
            name: crate::mag::shown::on_screen(names.or_folder(&m.id, &m.folder, None)),
            all: crate::mag::store::files_of(db, &m.id)?.len(),
            files: store::files(db, &m.id)?,
            copies: store::copies(db, &m.id)?,
            to_check: to_check.collect(),
            folder: m.folder.clone(),
            id: m.id.clone(),
            damage: d,
        });
    }
    if v.open().next().is_some() {
        v.drives = own_drives(cfg);
    }
    Ok(v)
}

/// What the pool of the mags says of its drives, in one sentence.
fn own_drives(cfg: &Config) -> Option<String> {
    let dataset = zfs::dataset_at(&cfg.paths.mags).ok()?;
    let status = zfs::status(crate::shared::snapshot_rules::pool_of(&dataset)).ok()?;
    sick(&status)
}

fn sick(s: &zfs::Status) -> Option<String> {
    let bad = |d: &&zfs::Drive| d.state != "ONLINE" || [&d.read, &d.write, &d.cksum].iter().any(|n| *n != "0");
    match s.drives.iter().find(bad) {
        Some(d) => Some(format!("A drive of this server is failing ({}).", d.name)),
        None if s.state != "ONLINE" => Some(format!("This server's drives are not well (pool {}).", s.state)),
        None => None,
    }
}

impl Damaged {
    pub fn is_mended(&self) -> bool {
        self.damage.step == Step::Mended
    }

    /// The files a good copy may take the place of.
    pub fn damaged(&self) -> usize {
        self.files.iter().filter(|f| f.what.damaged()).count()
    }

    /// Those, and the files that are good with a wrong record.
    pub fn to_mend(&self) -> usize {
        self.files.iter().filter(|f| f.what.mendable()).count()
    }

    /// The files whose record is wrong; on a mended mag those whose record was put right.
    pub fn records(&self) -> usize {
        self.files.iter().filter(|f| f.what == What::CatalogueWrong).count()
    }

    /// No file is damaged: only the server's record is wrong.
    pub fn only_records(&self) -> bool {
        self.damaged() == 0 && self.records() > 0
    }

    /// What is known of one of its copies.
    pub fn copy_says(&self, c: &MagCopy) -> String {
        let docked = if c.kind == Kind::Zmag { "docked · " } else { "" };
        let all = self.to_mend();
        let said = match c.state {
            State::Good if self.only_records() => format!("holds the same {}", if all == 1 { "file" } else { "files" }),
            State::Partly if self.only_records() => format!("holds {} of the {all} files the same", c.good),
            State::Bad if self.only_records() => "does not hold the same".into(),
            State::Good => match all {
                1 => "the file is good".into(),
                2 => "both files good".into(),
                n => format!("all {n} files good"),
            },
            State::Partly => format!("{} of {all} files good", c.good),
            State::Bad => "the same files are damaged".into(),
            State::Away if c.checked_at.is_empty() => return "not docked".into(),
            State::Away => return format!("not docked · good on {}", day(&c.checked_at)),
        };
        format!("{docked}{said}")
    }

    fn any(&self, what: What) -> bool {
        self.files.iter().any(|f| f.what == what)
    }

    /// One sentence for the dashboard, without the name: `has 2 damaged files`.
    pub fn says(&self) -> String {
        let d = &self.damage;
        let n = self.damaged();
        match d.step {
            Step::Look if d.percent > 0 => format!("may be damaged; it is being compared, {}%", d.percent),
            Step::Look => "may be damaged; it is compared next".into(),
            Step::Put if n == 0 => "matches its card; the server's record is being put right".into(),
            Step::Put => format!("has {}; the good files are being put back", files(n)),
            Step::Mended if self.to_check.is_empty() => "is mended".into(),
            Step::Mended => {
                format!(
                    "is mended; its copy on {} is still to be checked, when that is docked",
                    self.to_check.join(" and ")
                )
            }
            Step::Looked if n > 0 => format!("has {}", files(n)),
            Step::Looked if !d.error.is_empty() => "could not be compared".into(),
            Step::Looked if self.any(What::CatalogueWrong) => "matches its card; the server's record is wrong".into(),
            Step::Looked if self.any(What::ListWrong) => "matches the server's record; its card's list is wrong".into(),
            Step::Looked if self.files.is_empty() => "is whole after all".into(),
            Step::Looked => format!("holds {} that did not come from its card", n_files(self.files.len())),
        }
    }

    /// The copy to put the files back from: the nearest with all of them, a snapshot before a
    /// docked zmag; after a zmag only when the server's own `drives` are failing, as a snapshot
    /// is on them. Without a whole one, the one with the most.
    pub fn best(&self, drives: Option<&str>) -> Option<&MagCopy> {
        let rank = |c: &&MagCopy| {
            let near = (c.kind == Kind::Snapshot) != drives.is_some();
            (c.state == State::Good, near, c.good)
        };
        // The first of equals: the newest snapshot.
        self.copies.iter().rev().filter(|c| c.good > 0).max_by_key(rank)
    }

    /// The zmags to dock when no good copy is at hand: `zmag-03 or zmag-07`.
    pub fn to_dock(&self) -> String {
        let away = self.copies.iter().filter(|c| c.state == State::Away).map(|c| c.source.as_str());
        away.collect::<Vec<_>>().join(" or ")
    }

    /// May the files be put back now, from some copy?
    pub fn can_mend(&self) -> bool {
        self.damage.step == Step::Looked && self.copies.iter().any(|c| c.good > 0)
    }
}

/// `1 damaged file`, `2 damaged files`.
pub fn files(n: usize) -> String {
    format!("{n} damaged file{}", if n == 1 { "" } else { "s" })
}

/// `1 file`, `2 files`.
pub fn n_files(n: usize) -> String {
    format!("{n} file{}", if n == 1 { "" } else { "s" })
}

impl FileDamage {
    /// As a person reads it: the file's path in the mag; the card's own list by what it is.
    pub fn name(&self) -> String {
        if self.rel == crate::mhl::DIR {
            return "The card's own list".into();
        }
        crate::util::esc(&self.rel)
    }
}

impl MagCopy {
    /// `Snapshot of 25 Dec 2026`; a zmag's name.
    pub fn name(&self) -> String {
        match self.kind {
            Kind::Snapshot => format!("Snapshot of {}", day(&self.taken_at)),
            Kind::Zmag => self.source.clone(),
        }
    }
}

/// `25 Dec 2026` of a stored time.
fn day(iso: &str) -> String {
    crate::time::day_text(iso.get(..10).unwrap_or(iso))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failing_drive_is_said_and_a_healthy_pool_says_nothing() {
        let status = |state: &str, cksum: &str| {
            zfs::parse_status(&format!(
                "  pool: tank\n state: {state}\nconfig:\n\n\tNAME STATE READ WRITE CKSUM\n\ttank {state} 0 0 0\n\t  sda ONLINE 0 0 {cksum}\n\nerrors: No known data errors\n"
            ))
        };
        assert_eq!(sick(&status("ONLINE", "0")), None);
        assert_eq!(sick(&status("ONLINE", "3")).unwrap(), "A drive of this server is failing (sda).");
        assert!(sick(&status("DEGRADED", "0")).unwrap().contains("pool DEGRADED"));
    }

    #[test]
    fn the_nearest_whole_copy_is_the_best_and_a_failing_drive_turns_it_round() {
        let m = super::super::fixtures::damaged();
        assert_eq!(m.best(None).unwrap().source, "auto-1225", "the newest good snapshot");
        assert_eq!(m.best(Some("failing")).unwrap().source, "zmag-03");
        assert_eq!((m.says().as_str(), m.to_dock().as_str()), ("has 2 damaged files", "zmag-07"));
        let mut one = m.clone();
        one.copies.retain(|c| c.state != State::Good);
        assert!(one.best(None).is_none() && !one.can_mend());
    }
}
