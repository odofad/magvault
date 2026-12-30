//! What a server keeps everything on, as the dashboard's Storage block says it (PLAN.md D16;
//! docs/mockups/dashboard.md): the pool, the copies of the database, the mags here and cold,
//! the zmags, and what is still to do on a new server. Read without root.

use crate::config::Config;
use crate::db::{backups, Db};
use crate::error::Result;
use crate::mag::store::MagStatus;
use crate::shared::snapshot_rules::{is_auto, parse_conf, pool_of, DB_CONF};
use crate::zmag::store;
use crate::zmag::view::{tabs, Tab};
use crate::zmag::zfs::{self, Pool, Pools};

const HOUR: i64 = 3600;
/// The hourly snapshot of the database is late after two hours, and a problem after a day.
const LATE: i64 = 2 * HOUR;
pub const TOO_OLD: i64 = 25 * HOUR;

/// How old something is against what it should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    Fresh,
    Late,
    TooOld,
}

/// The newest copy of the database.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Copies {
    /// serve's own daily copy.
    pub daily: Option<i64>,
    /// The hourly snapshot, on a server that takes them; within: none yet.
    pub hourly: Option<Option<i64>>,
}

impl Copies {
    pub fn newest(&self) -> Option<i64> {
        self.daily.max(self.hourly.flatten())
    }

    /// Where the snapshots are taken, how old is the newest?
    pub fn age(&self, now: i64) -> Age {
        match self.hourly {
            None => Age::Fresh,
            Some(Some(t)) if now - t <= LATE => Age::Fresh,
            Some(Some(t)) if now - t <= TOO_OLD => Age::Late,
            Some(_) => Age::TooOld,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    /// The pool the mags are on; `None` off ZFS.
    pub pool: Option<Pool>,
    pub copies: Copies,
    pub here: usize,
    pub cold: usize,
    pub zmags: Vec<Tab>,
    /// Mags that do not have their two cold copies yet.
    pub waiting: usize,
    /// How many clients have a key.
    pub clients: usize,
    /// Why no computer can be let in, when sshd would turn them away.
    pub door_shut: Option<String>,
    /// Nobody is this server's administrator.
    pub unled: bool,
    /// What could not be read.
    pub error: Option<String>,
}

/// The pool the mags are on.
pub fn own_pool(cfg: &Config, pools: &Pools) -> Option<Pool> {
    let (dataset, _) = zfs::dataset_of(&cfg.paths.mags)?;
    pools.others.iter().find(|p| p.name == pool_of(&dataset)).cloned()
}

/// When the database was last copied.
///
/// # Errors
/// The copies or the snapshots cannot be listed.
pub fn copies(cfg: &Config) -> Result<Copies> {
    let daily = backups::list(&cfg.paths.db_dir.join(backups::DIR))?.first().and_then(|c| c.taken);
    let conf = match std::fs::read_to_string(DB_CONF) {
        Ok(text) => parse_conf(&text).map_err(crate::error::Error::new)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Copies { daily, hourly: None }),
        Err(e) => return Err(crate::error::Error::new(format!("{DB_CONF} cannot be read: {e}"))),
    };
    let mut newest = None;
    for dataset in &conf {
        let auto = |s: &zfs::Snapshot| s.name.split_once('@').is_some_and(|(_, n)| is_auto(n));
        newest = zfs::own_snapshots(dataset)?.iter().find(|s| auto(s)).map(|s| s.created).max(newest);
    }
    Ok(Copies { daily, hourly: Some(newest) })
}

/// Read it all; what cannot be read is said, never left out.
pub fn read(cfg: &Config) -> View {
    let mut v = View::default();
    let mut errors = Vec::new();
    let pools = match zfs::pools() {
        Ok(p) => p,
        // A server without ZFS has no pools.
        Err(e) if e.kind() == crate::error::ErrorKind::ToolMissing => Pools::default(),
        Err(e) => {
            errors.push(format!("the drives cannot be read: {}", e.msg()));
            Pools::default()
        }
    };
    v.pool = own_pool(cfg, &pools);
    match copies(cfg) {
        Ok(c) => v.copies = c,
        Err(e) => errors.push(e.into_msg()),
    }
    match crate::keys::read(&cfg.dir) {
        Ok(k) => v.clients = k.len(),
        Err(e) => errors.push(e.into_msg()),
    }
    match crate::access::door_shut() {
        Ok(why) => v.door_shut = why,
        Err(e) => errors.push(e.into_msg()),
    }
    v.unled = crate::setup::is_unled();
    if let Err(e) = from_db(cfg, &pools, &mut v) {
        errors.push(e.into_msg());
    }
    v.error = (!errors.is_empty()).then(|| errors.join("; "));
    v
}

fn from_db(cfg: &Config, pools: &Pools, v: &mut View) -> Result<()> {
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    let all = crate::mag::store::sizes(&db)?;
    v.here = all.iter().filter(|m| m.status == MagStatus::Online).count();
    v.cold = all.len() - v.here;
    v.waiting = store::without_two_copies(&db, &crate::time::iso_utc(crate::time::now_secs()))?;
    v.zmags = tabs(&pools.zmags, &store::zmags(&db)?);
    v.zmags.retain(|t| !t.forgotten());
    Ok(())
}

impl View {
    /// What is left to do on a new server, by the admin.
    pub fn to_do(&self) -> Vec<Todo> {
        let mut l = Vec::new();
        if self.error.is_some() {
            return l;
        }
        if let Some(why) = &self.door_shut {
            l.push(Todo::Door(why.clone()));
        }
        if self.unled {
            l.push(Todo::Admin);
        }
        if self.clients == 0 {
            l.push(Todo::Clients);
        }
        if self.zmags.len() < 2 {
            l.push(Todo::Zmags(self.zmags.len()));
        }
        l
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Todo {
    /// The server's sshd turns new computers away: why.
    Door(String),
    /// Nobody is its administrator: Magvault asks when it is opened again.
    Admin,
    /// No computer may send mags yet.
    Clients,
    /// Fewer than the two zmags every mag needs (how many there are).
    Zmags(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_an_hour_old_is_fresh_and_one_of_yesterday_too_old() {
        let c = |hourly| Copies { daily: Some(5), hourly };
        let now = 1_000_000;
        assert_eq!(c(None).age(now), Age::Fresh, "none are taken on this server");
        assert_eq!(c(Some(Some(now - HOUR))).age(now), Age::Fresh);
        assert_eq!(c(Some(Some(now - 3 * HOUR))).age(now), Age::Late);
        assert_eq!(c(Some(Some(now - 26 * HOUR))).age(now), Age::TooOld);
        assert_eq!(c(Some(None)).age(now), Age::TooOld);
        assert_eq!((c(Some(Some(9))).newest(), c(Some(None)).newest()), (Some(9), Some(5)));
    }

    #[test]
    fn a_new_server_has_two_things_to_do_and_then_none() {
        let s = crate::testkit::server("storage-todo");
        let mut v = read(&s.cfg);
        v.error = None;
        assert_eq!(v.to_do(), [Todo::Clients, Todo::Zmags(0)]);
        for id in ["zmag-01", "zmag-02"] {
            store::seen(&s.db, id, crate::zmag::Role::Primary, id, 100, "t0").unwrap();
        }
        v = read(&s.cfg);
        (v.clients, v.error) = (1, None);
        v.door_shut = Some("why".into());
        assert_eq!(v.to_do(), [Todo::Door("why".into())]);
        v.door_shut = None;
        v.unled = true;
        assert_eq!(v.to_do(), [Todo::Admin]);
        v.unled = false;
        assert_eq!((v.zmags.len(), v.to_do()), (2, Vec::new()));
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
