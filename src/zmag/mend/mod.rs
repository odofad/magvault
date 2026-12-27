//! A damaged mag (PLAN.md D66), inside serve's zmag worker. A mag on the list of integrity
//! problems is read whole and compared with both lists of what the card held (`look`), and so
//! are its damaged files in the snapshots and on the docked zmags. The screen then shows
//! which copies are good; when an admin says so, or when the only good copy is docked, the
//! good files are put back (`put`) and the whole mag is read again. One step a pass.

mod keep;
mod look;
mod put;
mod record;
pub mod shown;
pub mod store;

use super::zfs::Pool;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, ErrorKind, Result};
use crate::log::Log;
use crate::mag::store::MagSize;
use crate::time;
use look::{Copies, Lists, Meter, Source};
use std::path::Path;
use store::{Damage, FileDamage, Kind, MagCopy, State, Step, What};

/// Who the files are put back for when a good copy is docked and none was at hand before.
const BY_DOCKING: &str = "docking";

/// The next thing to do for a damaged mag.
pub fn tick(cfg: &Config, db: &Db, log: &Log, pools: &[Pool]) {
    let at_hand = |m: &MagSize| sources(cfg, db, m, pools);
    let done = pass(cfg, db, log, &at_hand);
    keep::follow(cfg, db, log);
    if let Err(e) = done {
        // serve is stopping: the step starts over next time.
        if !crate::interrupt::requested() {
            log.error("zmag", &format!("a damaged mag waits: {}", e.msg()), &[]);
        }
    }
}

/// `mag-mend`: put the good files back from `copy`, a snapshot or a docked zmag the last look
/// found good files in.
///
/// # Errors
/// The mag is not damaged, is being looked at or mended, or nothing good is in that copy.
pub fn ask(db: &Db, m: &MagSize, copy: &str, by: &str) -> Result<String> {
    known(db, m)?;
    let copies = store::copies(db, &m.id)?;
    let Some(c) = copies.iter().find(|c| c.source == copy) else {
        crate::bail!("{copy} is not one of the copies of {}", m.folder);
    };
    match c.state {
        State::Good | State::Partly => {}
        State::Bad => crate::bail!("{copy} has no good copy of the damaged files of {}", m.folder),
        State::Away => crate::bail!("{copy} is not docked; dock it, and Magvault compares its copy"),
    }
    store::next(db, &m.id, Step::Put, copy, by)?;
    if !any_damaged(&store::files(db, &m.id)?) {
        let n = crate::util::count(usize::try_from(c.good).unwrap_or_default(), "file");
        return Ok(format!("{}: the server's record of {n} is put right, then the whole mag is checked", m.folder));
    }
    Ok(format!(
        "{}: {files} to be put back from {copy}, then the whole mag is checked",
        m.folder,
        files = crate::util::count(c.good, "file")
    ))
}

/// `mag-look`: compare the mag's files and its copies again.
///
/// # Errors
/// The mag is not damaged, or is being looked at or mended.
pub fn look_again(db: &Db, m: &MagSize, by: &str) -> Result<String> {
    known(db, m)?;
    store::next(db, &m.id, Step::Look, "", by)?;
    Ok(format!("{}: every file and its copies are compared again", m.folder))
}

/// The mag is damaged and waits for a person.
fn known(db: &Db, m: &MagSize) -> Result<()> {
    match store::of(db, &m.id)?.map(|d| d.step) {
        None | Some(Step::Mended) => crate::bail!("{} has no damaged files that Magvault knows of", m.folder),
        Some(Step::Look) => crate::bail!("the files of {} are being compared; wait for it", m.folder),
        Some(Step::Put) => crate::bail!("the good files of {} are being put back; wait for it", m.folder),
        Some(Step::Looked) => Ok(()),
    }
}

type AtHand<'a> = &'a dyn Fn(&MagSize) -> Result<Vec<Source>>;

fn pass(cfg: &Config, db: &Db, log: &Log, at_hand: AtHand) -> Result<()> {
    store::follow(db)?;
    // Before the reading, which can take hours: the nightly run may come meanwhile.
    keep::follow(cfg, db, log);
    let mags = crate::mag::store::sizes(db)?;
    for d in store::all(db)?.into_iter().filter(|d| d.step != Step::Mended) {
        let Some(m) = mags.iter().find(|m| m.id == d.mag_id) else { continue };
        let acted = match d.step {
            Step::Look => look_at(cfg, db, log, m, &at_hand(m)?).map(|()| true)?,
            Step::Put => put_back(cfg, db, log, m, &d, &at_hand(m)?).map(|()| true)?,
            Step::Looked => docked_now(cfg, db, log, m, at_hand)?,
            Step::Mended => false,
        };
        if acted {
            break;
        }
    }
    Ok(())
}

/// The copies of `m` that can be read now: the snapshots, newest first, then the zmags.
fn sources(cfg: &Config, db: &Db, m: &MagSize, pools: &[Pool]) -> Result<Vec<Source>> {
    let mut out = Vec::new();
    // Not on ZFS, or its tools fail: there are no snapshots to look in.
    let snapshots = super::zfs::dataset_at(&cfg.paths.mags).and_then(|d| super::zfs::own_snapshots(&d));
    if let Err(e) = &snapshots {
        crate::log::dbg("mend", &format!("no snapshots: {}", e.msg()));
    }
    for s in snapshots.unwrap_or_default() {
        let Some((_, name)) = s.name.split_once('@') else { continue };
        let dir = cfg.paths.mags.join(".zfs/snapshot").join(name).join(&m.folder);
        // One from before the mag came holds nothing of it.
        if dir.is_dir() {
            out.push(Source { kind: Kind::Snapshot, name: name.into(), dir, taken_at: time::iso_utc(s.created) });
        }
    }
    for z in super::asks::holders(db, &m.id)? {
        let mount = super::copy::mounted(pools, &z).and_then(|p| p.mountpoint.as_ref());
        if let Some(dir) = mount.and_then(|mount| super::onzmag::folder(mount, Some(&m.folder)).ok()) {
            out.push(Source { kind: Kind::Zmag, name: z, dir, taken_at: String::new() });
        }
    }
    Ok(out)
}

/// The zmags that hold a copy and are not docked, with when that copy was last found right.
fn away(db: &Db, m: &MagSize, sources: &[Source]) -> Result<Vec<MagCopy>> {
    let placed = super::store::placements(db)?;
    let mut out = Vec::new();
    for z in super::asks::holders(db, &m.id)? {
        if sources.iter().any(|s| s.kind == Kind::Zmag && s.name == z) {
            continue;
        }
        let checked = placed.iter().find(|p| p.mag_id == m.id && p.zmag_id == z);
        out.push(MagCopy {
            kind: Kind::Zmag,
            state: State::Away,
            good: 0,
            checked_at: checked.map(|p| p.verified_at.clone()).unwrap_or_default(),
            taken_at: String::new(),
            source: z,
        });
    }
    Ok(out)
}

/// The mag's files on the server, compared with both lists.
fn read_server(cfg: &Config, db: &Db, m: &MagSize, sources: &[Source]) -> Result<(Lists, Vec<FileDamage>)> {
    let dir = cfg.paths.mags.join(&m.folder);
    let (lists, own_list) = Lists::read(db, m, &dir, sources)?;
    let mut files = look::server(&dir, &lists, &mut Meter::new(db, &m.id, m.size))?;
    files.extend(own_list);
    Ok((lists, files))
}

fn any_damaged(files: &[FileDamage]) -> bool {
    files.iter().any(|f| f.what.damaged())
}

/// Look at the whole mag and at its copies, and write down what was found.
fn look_at(cfg: &Config, db: &Db, log: &Log, m: &MagSize, sources: &[Source]) -> Result<()> {
    log.info("zmag", &format!("{}: an integrity problem; every file and its copies are compared", m.folder));
    let (lists, files) = match read_server(cfg, db, m, sources) {
        Err(e) if !crate::interrupt::requested() => {
            return store::looked(db, &m.id, &[], &[], e.msg(), &now());
        }
        other => other?,
    };
    if files.is_empty() {
        return whole_after_all(cfg, db, log, m, &lists);
    }
    let mut copies = Vec::new();
    if files.iter().any(|f| f.what.mendable()) {
        let mut c = Copies::new(&lists, &files, &cfg.paths.mags.join(&m.folder));
        let bytes = lists.size_of(c.want.iter().copied()).saturating_mul(sources.len() as u64);
        copies = c.all(sources, &mut Meter::new(db, &m.id, bytes), &now())?;
        copies.extend(away(db, m, sources)?);
        // With a wrong record it is not known which of a copy's files are.
        if files.iter().all(|f| f.what != What::CatalogueWrong) {
            distrust(db, log, m, &copies)?;
        }
    }
    store::looked(db, &m.id, &files, &copies, "", &now())?;
    let said: Vec<String> = files.iter().map(|f| format!("{}: {}", f.rel, f.what.says())).collect();
    log.error(
        "zmag",
        &format!("{}: {files} not as the card had it", m.folder, files = crate::util::count(files.len(), "file")),
        &said,
    );
    Ok(())
}

/// Every file matches both lists: what was wrong lies elsewhere (its card), or is gone.
fn whole_after_all(cfg: &Config, db: &Db, log: &Log, m: &MagSize, lists: &Lists) -> Result<()> {
    if let Some(why) = look::otherwise_wrong(cfg, db, &m.id)? {
        let added = look::strangers(&cfg.paths.mags.join(&m.folder), lists)?;
        let why = if added.is_empty() { why.as_str() } else { "" };
        return store::looked(db, &m.id, &added, &[], why, &now());
    }
    log.info("zmag", &format!("{}: every file matches the card; nothing is damaged", m.folder));
    remove_aside(&put::aside(&cfg.paths.mags, &m.folder), log);
    db.record_verified(&m.folder, &checked_at())?;
    store::looked(db, &m.id, &[], &[], "", &now())
}

/// A zmag's copy whose files are wrong too no longer counts.
fn distrust(db: &Db, log: &Log, m: &MagSize, copies: &[MagCopy]) -> Result<()> {
    for c in copies.iter().filter(|c| c.kind == Kind::Zmag && matches!(c.state, State::Bad | State::Partly)) {
        super::store::suspect(db, &c.source, Some(&m.id), "has damaged files too")?;
        log.warn("zmag", &format!("{}: its copy of {} has damaged files too and no longer counts", c.source, m.folder));
    }
    Ok(())
}

/// A zmag that was away when the mag was looked at is here now: its copy is compared too, and
/// when it is the first good one, the files are put back from it (the screen said so). Did
/// anything happen?
fn docked_now(cfg: &Config, db: &Db, log: &Log, m: &MagSize, at_hand: AtHand) -> Result<bool> {
    let mut copies = store::copies(db, &m.id)?;
    if !copies.iter().any(|c| c.state == State::Away) {
        return Ok(false);
    }
    let all = at_hand(m)?;
    let here = |c: &MagCopy| all.iter().find(|s| s.kind == Kind::Zmag && s.name == c.source);
    let Some((i, s)) = copies.iter().enumerate().find_map(|(i, c)| match c.state {
        State::Away => here(c).map(|s| (i, s)),
        _ => None,
    }) else {
        return Ok(false);
    };
    let none_before = !copies.iter().any(|c| matches!(c.state, State::Good | State::Partly));
    let files = store::files(db, &m.id)?;
    let dir = cfg.paths.mags.join(&m.folder);
    let (lists, _) = Lists::read(db, m, &dir, &all)?;
    let mut c = Copies::new(&lists, &files, &dir);
    let bytes = lists.size_of(c.want.iter().copied());
    let found = c.look(s, &mut Meter::new(db, &m.id, bytes), &now())?;
    let good = found.state == State::Good;
    if let Some(row) = copies.get_mut(i) {
        *row = found;
    }
    if files.iter().all(|f| f.what != What::CatalogueWrong) {
        distrust(db, log, m, copies.get(i..=i).unwrap_or_default())?;
    }
    db.transaction(|db| store::set_copies(db, &m.id, &copies))?;
    // Files by themselves; a record only when somebody says so.
    if none_before && good && any_damaged(&files) {
        log.info("zmag", &format!("{}: the copy on {} is good; its files are put back from it", m.folder, s.name));
        store::next(db, &m.id, Step::Put, &s.name, BY_DOCKING)?;
    }
    Ok(true)
}

/// Put the good files back from the copy that was chosen, then look at the whole mag again.
fn put_back(cfg: &Config, db: &Db, log: &Log, m: &MagSize, d: &Damage, sources: &[Source]) -> Result<()> {
    let ended = put_from(cfg, db, log, m, d, sources);
    match ended {
        Err(e) if !crate::interrupt::requested() => {
            log.error("zmag", &format!("{}: the good files are not put back: {}", m.folder, e.msg()), &[]);
            // What is known of the files stands; the damaged ones are looked at again.
            store::looked(db, &m.id, &store::files(db, &m.id)?, &store::copies(db, &m.id)?, e.msg(), &now())
        }
        other => other,
    }
}

fn put_from(cfg: &Config, db: &Db, log: &Log, m: &MagSize, d: &Damage, sources: &[Source]) -> Result<()> {
    let Some(from) = sources.iter().find(|s| s.name == d.source) else {
        return Err(Error::with(ErrorKind::NotFound, format!("{} is not here any more", d.source)));
    };
    log.info("zmag", &format!("{}: the good files are put back from {} (by {})", m.folder, from.name, d.asked_by));
    let (lists, files) = if put::aside(&cfg.paths.mags, &m.folder).exists() {
        // Read again: one that a put cut off before had brought is in its place.
        read_server(cfg, db, m, sources)?
    } else {
        let (lists, _) = Lists::read(db, m, &cfg.paths.mags.join(&m.folder), sources)?;
        (lists, store::files(db, &m.id)?)
    };
    if any_damaged(&files) {
        let damaged: Vec<FileDamage> = files.iter().filter(|f| f.what.damaged()).cloned().collect();
        let n = put::put(cfg, &m.folder, from, &damaged, &lists, &mut Meter::new(db, &m.id, m.size))?;
        store::add_put_back(db, &m.id, n as i64)?;
    }
    let records = match d.asked_by.as_str() {
        BY_DOCKING => Vec::new(),
        _ => record::put_right(cfg, db, log, (m, from, &lists), &files)?,
    };
    let (lists, mut left) = read_server(cfg, db, m, sources)?;
    if any_damaged(&left) || left.iter().any(|f| f.what != What::NotFromCard) {
        let mut copies = Copies::new(&lists, &left, &cfg.paths.mags.join(&m.folder)).all(
            sources,
            &mut Meter::new(db, &m.id, m.size),
            &now(),
        )?;
        copies.extend(away(db, m, sources)?);
        return store::looked(db, &m.id, &left, &copies, "", &now());
    }
    // The card is written again if it was gone too. What is wrong with a mag whose files all
    // match can be a file that somebody added while they were read.
    let wrong = look::otherwise_wrong(cfg, db, &m.id)?;
    if let (true, Some(why)) = (left.is_empty(), wrong) {
        left = look::strangers(&cfg.paths.mags.join(&m.folder), &lists)?;
        if left.is_empty() {
            return store::looked(db, &m.id, &[], &[], &why, &now());
        }
    }
    finish(cfg, db, log, m, d, from, (left, records))
}

/// The whole mag matches the card: the damaged files kept aside go, the programs that read
/// the archive are let in to the new ones, and the other copies are checked.
fn finish(
    cfg: &Config,
    db: &Db,
    log: &Log,
    m: &MagSize,
    d: &Damage,
    from: &Source,
    (left, records): (Vec<FileDamage>, Vec<FileDamage>),
) -> Result<()> {
    if left.is_empty() {
        db.record_verified(&m.folder, &checked_at())?;
    }
    remove_aside(&put::aside(&cfg.paths.mags, &m.folder), log);
    crate::readers::let_in(cfg, log, &m.folder);
    // The files whose record was put right stay on the row, for the screen to say so.
    let right = records.len();
    let known = [left, records].concat();
    store::looked(db, &m.id, &known, &store::copies(db, &m.id)?, "", &now())?;
    store::mended(db, &m.id, &from.name, &d.asked_by, &now())?;
    let put = store::of(db, &m.id)?.map_or(0, |d| d.put_back);
    log.info(
        "zmag",
        &format!(
            "{}: {files} put back from {}, {records} put right; the whole mag matches the card",
            m.folder,
            from.name,
            files = crate::util::count(put, "file"),
            records = crate::util::count(right, "record")
        ),
    );
    let fields = [
        ("mag", m.folder.clone()),
        ("mag_id", m.id.clone()),
        ("mag_path", cfg.paths.mags.join(&m.folder).display().to_string()),
        ("files", put.to_string()),
        ("records", right.to_string()),
        ("from", from.name.clone()),
        ("asked_by", d.asked_by.clone()),
    ];
    crate::events::record_or_warn(db, log, crate::events::Event::MagMended, &fields);
    // Every other copy is read whole: at once when its zmag is docked, else when it is.
    for z in super::asks::holders(db, &m.id)? {
        super::store::ask_check(db, &z, std::slice::from_ref(&m.id))?;
    }
    Ok(())
}

fn remove_aside(dir: &Path, log: &Log) {
    if let Err(e) = std::fs::remove_dir_all(dir) {
        if e.kind() != std::io::ErrorKind::NotFound {
            log.warn("zmag", &format!("the damaged files kept in {} are not removed: {e}", dir.display()));
        }
    }
}

/// A second on: one found damaged and checked out in the same second stays on the list, as
/// the order is not known.
fn checked_at() -> String {
    time::iso_utc(time::now_secs() + 1)
}

fn now() -> String {
    time::iso_utc(time::now_secs())
}

/// For the tests: a damaged mag as the screen and the command show it, and a server with a
/// mag to damage.
#[cfg(test)]
pub mod fixtures {
    use super::look::Source;
    use super::shown::Damaged;
    use super::store::{self, Damage, FileDamage, Kind, MagCopy, State, Step, What};
    use super::{ask, pass, put};
    use crate::error::Result;
    use crate::mag::store::MagSize;
    use crate::projects::Kind as Project;
    use crate::testkit;
    use crate::zmag::Role;
    use std::path::{Path, PathBuf};

    pub const MAG: &str = "cce28b9f-0000-4000-8000-0000000000d1";

    /// Two damaged files; a good snapshot under a newer one with the same damage, a docked zmag
    /// and one that is away.
    pub fn damaged() -> Damaged {
        let file = |rel: &str, what| FileDamage { rel: rel.into(), what };
        let copy = |kind, source: &str, state, good, day: &str| MagCopy {
            kind,
            source: source.into(),
            state,
            good,
            checked_at: format!("{day}T01:00:00Z"),
            taken_at: format!("{day}T01:00:00Z"),
        };
        Damaged {
            id: MAG.into(),
            folder: format!("20261126_{MAG}"),
            name: "26 Nov 2026 · Lions At Home · FX6 · Mag 02".into(),
            all: 22,
            damage: Damage {
                mag_id: MAG.into(),
                found_at: "2026-12-27T00:10:00Z".into(),
                step: Step::Looked,
                percent: 0,
                looked_at: "2026-12-27T00:20:00Z".into(),
                source: String::new(),
                asked_by: String::new(),
                put_back: 0,
                mended_at: String::new(),
                error: String::new(),
            },
            files: vec![
                file("PRIVATE/A001C004_261126XY.MXF", What::Differs),
                file("PRIVATE/A001C009_261126XY.MXF", What::Missing),
            ],
            copies: vec![
                copy(Kind::Snapshot, "auto-1226", State::Bad, 0, "2026-12-26"),
                copy(Kind::Snapshot, "auto-1225", State::Good, 2, "2026-12-25"),
                copy(Kind::Zmag, "zmag-03", State::Good, 2, "2026-12-14"),
                copy(Kind::Zmag, "zmag-07", State::Away, 0, "2026-12-02"),
            ],
            to_check: Vec::new(),
        }
    }

    pub const P: &str = "cce28b9f-0000-4000-8000-0000000000f1";
    pub const M: &str = "cce28b9f-0000-4000-8000-0000000000f2";
    pub const FILES: &[(&str, &[u8])] = &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C3.MP4", b"three")];

    /// A server with one whole mag, its card's own list, and what a snapshot and two zmags
    /// (one docked) hold of it.
    pub struct Bench {
        pub s: testkit::Server,
        pub mag: PathBuf,
        docked: std::cell::RefCell<Vec<Source>>,
    }

    pub fn copy_tree(from: &Path, to: &Path) {
        for f in crate::probe::walk(from).unwrap() {
            let t = to.join(&f.rel);
            std::fs::create_dir_all(t.parent().unwrap()).unwrap();
            std::fs::copy(&f.abs, &t).unwrap();
        }
    }

    impl Bench {
        pub fn new(name: &str) -> Bench {
            let s = testkit::server(name);
            testkit::project(&s.db, P, "Bamba", Project::Real, Some(25));
            let mag = testkit::mag_on_disk(&s, M, P, FILES);
            Bench { s, mag, docked: Default::default() }
        }

        /// A copy of the mag as it is now.
        pub fn copy(&self, kind: Kind, name: &str) -> Source {
            let dir = self.s.root.join("copies").join(name);
            copy_tree(&self.mag, &dir);
            if kind == Kind::Zmag {
                crate::zmag::store::seen(&self.s.db, name, Role::Primary, name, 100, "t0").unwrap();
                crate::zmag::store::placement_copying(&self.s.db, name, M, name).unwrap();
                crate::zmag::store::placement_complete(&self.s.db, M, name, "t0").unwrap();
            }
            Source { kind, name: name.into(), dir, taken_at: "2026-12-25T02:00:00Z".into() }
        }

        pub fn at_hand(&self, s: Source) {
            self.docked.borrow_mut().push(s);
        }

        pub fn damage(&self, rel: &str, bytes: &[u8]) {
            std::fs::write(self.mag.join(rel), bytes).unwrap();
        }

        pub fn found(&self) {
            self.s.db.set_damaged(&[(testkit::folder(M), "2026-12-27T00:10:00Z".into())]).unwrap();
        }

        pub fn pass(&self) {
            pass(&self.s.cfg, &self.s.db, &self.s.log, &|_: &MagSize| Ok(self.docked.borrow().clone())).unwrap();
        }

        pub fn row(&self) -> Damage {
            store::of(&self.s.db, M).unwrap().unwrap()
        }

        pub fn files(&self) -> Vec<(String, What)> {
            store::files(&self.s.db, M).unwrap().into_iter().map(|f| (f.rel, f.what)).collect()
        }

        pub fn copies(&self) -> Vec<(String, State, i64)> {
            store::copies(&self.s.db, M).unwrap().into_iter().map(|c| (c.source, c.state, c.good)).collect()
        }

        pub fn mag_size(&self) -> MagSize {
            crate::mag::store::sizes(&self.s.db).unwrap().remove(0)
        }

        pub fn ask(&self, copy: &str) -> Result<String> {
            ask(&self.s.db, &self.mag_size(), copy, "anna")
        }

        pub fn whole(&self) -> bool {
            FILES.iter().all(|(rel, b)| std::fs::read(self.mag.join(rel)).is_ok_and(|x| x == *b))
        }

        pub fn aside(&self) -> PathBuf {
            put::aside(&self.s.cfg.paths.mags, &testkit::folder(M))
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            // ignore: test scratch
            let _ = std::fs::remove_dir_all(&self.s.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{Bench, M};
    use super::*;
    use crate::testkit;

    #[test]
    fn a_damaged_and_a_missing_file_come_back_from_a_snapshot_and_the_rest_is_left_alone() {
        let b = Bench::new("mend-snapshot");
        b.at_hand(b.copy(Kind::Snapshot, "auto-a"));
        b.copy(Kind::Zmag, "zmag-07");
        b.damage("A/C1.MP4", b"0ne");
        std::fs::remove_file(b.mag.join("A/C3.MP4")).unwrap();
        b.found();
        b.pass();
        assert_eq!(b.files(), [("A/C1.MP4".into(), What::Differs), ("A/C3.MP4".into(), What::Missing)]);
        assert_eq!(b.copies(), [("auto-a".into(), State::Good, 2), ("zmag-07".into(), State::Away, 0)]);
        assert!(store::held(&b.s.db, M).unwrap().is_some());
        // Nothing happens before somebody says so.
        b.pass();
        assert_eq!((b.row().step, b.whole()), (Step::Looked, false));
        assert!(b.ask("zmag-07").unwrap_err().msg().contains("not docked"));
        assert!(b.ask("zmag-09").unwrap_err().msg().contains("not one of the copies"));
        assert!(b.ask("auto-a").unwrap().contains("2 files to be put back from auto-a"));
        assert!(b.ask("auto-a").unwrap_err().msg().contains("being put back"));
        let untouched = std::fs::metadata(b.mag.join("A/C2.MP4")).unwrap().modified().unwrap();
        b.pass();
        let d = b.row();
        assert_eq!((d.step, d.put_back, d.source.as_str(), d.asked_by.as_str()), (Step::Mended, 2, "auto-a", "anna"));
        assert!(b.whole() && !b.aside().exists(), "nothing is left beside the mags");
        assert_eq!(std::fs::metadata(b.mag.join("A/C2.MP4")).unwrap().modified().unwrap(), untouched);
        assert_eq!(store::held(&b.s.db, M).unwrap(), None);
        assert_eq!(b.s.db.take_verified().unwrap().len(), 1, "Health lets go of it");
        assert!(super::super::store::placements(&b.s.db).unwrap()[0].check_asked, "the zmag's copy is checked next");
        // The list still has it for a moment; it is not looked at again for that.
        b.pass();
        assert_eq!(b.row().step, Step::Mended);
        // Damaged once more: from the start.
        b.s.db.set_damaged(&[(testkit::folder(M), "2099-01-01T00:00:00Z".into())]).unwrap();
        b.pass();
        assert_eq!((b.row().step, b.row().put_back), (Step::Looked, 0));
    }

    #[test]
    fn a_zmag_that_is_docked_later_mends_the_mag_by_itself() {
        let b = Bench::new("mend-docked");
        let z = b.copy(Kind::Zmag, "zmag-03");
        b.damage("A/C1.MP4", b"0ne");
        // The card's own list is gone too: the copy's takes its place.
        std::fs::remove_dir_all(b.mag.join("ascmhl")).unwrap();
        b.found();
        b.pass();
        assert_eq!(b.copies(), [("zmag-03".into(), State::Away, 0)]);
        b.at_hand(z);
        b.pass();
        assert_eq!((b.row().step, b.copies()), (Step::Put, vec![("zmag-03".to_string(), State::Good, 2)]));
        b.pass();
        assert_eq!((b.row().step, b.row().asked_by.as_str(), b.whole()), (Step::Mended, BY_DOCKING, true));
        assert!(crate::mhl::read(&b.mag).is_ok(), "its list is back too");
    }

    #[test]
    fn a_file_added_while_the_mag_was_read_is_named_and_stops_nothing() {
        let b = Bench::new("mend-added");
        b.found();
        b.pass();
        std::fs::write(b.mag.join("A/notes.txt"), b"mine").unwrap();
        let m = b.mag_size();
        let (lists, _) = Lists::read(&b.s.db, &m, &b.mag, &[]).unwrap();
        whole_after_all(&b.s.cfg, &b.s.db, &b.s.log, &m, &lists).unwrap();
        assert_eq!((b.files(), b.row().error), (vec![("A/notes.txt".into(), What::NotFromCard)], String::new()));
        assert_eq!(store::held(&b.s.db, M).unwrap(), None);
    }

    #[test]
    fn a_whole_folder_that_is_gone_comes_back() {
        let b = Bench::new("mend-folder");
        b.at_hand(b.copy(Kind::Snapshot, "auto-a"));
        std::fs::remove_dir_all(&b.mag).unwrap();
        b.found();
        b.pass();
        assert_eq!(b.copies(), [("auto-a".into(), State::Good, 4)], "three files and the list");
        b.ask("auto-a").unwrap();
        b.pass();
        assert_eq!((b.row().step, b.whole()), (Step::Mended, true), "{}", b.row().error);
        assert!(b.mag.join("magcard.txt").is_file(), "its card is written again");
    }
}
