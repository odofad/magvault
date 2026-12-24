//! Pull requests from programs (PLAN.md D36, docs/app-access.md §10b): a program with the
//! right asks for a cold mag to be brought back (`mag-pull`), serve checks it by rule and
//! queues it beside the exports' own cold pulls ([`super::pull`] does the pulling). The admin
//! cancels one with `pull-cancel`; one that waited [`WAIT_DAYS`] expires.
//!
//! Who may ask is the queue's to say (`projects::spool`): it takes `mag-pull` only from a
//! program's own inbox or a reader key with the right.

use super::store::{self, PlacementStatus};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::library::store::{open_pulls, set_pull, OpenPull, PullStatus};
use crate::log::Log;
use crate::mag::store::{MagSize, MagStatus};
use crate::time;

/// The most requests one program may have waiting.
pub const WAITING_MAX: usize = 20;
/// Days a program's request waits for its zmag.
pub const WAIT_DAYS: i64 = 7;
/// The longest reason a program may give, in bytes.
pub const REASON_MAX: usize = 200;

/// The zmags with a complete copy of `mag`, the one seen last first: the likeliest to be at
/// hand.
///
/// # Errors
/// A database error.
pub fn holders(db: &Db, mag: &str) -> Result<Vec<String>> {
    let seen: Vec<(String, String)> = store::zmags(db)?.into_iter().map(|z| (z.id, z.last_seen_at)).collect();
    let last_seen = |z: &str| seen.iter().find(|(id, _)| id == z).map(|(_, t)| t.clone()).unwrap_or_default();
    let mut zmags: Vec<String> = store::placements(db)?
        .into_iter()
        .filter(|p| p.mag_id == mag && p.status == PlacementStatus::Complete)
        .map(|p| p.zmag_id)
        .collect();
    zmags.sort_by_key(|z| std::cmp::Reverse(last_seen(z)));
    Ok(zmags)
}

/// `mag-pull`: `mag` (its folder or its id) back from its zmag, asked `by` a program.
///
/// # Errors
/// The mag is not known or not cold, no zmag holds it, the program has [`WAITING_MAX`]
/// waiting, or the server has no room for it.
pub fn ask(cfg: &Config, db: &Db, mag: &str, reason: &str, by: &str, now: &str) -> Result<String> {
    let sizes = crate::mag::store::sizes(db)?;
    let Some(m) = sizes.iter().find(|m| m.folder == mag || m.id == mag) else {
        crate::bail!("there is no mag {:?}", crate::util::esc(mag));
    };
    if m.status == MagStatus::Online {
        crate::bail!("{} is online already; nothing to pull back", m.folder);
    }
    let open = open_pulls(db)?;
    let theirs = |p: &&OpenPull| p.by_program() && p.by == by;
    if open.iter().filter(theirs).any(|p| p.mag_id == m.id) {
        return Ok(format!("{} is asked for already; it waits", m.folder));
    }
    if open.iter().filter(theirs).count() >= WAITING_MAX {
        crate::bail!("{WAITING_MAX} of your requests wait already; ask again when one is done");
    }
    // Hot & cold: nothing is copied, so it needs no zmag and no room.
    let here = cfg.paths.mags.join(&m.folder).is_dir();
    let zmags = holders(db, &m.id)?;
    if !here && zmags.is_empty() {
        crate::bail!("no zmag holds a whole copy of {}", m.folder);
    }
    if !here && m.status == MagStatus::Cold {
        room(cfg, m, &sizes, &open)?;
    }
    crate::library::store::ask_pull(db, &crate::util::uuid_v4()?, &m.id, by, reason, now)?;
    Ok(match zmags.first() {
        _ if here => format!("{} is still on the server; it is online again in a moment", m.folder),
        Some(z) => format!("{} is asked for; it comes back once {z} is docked", m.folder),
        None => format!("{} is asked for", m.folder),
    })
}

/// Is there room for `m` beside the mags already waiting to come back?
fn room(cfg: &Config, m: &MagSize, sizes: &[MagSize], open: &[OpenPull]) -> Result<()> {
    let Some(free) = super::pull::free_bytes(&cfg.paths.incoming) else { return Ok(()) };
    let waits = |s: &&MagSize| s.id != m.id && s.status == MagStatus::Cold && open.iter().any(|p| p.mag_id == s.id);
    let waiting: u64 = sizes.iter().filter(waits).map(|s| s.size).sum();
    if free < m.size.saturating_add(waiting) {
        let (size, free) = (crate::util::human(m.size), crate::util::human(free));
        let waiting = crate::util::human(waiting);
        crate::bail!("no room for {} ({size}): {free} free, {waiting} of it for mags already asked for", m.folder);
    }
    Ok(())
}

/// `pull-cancel` (the admin's): the waiting request `id`, an export's or a program's.
///
/// # Errors
/// It does not wait any more, or its mag is being copied back now.
pub fn cancel(db: &Db, id: &str, by: &str, now: &str) -> Result<String> {
    let open = open_pulls(db)?;
    let Some(p) = open.iter().find(|p| p.id == id) else {
        crate::bail!("this pull request does not wait any more");
    };
    if p.status == PullStatus::Pulling {
        crate::bail!("{} is being copied back now; it is not stopped half-way", p.folder);
    }
    set_pull(db, id, PullStatus::Cancelled, None, Some(&format!("cancelled by {by}")), now)?;
    let others = open.iter().filter(|o| o.mag_id == p.mag_id && o.id != p.id).count();
    let rest = if others > 0 { format!("; {others} other request(s) for it still wait") } else { String::new() };
    Ok(format!("the pull of {} {} is cancelled{rest}", p.folder, p.asked()))
}

/// The programs' requests that waited [`WAIT_DAYS`] are cancelled, each with a log line.
///
/// # Errors
/// A database error.
pub fn expire(db: &Db, log: &Log, now: i64) -> Result<()> {
    let before = time::iso_utc(now - WAIT_DAYS * 86_400);
    let old = |p: &OpenPull| p.by_program() && p.status != PullStatus::Pulling && p.asked_at < before;
    for p in open_pulls(db)?.into_iter().filter(old) {
        let why = format!("not docked within {WAIT_DAYS} days");
        set_pull(db, &p.id, PullStatus::Cancelled, None, Some(&why), &time::iso_utc(now))?;
        log.warn("zmag", &format!("cold pull of {} {} expired: {why}", p.folder, p.asked()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000f1";
    const APP: &str = "program speciesnet";
    const T: &str = "2026-12-24T10:00:00Z";

    /// A server with `n` cold mags of 3 bytes, each on zmag-01.
    fn cold(name: &str, n: usize) -> testkit::Server {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "ACME", Kind::Real, None);
        store::seen(&s.db, "zmag-01", super::super::Role::Primary, "g1", 10, T).unwrap();
        for i in 0..n {
            testkit::mag(&s.db, &id(i), P, &[("A/C1.MP4", b"one")]);
            crate::mag::store::set_status(&s.db, &id(i), MagStatus::Cold, T).unwrap();
            store::placement_copying(&s.db, &format!("p{i}"), &id(i), "zmag-01").unwrap();
            store::placement_complete(&s.db, &id(i), "zmag-01", T).unwrap();
        }
        s
    }

    fn id(i: usize) -> String {
        format!("cce28b9f-0000-4000-8000-0000000001{i:02}")
    }

    fn folder(i: usize) -> String {
        testkit::folder(&id(i))
    }

    #[test]
    fn a_cold_mag_is_asked_for_once_and_others_are_refused_with_the_reason() {
        let s = cold("asks-rules", 2);
        testkit::mag(&s.db, &id(50), P, &[("A/C1.MP4", b"one")]);
        let ask = |mag: &str| ask(&s.cfg, &s.db, mag, "species run", APP, T);
        assert_eq!(
            ask(&folder(0)).unwrap(),
            format!("{} is asked for; it comes back once zmag-01 is docked", folder(0))
        );
        assert_eq!(ask(&id(0)).unwrap(), format!("{} is asked for already; it waits", folder(0)), "by its id, once");
        let p = &open_pulls(&s.db).unwrap()[0];
        assert!(p.by_program() && p.by == APP && p.reason == "species run", "{p:?}");
        assert_eq!(p.asked(), "asked by program speciesnet");
        assert!(ask("nosuch").unwrap_err().msg().contains("no mag"));
        assert!(ask(&folder(50)).unwrap_err().msg().contains("online already"));
        s.db.execute("DELETE FROM placements WHERE mag_id = ?1", &[id(1).into()]).unwrap();
        assert!(ask(&folder(1)).unwrap_err().msg().contains("no zmag holds a whole copy"));
        std::fs::create_dir_all(s.cfg.paths.mags.join(folder(1))).unwrap();
        assert!(ask(&folder(1)).unwrap().contains("still on the server"), "hot & cold needs no zmag");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_program_has_at_most_twenty_waiting_and_only_mags_that_fit() {
        let s = cold("asks-most", 22);
        for i in 0..WAITING_MAX {
            ask(&s.cfg, &s.db, &folder(i), "", APP, T).unwrap();
        }
        let e = ask(&s.cfg, &s.db, &folder(20), "", APP, T).unwrap_err();
        assert!(e.msg().starts_with("20 of your requests wait already"), "{}", e.msg());
        ask(&s.cfg, &s.db, &folder(20), "", "program other", T).unwrap();
        s.db.execute("UPDATE mags SET size_bytes = ?2 WHERE id = ?1", &[id(21).into(), i64::MAX.into()]).unwrap();
        let e = ask(&s.cfg, &s.db, &folder(21), "", "program other", T).unwrap_err();
        assert!(e.msg().starts_with(&format!("no room for {}", folder(21))), "{}", e.msg());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_request_is_cancelled_or_expires_and_a_running_pull_is_left_alone() {
        let s = cold("asks-end", 3);
        for i in 0..3 {
            ask(&s.cfg, &s.db, &folder(i), "", APP, T).unwrap();
        }
        ask(&s.cfg, &s.db, &folder(0), "", "program other", T).unwrap();
        let open = open_pulls(&s.db).unwrap();
        let of = |mag: usize| open.iter().find(|p| p.mag_id == id(mag) && p.by == APP).unwrap().id.clone();
        assert_eq!(
            cancel(&s.db, &of(0), "magvault", T).unwrap(),
            format!(
                "the pull of {} asked by program speciesnet is cancelled; 1 other request(s) for it still wait",
                folder(0)
            )
        );
        assert!(cancel(&s.db, &of(0), "magvault", T).unwrap_err().msg().contains("does not wait any more"));
        set_pull(&s.db, &of(1), PullStatus::Pulling, Some("zmag-01"), None, T).unwrap();
        assert!(cancel(&s.db, &of(1), "magvault", T).unwrap_err().msg().contains("being copied back now"));
        let asked = time::parse_iso(T).unwrap();
        expire(&s.db, &s.log, asked + WAIT_DAYS * 86_400).unwrap();
        assert_eq!(open_pulls(&s.db).unwrap().len(), 3, "a week is not over");
        expire(&s.db, &s.log, asked + WAIT_DAYS * 86_400 + 1).unwrap();
        let left: Vec<PullStatus> = open_pulls(&s.db).unwrap().into_iter().map(|p| p.status).collect();
        assert_eq!(left, [PullStatus::Pulling], "the one under way ends by itself");
        let log = testkit::log_text(&s.cfg.paths.logs);
        assert!(log.contains("asked by program speciesnet expired: not docked within 7 days"), "{log}");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
