//! The health file for outside monitors (PLAN.md D34): is anything wrong in Magvault right
//! now. serve is the one judge. Every [`EVERY_SECS`] it rewrites `/run/magvault/health`
//! (`app-health/1`, Vitalstatistix `docs/app-health.md`), even when nothing changed: the
//! file's age is how a reader knows serve is alive. Readers: `magvault status --check`, the
//! gate's `health` request, the dashboard and stix. A file missing or older than
//! [`MAX_AGE_SECS`] reads as [`NOT_RUNNING`].
//!
//! Problem lines are plain ASCII, at most [`MAX_LINE`] characters, the broken thing first,
//! and the same problem gives the same line every time: no times, counts or percentages.

use crate::config::Config;
use crate::db::Db;
use crate::error::{ErrorKind, Result};
use crate::log::Log;
use crate::storage::{Age, Copies};
use crate::time;
use crate::zmag::zfs::{Pool, Pools};
use std::path::{Path, PathBuf};

/// The line of a database without an hourly snapshot for a day.
pub const DATABASE_SNAPSHOT_OLD: &str = "db snapshot too old";

/// The format, owned by Vitalstatistix and shared by every app it watches.
pub const FORMAT: &str = "app-health/1";
/// Where serve writes it; serve's unit creates the folder (`RuntimeDirectory=magvault`).
pub const DEFAULT_PATH: &str = "/run/magvault/health";
/// Another path for the file (tests, a serve run by hand). Never read by the gate.
pub const PATH_ENV: &str = "MAGVAULT_HEALTH_FILE";
/// A file older than this reads as serve not running.
pub const MAX_AGE_SECS: i64 = 300;
/// What a reader says for a file that is missing or too old.
pub const NOT_RUNNING: &str = "serve not running";
const EVERY_SECS: i64 = 60;
const MAX_PROBLEMS: usize = 5;
const MAX_LINE: usize = 120;
/// A failed encode counts this long unless it is tried again first. A failed copy counts
/// until it is made: a proxy can be made again, a lost mag cannot.
const FAILED_DAYS: i64 = 7;
/// How old the newest copy of the database may be.
const COPY_DAYS: i64 = 3;
/// A mag has its two zmag copies this long after its ingest, or it is a problem.
const COPIED_DAYS: i64 = 7;

/// The health file's path: [`PATH_ENV`] when set, else [`DEFAULT_PATH`].
pub fn path() -> PathBuf {
    std::env::var_os(PATH_ENV).filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(DEFAULT_PATH), PathBuf::from)
}

/// How serious a problem is: lower first in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// Serve not running, or what it must read cannot be read (the database, the file).
    NotRead,
    RootMissing,
    Integrity,
    Shared,
    Pool,
    Drive,
    /// The database has no copy of the last days (PLAN.md D62).
    DatabaseCopy,
    /// No hourly snapshot of it for a day (PLAN.md D16).
    DatabaseSnapshot,
    Suspect,
    CopyFailed,
    /// Mags that never got their two zmag copies.
    TooFewCopies,
    EncodeFailed,
    Catalogue,
    /// A program closed its folder in the inbox to serve.
    Inbox,
}

/// One problem: its rank and its line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    pub rank: Rank,
    pub line: String,
}

impl Problem {
    pub fn new(rank: Rank, line: &str) -> Problem {
        Problem { rank, line: clean(line) }
    }
}

/// A line as the format wants it: printable ASCII (anything else becomes `?`), one line,
/// at most [`MAX_LINE`] characters.
pub fn clean(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| match c {
            ' '..='~' => c,
            c if c.is_control() => ' ',
            _ => '?',
        })
        .collect();
    t.trim().chars().take(MAX_LINE).collect::<String>().trim_end().to_string()
}

/// The file's text: the format, the time, the state and at most [`MAX_PROBLEMS`] problem
/// lines, most serious first, each once.
pub fn render(at: &str, problems: &[Problem]) -> String {
    let mut p = problems.to_vec();
    p.sort();
    let mut lines: Vec<String> = Vec::new();
    for x in p {
        if !lines.contains(&x.line) && !x.line.is_empty() {
            lines.push(x.line);
        }
    }
    lines.truncate(MAX_PROBLEMS);
    let state = if lines.is_empty() { "ok" } else { "problem" };
    let mut s = format!("format: {FORMAT}\nat: {at}\nstate: {state}\n");
    for l in lines {
        s.push_str(&format!("problem: {l}\n"));
    }
    s
}

/// serve's writer of the health file, and what it remembers between writes.
#[derive(Default)]
pub struct Writer {
    /// When the file is written next (seconds since 1970); 0: at once.
    next: i64,
    /// Mags with an integrity problem seen as a `problem` event (D29), with when. Kept in the
    /// database too, so a restart of serve does not forget them; `None` until read from there.
    integrity: Option<Vec<(i64, String)>>,
    /// Seen while the list could not be read: added to it as soon as it can.
    waiting: Vec<(i64, String)>,
    /// The database does not have the newest list yet.
    unsaved: bool,
    /// Since when the catalogue for other programs is not built (PLAN.md D36).
    pub catalogue: crate::catalogue::Failing,
    /// The last write error, logged once until writing works again.
    failing: Option<String>,
}

impl Writer {
    /// The `problem` events serve has just published (their `at` and body).
    pub fn notice(&mut self, db: &Db, log: &Log, events: Vec<(String, String)>) {
        for (at, body) in events {
            let kv = crate::textfile::parse_config(&body);
            let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
            let mag = get("mag");
            if get("kind") != crate::events::Problem::Integrity.as_str() || mag.is_empty() {
                continue;
            }
            self.waiting.push((time::parse_iso(&at).unwrap_or_else(time::now_secs), mag));
        }
        let Some(before) = self.known(db, log) else { return };
        let mut now = before.clone();
        for (at, mag) in std::mem::take(&mut self.waiting) {
            now.retain(|(_, m)| *m != mag);
            now.push((at, mag));
        }
        self.remember(db, log, &before, now);
    }

    /// The mags with an integrity problem, read from the database the first time. `None`: it
    /// cannot be read, so nothing may be kept or written in its place.
    fn known(&mut self, db: &Db, log: &Log) -> Option<Vec<(i64, String)>> {
        if self.integrity.is_none() {
            match db.damaged() {
                Ok(v) => {
                    let seen = |(mag, at): (String, String)| (time::parse_iso(&at).unwrap_or(0), mag);
                    self.integrity = Some(v.into_iter().map(seen).collect());
                }
                Err(e) => log.warn("health", &format!("cannot read which mags are damaged: {}", e.msg())),
            }
        }
        self.integrity.clone()
    }

    /// `now` in place of `before`, in the database too when it changed.
    fn remember(&mut self, db: &Db, log: &Log, before: &[(i64, String)], now: Vec<(i64, String)>) {
        if now != before || self.unsaved {
            let rows: Vec<(String, String)> = now.iter().map(|(t, m)| (m.clone(), time::iso_utc(*t))).collect();
            let saved = db.set_damaged(&rows);
            self.unsaved = saved.is_err();
            if let Err(e) = saved {
                log.warn("health", &format!("which mags are damaged is lost at a restart: {}", e.msg()));
            }
        }
        self.integrity = Some(now);
    }

    /// A mag has no integrity problem any more when a later reconcile found every hash right,
    /// or when it is not on the server: its folder gone, and the database not missing it.
    /// Times are whole seconds: in the same second the order is not known, so the problem stays.
    fn forgive(&mut self, cfg: &Config, db: &Db, log: &Log) {
        let Some(before) = self.known(db, log) else { return };
        let mut now = before.clone();
        match db.take_verified() {
            Ok(verified) => {
                for (folder, at) in verified {
                    let at = time::parse_iso(&at).unwrap_or(0);
                    let had = now.len();
                    now.retain(|(when, m)| *m != folder || *when >= at);
                    if now.len() < had {
                        log.info("health", &format!("{folder} checks out again: every hash is right"));
                    }
                }
            }
            Err(e) => log.warn("health", &format!("cannot read which mags check out again: {}", e.msg())),
        }
        // Without the mags folder (not mounted) nothing is known to be gone.
        if cfg.paths.mags.is_dir() {
            if let Ok(mags) = crate::mag::store::sizes(db) {
                let online =
                    |f: &str| mags.iter().any(|m| m.folder == f && m.status == crate::mag::store::MagStatus::Online);
                now.retain(|(_, m)| online(m) || cfg.paths.mags.join(m).exists());
            }
        }
        self.remember(db, log, &before, now);
    }

    /// A line for each damaged mag, and one when the list of them cannot be read.
    fn damaged(&mut self, db: &Db, log: &Log) -> Vec<Problem> {
        let known = self.known(db, log);
        let unread = known.is_none().then(|| Problem::new(Rank::NotRead, "list of damaged mags not read"));
        let mags = known.into_iter().flatten().chain(self.waiting.iter().cloned());
        unread.into_iter().chain(mags.map(|(_, m)| Problem::new(Rank::Integrity, &in_mag(&m)))).collect()
    }

    /// Once every [`EVERY_SECS`]: judge and write the file.
    pub fn tick(&mut self, cfg: &Config, db: &Db, log: &Log) {
        let now = time::now_secs();
        if now < self.next {
            return;
        }
        self.next = now + EVERY_SECS;
        // What waited for the list to be readable goes in first.
        self.notice(db, log, Vec::new());
        self.forgive(cfg, db, log);
        let mut problems = judge(cfg, db, now);
        problems.extend(self.damaged(db, log));
        if self.catalogue.is_problem(now) {
            problems.push(Problem::new(Rank::Catalogue, "catalogue not updating"));
        }
        let file = path();
        match write(&file, &render(&time::iso_utc(now), &problems)) {
            Ok(()) => {
                if self.failing.take().is_some() {
                    log.info("health", &format!("the health file is written to {} again", file.display()));
                }
            }
            Err(e) => {
                let msg = format!("health file not written: {}", e.msg());
                if self.failing.as_deref() != Some(msg.as_str()) {
                    log.warn("health", &msg);
                    self.failing = Some(msg);
                }
            }
        }
    }
}

/// How the line of a damaged mag begins.
pub const IN_MAG: &str = "integrity problem in mag ";

/// The line for a mag with an integrity problem, as the file has it.
pub fn in_mag(folder: &str) -> String {
    clean(&format!("{IN_MAG}{folder}"))
}

/// Everything serve judges at this moment (the integrity problems it remembers aside).
fn judge(cfg: &Config, db: &Db, now: i64) -> Vec<Problem> {
    let mut p = missing_roots(cfg);
    p.extend(shared_datasets(cfg));
    p.extend(sick_pools(crate::zmag::zfs::pools(), |pools| crate::storage::own_pool(cfg, pools)));
    for name in crate::projects::askers::closed_to_serve(cfg) {
        p.push(Problem::new(Rank::Inbox, &format!("inbox of {name} closed to serve")));
    }
    p.extend(old_copy(cfg, now));
    p.extend(old_snapshot(crate::storage::copies(cfg), now));
    p.extend(from_db(db, now));
    p
}

/// The zmags, and the server's own pool, that are not well, or that ZFS did not answer: a pool sick enough to make
/// `zpool` fail is never "nothing wrong". A server without ZFS has no pools.
fn sick_pools(read: Result<Pools>, own: impl Fn(&Pools) -> Option<Pool>) -> Vec<Problem> {
    match read {
        Ok(pools) => {
            let server = own(&pools).filter(|p| p.health != "ONLINE");
            let server = server.map(|p| Problem::new(Rank::Pool, &format!("server pool {} {}", p.name, p.health)));
            let sick = pools.zmags.iter().filter(|z| z.health != "ONLINE");
            let sick = sick.map(|z| Problem::new(Rank::Pool, &format!("{} pool {}", z.name, z.health)));
            server.into_iter().chain(sick).collect()
        }
        Err(e) if e.kind() == ErrorKind::ToolMissing => Vec::new(),
        Err(_) => vec![Problem::new(Rank::NotRead, "zfs pools not read")],
    }
}

/// serve copies the database every day; no copy of the last [`COPY_DAYS`] days is a problem
/// (a full disk, a folder it cannot write).
fn old_copy(cfg: &Config, now: i64) -> Option<Problem> {
    let newest = crate::db::backups::list(&cfg.paths.db_dir.join(crate::db::backups::DIR)).unwrap_or_default();
    let fresh = newest.first().is_some_and(|c| c.taken.is_some_and(|t| now - t < COPY_DAYS * 86_400));
    (!fresh).then(|| Problem::new(Rank::DatabaseCopy, &format!("database not copied for {COPY_DAYS} days")))
}

/// The database's hourly snapshots, on a server that takes them.
fn old_snapshot(read: Result<Copies>, now: i64) -> Option<Problem> {
    match read {
        Ok(c) if c.age(now) != Age::TooOld => None,
        Ok(_) => Some(Problem::new(Rank::DatabaseSnapshot, DATABASE_SNAPSHOT_OLD)),
        Err(_) => Some(Problem::new(Rank::NotRead, "snapshots of the database not read")),
    }
}

/// A root that is not there: nothing that lives in it can work.
fn missing_roots(cfg: &Config) -> Vec<Problem> {
    let paths = &cfg.paths;
    let roots = [
        ("mags", &paths.mags),
        ("proxies", &paths.proxies),
        ("bins", &paths.bins),
        ("db", &paths.db_dir),
        ("logs", &paths.logs),
        ("cameras", &paths.cameras),
        ("encoders", &paths.encoders),
        ("custom_encode", &paths.custom_encode),
    ];
    roots
        .iter()
        .filter(|(_, p)| !p.is_dir())
        .map(|(k, _)| Problem::new(Rank::RootMissing, &format!("root {k} missing")))
        .collect()
}

/// What the database says is wrong: drives marked failing, suspect zmag copies, and
/// failed copies and encodes that were not tried again, and mags without two copies. A database that
/// cannot be read is a problem of its own, never "nothing wrong" (maintainability audit
/// 2026-12-19, C9).
fn from_db(db: &Db, now: i64) -> Vec<Problem> {
    let mut p = Vec::new();
    if let Err(e) = db_problems(db, now, &mut p) {
        p.push(Problem::new(Rank::NotRead, &format!("database not read: {}", e.msg())));
    }
    p
}

fn db_problems(db: &Db, now: i64, p: &mut Vec<Problem>) -> crate::error::Result<()> {
    for serial in crate::zmag::store::failing(db)? {
        p.push(Problem::new(Rank::Drive, &format!("drive {serial} failing")));
    }
    for c in crate::zmag::store::suspect_copies(db)? {
        p.push(Problem::new(Rank::Suspect, &format!("copy of {} on {} suspect", c.folder, c.zmag)));
    }
    for c in crate::zmag::store::failed_copies_since(db, "")? {
        p.push(Problem::new(Rank::CopyFailed, &format!("copy of {} to {} failed", c.folder, c.zmag)));
    }
    // The line has no number: the same problem is the same line every time (PLAN.md D34).
    let since = time::iso_utc(now - COPIED_DAYS * 86_400);
    if crate::zmag::store::without_two_copies(db, &since)? > 0 {
        p.push(Problem::new(Rank::TooFewCopies, "mags without two zmag copies"));
    }
    let since = time::iso_utc(now - FAILED_DAYS * 86_400);
    for mag in crate::encoder::queue::health::failed_since(db, &since)? {
        let folder = crate::mag::store::get(db, &mag)?.map_or(mag, |m| m.folder);
        p.push(Problem::new(Rank::EncodeFailed, &format!("encode of {folder} failed")));
    }
    Ok(())
}

/// The archive is never shared over the network (PLAN.md D38): a ZFS dataset under `mags`,
/// `proxies`, `db` or the config with `sharesmb` or `sharenfs` on is a problem. A root not
/// on ZFS (before Phase 9) is not checked.
fn shared_datasets(cfg: &Config) -> Vec<Problem> {
    let roots =
        [("mags", &cfg.paths.mags), ("proxies", &cfg.paths.proxies), ("db", &cfg.paths.db_dir), ("config", &cfg.dir)];
    let mut p = Vec::new();
    for (key, path) in roots {
        let Some((dataset, _)) = crate::zmag::zfs::dataset_of(path) else { continue };
        let read = crate::cmd::Cmd::new("zfs")
            .args(["get", "-H", "-o", "property,value", "sharesmb,sharenfs", dataset.as_str()])
            .c_locale()
            .timeout(crate::cmd::QUICK)
            .run();
        match read {
            Ok(out) => p.extend(shares(key, &out)),
            Err(_) => p.push(Problem::new(Rank::NotRead, &format!("sharing of the {key} dataset not read"))),
        }
    }
    p
}

/// The problems in `zfs get -H -o property,value sharesmb,sharenfs` output.
fn shares(key: &str, out: &str) -> Vec<Problem> {
    let mut p = Vec::new();
    for line in out.lines() {
        let mut w = line.split_whitespace();
        let (Some(prop), Some(value)) = (w.next(), w.next()) else { continue };
        if value == "off" || value == "-" {
            continue;
        }
        let how = if prop == "sharesmb" { "Samba" } else { "NFS" };
        p.push(Problem::new(Rank::Shared, &format!("{key} dataset shared over {how}")));
    }
    p
}

/// Write the file atomically, readable by everyone (0644): a temp file beside it, then a
/// rename. A temp name left over is removed, never followed.
fn write(path: &Path, text: &str) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    if !dir.is_dir() {
        crate::bail!("{} is missing (serve's unit creates it: RuntimeDirectory=magvault)", dir.display());
    }
    // Readable by everyone: outside monitors read it (app-health/1).
    crate::textfile::atomic_write_mode(path, text.as_bytes(), crate::layout::HEALTH_FILE)
}

/// What a reader makes of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Ok,
    /// The problem lines (serve not running, when the file is missing or old).
    Problems(Vec<String>),
    /// The file is there and fresh but cannot be read as `app-health/1`.
    Unreadable(String),
}

/// Read the file at `path` as of `now`.
pub fn read(path: &Path, now: i64) -> Check {
    let Ok(meta) = std::fs::metadata(path) else { return Check::Problems(vec![NOT_RUNNING.into()]) };
    let modified = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok());
    let age = modified.map_or(i64::MAX, |d| now - d.as_secs() as i64);
    if age > MAX_AGE_SECS {
        return Check::Problems(vec![NOT_RUNNING.into()]);
    }
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) => Check::Unreadable(format!("cannot read {}: {e}", path.display())),
    }
}

/// The file's text read as `app-health/1`.
pub fn parse(text: &str) -> Check {
    let kv = crate::textfile::parse_config(text);
    if kv.first().map(|(k, v)| (k.as_str(), v.as_str())) != Some(("format", FORMAT)) {
        return Check::Unreadable(format!("not an {FORMAT} file"));
    }
    let lines: Vec<String> = kv.iter().filter(|(k, _)| k == "problem").map(|(_, v)| v.clone()).collect();
    match kv.iter().find(|(k, _)| k == "state").map(|(_, v)| v.as_str()) {
        Some("ok") if lines.is_empty() => Check::Ok,
        Some("ok" | "problem") if !lines.is_empty() => Check::Problems(lines),
        Some("problem") => Check::Problems(vec!["problem".into()]),
        _ => Check::Unreadable("no state: line".into()),
    }
}

/// The gate's `health` answer: the file itself when it is fresh and readable, otherwise
/// an `app-health/1` text saying why, so the reader on the other end needs one parser.
pub fn gate_text(path: &Path, now: i64) -> String {
    let unreadable = |why: &str| {
        render(&time::iso_utc(now), &[Problem::new(Rank::NotRead, &format!("health file unreadable: {why}"))])
    };
    match read(path, now) {
        Check::Ok | Check::Problems(_) if fresh(path, now) => {
            std::fs::read_to_string(path).unwrap_or_else(|e| unreadable(&e.to_string()))
        }
        Check::Unreadable(why) => unreadable(&why),
        _ => render(&time::iso_utc(now), &[Problem::new(Rank::NotRead, NOT_RUNNING)]),
    }
}

fn fresh(path: &Path, now: i64) -> bool {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .is_some_and(|d| now - d.as_secs() as i64 <= MAX_AGE_SECS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_ascii_one_line_and_short() {
        assert_eq!(clean("zmag-02 drive 314AKTRKFWCC failing"), "zmag-02 drive 314AKTRKFWCC failing");
        assert_eq!(clean("caf\u{e9}\nline\u{1b}[31m"), "caf? line [31m");
        assert_eq!(clean(&"x".repeat(300)).len(), MAX_LINE);
    }

    #[test]
    fn the_file_lists_at_most_five_problems_most_serious_first_each_once() {
        let p = vec![
            Problem::new(Rank::EncodeFailed, "encode of B failed"),
            Problem::new(Rank::RootMissing, "root proxies missing"),
            Problem::new(Rank::EncodeFailed, "encode of B failed"),
            Problem::new(Rank::Drive, "drive S1 failing"),
            Problem::new(Rank::CopyFailed, "copy of A to zmag-02 failed"),
            Problem::new(Rank::Pool, "zmag-02 pool DEGRADED"),
            Problem::new(Rank::Suspect, "copy of A on zmag-03 suspect"),
            Problem::new(Rank::EncodeFailed, "encode of C failed"),
        ];
        let text = render("2026-12-18T20:00:00Z", &p);
        let want = "format: app-health/1\nat: 2026-12-18T20:00:00Z\nstate: problem\n\
                    problem: root proxies missing\nproblem: zmag-02 pool DEGRADED\nproblem: drive S1 failing\n\
                    problem: copy of A on zmag-03 suspect\nproblem: copy of A to zmag-02 failed\n";
        assert_eq!(text, want);
        assert_eq!(parse(&text), Check::Problems(text.lines().skip(3).map(|l| l[9..].to_string()).collect()));
        assert_eq!(render("t", &[]), "format: app-health/1\nat: t\nstate: ok\n");
        assert_eq!(parse(&render("t", &[])), Check::Ok);
    }

    #[test]
    fn readers_say_serve_not_running_for_a_missing_or_old_file() {
        let dir = crate::testkit::scratch("health_read");
        let file = dir.join("health");
        let now = time::now_secs();
        assert_eq!(read(&file, now), Check::Problems(vec![NOT_RUNNING.into()]));
        write(&file, &render("t", &[])).unwrap();
        assert_eq!(read(&file, now), Check::Ok);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o644);
        assert_eq!(read(&file, now + MAX_AGE_SECS + 5), Check::Problems(vec![NOT_RUNNING.into()]));
        assert!(gate_text(&file, now + MAX_AGE_SECS + 5).contains("problem: serve not running"));
        assert_eq!(gate_text(&file, now), "format: app-health/1\nat: t\nstate: ok\n");
        std::fs::write(&file, "hello\n").unwrap();
        assert!(matches!(read(&file, now), Check::Unreadable(_)));
        assert!(gate_text(&file, now).contains("problem: health file unreadable"));
        assert!(write(&dir.join("nope/health"), "x").unwrap_err().msg().contains("RuntimeDirectory=magvault"));
    }

    #[test]
    fn a_mag_that_checks_out_again_is_no_problem_any_more() {
        let s = crate::testkit::server("health_verified");
        let log = Log::new(&s.cfg.paths.logs);
        let mut w = Writer::default();
        let event = |mag: &str, at: &str| (at.to_string(), format!("kind: integrity\nmag: {mag}\n"));
        for m in ["A", "B", "D"] {
            std::fs::create_dir_all(s.cfg.paths.mags.join(m)).unwrap();
        }
        w.notice(
            &s.db,
            &log,
            vec![
                event("A", "2026-12-23T10:00:00Z"),
                event("B", "2026-12-23T12:00:00Z"),
                event("D", "2026-12-23T11:00:00Z"),
            ],
        );
        // B went wrong again after it was checked; C never had a problem; D in the same second.
        for m in ["A", "B", "C", "D"] {
            s.db.record_verified(m, "2026-12-23T11:00:00Z").unwrap();
        }
        w.forgive(&s.cfg, &s.db, &log);
        let left = |w: &mut Writer| w.known(&s.db, &log).unwrap().into_iter().map(|(_, m)| m).collect::<Vec<_>>();
        assert_eq!(left(&mut w), ["B", "D"]);
        // serve starts again: still known. A folder that is gone and no mag of ours is not.
        let mut w = Writer::default();
        assert_eq!(left(&mut w), ["B", "D"]);
        std::fs::remove_dir_all(s.cfg.paths.mags.join("D")).unwrap();
        w.forgive(&s.cfg, &s.db, &log);
        assert_eq!(left(&mut w), ["B"]);
        assert_eq!(left(&mut Writer::default()), ["B"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_list_of_damaged_mags_that_cannot_be_read_is_said_and_never_replaced() {
        let s = crate::testkit::server("health_unread");
        let log = Log::new(&s.cfg.paths.logs);
        for m in ["A", "B"] {
            std::fs::create_dir_all(s.cfg.paths.mags.join(m)).unwrap();
        }
        s.db.set_damaged(&[("A".into(), "2026-12-23T10:00:00Z".into())]).unwrap();
        s.db.exec("ALTER TABLE meta RENAME TO meta_away").unwrap();
        let mut w = Writer::default();
        w.forgive(&s.cfg, &s.db, &log);
        w.notice(&s.db, &log, vec![("2026-12-23T12:00:00Z".into(), "kind: integrity\nmag: B\n".into())]);
        let lines = |w: &mut Writer| w.damaged(&s.db, &log).into_iter().map(|p| p.line).collect::<Vec<_>>();
        assert_eq!(lines(&mut w), ["list of damaged mags not read", "integrity problem in mag B"]);
        s.db.exec("ALTER TABLE meta_away RENAME TO meta").unwrap();
        w.notice(&s.db, &log, Vec::new());
        w.forgive(&s.cfg, &s.db, &log);
        let both = ["integrity problem in mag A", "integrity problem in mag B"];
        assert_eq!(lines(&mut w), both);
        assert_eq!(lines(&mut Writer::default()), both, "after a restart of serve too");
    }

    #[test]
    fn pools_that_cannot_be_read_are_a_problem_and_a_server_without_zfs_is_not() {
        let line = |r| sick_pools(r, |p| p.others.first().cloned()).into_iter().map(|p| p.line).collect::<Vec<_>>();
        assert_eq!(
            line(Err(crate::error::Error::with(ErrorKind::ToolFailed, "zpool timed out"))),
            ["zfs pools not read"]
        );
        assert!(line(Err(crate::error::Error::with(ErrorKind::ToolMissing, "zpool not found"))).is_empty());
        assert!(line(Ok(Default::default())).is_empty());
        let pool = |name: &str| Pool {
            name: name.into(),
            guid: "1".into(),
            size: 2,
            alloc: 1,
            health: "DEGRADED".into(),
            role: None,
            mountpoint: None,
        };
        let both = Pools { zmags: vec![pool("zmag-02")], others: vec![pool("vault"), pool("tank")] };
        assert_eq!(line(Ok(both)), ["server pool vault DEGRADED", "zmag-02 pool DEGRADED"], "tank is nobody's here");
    }

    #[test]
    fn a_day_without_a_snapshot_of_the_database_is_a_problem() {
        let line = |hourly| old_snapshot(Ok(Copies { daily: Some(0), hourly }), 200_000).map(|p| p.line);
        assert_eq!((line(None), line(Some(Some(190_000)))), (None, None));
        assert_eq!(line(Some(Some(100_000))).as_deref(), Some("db snapshot too old"));
    }

    #[test]
    fn a_shared_dataset_is_a_problem_and_off_is_not() {
        assert!(shares("mags", "sharesmb\toff\nsharenfs\toff\n").is_empty());
        let p = shares("proxies", "sharesmb\ton\nsharenfs\trw=@192.168.1.0/24\n");
        let lines: Vec<&str> = p.iter().map(|x| x.line.as_str()).collect();
        assert_eq!(lines, ["proxies dataset shared over Samba", "proxies dataset shared over NFS"]);
    }

    #[test]
    fn the_database_names_failing_drives_suspect_copies_and_failed_work_not_tried_again() {
        let s = crate::testkit::server("health_db");
        let db = &s.db;
        crate::testkit::project(db, "p1", "Lions", crate::projects::Kind::Real, None);
        crate::testkit::mag(db, "aaaa", "p1", &[("C0001.MP4", b"x")]);
        let mag = "aaaa";
        db.exec(&format!(
            "INSERT INTO failing_drives VALUES ('S1','x','t','me');
             INSERT INTO zmags(id, role, pool_guid, created_at) VALUES ('zmag-02','primary','g','t');
             INSERT INTO placements(id, mag_id, zmag_id, status) VALUES ('p1','{mag}','zmag-02','suspect');
             INSERT INTO copy_jobs(id, kind, mag_id, zmag_id, status, requested_by, created_at, finished_at)
               VALUES ('c1','zmag_copy','{mag}','zmag-02','failed','me','2026-12-18T10:00:00Z','2026-12-18T10:01:00Z');
             INSERT INTO encoder_jobs(id, type, mag_id, profile_id, status, clips_total, output_root, requested_by, created_at, finished_at)
               VALUES ('e1','320p','{mag}','default-320p','failed',1,'x','me','2026-12-18T10:00:00Z','2026-12-18T10:02:00Z');"
        ))
        .unwrap();
        let lines =
            |day: &str| from_db(db, time::parse_iso(day).unwrap()).into_iter().map(|p| p.line).collect::<Vec<_>>();
        assert_eq!(
            lines("2026-12-18T12:00:00Z"),
            [
                "drive S1 failing",
                "copy of 20261201_aaaa on zmag-02 suspect",
                "copy of 20261201_aaaa to zmag-02 failed",
                "mags without two zmag copies",
                "encode of 20261201_aaaa failed",
            ]
        );
        // A zmag forgotten on purpose is no problem.
        db.exec("UPDATE zmags SET station = 'forgotten'").unwrap();
        assert!(lines("2026-12-18T12:00:00Z").iter().all(|l| !l.starts_with("copy")));
        db.exec("UPDATE zmags SET station = 'local'").unwrap();
        // A failed encode counts seven days; a copy that failed counts until it is made.
        let later = lines("2027-03-01T00:00:00Z");
        assert_eq!(later.len(), 4, "{later:?}");
        assert!(later.contains(&"copy of 20261201_aaaa to zmag-02 failed".to_string()), "{later:?}");
        // A mag has seven days to get its copies.
        assert!(!lines("2026-12-05T00:00:00Z").contains(&"mags without two zmag copies".to_string()));
        // Tried again: the failure no longer counts.
        db.exec(&format!(
            "INSERT INTO encoder_jobs(id, type, mag_id, profile_id, status, clips_total, output_root, requested_by, created_at)
               VALUES ('e2','320p','{mag}','default-320p','queued',1,'x','me','2026-12-18T11:00:00Z');"
        ))
        .unwrap();
        assert!(!lines("2026-12-18T12:00:00Z").iter().any(|l| l.starts_with("encode")));
        // A database that cannot be read is a problem, first in the file: never "ok".
        db.exec("ALTER TABLE failing_drives RENAME TO hidden").unwrap();
        let p = from_db(db, time::now_secs());
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].rank, Rank::NotRead);
        assert!(p[0].line.starts_with("database not read: "), "{}", p[0].line);
        db.exec("ALTER TABLE hidden RENAME TO failing_drives").unwrap();
    }

    #[test]
    fn integrity_events_are_remembered_by_mag() {
        let s = crate::testkit::server("health_events");
        let log = Log::new(&s.cfg.paths.logs);
        let mut w = Writer::default();
        let body = "kind: integrity\nwhat: integrity problem in mag A: x\nmag: A\n".to_string();
        let twice = vec![("2026-12-18T20:00:00Z".into(), body.clone()), ("2026-12-18T20:01:00Z".into(), body)];
        w.notice(&s.db, &log, twice);
        w.notice(&s.db, &log, vec![("2026-12-18T20:02:00Z".into(), "kind: encode-failed\nmag: B\n".into())]);
        let mags: Vec<String> = w.known(&s.db, &log).unwrap().into_iter().map(|(_, m)| m).collect();
        assert_eq!(mags, ["A"]);
    }
}
