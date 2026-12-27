//! What is known of a damaged mag: the tables `damage`, `damage_files` and `damage_copies`.

use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::Result;
use crate::mag::store::MagStatus;
use std::collections::BTreeSet;

crate::text_enum! {
    /// `damage.step`.
    pub enum Step {
        /// Its files and copies are to be compared.
        Look = "look",
        /// Compared: a person chooses, or a zmag is to be docked.
        Looked = "looked",
        /// The good files are to be put back from `source`.
        Put = "put",
        /// The whole mag checked out after the files were put back.
        Mended = "mended",
    }
}

crate::text_enum! {
    /// `damage_files.what`: what is wrong with a file on the server.
    pub enum What {
        /// It matches neither the catalogue nor the card's own list.
        Differs = "differs",
        Missing = "missing",
        Unreadable = "unreadable",
        /// It matches the card's own list and not the catalogue.
        CatalogueWrong = "catalogue-wrong",
        /// It matches the catalogue and not the card's own list.
        ListWrong = "list-wrong",
        /// It is on neither list.
        NotFromCard = "not-from-card",
    }
}

impl What {
    /// A good copy of it may be put in its place.
    pub fn damaged(self) -> bool {
        matches!(self, What::Differs | What::Missing | What::Unreadable)
    }

    /// Something can be done about it: a good copy put in its place, or its record put right.
    pub fn mendable(self) -> bool {
        self.damaged() || self == What::CatalogueWrong
    }

    /// As the screen says it of a file.
    pub fn says(self) -> &'static str {
        match self {
            What::Differs => "does not match the card",
            What::Missing => "missing",
            What::Unreadable => "cannot be read",
            What::CatalogueWrong => "good; the server's record is wrong",
            What::ListWrong => "good; the card's list is wrong",
            What::NotFromCard => "not from the card; stays here",
        }
    }
}

crate::text_enum! {
    /// `damage_copies.kind`.
    pub enum Kind {
        Snapshot = "snapshot",
        Zmag = "zmag",
    }
}

crate::text_enum! {
    /// `damage_copies.state`: the damaged files in this copy.
    pub enum State {
        /// All of them are good here.
        Good = "good",
        /// Some are.
        Partly = "partly",
        Bad = "bad",
        /// Not docked.
        Away = "away",
    }
}

/// A `damage` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damage {
    pub mag_id: String,
    pub found_at: String,
    pub step: Step,
    pub percent: i64,
    pub looked_at: String,
    pub source: String,
    pub asked_by: String,
    pub put_back: i64,
    pub mended_at: String,
    pub error: String,
}

impl FromRow for Damage {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let or_empty = |col: &str| Ok::<_, crate::error::Error>(r.opt_text(col)?.unwrap_or_default());
        Ok(Damage {
            mag_id: r.text("mag_id")?,
            found_at: r.text("found_at")?,
            step: r.parse("step")?,
            percent: r.int("percent")?,
            looked_at: or_empty("looked_at")?,
            source: or_empty("source")?,
            asked_by: or_empty("asked_by")?,
            put_back: r.int("put_back")?,
            mended_at: or_empty("mended_at")?,
            error: or_empty("error")?,
        })
    }
}

/// A `damage_files` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDamage {
    pub rel: String,
    pub what: What,
}

impl FromRow for FileDamage {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(FileDamage { rel: r.text("relative_path")?, what: r.parse("what")? })
    }
}

/// A `damage_copies` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagCopy {
    pub kind: Kind,
    pub source: String,
    pub state: State,
    pub good: i64,
    pub checked_at: String,
    pub taken_at: String,
}

impl FromRow for MagCopy {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagCopy {
            kind: r.parse("kind")?,
            source: r.text("source")?,
            state: r.parse("state")?,
            good: r.int("good")?,
            checked_at: r.text("checked_at")?,
            taken_at: r.text("taken_at")?,
        })
    }
}

/// Every mag that is damaged or was, the oldest first.
///
/// # Errors
/// A database error.
pub fn all(db: &Db) -> Result<Vec<Damage>> {
    db.query_as(
        "SELECT mag_id, found_at, step, percent, looked_at, source, asked_by, put_back, mended_at, error
           FROM damage ORDER BY found_at, mag_id",
        &[],
    )
}

/// # Errors
/// A database error.
pub fn of(db: &Db, mag: &str) -> Result<Option<Damage>> {
    Ok(all(db)?.into_iter().find(|d| d.mag_id == mag))
}

/// # Errors
/// A database error.
pub fn files(db: &Db, mag: &str) -> Result<Vec<FileDamage>> {
    db.query_as(
        "SELECT relative_path, what FROM damage_files WHERE mag_id = ?1 ORDER BY relative_path <> ?2, relative_path",
        &[mag.into(), crate::mhl::DIR.into()],
    )
}

/// # Errors
/// A database error.
pub fn copies(db: &Db, mag: &str) -> Result<Vec<MagCopy>> {
    db.query_as(
        "SELECT kind, source, state, good, checked_at, taken_at FROM damage_copies WHERE mag_id = ?1 ORDER BY position",
        &[mag.into()],
    )
}

/// The rows follow the list of mags with an integrity problem ([`Db::damaged`]): a new one is
/// to be looked at, one found again later too, and one that checked out by itself goes.
///
/// # Errors
/// A database error.
pub fn follow(db: &Db) -> Result<()> {
    let mags = crate::mag::store::sizes(db)?;
    let known = all(db)?;
    let mut now = BTreeSet::new();
    for (folder, at) in db.damaged()? {
        let online = |m: &&crate::mag::store::MagSize| m.folder == folder && m.status == MagStatus::Online;
        let Some(m) = mags.iter().find(online) else { continue };
        let row = known.iter().find(|d| d.mag_id == m.id);
        // Known since before it was mended: the list is brought up to date a moment later.
        if row.is_none_or(|d| d.step == Step::Mended && at > d.mended_at || d.step == Step::Looked && at > d.found_at) {
            db.execute(
                "INSERT INTO damage(mag_id, found_at, step) VALUES (?1, ?2, 'look')
                   ON CONFLICT(mag_id) DO UPDATE SET found_at = ?2, step = 'look', percent = 0, source = NULL,
                     asked_by = NULL, put_back = 0, mended_at = NULL, error = NULL",
                &[m.id.as_str().into(), at.into()],
            )?;
        }
        now.insert(m.id.clone());
    }
    for d in known.iter().filter(|d| !now.contains(&d.mag_id) && matches!(d.step, Step::Look | Step::Looked)) {
        db.execute("DELETE FROM damage WHERE mag_id = ?1", &[d.mag_id.as_str().into()])?;
    }
    Ok(())
}

/// Why this mag may not be copied, exported or deleted now; `None`: it may. It says so from
/// the moment the damage is known until the files are put back. A file that did not come from
/// the card stands in nothing's way.
///
/// # Errors
/// A database error.
pub fn held(db: &Db, mag: &str) -> Result<Option<&'static str>> {
    let Some(d) = of(db, mag)? else { return Ok(None) };
    let whole = match d.step {
        Step::Mended => true,
        Step::Look | Step::Put => false,
        Step::Looked => d.error.is_empty() && files(db, mag)?.iter().all(|f| f.what == What::NotFromCard),
    };
    Ok((!whole).then_some("it has damaged files on the server; mend it first (the dashboard's Health line)"))
}

/// What a look found, in place of what was known.
///
/// # Errors
/// A database error.
pub fn looked(db: &Db, mag: &str, files: &[FileDamage], copies: &[MagCopy], error: &str, now: &str) -> Result<()> {
    db.transaction(|db| {
        db.execute("DELETE FROM damage_files WHERE mag_id = ?1", &[mag.into()])?;
        for f in files {
            db.execute(
                "INSERT INTO damage_files(mag_id, relative_path, what) VALUES (?1, ?2, ?3)",
                &[mag.into(), f.rel.as_str().into(), f.what.as_str().into()],
            )?;
        }
        set_copies(db, mag, copies)?;
        db.execute(
            "UPDATE damage SET step = 'looked', percent = 0, looked_at = ?2, source = NULL, error = ?3 WHERE mag_id = ?1",
            &[mag.into(), now.into(), (!error.is_empty()).then_some(error).into()],
        )
        .map(drop)
    })
}

/// # Errors
/// A database error.
pub fn set_copies(db: &Db, mag: &str, copies: &[MagCopy]) -> Result<()> {
    db.execute("DELETE FROM damage_copies WHERE mag_id = ?1", &[mag.into()])?;
    for (i, c) in (0i64..).zip(copies) {
        db.execute(
            "INSERT INTO damage_copies(mag_id, position, kind, source, state, good, checked_at, taken_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            &[
                mag.into(),
                i.into(),
                c.kind.as_str().into(),
                c.source.as_str().into(),
                c.state.as_str().into(),
                c.good.into(),
                c.checked_at.as_str().into(),
                c.taken_at.as_str().into(),
            ],
        )?;
    }
    Ok(())
}

/// The next step of a damaged mag: another look (`source` empty), or its files put back.
///
/// # Errors
/// A database error.
pub fn next(db: &Db, mag: &str, step: Step, source: &str, by: &str) -> Result<()> {
    let text = |s: &str| if s.is_empty() { Value::Null } else { s.into() };
    db.execute(
        "UPDATE damage SET step = ?2, percent = 0, source = ?3, asked_by = ?4, error = NULL WHERE mag_id = ?1",
        &[mag.into(), step.as_str().into(), text(source), text(by)],
    )
    .map(drop)
}

/// `n` more files are in place, checked.
///
/// # Errors
/// A database error.
pub fn add_put_back(db: &Db, mag: &str, n: i64) -> Result<()> {
    db.execute("UPDATE damage SET put_back = put_back + ?2 WHERE mag_id = ?1", &[mag.into(), n.into()]).map(drop)
}

/// # Errors
/// A database error.
pub fn mended(db: &Db, mag: &str, source: &str, by: &str, now: &str) -> Result<()> {
    db.execute(
        "UPDATE damage SET step = 'mended', percent = 0, mended_at = ?2, source = ?3, asked_by = ?4, error = NULL
           WHERE mag_id = ?1",
        &[mag.into(), now.into(), source.into(), by.into()],
    )
    .map(drop)
}

/// # Errors
/// A database error.
pub fn set_percent(db: &Db, mag: &str, percent: i64) -> Result<()> {
    db.execute("UPDATE damage SET percent = ?2 WHERE mag_id = ?1", &[mag.into(), percent.into()]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{Bench, M};
    use super::*;

    #[test]
    fn a_file_that_did_not_come_from_the_card_holds_nothing_up() {
        let b = Bench::new("mend-stranger");
        std::fs::write(b.mag.join("A/notes.txt"), b"mine").unwrap();
        b.found();
        b.pass();
        assert_eq!(b.files(), [("A/notes.txt".into(), What::NotFromCard)]);
        assert_eq!(held(&b.s.db, M).unwrap(), None);
    }

    #[test]
    fn a_mag_that_is_whole_after_all_is_let_go() {
        let b = Bench::new("mend-whole");
        b.found();
        b.pass();
        assert_eq!((b.row().step, b.files().len()), (Step::Looked, 0));
        assert_eq!(b.s.db.take_verified().unwrap().len(), 1);
        assert_eq!(held(&b.s.db, M).unwrap(), None);
        b.s.db.set_damaged(&[]).unwrap();
        b.pass();
        assert!(of(&b.s.db, M).unwrap().is_none());
    }
}
