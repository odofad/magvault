//! The claimbox (PLAN.md D41, D60): who is logging a mag now, so two loggers do not overwrite
//! each other. A claim is a reservation, not ownership: a mag belongs to Magvault.
//!
//! One file per mag, `event_folder/claims/<mag folder>.claim` (`magvault-claim/1`), made only
//! when there is none: the first logger wins, whoever makes it (the gate for a client, serve
//! for an account on the server). It is a lease: void once its `until:` has passed, by this
//! machine's clock. Deleting the file clears it. serve's [`Watch`] tells the event files.
//!
//! Every change of the box is made under its lock; reading takes none, as a file is replaced
//! whole.

use crate::config::Config;
use crate::db::{Db, FromRow, NamedRow};
use crate::error::{Context, Error, Result};
use crate::events::{record_or_warn, Event};
use crate::layout::{CLAIMS, CLAIM_FILE};
use crate::log::Log;
use crate::textfile::{atomic_write_mode, parse_config, version_line, versioned};
use crate::time::{iso_utc, now_secs, parse_iso};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "magvault-claim/1";
/// The box's folder for claims that ran out.
pub const EXPIRED: &str = "expired";
const EXT: &str = "claim";
const LOCK: &str = ".lock";
/// A holder's lease is written again once this much of it is used, not at every value.
pub const RENEW_EVERY: i64 = 15 * 60;
/// Claims that ran out are kept this long.
const KEEP_EXPIRED: i64 = 30 * 86_400;

/// Who holds a claim: a stable id (`uid:<n>`, `key:<label>`; [`crate::projects::sender::Sender::id`]) and the
/// name people see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub id: String,
    pub name: String,
}

impl Holder {
    /// A client key, by its label.
    pub fn key(label: &str) -> Holder {
        Holder { id: format!("key:{label}"), name: label.into() }
    }

    /// The sender of a request: a key shows its label, an account its name.
    pub fn sender(id: &str, name: &str) -> Holder {
        match id.strip_prefix("key:") {
            Some(label) => Holder::key(label),
            None => Holder { id: id.into(), name: name.into() },
        }
    }

    /// The account `uid`, as [`crate::projects::sender::Sender::id`] names it.
    pub fn account_id(uid: u32) -> String {
        format!("uid:{uid}")
    }

    /// This client, whose changes serve applied and whose copy does not name it yet.
    pub fn here() -> Holder {
        Holder { id: "here".into(), name: "this client".into() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The mag's folder.
    pub mag: String,
    pub holder: Holder,
    pub since: String,
    pub until: String,
    /// The holder let it go; the file goes with serve's next pass.
    released: bool,
}

impl Claim {
    /// Another logger's, as the gate names it to a client: `name` is all it says of who.
    pub fn other(mag: &str, name: &str, until: &str) -> Claim {
        let holder = Holder { id: String::new(), name: name.into() };
        Claim { mag: mag.into(), holder, since: String::new(), until: until.into(), released: false }
    }

    /// This client's own, just made: serve took a value from it.
    pub fn here(mag: &str) -> Claim {
        Claim { holder: Holder::here(), ..Claim::other(mag, "", "") }
    }

    pub fn is_void(&self, now: i64) -> bool {
        self.released || parse_iso(&self.until).is_none_or(|t| t <= now)
    }

    /// For another logger: `being logged by dit-a, until 25 Dec 2026 18:00 at the latest`. Its
    /// own logger, who does not know the end yet, is told no time.
    pub fn said(&self) -> String {
        if self.until.is_empty() {
            return format!("being logged by {}", self.holder.name);
        }
        let until = crate::time::stored_when(&self.until);
        format!("being logged by {}, until {until} at the latest", self.holder.name)
    }

    fn render(&self) -> String {
        let released = if self.released { "released: yes\n" } else { "" };
        format!(
            "{}mag: {}\nholder: {}\nname: {}\nsince: {}\nuntil: {}\n{released}",
            version_line(FORMAT),
            self.mag,
            self.holder.id,
            self.holder.name,
            self.since,
            self.until
        )
    }

    fn parse(text: &str) -> std::result::Result<Claim, String> {
        let kv = parse_config(versioned(text, FORMAT)?);
        let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let (mag, id) = (get("mag"), get("holder"));
        if mag.is_empty() || id.is_empty() {
            return Err("it names no mag or no holder".into());
        }
        Ok(Claim {
            mag,
            holder: Holder { id, name: get("name") },
            since: get("since"),
            until: get("until"),
            released: get("released") == "yes",
        })
    }
}

impl FromRow for Claim {
    /// From the `claims` of a client's copy of the catalogue.
    fn from_row(r: &NamedRow) -> Result<Claim> {
        let holder = Holder { id: r.text("holder")?, name: r.text("name")? };
        Ok(Claim { mag: r.text("folder")?, holder, since: r.text("since")?, until: r.text("until")?, released: false })
    }
}

/// The claimbox of an install; `None` without an event folder, where nothing is claimed.
pub fn folder(cfg: &Config) -> Option<PathBuf> {
    Some(cfg.paths.event_folder.as_ref()?.join(CLAIMS))
}

fn file(dir: &Path, mag: &str) -> PathBuf {
    dir.join(format!("{mag}.{EXT}"))
}

/// The claim in `path`; `None` when there is none.
///
/// # Errors
/// It is there and cannot be read: never taken as free.
fn read(path: &Path) -> Result<Option<Claim>> {
    match std::fs::read_to_string(path) {
        Ok(t) => Claim::parse(&t).map(Some).map_err(|e| Error::new(format!("{}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::new(format!("cannot read {}: {e}", path.display()))),
    }
}

/// Held while a claim changes; let go when dropped.
fn lock(dir: &Path) -> Result<std::fs::File> {
    let path = dir.join(LOCK);
    let what = || format!("cannot use the claimbox {}", dir.display());
    let made = !path.exists();
    let f = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(&path).ctx(what())?;
    if made {
        use std::os::unix::fs::PermissionsExt;
        // serve and the gate share it by their group; when this fails the other one says so.
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(CLAIM_FILE));
    }
    f.lock().ctx(what())?;
    Ok(f)
}

/// What [`take`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    /// The asker holds the mag.
    Yes(Claim),
    /// Another logger does.
    Held(Claim),
}

/// Claim `mag` for `who`, or renew the claim it has. A free mag is claimed by making its file
/// only if there is none; one that ran out is put away first.
///
/// # Errors
/// The claimbox cannot be read or written.
pub fn take(dir: &Path, mag: &str, who: &Holder, hours: u64, now: i64) -> Result<Taken> {
    let _held = lock(dir)?;
    let path = file(dir, mag);
    let lease = i64::try_from(hours).unwrap_or(i64::MAX / 7200) * 3600;
    let mut c = Claim {
        mag: mag.into(),
        holder: who.clone(),
        since: iso_utc(now),
        until: iso_utc(now + lease),
        released: false,
    };
    match read(&path)? {
        Some(old) if !old.is_void(now) && old.holder.id != who.id => return Ok(Taken::Held(old)),
        Some(old) if !old.is_void(now) => {
            if parse_iso(&old.until).is_some_and(|t| t - now > lease - RENEW_EVERY && t - now <= lease) {
                return Ok(Taken::Yes(old));
            }
            c.since = old.since;
            atomic_write_mode(&path, c.render().as_bytes(), CLAIM_FILE)?;
            return Ok(Taken::Yes(c));
        }
        Some(old) => put_away(dir, &path, &old)?,
        None => {}
    }
    // Linked into place whole: it fails when another program made one meanwhile.
    let tmp = dir.join(format!(".{mag}.new"));
    atomic_write_mode(&tmp, c.render().as_bytes(), CLAIM_FILE)?;
    let linked = std::fs::hard_link(&tmp, &path);
    std::fs::remove_file(&tmp).ctx(format!("cannot remove {}", tmp.display()))?;
    match linked {
        Ok(()) => Ok(Taken::Yes(c)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => match read(&path)? {
            Some(other) => Ok(Taken::Held(other)),
            None => Err(Error::new(format!("the claim of {mag} changed just now; try again"))),
        },
        Err(e) => Err(Error::new(format!("cannot claim {mag}: {e}"))),
    }
}

/// A void claim leaves the box: one that ran out is kept for a while, one let go is not.
fn put_away(dir: &Path, path: &Path, c: &Claim) -> Result<()> {
    if c.released {
        return std::fs::remove_file(path).ctx(format!("cannot remove {}", path.display()));
    }
    let stamp: String = c.until.chars().filter(char::is_ascii_alphanumeric).collect();
    let to = dir.join(EXPIRED).join(format!("{}.{stamp}.{EXT}", c.mag));
    std::fs::rename(path, &to).ctx(format!("cannot move {} away", path.display()))
}

/// Whose claim [`end`] may end.
#[derive(Debug, Clone, Copy)]
pub enum Whose<'a> {
    /// This holder's only (`u`).
    Id(&'a str),
    /// Anyone's: the mag was marked complete.
    Any,
}

/// End the claim of `mag`; serve's next pass takes the file away. `false`: there was none to
/// end.
///
/// # Errors
/// The claimbox cannot be read or written.
pub fn end(dir: &Path, mag: &str, whose: Whose, now: i64) -> Result<bool> {
    let _held = lock(dir)?;
    let path = file(dir, mag);
    let ends = |c: &Claim| match whose {
        Whose::Id(id) => c.holder.id == id,
        Whose::Any => true,
    };
    let Some(mut c) = read(&path)?.filter(|c| !c.is_void(now) && ends(c)) else { return Ok(false) };
    c.released = true;
    c.until = iso_utc(now);
    atomic_write_mode(&path, c.render().as_bytes(), CLAIM_FILE)?;
    Ok(true)
}

/// Every claim that holds at `now`, by mag folder. One that cannot be read is left out, with a
/// debug line; [`take`] still refuses its mag.
pub fn current(dir: &Path, now: i64) -> Vec<Claim> {
    all(dir).into_iter().filter(|c| !c.is_void(now)).collect()
}

fn all(dir: &Path) -> Vec<Claim> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let paths = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == EXT));
    let mut out: Vec<Claim> = paths
        .filter_map(|p| match read(&p) {
            Ok(c) => c,
            Err(e) => {
                crate::log::dbg("logging", &format!("claim not read: {}", e.msg()));
                None
            }
        })
        .collect();
    out.sort_by(|a, b| a.mag.cmp(&b.mag));
    out
}

/// serve's look at the claimbox, once a pass: claims that ran out or were let go leave it, and
/// every change since the last look becomes an event (PLAN.md D29).
#[derive(Debug, Default)]
pub struct Watch {
    seen: BTreeMap<String, Seen>,
}

/// A claim as last seen, and whether its end was told: a void one may be there still.
#[derive(Debug, Clone)]
struct Seen {
    claim: Claim,
    ended: bool,
}

impl Seen {
    fn at(claim: &Claim, now: i64) -> (String, Seen) {
        (claim.mag.clone(), Seen { claim: claim.clone(), ended: claim.is_void(now) })
    }

    /// As the serve before saw it, if it did: that one last looked at `last`.
    fn before(claim: &Claim, last: i64) -> Option<(String, Seen)> {
        let since = |t: &str| parse_iso(t).is_none_or(|t| t <= last);
        since(&claim.since).then(|| (claim.mag.clone(), Seen { claim: claim.clone(), ended: since(&claim.until) }))
    }

    fn is(&self, c: &Claim) -> bool {
        self.claim.holder.id == c.holder.id && self.claim.since == c.since
    }
}

impl Watch {
    /// What the serve before told, which ran until `last`, is not told again; what was claimed
    /// or ended since is news. Without that time nothing is.
    pub fn start(cfg: &Config, last: Result<Option<i64>>, log: &Log) -> Watch {
        let last = last.unwrap_or_else(|e| {
            log.warn("logging", &format!("claims made while serve was stopped are not told: {}", e.msg()));
            None
        });
        let there = folder(cfg).map(|dir| all(&dir)).unwrap_or_default();
        Watch { seen: there.iter().filter_map(|c| Seen::before(c, last.unwrap_or_else(now_secs))).collect() }
    }

    pub fn look(&mut self, cfg: &Config, db: &Db, log: &Log) {
        let Some(dir) = folder(cfg) else { return };
        let now = now_secs();
        let there = all(&dir);
        for c in there.iter().filter(|c| c.is_void(now)) {
            if let Err(e) = tidy(&dir, c) {
                log.warn("logging", &format!("the claim of {} stays: {}", c.mag, e.msg()));
            }
        }
        for (event, c) in changes(&self.seen, &there, now) {
            log.info("logging", &format!("{}: {} by {}", event.as_str(), c.mag, c.holder.name));
            let f = [("mag", c.mag.clone()), ("holder", c.holder.id.clone()), ("by", c.holder.name.clone())];
            record_or_warn(db, log, event, &f);
        }
        self.seen = there.iter().map(|c| Seen::at(c, now)).collect();
    }
}

/// Put a void claim away, unless the mag was claimed again since it was read.
fn tidy(dir: &Path, c: &Claim) -> Result<()> {
    let _held = lock(dir)?;
    let path = file(dir, &c.mag);
    match read(&path)? {
        Some(now) if now == *c => put_away(dir, &path, c),
        _ => Ok(()),
    }
}

/// Once a day: claims that ran out long ago go.
pub fn prune(cfg: &Config, now: i64) {
    let Some(dir) = folder(cfg).map(|d| d.join(EXPIRED)) else { return };
    crate::textfile::remove_old(&dir, KEEP_EXPIRED, now, |_| true);
}

/// What happened between two looks at the box.
fn changes(before: &BTreeMap<String, Seen>, there: &[Claim], now: i64) -> Vec<(Event, Claim)> {
    let mut out = Vec::new();
    for seen in before.values().filter(|s| !s.ended) {
        let old = &seen.claim;
        let new = there.iter().find(|c| c.mag == old.mag);
        let same = new.is_some_and(|n| seen.is(n));
        let ran_out = parse_iso(&old.until).is_none_or(|t| t <= now);
        match new {
            Some(n) if same && n.released => out.push((Event::MagReleased, old.clone())),
            Some(n) if same && n.is_void(now) => out.push((Event::ClaimExpired, old.clone())),
            Some(_) if same => {}
            _ if ran_out => out.push((Event::ClaimExpired, old.clone())),
            Some(_) => out.push((Event::MagReleased, old.clone())),
            None => out.push((Event::ClaimCleared, old.clone())),
        }
    }
    for c in there {
        if !before.get(&c.mag).is_some_and(|s| s.is(c)) {
            out.push((Event::MagClaimed, c.clone()));
            if c.is_void(now) {
                out.push((if c.released { Event::MagReleased } else { Event::ClaimExpired }, c.clone()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAG: &str = "20261201_a3f9c2";
    const T: i64 = 1_798_200_000;

    fn boxed(name: &str) -> PathBuf {
        let d = crate::testkit::scratch(name);
        std::fs::create_dir_all(d.join(EXPIRED)).unwrap();
        d
    }

    fn who(label: &str) -> Holder {
        Holder::key(label)
    }

    #[test]
    fn the_first_logger_wins_and_a_lease_that_ran_out_is_taken_over() {
        let d = boxed("claims-first");
        let Taken::Yes(a) = take(&d, MAG, &who("dit-a"), 4, T).unwrap() else { panic!("free") };
        assert_eq!((a.since.clone(), a.until.clone()), (iso_utc(T), iso_utc(T + 4 * 3600)));
        let held = take(&d, MAG, &who("dit-b"), 4, T + 60).unwrap();
        assert_eq!(held, Taken::Held(a.clone()));
        assert!(
            a.said().starts_with("being logged by dit-a, until ") && a.said().ends_with(" at the latest"),
            "{}",
            a.said()
        );
        assert_eq!(Claim::here("m").said(), "being logged by this client", "no time is known yet");
        // Its holder renews it, but not at every value.
        assert_eq!(take(&d, MAG, &who("dit-a"), 4, T + 60).unwrap(), Taken::Yes(a.clone()));
        let Taken::Yes(more) = take(&d, MAG, &who("dit-a"), 4, T + RENEW_EVERY).unwrap() else { panic!("its own") };
        assert_eq!((more.since, more.until), (a.since, iso_utc(T + RENEW_EVERY + 4 * 3600)));
        // Run out: the next one takes it, and the old one is kept beside the box.
        let late = T + 5 * 3600;
        assert_eq!(current(&d, late), []);
        assert!(matches!(take(&d, MAG, &who("dit-b"), 4, late).unwrap(), Taken::Yes(_)));
        assert_eq!(std::fs::read_dir(d.join(EXPIRED)).unwrap().count(), 1);
        assert_eq!(current(&d, late)[0].holder, who("dit-b"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn only_its_holder_lets_a_mag_go_and_complete_ends_any_claim() {
        let d = boxed("claims-end");
        take(&d, MAG, &who("dit-a"), 4, T).unwrap();
        assert!(!end(&d, MAG, Whose::Id("key:dit-b"), T).unwrap());
        assert!(end(&d, MAG, Whose::Id("key:dit-a"), T).unwrap() && current(&d, T).is_empty());
        assert!(!end(&d, MAG, Whose::Any, T).unwrap(), "it has ended already");
        take(&d, MAG, &Holder::sender("uid:1000", "anna"), 4, T).unwrap();
        assert_eq!(current(&d, T)[0].holder.name, "anna");
        assert!(end(&d, MAG, Whose::Any, T).unwrap());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_claim_that_cannot_be_read_is_never_taken_as_free() {
        let d = boxed("claims-bad");
        std::fs::write(file(&d, MAG), "format: magvault-claim/2\n").unwrap();
        assert!(take(&d, MAG, &who("dit-a"), 4, T).unwrap_err().msg().contains(MAG));
        assert!(current(&d, T).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn every_change_of_the_box_is_one_event() {
        let s = crate::testkit::server("claims-watch");
        let d = folder(&s.cfg).unwrap();
        std::fs::create_dir_all(d.join(EXPIRED)).unwrap();
        let now = now_secs();
        take(&d, "20261201_a", &who("dit-a"), 4, now).unwrap();
        // The serve before stopped at `now`: the first was told, this one came after it.
        take(&d, "20261201_z", &who("dit-z"), 4, now + 5).unwrap();
        let mut w = Watch::start(&s.cfg, Ok(Some(now)), &s.log);
        let mut told = || {
            w.look(&s.cfg, &s.db, &s.log);
            let rows = s.db.query("SELECT event, body FROM event_outbox ORDER BY seq", &[]).unwrap();
            s.db.execute("DELETE FROM event_outbox", &[]).unwrap();
            rows.iter()
                .map(|r| format!("{} {}", r[0].s(), r[1].s().lines().next().unwrap().trim_start_matches("mag: ")))
                .collect::<Vec<_>>()
        };
        assert_eq!(told(), ["mag-claimed 20261201_z"], "the first was told by the serve before");
        take(&d, "20261201_b", &who("dit-b"), 4, now).unwrap();
        assert_eq!(told(), ["mag-claimed 20261201_b"]);
        assert!(told().is_empty(), "once");
        end(&d, "20261201_b", Whose::Id("key:dit-b"), now).unwrap();
        assert_eq!(told(), ["mag-released 20261201_b"]);
        assert!(!file(&d, "20261201_b").exists());
        std::fs::remove_file(file(&d, "20261201_a")).unwrap();
        assert_eq!(told(), ["claim-cleared 20261201_a"]);
        // One that ran out while it was there, and one claimed and run out between two looks.
        take(&d, "20261201_c", &who("dit-c"), 1, now - 7200).unwrap();
        assert_eq!(told(), ["mag-claimed 20261201_c", "claim-expired 20261201_c"]);
        assert_eq!(std::fs::read_dir(d.join(EXPIRED)).unwrap().count(), 1);
    }
}
