//! Sorting mags between projects in the Library (PLAN.md D7, D3, D4, D35): `mag-move`,
//! `mag-copy` and `mag-remove`, the admin's, applied by serve in the request's transaction.
//! The mag card is rewritten from the database after the commit (its `# projects`). A
//! request may name several mags: all are sorted, or none.
//!
//! The D3 rules: a mag always has a project (its last one removed, it is in Unassigned);
//! closed projects never take mags and keep the ones they have; a temp project is not a
//! target (it is approved or merged in the Project manager).

use crate::db::Db;
use crate::error::{Error, Result};
use crate::mag::store::{self as mags, Mag};
use crate::projects::store::{self as projects, Kind, Project, UNASSIGNED_ID};
use crate::projects::{Applied, ApplyCtx, Request, RequestAction};

/// Apply a `mag-move`, `mag-copy` or `mag-remove`.
///
/// # Errors
/// What makes serve refuse it (a closed or temp target, a mag not in the project it leaves,
/// already in the target), or a database error.
pub fn apply_tx(cx: &ApplyCtx, r: &Request) -> Result<Applied> {
    let b = r.library()?;
    let names = crate::mag::names::Names::load(cx.db, &crate::profiles::load_cameras(&cx.cfg.paths.cameras).profiles)?;
    let mut done = Applied::default();
    let mut said = Vec::new();
    for id in b.mags() {
        let one = sort_one(cx, r, id, &names).map_err(|e| match b.also.len() {
            0 => e,
            n => Error::with(e.kind(), format!("{}; none of the {} mags was changed", e.msg(), n + 1)),
        })?;
        done.project = one.project;
        done.cards.extend(one.cards);
        said.push(one.message);
    }
    done.message = match said.as_slice() {
        [one] => one.clone(),
        all => format!("{} mags: {}", all.len(), all.join("; ")),
    };
    Ok(done)
}

fn sort_one(cx: &ApplyCtx, r: &Request, id: &str, names: &crate::mag::names::Names) -> Result<Applied> {
    let b = r.library()?;
    let m = mags::get(cx.db, id)?.ok_or_else(|| Error::new(format!("no mag {id}")))?;
    let name = names.or_folder(&m.id, &m.folder, None).to_string();
    let (message, project) = match r.action {
        RequestAction::MagMove => moved(cx, &m, &name, &b.project, &b.target)?,
        RequestAction::MagCopy => copied(cx, &m, &name, &b.target)?,
        RequestAction::MagRemove => removed(cx, &m, &name, &b.project)?,
        other => crate::bail!("{other} is not a mag's sorting"),
    };
    Ok(Applied { message, project, cards: vec![(m.id, m.folder)] })
}

/// The project a mag goes to: open, and real or Unassigned.
fn target(db: &Db, id: &str) -> Result<Project> {
    let p = projects::get(db, id)?;
    if !p.open {
        crate::bail!("{} is closed: a closed project takes no mags", p.label());
    }
    if p.kind == Kind::Temp {
        crate::bail!("{} is a temp project: approve or merge it in the Project manager first", p.label());
    }
    Ok(p)
}

/// The project a mag leaves: one it is in, and open (a closed project keeps its mags).
fn source(db: &Db, m: &Mag, name: &str, id: &str) -> Result<Project> {
    let p = projects::get(db, id)?;
    if !in_project(db, m, &p.id)? {
        crate::bail!("{name} is not in {}", p.label());
    }
    if !p.open {
        crate::bail!("{} is closed: a closed project keeps its mags", p.label());
    }
    Ok(p)
}

fn in_project(db: &Db, m: &Mag, project: &str) -> Result<bool> {
    Ok(mags::projects_of(db, &m.id)?.iter().any(|p| p.project_id == project))
}

fn moved(cx: &ApplyCtx, m: &Mag, name: &str, from: &str, to: &str) -> Result<(String, String)> {
    let (from, to) = (source(cx.db, m, name, from)?, target(cx.db, to)?);
    if from.id == to.id {
        crate::bail!("{name} is in {} already", to.label());
    }
    if in_project(cx.db, m, &to.id)? {
        crate::bail!("{name} is in {} already: remove it from {} instead (u)", to.label(), from.label());
    }
    let n = mags::move_mag(cx.db, &m.id, &from.id, &to.id, cx.now, cx.by)?;
    let warned = checked(cx, m, &to)?;
    Ok((format!("{name} moved from {} to {} (mag {n} there){warned}", from.label(), to.label()), to.id))
}

fn copied(cx: &ApplyCtx, m: &Mag, name: &str, to: &str) -> Result<(String, String)> {
    let to = target(cx.db, to)?;
    if in_project(cx.db, m, &to.id)? {
        crate::bail!("{name} is in {} already", to.label());
    }
    let n = mags::link_mag(cx.db, &m.id, &to.id, cx.now, cx.by)?;
    // A mag that is sorted leaves Unassigned (D4: it holds what is not sorted yet).
    let left = if to.id != UNASSIGNED_ID && in_project(cx.db, m, UNASSIGNED_ID)? {
        mags::move_mag(cx.db, &m.id, UNASSIGNED_ID, &to.id, cx.now, cx.by)?;
        " (out of Unassigned)"
    } else {
        touch(cx, m)?;
        ""
    };
    let warned = checked(cx, m, &to)?;
    Ok((format!("{name} copied to {} (mag {n} there){left}{warned}", to.label()), to.id))
}

fn removed(cx: &ApplyCtx, m: &Mag, name: &str, from: &str) -> Result<(String, String)> {
    let from = source(cx.db, m, name, from)?;
    let others = mags::projects_of(cx.db, &m.id)?.into_iter().filter(|p| p.project_id != from.id).count();
    if others == 0 && from.id == UNASSIGNED_ID {
        crate::bail!("{name} is only in Unassigned: a mag always has a project (move it with m)");
    }
    if others == 0 {
        // Its last project: it goes back to Unassigned (D3, D4).
        mags::move_mag(cx.db, &m.id, &from.id, UNASSIGNED_ID, cx.now, cx.by)?;
        return Ok((format!("{name} removed from {}: back in Unassigned", from.label()), from.id));
    }
    mags::unlink_mag(cx.db, &m.id, &from.id, cx.now, cx.by)?;
    touch(cx, m)?;
    Ok((
        format!(
            "{name} removed from {} (in {projects})",
            from.label(),
            projects = crate::util::count(others, "other project")
        ),
        from.id,
    ))
}

fn touch(cx: &ApplyCtx, m: &Mag) -> Result<()> {
    cx.db.execute("UPDATE mags SET updated_at = ?2 WHERE id = ?1", &[m.id.as_str().into(), cx.now.into()]).map(drop)
}

/// The target's requirements, checked as a merge checks them: a mag that does not meet
/// them is noted in the project's log and said.
fn checked(cx: &ApplyCtx, m: &Mag, to: &Project) -> Result<String> {
    let n = crate::projects::recheck_mags(cx.db, cx.log, to, &[(m.id.clone(), m.folder.clone())], cx.now)?;
    Ok(if n > 0 { "; it does not meet the project's requirements (project log)".into() } else { String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::testkit::{self, Server};

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const Q: &str = "cce28b9f-0000-4000-8000-0000000000a2";
    const CLOSED: &str = "cce28b9f-0000-4000-8000-0000000000a3";
    const TEMP: &str = "cce28b9f-0000-4000-8000-0000000000a4";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const U: &str = "cce28b9f-0000-4000-8000-0000000000b2";
    const N: &str = "cce28b9f-0000-4000-8000-0000000000b3";

    fn install(name: &str) -> Server {
        let s = testkit::server(name);
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::project(&s.db, Q, "Karoo", Kind::Real, Some(25));
        testkit::project(&s.db, CLOSED, "Old", Kind::Real, Some(25));
        testkit::project(&s.db, TEMP, "Night", Kind::Temp, None);
        s.db.execute("UPDATE projects SET status = 'closed' WHERE id = ?1", &[CLOSED.into()]).unwrap();
        testkit::mag_on_disk(&s, M, P, &[("A/C1.MP4", b"one")]);
        testkit::mag_on_disk(&s, U, UNASSIGNED_ID, &[("B/C2.MP4", b"two")]);
        s
    }

    fn send(s: &Server, r: Request) -> Result<String> {
        let log = crate::log::Log::new(&s.cfg.paths.logs);
        crate::projects::apply(&s.cfg, &s.db, &log, &r, "odofad").map(|(m, _)| m)
    }

    fn projects_of(s: &Server, mag: &str) -> Vec<String> {
        mags::projects_of(&s.db, mag).unwrap().into_iter().map(|p| p.project_name).collect()
    }

    fn card_projects(s: &Server, mag: &str) -> Vec<String> {
        let dir = s.cfg.paths.mags.join(testkit::folder(mag));
        let card = crate::magcard::MagCard::parse(&std::fs::read_to_string(dir.join("magcard.txt")).unwrap()).unwrap();
        card.projects.into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn a_mag_moves_copies_and_is_removed_by_the_d3_rules_and_its_card_follows() {
        let s = install("lib-sort");
        let msg = send(&s, Request::mag_move(M, P, Q).unwrap()).unwrap();
        assert!(msg.contains("moved from Bamba to Karoo (mag 1 there)"), "{msg}");
        assert_eq!(projects_of(&s, M), ["Karoo"]);
        assert_eq!(card_projects(&s, M), ["Karoo"], "the card follows");
        let primary: String = s.db.query("SELECT primary_project_id FROM mags WHERE id = ?1", &[M.into()]).unwrap()[0]
            [0]
        .text()
        .unwrap()
        .into();
        assert_eq!(primary, Q, "shot for the project it left: now for the one it went to (D39)");
        let msg = send(&s, Request::mag_copy(M, P).unwrap()).unwrap();
        assert!(msg.contains("copied to Bamba (mag 1 there)"), "its old number back: {msg}");
        let mut both = projects_of(&s, M);
        both.sort();
        assert_eq!(both, ["Bamba", "Karoo"]);
        let msg = send(&s, Request::mag_remove(M, Q).unwrap()).unwrap();
        assert!(msg.contains("removed from Karoo (in 1 other project)"), "{msg}");
        let msg = send(&s, Request::mag_remove(M, P).unwrap()).unwrap();
        assert!(msg.ends_with("removed from Bamba: back in Unassigned"), "{msg}");
        assert_eq!(projects_of(&s, M), ["Unassigned"]);
        assert_eq!(card_projects(&s, M), ["Unassigned"]);
        // Copied out of Unassigned: it leaves it.
        let msg = send(&s, Request::mag_copy(U, P).unwrap()).unwrap();
        assert!(msg.contains("(out of Unassigned)"), "{msg}");
        assert_eq!(projects_of(&s, U), ["Bamba"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn several_mags_in_one_request_are_all_sorted_or_none() {
        let s = install("lib-sort-several");
        testkit::mag_on_disk(&s, N, P, &[("C/C3.MP4", b"three")]);
        // U is not in Bamba: M, before it, stays too.
        let why = send(&s, Request::mag_move(M, P, Q).unwrap().with_mags(&[U.into()])).unwrap_err();
        assert!(why.msg().ends_with("is not in Bamba; none of the 2 mags was changed"), "{}", why.msg());
        assert_eq!(projects_of(&s, M), ["Bamba"]);
        assert_eq!(card_projects(&s, M).len(), card_projects(&s, N).len(), "no card rewritten for it");
        let msg = send(&s, Request::mag_move(M, P, Q).unwrap().with_mags(&[N.into()])).unwrap();
        assert!(
            msg.starts_with("2 mags: ") && msg.contains("(mag 1 there); ") && msg.contains("(mag 2 there)"),
            "{msg}"
        );
        for m in [M, N] {
            assert_eq!(projects_of(&s, m), ["Karoo"]);
            assert_eq!(card_projects(&s, m), ["Karoo"], "each card follows");
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn closed_and_temp_projects_and_a_mags_last_project_are_refused() {
        let s = install("lib-sort-refused");
        let refused = |r: Request| send(&s, r).unwrap_err().msg().to_string();
        assert!(refused(Request::mag_move(M, P, CLOSED).unwrap()).contains("Old is closed: a closed project takes no"));
        assert!(refused(Request::mag_copy(M, TEMP).unwrap()).contains("Night (T) is a temp project"));
        assert!(refused(Request::mag_move(M, Q, P).unwrap()).contains("is not in Karoo"));
        assert!(refused(Request::mag_move(M, P, P).unwrap()).contains("is in Bamba already"));
        assert!(refused(Request::mag_copy(M, P).unwrap()).contains("is in Bamba already"));
        assert!(refused(Request::mag_remove(U, UNASSIGNED_ID).unwrap()).contains("is only in Unassigned"));
        s.db.execute("UPDATE projects SET status = 'closed' WHERE id = ?1", &[P.into()]).unwrap();
        assert!(
            refused(Request::mag_move(M, P, Q).unwrap()).contains("Bamba is closed: a closed project keeps its mags")
        );
        assert_eq!(projects_of(&s, M), ["Bamba"], "nothing changed");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
