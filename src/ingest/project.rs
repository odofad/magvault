//! The project an ingest goes to: an open project by name (a real one before a temp) or by
//! id, a new temp project otherwise, its requirements, and the lines written to its log.

use super::*;

/// The mismatch in the project log (database) and the daily log (server side).
pub fn log_to_project(db: &Db, log: &Log, project: &ProjectChoice, mag_id: &str, folder: &str, line: &str) {
    let msg = format!("{} Mag {folder}: {line}", cardinfo::WARNING);
    let now = time::iso_utc(time::now_secs());
    if let Err(e) = crate::projects::store::add_log(db, project.id(), Some(mag_id), Level::Warn, &msg, &now) {
        log.error(
            "project",
            &format!("project {}: could not write to the project log: {}", project.name(), e.msg()),
            &[],
        );
    }
    log.warn("project", &format!("project {}: {msg}", project.name()));
}

/// Server: pick an open project from the database by `--project-id` or `--project`
/// (PLAN.md "Producer key": open real project, then a known temp project, then a new temp
/// project, whose frame rate is `--require-fps` or the card's; ingest never creates a real
/// project).
pub fn choose_project(db: &Db, a: &Args, card: &cardinfo::Summary) -> Result<ProjectChoice> {
    if let Some(id) = &a.project_id {
        let row =
            crate::projects::store::by_id(db, id)?.ok_or_else(|| Error::new(format!("project {id} not found")))?;
        if !row.open {
            crate::bail!("project {} [{id}] is closed; closed projects do not receive new mags", row.name);
        }
        if let Some(name) = &a.project {
            if !crate::projects::same_name(&row.name, name) {
                crate::bail!("--project {name:?} does not match the name of project {id} ({:?})", row.name);
            }
        }
        let p = ProjectChoice::from(row);
        let current = project_requirements(db, &p)?;
        return with_requirements(p, a, &current, card);
    }
    let name = project_name_arg(a)?;
    let rows: Vec<Known> = crate::projects::store::by_name(db, &name)?
        .into_iter()
        .map(|p| Known { id: p.id, name: p.name, open: p.open, kind: p.kind })
        .collect();
    let p = pick_project(&name, &rows)?;
    let current = project_requirements(db, &p)?;
    with_requirements(p, a, &current, card)
}

/// What the project asks of this card: its requirements, with the card's own frame rate
/// where it has none yet. The clips of a mixed card at other rates are then warned about
/// (issue 83).
pub fn requirements_with(db: &Db, p: &ProjectChoice, card: &cardinfo::Summary) -> Result<Requirements> {
    Ok(p.with_rate_of(project_requirements(db, p)?, card))
}

/// Requirements stored for a project (a new one: what it is created with).
fn project_requirements(db: &Db, p: &ProjectChoice) -> Result<Requirements> {
    match p {
        ProjectChoice::New { req, .. } => Ok(*req),
        ProjectChoice::Existing { id, .. } => {
            Ok(crate::projects::store::by_id(db, id)?.map(|p| p.requirements).unwrap_or_default())
        }
    }
}

/// Said when a new temp project has no frame rate, and its first card's clips do not agree on one.
pub fn fps_needed() -> String {
    format!(
        "a new temp project needs a frame rate, and this card does not give one: --require-fps {} (resolution and GOP are optional)",
        crate::cardinfo::fps_choices()
    )
}

/// The requirements of a new temp project made with this card: the frame rate given, else the
/// one all its clips have. A card of photos has none to give, and the project waits for one.
pub fn new_temp(given: Requirements, card: &cardinfo::Summary) -> Result<Requirements> {
    let req = Requirements { fps: given.fps.or(card.only_rate()), ..given };
    if req.fps.is_none() && !card.only_photos() {
        return Err(Error::with(ErrorKind::Missing, fps_needed()));
    }
    Ok(req)
}

/// `--require-*` flags: they set a new temp project's requirements ([`new_temp`]). An existing project keeps its own; different flags are refused
/// rather than ignored.
pub fn with_requirements(
    p: ProjectChoice,
    a: &Args,
    current: &Requirements,
    card: &cardinfo::Summary,
) -> Result<ProjectChoice> {
    match (p, &a.requirements) {
        (ProjectChoice::New { id, name, req, notes }, given) => {
            let req = new_temp(given.unwrap_or(req), card)?;
            Ok(ProjectChoice::New { id, name, req, notes })
        }
        (p @ ProjectChoice::Existing { .. }, Some(r)) if r != current => Err(Error::new(format!(
            "project {} already exists with requirements {}; requirements are set when a project is created (given: {})",
            p.name(),
            current.display(),
            r.display()
        ))),
        (p, _) => Ok(p),
    }
}

pub fn project_name_arg(a: &Args) -> Result<String> {
    let Some(name) = a.project.as_deref().map(str::trim).filter(|n| !n.is_empty()) else {
        crate::bail!(
            "choose a project: --project <name> (an open project, or a new temp project) or --project-id <uuid>"
        );
    };
    check_card_field("project name", name)?;
    Ok(name.to_string())
}

/// A project known by name (from the database, or the client's list).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub open: bool,
    pub kind: Kind,
}

/// From all projects with this name: the one open real project; else the one open temp
/// project; else a new temp project (its requirements come from the flags). Several open
/// projects of the same kind need `--project-id`; a name used only by closed projects is
/// refused. Never a name match across to another project: the name picks among projects
/// with exactly this name (PLAN.md "Temp project names": no auto-merge).
pub fn pick_project(name: &str, rows: &[Known]) -> Result<ProjectChoice> {
    for kind in [Kind::Unassigned, Kind::Real, Kind::Temp] {
        let open: Vec<&Known> = rows.iter().filter(|r| r.open && r.kind == kind).collect();
        match open.as_slice() {
            [] => continue,
            [one] => {
                return Ok(ProjectChoice::Existing {
                    id: one.id.clone(),
                    name: one.name.clone(),
                    status: crate::projects::store::ProjectStatus::Open,
                    kind,
                })
            }
            many => {
                return Err(Error::new(format!(
                    "{} open {} projects are named {name:?}; pick one with --project-id ({})",
                    many.len(),
                    kind.as_str(),
                    many.iter().map(|r| r.id.clone()).collect::<Vec<_>>().join(", ")
                )))
            }
        }
    }
    if !rows.is_empty() {
        crate::bail!("project {name:?} exists but is closed; closed projects are hidden from ingest. Use another name or reopen it first.");
    }
    Ok(ProjectChoice::New {
        id: util::uuid_v4()?,
        name: name.to_string(),
        req: Requirements::default(),
        notes: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{existing, fps, known, with_flags, CLOSED, REAL};
    use super::*;
    use crate::projects::store::{self as projects, ProjectStatus};
    use crate::testkit;

    fn video() -> cardinfo::Summary {
        cardinfo::summarize_stored(&[(Some("50".into()), None, None)])
    }

    fn photos() -> cardinfo::Summary {
        cardinfo::Summary { photos: 3, ..cardinfo::summarize_stored(&[]) }
    }

    #[test]
    fn a_card_of_photos_only_makes_a_project_with_no_frame_rate_and_the_first_video_sets_it() {
        let new = pick_project("Night", &[]).unwrap();
        let none = Requirements::default();
        let p = with_requirements(new, &with_flags(None), &none, &photos()).unwrap().taking_rate_of(&photos());
        assert!(matches!(&p, ProjectChoice::New { req, .. } if req.fps.is_none()));
        assert_eq!(none.on_card(), "none", "its mag card still says that it is a temp's");
        assert_eq!(Requirements::parse("none"), none);
        let p = p.taking_rate_of(&video());
        assert!(matches!(&p, ProjectChoice::New { req, .. } if *req == fps(50)));
        assert_eq!(p.with_rate_of(fps(25), &video()), fps(25), "a rate that is set stays");
        assert_eq!(existing(REAL, Kind::Unassigned).with_rate_of(none, &video()), none, "Unassigned asks for none");
    }

    #[test]
    fn an_open_real_project_is_chosen_before_an_open_temp_of_the_same_name() {
        let rows = [known("t", true, Kind::Temp), known("r", true, Kind::Real), known("old", false, Kind::Real)];
        let p = pick_project("Night", &rows).unwrap();
        assert_eq!((p.id(), p.kind(), p.status()), ("r", Kind::Real, crate::projects::store::ProjectStatus::Open));
        let p = pick_project("Night", &rows[..1]).unwrap();
        assert_eq!((p.id(), p.kind()), ("t", Kind::Temp), "the open temp when there is no open real project");
    }

    #[test]
    fn two_open_projects_of_one_kind_and_name_need_a_project_id() {
        for kind in [Kind::Real, Kind::Temp] {
            assert!(pick_project("Night", &[known("a", true, kind), known("b", true, kind)]).is_err(), "{kind}");
        }
    }

    #[test]
    fn a_name_used_only_by_closed_projects_is_refused_not_reused() {
        assert!(pick_project("Night", &[known("a", false, Kind::Real), known("b", false, Kind::Temp)]).is_err());
    }

    #[test]
    fn an_unknown_name_becomes_a_new_open_temp_project() {
        let p = pick_project("Night", &[]).unwrap();
        match &p {
            ProjectChoice::New { id, name, req, notes } => {
                assert!(util::uuid_ok(id), "a fresh project UUID");
                assert_eq!(name, "Night");
                assert!(req.is_empty() && notes.is_empty(), "requirements come from the flags later");
            }
            other => panic!("expected a new project, got {other:?}"),
        }
        assert_eq!((p.kind(), p.status()), (Kind::Temp, crate::projects::store::ProjectStatus::Open));
        assert!(p.summary_line().contains("(T)"), "a temp project is marked (T) in the summary");
        assert!(!existing(REAL, Kind::Real).summary_line().contains("(T)"));
    }

    #[test]
    fn a_new_temp_project_takes_its_frame_rate_from_the_flags_else_from_the_card() {
        let new = || pick_project("Night", &[]).unwrap();
        let none = Requirements::default();
        let p = with_requirements(new(), &with_flags(Some(fps(25))), &none, &video()).unwrap();
        assert!(matches!(p, ProjectChoice::New { req, .. } if req == fps(25)));
        for flags in [None, Some(none)] {
            let p = with_requirements(new(), &with_flags(flags), &none, &video()).unwrap();
            assert!(matches!(p, ProjectChoice::New { req, .. } if req == fps(50)), "all its clips are 50");
        }
        let clip = |r: &str| (Some(r.to_string()), None, None);
        for rates in [vec![clip("25"), clip("50")], vec![]] {
            let card = cardinfo::summarize_stored(&rates);
            let e = with_requirements(new(), &with_flags(None), &none, &card).unwrap_err();
            assert_eq!((e.kind(), e.msg()), (ErrorKind::Missing, fps_needed().as_str()), "{rates:?}");
        }
    }

    #[test]
    fn a_mixed_card_is_warned_about_also_when_it_sets_the_projects_rate() {
        let s = testkit::server("ingest-mixed-first");
        testkit::project(&s.db, REAL, "Night", Kind::Real, None);
        let clip = |r: &str| (Some(r.to_string()), None, None);
        let card = cardinfo::summarize_stored(&[clip("25"), clip("25"), clip("50")]);
        let req = requirements_with(&s.db, &existing(REAL, Kind::Real), &card).unwrap();
        assert_eq!(req, fps(25));
        assert!(!req.check(&card).ok());
    }

    #[test]
    fn an_existing_project_keeps_its_requirements_and_refuses_different_flags() {
        let current = fps(25);
        let p = with_requirements(existing(REAL, Kind::Real), &with_flags(None), &current, &video()).unwrap();
        assert_eq!(p.id(), REAL);
        assert!(with_requirements(existing(REAL, Kind::Real), &with_flags(Some(fps(25))), &current, &video()).is_ok());
        assert!(with_requirements(existing(REAL, Kind::Real), &with_flags(Some(fps(50))), &current, &video()).is_err());
    }

    #[test]
    fn the_project_name_is_required_trimmed_and_free_of_the_field_separator() {
        let named = |n: &str| Args { project: Some(n.into()), ..Default::default() };
        assert_eq!(project_name_arg(&named("  Night  ")).unwrap(), "Night");
        assert!(project_name_arg(&Args::default()).is_err());
        assert!(project_name_arg(&named("   ")).is_err());
        assert!(project_name_arg(&named("Night | Day")).is_err());
    }

    #[test]
    fn a_project_id_must_name_an_open_project_and_agree_with_a_given_name() {
        let s = testkit::server("ingest-choose");
        testkit::project(&s.db, REAL, "Night", Kind::Real, Some(25));
        testkit::project(&s.db, CLOSED, "Old", Kind::Real, Some(25));
        projects::set_status(&s.db, CLOSED, ProjectStatus::Closed, "2026-12-01T11:00:00Z").unwrap();
        let by_id = |id: &str, name: Option<&str>| Args {
            project_id: Some(id.into()),
            project: name.map(String::from),
            ..Default::default()
        };
        let p = choose_project(&s.db, &by_id(REAL, None), &video()).unwrap();
        assert_eq!((p.id(), p.kind()), (REAL, Kind::Real));
        assert!(choose_project(&s.db, &by_id(REAL, Some("Night")), &video()).is_ok());
        assert!(choose_project(&s.db, &by_id(REAL, Some("night")), &video()).is_ok(), "D49: any letter case");
        assert!(choose_project(&s.db, &by_id(REAL, Some("Day")), &video()).is_err(), "the name of another project");
        assert!(choose_project(&s.db, &by_id(CLOSED, None), &video()).is_err(), "closed");
        assert!(
            choose_project(&s.db, &by_id("cce28b9f-0000-4000-8000-0000000000ff", None), &video()).is_err(),
            "unknown"
        );
        let p = choose_project(&s.db, &Args { project: Some("Night".into()), ..Default::default() }, &video()).unwrap();
        assert_eq!(p.id(), REAL, "by name");
        let p = choose_project(&s.db, &Args { project: Some("NIGHT".into()), ..Default::default() }, &video()).unwrap();
        assert_eq!((p.id(), p.name()), (REAL, "Night"), "D49: no second temp beside Night; the stored name");
        assert_eq!(project_requirements(&s.db, &p).unwrap(), fps(25), "the stored requirements are checked");
        let p = choose_project(&s.db, &Args { project: Some("unassigned".into()), ..Default::default() }, &video())
            .unwrap();
        assert_eq!((p.id(), p.kind()), (projects::UNASSIGNED_ID, Kind::Unassigned), "D4: the fixed project");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_requirements_mismatch_goes_to_the_project_log_and_the_daily_log() {
        let s = testkit::server("ingest-mismatch");
        testkit::project(&s.db, REAL, "Night", Kind::Real, Some(25));
        testkit::mag(&s.db, "m1", REAL, &[("A/C1.MP4", b"one")]);
        let log = Log::new(&s.cfg.paths.logs);
        log_to_project(&s.db, &log, &existing(REAL, Kind::Real), "m1", "20261201_m1", "frame rate 50");
        assert_eq!(projects::warning_count(&s.db, REAL).unwrap(), 1);
        let line = projects::all_log_lines(&s.db, REAL).unwrap().pop().unwrap();
        assert_eq!(line.level, Level::Warn.as_str());
        let text = testkit::log_text(&s.cfg.paths.logs);
        assert_eq!(text.lines().filter(|l| l.contains("  WARN   project ")).count(), 1, "{text}");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
