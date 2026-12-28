//! A lost database brought back from the screen (PLAN.md D76, issue 72): is it lost, what
//! there is to bring it back from, and the steps that do it. The words of what is lost and
//! what comes back are here, for the screen (`tui/restore.rs`) to draw.

use super::{mounted, newest_good, run};
use crate::config::Config;
use crate::db::{backups, Db};
use crate::error::{ErrorKind, Result};
use crate::fieldset::Secret;
use crate::log::Log;
use crate::setup::steps::State;
use crate::util::count;
use crate::zmag::zfs::Pool;

/// Why there is no database to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    /// No file, but its folder and what stands beside it are there.
    Gone,
    /// Nothing of its folder is there: rather a drive that is not connected.
    FolderGone,
    /// The file is there and is no whole database.
    Damaged,
}

/// Is the server's database lost? What cannot be told (a folder this account may not look
/// into, a database that is busy) is not: only what is known to be gone is brought back.
pub fn lost(cfg: &Config) -> Option<Lost> {
    let file = cfg.paths.db_file();
    match file.try_exists() {
        Ok(true) => {
            let read = Db::open_readonly(&file).and_then(|db| db.schema_version());
            read.is_err_and(|e| e.kind() == ErrorKind::Integrity).then_some(Lost::Damaged)
        }
        Ok(false) => match std::fs::read_dir(&cfg.paths.db_dir).map(Iterator::count) {
            Ok(1..) => Some(Lost::Gone),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => None,
            _ => Some(Lost::FolderGone),
        },
        Err(_) => None,
    }
}

/// What it would be brought back from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub lost: Lost,
    /// The newest copy that is whole: when it was made (seconds since 1970) and where it is.
    /// None: the mags' cards alone.
    pub copy: Option<(i64, String)>,
}

/// Look for the newest good copy, beside the database and on the zmags that are here.
pub fn offer(cfg: &Config, lost: Lost) -> Offer {
    // What is wrong with the others is said by the restore itself.
    let mut problems = Vec::new();
    let zmags = mounted(&mut problems);
    let copy = newest_good(cfg, &zmags, &mut problems);
    Offer { lost, copy: copy.and_then(|c| Some((c.taken?, place(&c, &zmags)))) }
}

fn place(c: &backups::Copy, zmags: &[Pool]) -> String {
    let on = |z: &&Pool| z.mountpoint.as_ref().is_some_and(|m| c.path.starts_with(m));
    zmags.iter().find(on).map_or("this server".into(), |z| z.name.clone())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Database,
    Server,
    Compare,
}

impl Step {
    pub const ALL: [Step; 3] = [Step::Database, Step::Server, Step::Compare];

    pub fn says(self) -> &'static str {
        match self {
            Step::Database => "The database is brought back",
            Step::Server => "The server is started",
            Step::Compare => "Every mag is compared with its card",
        }
    }
}

/// Do one step; what to say beside it.
///
/// # Errors
/// It did not work: why. [`ErrorKind::Refused`] at [`Step::Server`]: the password.
pub fn step(cfg: &Config, step: Step, by: &str, password: Option<Secret>) -> Result<State> {
    match step {
        Step::Database => {
            let log = Log::new(&cfg.paths.logs);
            log.info("database", &format!("{by} brings the database back"));
            Ok(brought_back(&run(cfg, None, &log)?))
        }
        Step::Server => {
            let (said, _) = crate::zmag::helper::call(&crate::zmag::helper::Op::Start, password);
            said.map(|_| State::Done(String::new()))
        }
        Step::Compare => {
            let reports = crate::reconcile::run(cfg, &[], true, false)?;
            let bad: Vec<&str> =
                reports.iter().filter(|r| !r.integrity.is_empty()).map(|r| r.folder.as_str()).collect();
            let all = count(reports.len(), "mag");
            Ok(match bad.as_slice() {
                [] => State::Done(format!("{all}, all well")),
                some => State::NotYet(format!("{all}; these are not as their card says: {}", few(some))),
            })
        }
    }
}

fn brought_back(r: &super::Restored) -> State {
    let from = match r.from.as_ref().and_then(|c| c.taken) {
        Some(t) => format!("the copy of {}", crate::time::when(t)),
        None => "the mags' cards alone".into(),
    };
    let cards = r.adopted.len() + r.updated.len();
    let newer = if r.from.is_some() && cards > 0 {
        format!(", and {} from newer cards", count(cards, "mag"))
    } else {
        String::new()
    };
    let problems: Vec<&str> = r.problems.iter().map(String::as_str).collect();
    match problems.as_slice() {
        [] => State::Done(format!("from {from}{newer}")),
        some => State::NotYet(format!("It is back, from {from}{newer}. Not all of it could be read: {}", few(some))),
    }
}

/// The first few, and how many more the log names.
fn few(all: &[&str]) -> String {
    const SHOWN: usize = 4;
    let first = all[..all.len().min(SHOWN)].join("; ");
    match all.len().saturating_sub(SHOWN) {
        0 => first,
        more => format!("{first}; and {more} more, which the log names"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::backups::Why;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000c1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000c2";

    #[test]
    fn a_database_is_gone_damaged_or_there_and_a_folder_that_is_gone_is_told_apart() {
        let s = testkit::server("lost-db");
        assert_eq!(lost(&s.cfg), None);
        let file = s.cfg.paths.db_file();
        backups::make(&s.db, &s.cfg.paths.db_dir.join(backups::DIR), Why::Daily, 1_798_000_000).unwrap();
        std::fs::write(&file, vec![b'x'; 8192]).unwrap();
        assert_eq!(lost(&s.cfg), Some(Lost::Damaged));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(lost(&s.cfg), Some(Lost::Gone));
        let o = offer(&s.cfg, Lost::Gone);
        assert_eq!(o.copy, Some((1_798_000_000, "this server".into())));
        std::fs::remove_dir_all(&s.cfg.paths.db_dir).unwrap();
        assert_eq!(lost(&s.cfg), Some(Lost::FolderGone));
        assert_eq!(offer(&s.cfg, Lost::FolderGone).copy, None);
    }

    #[test]
    fn the_steps_bring_it_back_and_compare_every_mag() {
        let s = testkit::server("lost-db-steps");
        testkit::project(&s.db, P, "Field", Kind::Real, Some(25));
        testkit::mag_on_disk(&s, M, P, &[("C1.MP4", b"one")]);
        std::fs::remove_file(s.cfg.paths.db_file()).unwrap();
        let ok = |st: Step| step(&s.cfg, st, "anna", None).unwrap();
        assert_eq!(ok(Step::Database), State::Done("from the mags' cards alone".into()));
        assert_eq!(lost(&s.cfg), None);
        assert_eq!(ok(Step::Compare), State::Done("1 mag, all well".into()));
    }

    #[test]
    fn what_came_back_is_said_and_so_is_what_did_not() {
        let copy = backups::Copy::named(std::path::Path::new("/x/magvault-20261226-031500-day.sqlite"));
        let mut r = super::super::Restored { from: Some(copy), adopted: vec!["a".into()], ..Default::default() };
        let State::Done(says) = brought_back(&r) else { panic!("{r:?}") };
        assert!(
            says.starts_with("from the copy of 26 Dec 2026") && says.ends_with(", and 1 mag from newer cards"),
            "{says}"
        );
        r.problems = (0..6).map(|i| format!("mag {i} has no card")).collect();
        let State::NotYet(says) = brought_back(&r) else { panic!("{r:?}") };
        assert!(says.contains("mag 3 has no card; and 2 more, which the log names"), "{says}");
    }
}
