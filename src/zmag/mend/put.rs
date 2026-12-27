//! Putting the good files back (PLAN.md D66). Beside the mags, in `mags/.mending-<folder>`:
//! `new/` takes the good files, which are written out to the drive, read back and compared
//! with both lists; only then does the damaged file go to `damaged/` and the new one get its
//! name. Nothing is deleted before the whole mag has checked out, and a put that was cut off
//! goes on: a file in its place already is good and no longer on the list.

use super::look::{Copies, Lists, Meter, Source};
use super::store::{FileDamage, Kind};
use crate::config::Config;
use crate::error::{Context, Result};
use std::path::{Path, PathBuf};

/// Where the files of `folder` are kept aside.
pub fn aside(mags: &Path, folder: &str) -> PathBuf {
    mags.join(format!(".mending-{folder}"))
}

/// Put back what is damaged and good in `from`; how many files that were.
///
/// # Errors
/// No room, a copy that did not work, or a file that could not be moved: those not in place
/// yet are still the ones the server had.
pub fn put(
    cfg: &Config,
    folder: &str,
    from: &Source,
    damaged: &[FileDamage],
    lists: &Lists,
    meter: &mut Meter,
) -> Result<usize> {
    let (mag, aside) = (cfg.paths.mags.join(folder), aside(&cfg.paths.mags, folder));
    let new = aside.join("new");
    if new.exists() {
        std::fs::remove_dir_all(&new).ctx("a copy that was cut off cannot be removed")?;
    }
    let mut copies = Copies::new(lists, damaged, &mag);
    let need = lists.size_of(copies.want.iter().copied());
    let free = crate::util::free_bytes(&cfg.paths.mags).ctx("the free space cannot be read")?;
    if free <= need {
        crate::bail!("not enough space: {} needed, {} free", crate::util::human(need), crate::util::human(free));
    }
    std::fs::create_dir_all(&new).ctx(format!("cannot create {}", new.display()))?;
    crate::ingest::seal::close(&aside)?;
    bring(cfg, from, &copies.want, &new)?;
    crate::sys::flush_file_system(&new).ctx("cannot write the files out to the drive")?;
    // Read back from the drive, as a copy of its own.
    let brought = Source { kind: Kind::Zmag, name: from.name.clone(), dir: new.clone(), taken_at: String::new() };
    let good = copies.good_in(&brought, meter)?;
    if good.is_empty() {
        crate::bail!("no file from {} was good after it was copied", from.name);
    }
    if !mag.is_dir() {
        std::fs::create_dir(&mag).ctx(format!("cannot create {}", mag.display()))?;
        crate::ingest::seal::close(&mag)?;
    }
    for rel in &good {
        change_places(&mag, &new, &aside.join("damaged"), rel)?;
    }
    Ok(good.len())
}

/// Copy these files (or the whole hash list) from `from` into `new`; one that is not there or
/// cannot be read is left out.
fn bring(cfg: &Config, from: &Source, want: &[&str], new: &Path) -> Result<()> {
    let there = crate::probe::walk(&from.dir).ctx(format!("cannot list the mag in {}", from.name))?;
    let of = |rel: &str| want.iter().any(|w| rel == *w || (*w == crate::mhl::DIR && rel.starts_with("ascmhl/")));
    let rels: Vec<&str> = there.iter().map(|f| f.rel.as_str()).filter(|r| of(r)).collect();
    if rels.is_empty() {
        crate::bail!("{} has none of the damaged files", from.name);
    }
    let list = cfg.paths.incoming.join(format!(".mend-{}.list", crate::util::uuid_v4()?));
    let ui = crate::zmag::copy::Progress::new(&cfg.paths.db_file(), None);
    let copied = crate::ingest::rsync_copy(&from.dir, &rels, new, &list, &ui);
    // Only the list of files.
    let _ = std::fs::remove_file(&list);
    crate::interrupt::check()?;
    // One file that cannot be read does not keep the others from it: what did arrive is
    // checked next, and what did not is still on the list.
    if let Err(e) = copied {
        crate::log::dbg("mend", &format!("copying from {}: {}", from.name, e.msg()));
    }
    Ok(())
}

/// The damaged `rel` aside, the new one in its place.
fn change_places(mag: &Path, new: &Path, damaged: &Path, rel: &str) -> Result<()> {
    let (place, good) = (mag.join(rel), new.join(rel));
    let parent = |p: &Path| p.parent().map(Path::to_path_buf).unwrap_or_default();
    if std::fs::symlink_metadata(&place).is_ok() {
        // One kept from an earlier try stays too.
        let mut kept = damaged.join(rel);
        let mut n = 1;
        while std::fs::symlink_metadata(&kept).is_ok() {
            n += 1;
            kept = damaged.join(format!("{rel}.{n}"));
        }
        std::fs::create_dir_all(parent(&kept)).ctx("cannot keep the damaged file aside")?;
        std::fs::rename(&place, &kept).ctx(format!("cannot move the damaged {rel} aside"))?;
        crate::textfile::sync_dir(&parent(&kept));
    }
    std::fs::create_dir_all(parent(&place)).ctx(format!("cannot create the folder of {rel}"))?;
    std::fs::rename(&good, &place).ctx(format!("cannot put {rel} in its place"))?;
    crate::textfile::sync_dir(&parent(&place));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{Bench, FILES};
    use super::super::look_again;
    use super::super::store::{Kind, State, Step, What};

    #[test]
    fn half_a_copy_puts_back_what_it_has_and_the_rest_comes_from_another() {
        let b = Bench::new("mend-partly");
        let (one, two) = (b.copy(Kind::Snapshot, "auto-b"), b.copy(Kind::Zmag, "zmag-01"));
        std::fs::write(one.dir.join("A/C1.MP4"), b"0ne").unwrap();
        b.at_hand(one);
        b.at_hand(two);
        b.damage("A/C1.MP4", b"0n0");
        b.damage("A/C2.MP4", b"tw0");
        b.found();
        b.pass();
        assert_eq!(b.copies(), [("auto-b".into(), State::Partly, 1), ("zmag-01".into(), State::Good, 2)]);
        b.ask("auto-b").unwrap();
        b.pass();
        assert_eq!((b.row().step, b.files()), (Step::Looked, vec![("A/C1.MP4".to_string(), What::Differs)]));
        assert!(b.aside().join("damaged/A/C2.MP4").is_file(), "kept until the whole mag checks out");
        b.ask("zmag-01").unwrap();
        b.pass();
        assert_eq!((b.row().step, b.row().put_back, b.whole()), (Step::Mended, 2, true));
        assert!(!b.aside().exists());
    }

    #[test]
    fn a_put_that_fails_or_was_cut_off_loses_nothing() {
        let b = Bench::new("mend-again");
        let s = b.copy(Kind::Snapshot, "auto-a");
        b.at_hand(s.clone());
        b.damage("A/C1.MP4", b"0ne");
        b.damage("A/C2.MP4", b"tw0");
        b.found();
        b.pass();
        b.ask("auto-a").unwrap();
        // The copy went bad since the look: the damaged file stays where it is.
        std::fs::write(s.dir.join("A/C1.MP4"), b"xxx").unwrap();
        std::fs::write(s.dir.join("A/C2.MP4"), b"xxx").unwrap();
        b.pass();
        assert_eq!(b.row().step, Step::Looked);
        assert!(b.row().error.contains("no file from auto-a was good"), "{}", b.row().error);
        assert_eq!(std::fs::read(b.mag.join("A/C1.MP4")).unwrap(), b"0ne");
        // Cut off after the first file was in its place: the rest follows.
        for (rel, bytes) in FILES {
            std::fs::write(s.dir.join(rel), bytes).unwrap();
        }
        look_again(&b.s.db, &b.mag_size(), "anna").unwrap();
        b.pass();
        b.ask("auto-a").unwrap();
        std::fs::create_dir_all(b.aside().join("damaged/A")).unwrap();
        std::fs::create_dir_all(b.aside().join("new/A")).unwrap();
        std::fs::rename(b.mag.join("A/C1.MP4"), b.aside().join("damaged/A/C1.MP4")).unwrap();
        std::fs::write(b.aside().join("new/A/C2.MP4"), b"t").unwrap();
        b.pass();
        assert_eq!((b.row().step, b.whole()), (Step::Mended, true), "{}", b.row().error);
    }
}
