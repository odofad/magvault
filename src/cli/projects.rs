//! `magvault projects …` (client temp projects, the server's Project manager) and the client's
//! `magvault jobcard` (PLAN.md "Offline temp project", "Project manager", "Job card (client)").

use super::args::Cli;
use crate::client::temps;
use crate::error::{Error, Result};
use crate::{cardinfo, client, config, db, log, mag, projects, util};

/// Client `magvault projects [new|edit|delete]` (PLAN.md "Offline temp project"): list the
/// projects this client knows, or create / edit / delete one of its own temp projects.
pub(super) fn client_projects(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    let t = client::Transport::new(cc);
    let online = t.as_ref();
    let known = client::projects(cc, online);
    let reqs = client::requirements(cc, online);
    let pick = |key: &str| -> Result<temps::Known> {
        let m: Vec<&temps::Known> = known.iter().filter(|k| k.id == key || projects::same_name(&k.name, key)).collect();
        match m.as_slice() {
            [one] => Ok((*one).clone()),
            [] => bail!("no project {key:?} known to this client (see `magvault projects`)"),
            _ => bail!("{} projects are named {key:?}; use the UUID", m.len()),
        }
    };
    let flags = |cli: &mut Cli, base: cardinfo::Requirements| -> Result<cardinfo::Requirements> {
        let (f, r, g) = (cli.take("--require-fps"), cli.take("--require-resolution"), cli.take("--require-gop"));
        let given = cardinfo::Requirements::from_flags(f.as_deref(), r.as_deref(), g.as_deref()).map_err(Error::new)?;
        Ok(cardinfo::Requirements {
            fps: given.fps.or(base.fps),
            res: given.res.or(base.res),
            gop: given.gop.or(base.gop),
        })
    };
    let sub = cli.positional.first().cloned();
    match (sub.as_deref(), cli.positional.len()) {
        (None, _) => {
            cli.reject_unknown(&[])?;
            for k in &known {
                let r = reqs.get(&k.id).copied().unwrap_or_default();
                let note = match &k.lock {
                    temps::Lock::Free => "  · local temp, not on the server yet (e edit, delete)".to_string(),
                    temps::Lock::Pending(n) => format!("  · local temp, {mags} not on the server yet (locked)", mags = crate::util::count(*n, "mag")),
                    _ => String::new(),
                };
                println!("{}  {}  requires {}{note}", k.id, util::esc(&k.label()), r.display());
            }
        }
        (Some("new"), 2) => {
            let req = flags(cli, Default::default())?;
            let notes = cli.take("--notes").unwrap_or_default();
            cli.reject_unknown(&[])?;
            let tp = temps::create(cc, &known, &cli.positional[1], req, &notes)?;
            log::Log::new(&cc.logs).info("project", &format!("temp project {} created (requires {})", tp.name, tp.req.display()));
            println!("{}  {} (T)  requires {}  · local temp, not on the server yet", tp.id, util::esc(&tp.name), tp.req.display());
        }
        (Some("edit"), 2) => {
            let k = pick(&cli.positional[1])?;
            let cur = temps::get(cc, &k.id);
            if cur.is_none() || !k.lock.editable() {
                bail!("{} cannot be changed here: {}", k.label(), k.lock.why().unwrap_or_default());
            }
            let cur = cur.expect("checked");
            let req = flags(cli, cur.req)?;
            let name = cli.take("--name").unwrap_or(cur.name.clone());
            let notes = cli.take("--notes").unwrap_or(cur.notes.clone());
            cli.reject_unknown(&[])?;
            let tp = temps::edit(cc, &known, &k.id, &name, req, &notes)?;
            log::Log::new(&cc.logs).info("project", &format!("temp project {} edited: name {}, requires {}", cur.name, tp.name, tp.req.display()));
            println!("{}  {} (T)  requires {}", tp.id, util::esc(&tp.name), tp.req.display());
        }
        (Some("delete"), 2) => {
            let yes = cli.flag(&["--yes", "-y"]);
            cli.reject_unknown(&["--yes", "-y"])?;
            let k = pick(&cli.positional[1])?;
            if let Some(why) = k.lock.why() {
                bail!("{} cannot be deleted here: {why}", k.label());
            }
            if !yes && !crate::out::confirm(&format!("Delete temp project {}?", k.label()))? {
                bail!("cancelled; nothing deleted");
            }
            let tp = temps::delete(cc, &known, &k.id)?;
            log::Log::new(&cc.logs).info("project", &format!("temp project {} deleted", tp.name));
            println!("deleted {} (T)", util::esc(&tp.name));
        }
        _ => bail!("usage: magvault projects [new <name> --require-fps <n> | edit <name|uuid> | delete <name|uuid>] (see `magvault projects --help`)"),
    }
    Ok(())
}

/// Server `magvault projects …` (PLAN.md "Project manager — Phase 2"): list projects from the
/// database (read-only, so `magvault-producer` can run it), or send a Project manager request
/// that `serve` applies (the one write path) and print its answer.
/// `magvault projects show <project>` on the server.
fn project_show(db: &db::Db, cli: &mut Cli) -> Result<()> {
    let key = cli.positional.get(1).cloned().ok_or_else(|| Error::new("projects show needs a project".into()))?;
    if cli.positional.len() > 2 {
        bail!("projects show: too many arguments (quote names with spaces)");
    }
    let all = cli.flag(&["--all"]);
    cli.reject_unknown(&["--all"])?;
    let p = projects::store::find(db, &key)?;
    let mags: Vec<String> = mag::store::of_project(db, &p.id)?.into_iter().map(|m| m.folder).collect();
    let log = if all { projects::store::all_log_lines(db, &p.id)? } else { projects::store::log_lines(db, &p.id, 8)? };
    for line in project_lines(&p, &mags, &log) {
        println!("{line}");
    }
    let more = projects::store::log_count(db, &p.id)?.saturating_sub(log.len());
    if more > 0 {
        println!(
            "    … {lines}: magvault projects show {} --all",
            util::shell_word(&p.name),
            lines = crate::util::count(more, "older line")
        );
    }
    Ok(())
}

/// `magvault projects show`: the Project manager's details pane (rulebook §20, parity gap
/// G4): kind and state, requirements, notes, dates, the project's mags and its latest log.
fn project_lines(p: &projects::store::Project, mags: &[String], log: &[projects::store::LogLine]) -> Vec<String> {
    use projects::store::Kind;
    let kind = match (p.kind, p.open) {
        (Kind::Real, true) => "real · open",
        (Kind::Real, false) => "real · closed",
        (Kind::Temp, true) => "temp (T) · open · waiting to be merged or approved",
        (Kind::Temp, false) => "temp (T) · closed",
        (Kind::Unassigned, _) => "Unassigned · mags not sorted into a project yet",
    };
    let mut l = vec![
        util::esc(&p.label()),
        format!("  kind       {kind}"),
        format!("  requires   {}", p.requirements.display()),
    ];
    if !p.notes.is_empty() {
        l.push(format!("  notes      {}", util::esc(&p.notes)));
    }
    l.push(format!("  created    {}", p.created_at));
    if !p.approved_by.is_empty() {
        l.push(match p.merged_into.as_str() {
            "" => format!("  approved   {} by {}", p.approved_at, p.approved_by),
            into => format!("  merged     {} into {into} by {}", p.approved_at, p.approved_by),
        });
    }
    l.push(format!("  uuid       {}", p.id));
    l.push(format!("  mags       {}", mags.len()));
    l.extend(mags.iter().map(|m| format!("    {m}")));
    l.push("  log (latest)".into());
    if log.is_empty() {
        l.push("    (nothing logged)".into());
    }
    l.extend(log.iter().map(|g| format!("    {}  {:<4}  {}", g.at, g.level, util::esc(&g.message))));
    l
}

pub(super) fn server_projects(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let all = cli.flag(&["--all"]);
    let wait = match cli.take("--wait") {
        Some(w) => w.parse::<u64>().map_err(|_| Error::new(format!("--wait {w:?}: whole seconds")))?,
        None => 30,
    };
    let reqs = |cli: &mut Cli, base: cardinfo::Requirements| -> Result<Option<cardinfo::Requirements>> {
        let (f, r, g) = (cli.take("--require-fps"), cli.take("--require-resolution"), cli.take("--require-gop"));
        if f.is_none() && r.is_none() && g.is_none() {
            return Ok(None);
        }
        let given = cardinfo::Requirements::from_flags(f.as_deref(), r.as_deref(), g.as_deref()).map_err(Error::new)?;
        Ok(Some(cardinfo::Requirements {
            fps: given.fps.or(base.fps),
            res: given.res.or(base.res),
            gop: given.gop.or(base.gop),
        }))
    };
    let db = || db::Db::open_readonly(&cfg.paths.db_file());
    let sub = cli.positional.first().cloned();
    let action = match sub.as_deref() {
        None => {
            cli.reject_unknown(&["--all"])?;
            let db = db()?;
            for p in projects::store::list(&db)?.into_iter().filter(|p| all || p.open) {
                let warns = projects::store::warning_count(&db, &p.id)?;
                let log = if warns > 0 {
                    format!("  · {warnings} in the project log", warnings = crate::util::count(warns, "warning"))
                } else {
                    String::new()
                };
                let closed = if p.open { "" } else { "  · closed" };
                println!("{}  {}  requires {}{closed}{log}", p.id, util::esc(&p.label()), p.requirements.display());
            }
            return Ok(());
        }
        Some("show") => return project_show(&db()?, cli),
        Some(a) if a.parse::<projects::RequestAction>().is_ok_and(|a| a.group() == projects::Group::Project) => {
            a.parse::<projects::RequestAction>()?
        }
        Some(other) => {
            bail!(
                "unknown projects action {other:?} (show, create, merge, approve, rename, requirements, close, reopen)"
            )
        }
    };
    let pos = cli.positional.clone();
    let arg = |i: usize, what: &str| -> Result<String> {
        pos.get(i).cloned().ok_or_else(|| Error::new(format!("projects {} needs {what}", pos[0])))
    };
    if pos.len() > 2 {
        bail!("projects {}: too many arguments (quote names with spaces)", pos[0]);
    }
    use projects::{Request, RequestAction as A};
    let req = match action {
        A::Create => {
            let notes = cli.take("--notes").unwrap_or_default();
            Request::create(&arg(1, "a name")?, reqs(cli, Default::default())?, &notes)?
        }
        A::Merge => {
            let db = db()?;
            let temp = projects::store::find(&db, &arg(1, "the temp project")?)?.id;
            let into =
                cli.take("--into").ok_or_else(|| Error::new("projects merge needs --into <real project>".into()))?;
            Request::merge(&temp, &projects::store::find(&db, &into)?.id)?
        }
        A::Approve => {
            let temp = projects::store::find(&db()?, &arg(1, "the temp project")?)?.id;
            Request::named(A::Approve, &temp, &cli.take("--name").unwrap_or_default())?
        }
        A::Rename => {
            let p = projects::store::find(&db()?, &arg(1, "the project")?)?.id;
            let name =
                cli.take("--name").ok_or_else(|| Error::new("projects rename needs --name <new name>".into()))?;
            Request::named(A::Rename, &p, &name)?
        }
        A::Requirements => {
            let p = projects::store::find(&db()?, &arg(1, "the project")?)?;
            let req = reqs(cli, p.requirements)?.ok_or_else(|| {
                Error::new("projects requirements needs --require-fps, --require-resolution or --require-gop".into())
            })?;
            Request::requirements(&p.id, req)?
        }
        // close, reopen
        a => Request::on_project(a, &projects::store::find(&db()?, &arg(1, "the project")?)?.id)?,
    };
    cli.reject_unknown(&[])?;
    let o = projects::run(cfg, &req, std::time::Duration::from_secs(wait))?;
    println!("{}", util::esc(&o.message));
    if req.action == A::Create {
        println!("  project {}", o.project);
    }
    Ok(())
}

/// The requirement lines of a Job card.
fn jobcard_lines(r: &cardinfo::Requirements) -> Vec<String> {
    if r.is_empty() {
        return vec!["no requirements set (the producer has not set the Job card)".into()];
    }
    let v = |o: Option<String>| o.unwrap_or_else(|| "any".into());
    vec![
        format!("frame rate  {}", v(r.fps.map(|f| format!("{f} fps")))),
        format!("resolution  {}", v(r.res.map(|x| x.as_str().to_string()))),
        format!("GOP         {}", v(r.gop.map(|g| g.as_str().to_string()))),
    ]
}

/// Client `magvault jobcard [<project>] [--require-…]` (PLAN.md "Job card (client)"): show
/// the requirements of open projects; a producer key may change them on an open project
/// (the gate checks the key, serve applies and logs it with the key's label).
pub(super) fn client_jobcard(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    let (f, r, g) = (cli.take("--require-fps"), cli.take("--require-resolution"), cli.take("--require-gop"));
    cli.reject_unknown(&[])?;
    let t = client::Transport::new(cc);
    let known = client::projects(cc, t.as_ref());
    let reqs = client::requirements(cc, t.as_ref());
    let role = client::role(cc, t.as_ref()).map(crate::gate::Role::manages_projects);
    let role_line = match role {
        Some(true) => "this key: producer (may change the Job card of an open project)",
        Some(false) => "this key: operator (the Job card is read-only)",
        None => "this key: not known yet (the server has not been reached)",
    };
    let set = f.is_some() || r.is_some() || g.is_some();
    match cli.positional.as_slice() {
        [] if !set => {
            println!("{role_line}");
            for k in &known {
                let req = reqs.get(&k.id).copied().unwrap_or_default();
                println!("{}  {}", util::esc(&k.label()), jobcard_lines(&req).join(" · "));
            }
            Ok(())
        }
        [key] => {
            let m: Vec<&temps::Known> =
                known.iter().filter(|k| &k.id == key || projects::same_name(&k.name, key)).collect();
            let k = match m.as_slice() {
                [one] => *one,
                [] => bail!("no open project {key:?} known to this client (see `magvault jobcard`)"),
                _ => bail!("{} projects are named {key:?}; use the UUID", m.len()),
            };
            let cur = reqs.get(&k.id).copied().unwrap_or_default();
            if !set {
                println!("Job card  {}", util::esc(&k.label()));
                for l in jobcard_lines(&cur) {
                    println!("  {l}");
                }
                println!("{role_line}");
                return Ok(());
            }
            if k.local() {
                bail!(
                    "{} is a local temp project (not on the server yet); change it with `magvault projects edit`",
                    k.label()
                );
            }
            let given =
                cardinfo::Requirements::from_flags(f.as_deref(), r.as_deref(), g.as_deref()).map_err(Error::new)?;
            let new = cardinfo::Requirements {
                fps: given.fps.or(cur.fps),
                res: given.res.or(cur.res),
                gop: given.gop.or(cur.gop),
            };
            if new.fps.is_none() {
                bail!("a frame rate is required (--require-fps {})", crate::cardinfo::fps_choices());
            }
            let t = t.ok_or_else(|| Error::new("no server configured (server_host in path.conf)".into()))?;
            let log = log::Log::new(&cc.logs);
            let msg = match t.jobcard(&k.id, &new) {
                Ok(m) => m,
                Err(e) => {
                    log.warn("project", &crate::projects::jobcard::log_line(&k.label(), Err(e.msg())));
                    return Err(e);
                }
            };
            log.info("project", &crate::projects::jobcard::log_line(&k.label(), Ok(&msg)));
            println!("{}", util::esc(&msg));
            Ok(())
        }
        _ => bail!(
            "usage: magvault jobcard [<project>] [--require-fps <n>] [--require-resolution <r>] [--require-gop <g>]"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_card_shows_every_requirement_and_any_for_one_not_set() {
        assert_eq!(jobcard_lines(&cardinfo::Requirements::default()).len(), 1, "one line: none set");
        let r = cardinfo::Requirements { fps: Some(25), ..Default::default() };
        let lines = jobcard_lines(&r);
        assert_eq!(lines.len(), 3, "frame rate, resolution, GOP");
        assert!(lines[0].ends_with("25 fps"));
        assert!(lines[1].ends_with("any") && lines[2].ends_with("any"));
    }

    #[test]
    fn a_projects_details_are_its_kind_requirements_mags_and_latest_log() {
        let p = projects::store::Project {
            id: "cce28b9f-0000-4000-8000-000000000001".into(),
            name: "Dusk".into(),
            kind: projects::store::Kind::Temp,
            open: true,
            requirements: cardinfo::Requirements { fps: Some(25), ..Default::default() },
            notes: "Night unit".into(),
            created_at: "2026-12-01T10:00:00Z".into(),
            approved_at: String::new(),
            approved_by: String::new(),
            merged_into: String::new(),
            mags: 1,
        };
        let log = [projects::store::LogLine {
            at: "2026-12-01T11:00:00Z".into(),
            level: "WARN".into(),
            message: "requirement check of 20261201_a: 50 fps (required 25)".into(),
        }];
        assert_eq!(
            project_lines(&p, &["20261201_a".into()], &log),
            [
                "Dusk (T)",
                "  kind       temp (T) · open · waiting to be merged or approved",
                "  requires   25 fps",
                "  notes      Night unit",
                "  created    2026-12-01T10:00:00Z",
                "  uuid       cce28b9f-0000-4000-8000-000000000001",
                "  mags       1",
                "    20261201_a",
                "  log (latest)",
                "    2026-12-01T11:00:00Z  WARN  requirement check of 20261201_a: 50 fps (required 25)",
            ]
        );
        let closed =
            projects::store::Project { kind: projects::store::Kind::Real, open: false, notes: String::new(), ..p };
        let l = project_lines(&closed, &[], &[]);
        assert_eq!(l[1], "  kind       real · closed");
        assert_eq!(l[l.len() - 3..], ["  mags       0", "  log (latest)", "    (nothing logged)"]);
    }
}
