//! serve's own line of life on the pool (`shared::server_record`, PLAN.md D69): who it is,
//! what it holds and the numbers of its accounts, for the day the drives are moved.

use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::shared::server_record::{Record, FILE, GROUPS, USERS};
use crate::time;

const EVERY_SECS: i64 = 3600;

/// What serve remembers between two writes.
#[derive(Default)]
pub struct Writer {
    /// When it is written next (seconds since 1970); 0: at once.
    next: i64,
}

impl Writer {
    /// Once every [`EVERY_SECS`].
    pub fn look(&mut self, cfg: &Config, db: &Db, log: &crate::log::Log) {
        let now = time::now_secs();
        if now >= self.next {
            self.next = now + EVERY_SECS;
            write(cfg, db, log);
        }
    }
}

/// Write it now: at every look, and as serve stops.
pub fn write(cfg: &Config, db: &Db, log: &crate::log::Log) {
    let done = of(cfg, db).and_then(|r| {
        let mode = crate::layout::SHARED_FILE;
        crate::textfile::atomic_write_mode(&cfg.dir.join(FILE), r.render().as_bytes(), mode)
    });
    if let Err(e) = done {
        log.warn(
            "system",
            &format!("{FILE}, which another server reads when the drives are moved, was not written: {}", e.msg()),
        );
    }
}

fn of(cfg: &Config, db: &Db) -> Result<Record> {
    let count = |sql: &str| -> Result<u64> {
        let n = db.query_one(sql, &[])?.and_then(|r| r.first().and_then(crate::db::Value::int));
        Ok(n.unwrap_or_default().unsigned_abs())
    };
    let numbers = |database: &str, names: &[&str]| -> Vec<(String, u32)> {
        names.iter().filter_map(|n| Some((n.to_string(), crate::readers::number(database, n)?))).collect()
    };
    Ok(Record {
        host: crate::util::hostname(),
        seen: time::now_secs(),
        version: env!("CARGO_PKG_VERSION").into(),
        schema: db.schema_version()?,
        mags: count("SELECT COUNT(*) FROM mags")?,
        projects: count("SELECT COUNT(*) FROM projects WHERE kind <> 'unassigned'")?,
        clients: crate::keys::read(&cfg.dir)?.len() as u64,
        users: numbers("passwd", &USERS),
        groups: numbers("group", &GROUPS),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serve_says_who_it_is_and_what_it_holds_once_an_hour() {
        let s = crate::testkit::server("server-record");
        crate::testkit::project(&s.db, "p1", "Field", crate::projects::Kind::Real, None);
        let mut w = Writer::default();
        w.look(&s.cfg, &s.db, &s.log);
        let at = s.cfg.dir.join(FILE);
        let r = Record::parse(&std::fs::read_to_string(&at).unwrap()).unwrap();
        assert_eq!((r.projects, r.mags, r.schema), (1, 0, crate::db::SCHEMA_VERSION));
        assert!(!r.host.is_empty() && r.seen > 0);
        std::fs::remove_file(&at).unwrap();
        w.look(&s.cfg, &s.db, &s.log);
        assert!(!at.exists(), "not before the hour is over");
    }
}
