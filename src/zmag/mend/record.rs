//! Putting the server's own record of a file right (PLAN.md D66), when the file is good and the
//! record is what is wrong: the file on the server and a copy of it both match the card's own
//! list. No file is touched.

use super::look::{Copies, Lists, Meter, Source};
use super::store::{FileDamage, What};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::hash::hash_file;
use crate::log::Log;
use crate::mag::store::MagSize;

/// Of `files`, the ones with a wrong record that `from` holds as the card's list has them:
/// each gets the size and SHA-256 its file has. Those put right.
///
/// # Errors
/// serve is stopping, a file cannot be read, or a database error; then no record is changed.
pub fn put_right(
    cfg: &Config,
    db: &Db,
    log: &Log,
    (m, from, lists): (&MagSize, &Source, &Lists),
    files: &[FileDamage],
) -> Result<Vec<FileDamage>> {
    let wrong: Vec<FileDamage> = files.iter().filter(|f| f.what == What::CatalogueWrong).cloned().collect();
    if wrong.is_empty() {
        return Ok(wrong);
    }
    let dir = cfg.paths.mags.join(&m.folder);
    let mut meter = Meter::new(db, &m.id, m.size);
    let good: Vec<String> = {
        let mut copies = Copies::new(lists, &wrong, &dir);
        copies.good_in(from, &mut meter)?.into_iter().map(String::from).collect()
    };
    let mut right = Vec::new();
    for rel in &good {
        let h = hash_file(&dir.join(rel), true, &mut |_| !crate::interrupt::requested())?;
        // Read once more: only what matches the card's list now is written down.
        if lists.only_the_record_is_wrong(rel, &h) {
            right.push((rel, h));
        }
    }
    db.transaction(|db| {
        right.iter().try_for_each(|(rel, h)| crate::mag::store::set_file_hash(db, &m.id, rel, h.bytes, &h.sha256))
    })?;
    let said: Vec<String> = right.iter().map(|(rel, h)| format!("{rel}: SHA-256 is now {}", h.sha256)).collect();
    if !said.is_empty() {
        let n = crate::util::count(said.len(), "file");
        let what = format!(
            "{}: the server's record of {n} was wrong and is put right from the card's list; {} holds the same",
            m.folder, from.name
        );
        log.write(crate::log::Level::Warn, "zmag", &what, &said);
    }
    Ok(wrong.into_iter().filter(|f| right.iter().any(|(rel, _)| **rel == f.rel)).collect())
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{Bench, M};
    use super::super::store::{held, Kind, State, Step, What};

    fn record(b: &Bench) -> String {
        let files = crate::mag::store::files_of(&b.s.db, M).unwrap();
        files.into_iter().find(|f| f.rel == "A/C1.MP4").unwrap().sha256
    }

    fn wrong(name: &str) -> (Bench, String) {
        let b = Bench::new(name);
        let right = record(&b);
        b.s.db.execute("UPDATE files SET sha256 = ?1 WHERE relative_path = 'A/C1.MP4'", &["00".into()]).unwrap();
        (b, right)
    }

    #[test]
    fn a_wrong_record_is_put_right_when_a_copy_agrees_with_the_card_and_somebody_says_so() {
        let (b, right) = wrong("mend-record");
        b.at_hand(b.copy(Kind::Zmag, "zmag-01"));
        b.found();
        b.pass();
        assert_eq!(b.files(), [("A/C1.MP4".into(), What::CatalogueWrong)]);
        assert_eq!(b.copies(), [("zmag-01".into(), State::Good, 1)]);
        b.pass();
        assert_eq!((b.row().step, record(&b).as_str()), (Step::Looked, "00"), "nothing before somebody says so");
        assert!(b.ask("zmag-01").unwrap().contains("the server's record of 1 file is put right"));
        b.pass();
        assert_eq!((b.row().step, b.row().put_back, record(&b)), (Step::Mended, 0, right));
        assert!(b.whole() && held(&b.s.db, M).unwrap().is_none());
        assert_eq!(b.files(), [("A/C1.MP4".into(), What::CatalogueWrong)], "what was put right stays known");
    }

    #[test]
    fn with_no_copy_that_agrees_the_record_stays() {
        let (b, _) = wrong("mend-record-alone");
        let z = b.copy(Kind::Zmag, "zmag-01");
        std::fs::write(z.dir.join("A/C1.MP4"), b"0ne").unwrap();
        b.at_hand(z);
        b.found();
        b.pass();
        assert_eq!(b.copies(), [("zmag-01".into(), State::Bad, 0)]);
        assert!(b.ask("zmag-01").unwrap_err().msg().contains("no good copy"));
        assert_eq!(record(&b), "00");
    }

    #[test]
    fn a_zmag_docked_later_does_not_change_a_record_by_itself() {
        let (b, _) = wrong("mend-record-docked");
        let z = b.copy(Kind::Zmag, "zmag-01");
        b.found();
        b.pass();
        assert_eq!(b.copies()[0].1, State::Away);
        b.at_hand(z);
        b.pass();
        b.pass();
        assert_eq!((b.row().step, b.copies()[0].1, record(&b).as_str()), (Step::Looked, State::Good, "00"));
    }
}
