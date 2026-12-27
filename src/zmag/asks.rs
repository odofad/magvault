//! Asking for a cold mag (`mag-pull`): a person does in the Library (PLAN.md D66), and a
//! program with the right (PLAN.md D36, docs/app-access.md §10b). serve checks it by rule and
//! queues it beside the exports' own cold pulls ([`super::pull`] does the pulling, one way for
//! all three). `pull-cancel` takes one back. A program's that waited [`WAIT_DAYS`] expires; a
//! person's waits until the mag is back.
//!
//! Who may ask is the queue's to say (`projects::spool`): anybody at the server, a program
//! from its own inbox, a reader key with the right.

use super::store::{self, PlacementStatus};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::library::store::{open_pulls, set_pull, Asker, OpenPull, PullStatus};
use crate::log::Log;
use crate::mag::store::{MagSize, MagStatus};
use crate::time;

/// The most requests one program may have waiting.
pub const WAITING_MAX: usize = 20;
/// Days a program's request waits for its zmag.
pub const WAIT_DAYS: i64 = 7;
/// The longest reason a program may give, in bytes.
pub const REASON_MAX: usize = 200;

/// The zmags with a complete copy of `mag`: the primary first, then the one seen last, the
/// likeliest to be at hand.
///
/// # Errors
/// A database error.
pub fn holders(db: &Db, mag: &str) -> Result<Vec<String>> {
    let known = store::zmags(db)?;
    let rank =
        |id: &str| known.iter().find(|z| z.id == id).map(|z| (z.role == super::Role::Primary, z.last_seen_at.clone()));
    let mut zmags: Vec<String> = store::placements(db)?
        .into_iter()
        .filter(|p| p.mag_id == mag && p.status == PlacementStatus::Complete)
        .map(|p| p.zmag_id)
        .collect();
    zmags.sort_by_key(|z| std::cmp::Reverse(rank(z)));
    Ok(zmags)
}

/// `mag-pull`: `mag` (its folder or its id) back from its zmag, asked `by` a program or a person.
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
    let program = crate::projects::sender::is_program(by);
    let theirs = |p: &&OpenPull| match p.asker() {
        Asker::Program => program && p.by == by,
        // One person's request is every person's: whoever asked, the mag comes back for all.
        Asker::Person => !program,
        Asker::Export => false,
    };
    if open.iter().filter(theirs).any(|p| p.mag_id == m.id) {
        return Ok(format!("{} is asked for already; it waits", m.folder));
    }
    if program && open.iter().filter(theirs).count() >= WAITING_MAX {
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
    if here {
        return Ok(format!("{} is still on the server; it is online again in a moment", m.folder));
    }
    Ok(format!("{} is asked for; it comes back from {} when that is docked", m.folder, zmags.join(" or ")))
}

/// What the mags asked for already take once they are back, `but` those being asked about.
fn waiting(sizes: &[MagSize], open: &[OpenPull], but: &[String]) -> u64 {
    let waits =
        |s: &&MagSize| !but.contains(&s.id) && s.status == MagStatus::Cold && open.iter().any(|p| p.mag_id == s.id);
    sizes.iter().filter(waits).map(|s| s.size).sum()
}

/// What bringing cold mags back needs, for the question before it is asked (PLAN.md D66).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needs {
    pub size: u64,
    /// The room on the server beside the mags asked for already; `None`: not known.
    pub free: Option<u64>,
    /// For each mag, the zmags with a whole copy of it, the one to dock first at the head.
    pub zmags: Vec<Vec<String>>,
}

/// What bringing `mags` (ids) back needs.
///
/// # Errors
/// A database error.
pub fn needs(cfg: &Config, db: &Db, mags: &[String]) -> Result<Needs> {
    let sizes = crate::mag::store::sizes(db)?;
    let before = waiting(&sizes, &open_pulls(db)?, mags);
    Ok(Needs {
        size: sizes.iter().filter(|m| mags.contains(&m.id)).map(|m| m.size).sum(),
        free: super::pull::free_bytes(&cfg.paths.incoming).map(|free| free.saturating_sub(before)),
        zmags: mags.iter().map(|m| holders(db, m)).collect::<Result<_>>()?,
    })
}

/// Is there room for `m` beside the mags already waiting to come back?
fn room(cfg: &Config, m: &MagSize, sizes: &[MagSize], open: &[OpenPull]) -> Result<()> {
    let Some(free) = super::pull::free_bytes(&cfg.paths.incoming) else { return Ok(()) };
    let waiting = waiting(sizes, open, std::slice::from_ref(&m.id));
    if free < m.size.saturating_add(waiting) {
        let (size, free) = (crate::util::human(m.size), crate::util::human(free));
        let beside = match waiting {
            0 => String::new(),
            n => format!(" beside the mags asked for already ({})", crate::util::human(n)),
        };
        crate::bail!("no room for {} ({size}){beside}: {free} free", m.folder);
    }
    Ok(())
}

/// Is `id` a request that waits and that a person made? Then anybody here may cancel it.
///
/// # Errors
/// A database error.
pub fn by_person(db: &Db, id: &str) -> Result<bool> {
    Ok(open_pulls(db)?.iter().any(|p| p.id == id && p.asker() == Asker::Person))
}

/// `pull-cancel`: the waiting request `id`, an export's, a program's or a person's.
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
    let rest = if others > 0 {
        format!("; still waiting for it: {requests}", requests = crate::util::count(others, "other request"))
    } else {
        String::new()
    };
    Ok(format!("the pull of {} {} is cancelled{rest}", p.folder, p.asked()))
}

/// The programs' requests that waited [`WAIT_DAYS`] are cancelled, each with a log line.
///
/// # Errors
/// A database error.
pub fn expire(db: &Db, log: &Log, now: i64) -> Result<()> {
    let before = time::iso_utc(now - WAIT_DAYS * 86_400);
    let old = |p: &OpenPull| p.asker() == Asker::Program && p.status != PullStatus::Pulling && p.asked_at < before;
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
            format!("{} is asked for; it comes back from zmag-01 when that is docked", folder(0))
        );
        assert_eq!(ask(&id(0)).unwrap(), format!("{} is asked for already; it waits", folder(0)), "by its id, once");
        let p = &open_pulls(&s.db).unwrap()[0];
        assert!(p.asker() == Asker::Program && p.by == APP && p.reason == "species run", "{p:?}");
        assert_eq!(p.asked(), "asked by program speciesnet");
        assert!(ask("nosuch").unwrap_err().msg().contains("no mag"));
        assert!(ask(&folder(50)).unwrap_err().msg().contains("online already"));
        s.db.execute("DELETE FROM placements WHERE mag_id = ?1", &[id(1).into()]).unwrap();
        assert!(ask(&folder(1)).unwrap_err().msg().contains("no zmag holds a whole copy"));
        std::fs::create_dir_all(s.cfg.paths.mags.join(folder(1))).unwrap();
        assert!(ask(&folder(1)).unwrap().contains("still on the server"), "warm & cold needs no zmag");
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
    fn a_persons_request_stays_until_the_mag_is_back_and_is_one_for_all_people() {
        const LATER: &str = "2026-12-24T11:00:00Z";
        let s = cold("asks-person", 2);
        ask(&s.cfg, &s.db, &folder(0), "", APP, T).unwrap();
        assert!(
            ask(&s.cfg, &s.db, &id(0), "", "anna", LATER).unwrap().contains("comes back from zmag-01"),
            "a person's own"
        );
        assert!(ask(&s.cfg, &s.db, &id(0), "", "naledi", T).unwrap().contains("asked for already"));
        let asked = time::parse_iso(T).unwrap();
        expire(&s.db, &s.log, asked + 400 * 86_400).unwrap();
        let open = open_pulls(&s.db).unwrap();
        assert_eq!((open.len(), open[0].asker(), open[0].asked().as_str()), (1, Asker::Person, "asked by anna"));
        assert!(by_person(&s.db, &open[0].id).unwrap() && !by_person(&s.db, "no-such").unwrap());
        // What the question says before: the size, and the zmags to dock.
        let n = needs(&s.cfg, &s.db, &[id(0), id(1)]).unwrap();
        assert_eq!((n.size, n.zmags), (6, vec![vec!["zmag-01".to_string()]; 2]));
        assert!(n.free.is_some_and(|f| f > 0));
        // One that failed says why, until it is asked for again.
        set_pull(&s.db, &open[0].id, PullStatus::Failed, None, Some("a file did not match"), T).unwrap();
        let why = || crate::library::store::last_failure(&s.db, &id(0)).unwrap();
        assert_eq!(why(), "a file did not match");
        ask(&s.cfg, &s.db, &id(0), "", "anna", "2027-12-24T10:00:00Z").unwrap();
        assert_eq!(why(), "");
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
                "the pull of {} asked by program speciesnet is cancelled; still waiting for it: 1 other request",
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
