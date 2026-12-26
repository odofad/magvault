//! The published catalogue (PLAN.md D36, D46; `docs/app-access.md`): a copy of what the
//! database holds of projects, mags, files, clips, proxies, copies and exports, for other
//! programs. They never open the live database.
//!
//! serve's catalogue thread looks every two seconds whether anything changed (SQLite's
//! `data_version`, the lists, the mag folders there) and then builds the file again
//! ([`build`]). It is replaced whole, and only when it would say something new. The general
//! copy is in `event_folder/readers/`; the one with the names of people in
//! `event_folder/library/`. Clients log from the fuller one (PLAN.md D41), so it is put beside
//! the lists they read too, where the gate gives it to them. A server without an event folder publishes none.

pub mod build;
pub mod copy;
mod logging;
pub mod share;

use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::layout;
use crate::log::Log;
use build::{Files, Places, Proxies};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the thread looks for a change.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// The least time between two builds; a big catalogue rests [`REST`] times as long as its
/// build took, so building never takes more than a sixth of the time.
const BUILD_EVERY: Duration = Duration::from_secs(5);
const REST: u32 = 5;
/// A catalogue not updated for this long is a problem in the health file.
const PROBLEM_AFTER_SECS: i64 = 600;

/// Since when builds fail (seconds since 1970), for the health file; 0: they work.
#[derive(Debug, Clone, Default)]
pub struct Failing(Arc<AtomicI64>);

impl Failing {
    fn since(&self, now: i64) {
        // Only the first failure sets it; a build that works clears it.
        let _first = self.0.compare_exchange(0, now, Ordering::SeqCst, Ordering::SeqCst);
    }

    fn clear(&self) {
        self.0.store(0, Ordering::SeqCst);
    }

    /// Is it a problem by `now`?
    pub fn is_problem(&self, now: i64) -> bool {
        let since = self.0.load(Ordering::SeqCst);
        since != 0 && now - since >= PROBLEM_AFTER_SECS
    }
}

/// Where the catalogue goes; `None` without an event folder.
pub fn places(cfg: &Config) -> Option<Places> {
    let root = cfg.paths.event_folder.as_ref()?;
    Some(Places {
        live: cfg.paths.db_file(),
        readers: root.join(layout::READERS),
        library: root.join(layout::LIBRARY),
        clients: layout::CLIENT_ANSWERS.at(cfg),
    })
}

/// The builder between two looks: what the last build saw, and where the proxies are.
struct Builder<'a> {
    cfg: &'a Config,
    db: Db,
    to: Places,
    proxies: Proxies,
    seen: Option<(i64, Files)>,
}

impl<'a> Builder<'a> {
    fn new(cfg: &'a Config, to: Places) -> Result<Builder<'a>> {
        Ok(Builder { cfg, db: Db::open_readonly(&to.live)?, to, proxies: Proxies::default(), seen: None })
    }

    /// Build when something changed since the last build. `Ok(None)`: nothing new to say.
    fn look(&mut self, now: &str) -> Result<Option<i64>> {
        // The number before the content: a change during the build is seen at the next look.
        let state = (self.db.data_version()?, Files::read(self.cfg)?);
        if self.seen.as_ref() == Some(&state) {
            return Ok(None);
        }
        let root = &self.cfg.paths.proxies;
        let made = build::publish(&self.to, &self.db, &state.1, &mut self.proxies, root, now)?;
        self.seen = Some(state);
        Ok(made)
    }
}

/// One build, at once (`serve --once`).
pub fn once(cfg: &Config, log: &Log) {
    let Some(to) = places(cfg) else { return };
    say_where(cfg, &to, log);
    if let Err(e) = Builder::new(cfg, to).and_then(|mut b| b.look(&now())) {
        log.warn("readers", &format!("the catalogue for other programs was not built: {}", e.msg()));
    }
}

/// Write `share.txt`; the catalogue is built whether that works or not.
fn say_where(cfg: &Config, to: &Places, log: &Log) {
    if let Err(e) = share::write(cfg, &to.readers, &to.library) {
        log.warn("readers", &format!("share.txt was not written: {}", e.msg()));
    }
}

/// The running thread; stopped when it goes out of scope.
pub struct Worker {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if self.handle.take().is_some_and(|h| h.join().is_err()) {
            crate::log::dbg("catalogue", "the catalogue thread ended in a panic");
        }
    }
}

/// Start the thread. `None` without an event folder.
pub fn start(cfg: &Config, failing: &Failing) -> Option<Worker> {
    cfg.paths.event_folder.as_ref()?;
    let stop = Arc::new(AtomicBool::new(false));
    let (cfg, s2, failing) = (cfg.clone(), stop.clone(), failing.clone());
    let handle = std::thread::spawn(move || worker(&cfg, &s2, &failing));
    Some(Worker { stop, handle: Some(handle) })
}

fn worker(cfg: &Config, stop: &AtomicBool, failing: &Failing) {
    let log = Log::new(&cfg.paths.logs);
    let Some(to) = places(cfg) else { return };
    log.info("readers", &format!("the catalogue for other programs is in {}", to.readers.display()));
    say_where(cfg, &to, &log);
    let mut builder = None;
    let mut said: Option<String> = None;
    let mut next = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        if Instant::now() >= next {
            let start = Instant::now();
            let made = look(cfg, &mut builder);
            let took = start.elapsed();
            let rest = if matches!(made, Ok(Some(_))) { BUILD_EVERY } else { LOOK_EVERY };
            next = Instant::now() + rest.max(took * REST);
            match made {
                Ok(n) => {
                    if let Some(n) = n {
                        log.debug("readers", &format!("catalogue {n} published in {} ms", took.as_millis()));
                    }
                    failing.clear();
                    if said.take().is_some() {
                        log.info("readers", "the catalogue for other programs is built again");
                    }
                }
                // Said once until the reason changes; the published one stays, tried again.
                Err(e) => {
                    failing.since(crate::time::now_secs());
                    let why = e.into_msg();
                    if said.as_ref() != Some(&why) {
                        log.warn("readers", &format!("the catalogue for other programs was not built: {why}"));
                    }
                    said = Some(why);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn look<'a>(cfg: &'a Config, builder: &mut Option<Builder<'a>>) -> Result<Option<i64>> {
    let b = match (builder.as_mut(), places(cfg)) {
        (Some(b), _) => b,
        (None, Some(to)) => builder.insert(Builder::new(cfg, to)?),
        (None, None) => return Ok(None),
    };
    b.look(&now())
}

fn now() -> String {
    crate::time::iso_utc(crate::time::now_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_in_the_database_or_the_lists_is_seen_and_nothing_else_builds() {
        let s = crate::testkit::server("cat-look");
        let mut b = Builder::new(&s.cfg, places(&s.cfg).unwrap()).unwrap();
        assert_eq!(b.look("t1").unwrap(), Some(1));
        assert_eq!(b.look("t2").unwrap(), None);
        crate::lists::add_location(&s.cfg, "Mara", "anna", "2026-12-23T10:00:00Z").unwrap();
        assert_eq!(b.look("t3").unwrap(), Some(2), "a list is a file, not in the database");
        crate::testkit::project(&s.db, "p1", "Night", crate::projects::Kind::Real, None);
        assert_eq!(b.look("t4").unwrap(), Some(3));
        let mut none = s.cfg.clone();
        none.paths.event_folder = None;
        assert!(places(&none).is_none() && start(&none, &Failing::default()).is_none());
    }

    #[test]
    fn a_share_txt_that_cannot_be_written_does_not_stop_the_catalogue() {
        let s = crate::testkit::server("cat-once");
        let to = places(&s.cfg).unwrap();
        // A folder in the file's place.
        std::fs::create_dir(to.readers.join(share::FILE)).unwrap();
        once(&s.cfg, &s.log);
        assert!(to.readers.join(build::FILE).is_file());
        assert!(crate::testkit::log_text(&s.cfg.paths.logs).contains("share.txt was not written"));
    }

    #[test]
    fn builds_that_fail_for_ten_minutes_are_a_problem_until_one_works() {
        let f = Failing::default();
        assert!(!f.is_problem(10_000));
        f.since(1_000);
        f.since(1_500);
        assert!(!f.is_problem(1_599), "not yet");
        assert!(f.is_problem(1_600), "from the first failure");
        f.clear();
        assert!(!f.is_problem(10_000));
    }
}
