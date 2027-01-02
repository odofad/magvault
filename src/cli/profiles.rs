//! `magvault profiles …` on the server (PLAN.md "Profile Editor module"), admin only: the
//! Profile editor from the command line, through the same `profile_edit` (the same checks
//! and warnings), and the same `profile-save` / `profile-delete` requests serve applies and
//! logs under `profiles` (PLAN.md D51). A profile is named by its id (its file name);
//! `--type camera|encoder` when both types have that id.

use super::args::{confirmed, Cli};
use crate::error::{Error, Result};
use crate::profile_edit::{self as pe, Draft, Mark, ProfileKind, Row, LOCKED};
use crate::{config, projects, util};

/// Server `magvault profiles …`.
pub(super) fn server_profiles(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let kind = match cli.take("--type") {
        Some(t) => Some(t.parse::<ProfileKind>().map_err(|_| Error::new(format!("--type {t:?}: camera or encoder")))?),
        None => None,
    };
    let yes = cli.yes();
    let wait = cli.wait()?;
    cli.reject_unknown(&["--yes", "-y"])?;
    super::common::require_admin(cfg, crate::profile_edit::NOT_ADMIN)?;
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let args = &pos[pos.len().min(1)..];
    let lines = match (sub, args) {
        ("list", []) => list_lines(cfg, kind),
        ("show", [id]) => show_lines(cfg, &open(cfg, kind, id)?),
        ("set", [id, fields @ ..]) if !fields.is_empty() => {
            let mut d = open(cfg, kind, id)?;
            fill(&mut d, fields)?;
            save(cfg, &d, wait)?
        }
        ("new", [id, fields @ ..]) => {
            let k = kind.ok_or_else(|| Error::new("profiles new needs --type camera|encoder".into()))?;
            let mut d = Draft::create(k, &k.dir(cfg), id, None)?;
            fill(&mut d, fields)?;
            save(cfg, &d, wait)?
        }
        ("copy", [from, id, fields @ ..]) => {
            let src = open(cfg, kind, from)?;
            let mut d = Draft::create(src.kind, &src.kind.dir(cfg), id, Some(&src))?;
            fill(&mut d, fields)?;
            save(cfg, &d, wait)?
        }
        ("delete", [id]) => {
            let d = open(cfg, kind, id)?;
            warn_in_use(cfg, &d);
            confirmed(yes, &format!("delete {}", d.path.display()))?;
            vec![send(cfg, &projects::Request::profile_delete(d.kind, &d.id())?, wait)?]
        }
        ("list" | "show" | "set" | "new" | "copy" | "delete", _) => {
            bail!("profiles {sub}: wrong arguments (see `magvault profiles --help`)")
        }
        (other, _) => bail!("unknown profiles action {other:?} (list, show, set, new, copy, delete)"),
    };
    for l in lines {
        println!("{}", util::esc(&l));
    }
    Ok(())
}

/// The profile `id` (of `kind`, or of whichever type has it).
fn open(cfg: &config::Config, kind: Option<ProfileKind>, id: &str) -> Result<Draft> {
    // The id is the file name: never a path out of the profile folders.
    if !crate::profiles::valid_id(id) {
        bail!("{:?} is not a profile id (see `magvault profiles`)", util::esc(id));
    }
    let kinds: Vec<ProfileKind> = kind.map_or_else(|| ProfileKind::ALL.to_vec(), |k| vec![k]);
    let found: Vec<(ProfileKind, std::path::PathBuf)> = kinds
        .into_iter()
        .map(|k| (k, k.dir(cfg).join(format!("{id}.{}", k.ext()))))
        .filter(|(_, p)| p.is_file())
        .collect();
    match found.as_slice() {
        [(k, p)] => Draft::open(*k, p),
        [] => bail!("no profile {:?} (see `magvault profiles`)", util::esc(id)),
        _ => bail!("both a camera and an encoder profile are named {id}: add --type"),
    }
}

/// `<field>=<value>` arguments into the draft.
fn fill(d: &mut Draft, fields: &[String]) -> Result<()> {
    for f in fields {
        let (k, v) =
            f.split_once('=').ok_or_else(|| Error::new(format!("{:?}: give <field>=<value>", util::esc(f))))?;
        d.set(k.trim(), v).map_err(Error::new)?;
    }
    Ok(())
}

/// Save as the screen's Ctrl+S: refused, with every ✖, while a check fails; else a
/// `profile-save` request, which serve checks again and applies.
fn save(cfg: &config::Config, d: &Draft, wait: std::time::Duration) -> Result<Vec<String>> {
    let bad: Vec<String> = d.checks().into_iter().filter(|c| c.mark == Mark::Bad).map(|c| c.text).collect();
    if !bad.is_empty() {
        bail!("not saved:\n  ✖ {}", bad.join("\n  ✖ "));
    }
    if !d.dirty() {
        bail!("nothing to save: no value changed");
    }
    warn_in_use(cfg, d);
    Ok(vec![send(cfg, &projects::Request::profile_save(d)?, wait)?])
}

/// Send `r` to serve and wait for its answer.
fn send(cfg: &config::Config, r: &projects::Request, wait: std::time::Duration) -> Result<String> {
    Ok(projects::run(cfg, r, wait)?.message)
}

fn warn_in_use(cfg: &config::Config, d: &Draft) {
    for c in pe::in_use(cfg, d.kind, &d.id()) {
        eprintln!("WARNING: {}: {}", d.id(), c.text);
    }
}

/// Each type's files, each with whether it loads.
fn list_lines(cfg: &config::Config, kind: Option<ProfileKind>) -> Vec<String> {
    let mut out = vec![format!("{:<10}{:<32}check", "type", "id")];
    for k in ProfileKind::ALL.iter().filter(|k| kind.is_none_or(|x| x == **k)) {
        for e in pe::list(*k, &k.dir(cfg)) {
            let check = e.problem.map_or_else(|| "ok".to_string(), |p| format!("PROBLEM: {p}"));
            out.push(format!("{:<10}{:<32}{check}", k.as_str(), e.id));
        }
    }
    if out.len() == 1 {
        out.push("no profiles".into());
    }
    out
}

/// The edit pane and the checks as text.
fn show_lines(cfg: &config::Config, d: &Draft) -> Vec<String> {
    let mut out = vec![format!("{} profile {}  ({})", d.kind, d.id(), d.path.display())];
    out.extend(d.group().map(|g| g.about().to_string()));
    out.push(String::new());
    for r in d.rows() {
        match r {
            Row::Key(k) => out.push(format!("  {k:<20}{}", d.value(k))),
            Row::Locked(what) => out.push(format!("  {what:<20}{LOCKED}")),
            Row::Fact(what, value) => out.push(format!("  {what:<20}{value}")),
        }
    }
    out.push(String::new());
    out.push("checks".into());
    let mut checks = d.checks();
    checks.extend(pe::in_use(cfg, d.kind, &d.id()));
    for c in checks {
        let mark = match c.mark {
            Mark::Ok => "✓",
            Mark::Bad => "✖",
            Mark::Warn => "⚠",
        };
        out.push(format!("  {mark} {}", c.text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_command_saves_through_the_same_checks() {
        let srv = crate::testkit::server("cli-profiles");
        let cfg = &srv.cfg;
        assert!(list_lines(cfg, Some(ProfileKind::Encoder))
            .iter()
            .any(|l| l.contains("default-320p") && l.ends_with("ok")));
        // The id is a file name, never a path out of the profile folders.
        for bad in ["../default-320p", "a/b", ""] {
            assert!(open(cfg, None, bad).unwrap_err().msg().contains("not a profile id"), "{bad}");
        }
        let d = open(cfg, None, "default-320p").unwrap();
        let shown = show_lines(cfg, &d).join("\n");
        assert!(
            shown.contains("  frame rate          source (locked)") && shown.contains("✓ required fields present"),
            "{shown}"
        );
        let mut d = open(cfg, Some(ProfileKind::Camera), "sony-a7siii").unwrap();
        fill(&mut d, &s(&["default_gamma=HLG"])).unwrap();
        let now = std::time::Duration::ZERO;
        let e = save(cfg, &d, now).unwrap_err().msg().to_string();
        assert!(e.starts_with("not saved:\n  ✖ default_gamma must be one of gamma"), "{e}");
        assert!(fill(&mut d, &s(&["id=x"])).is_err() && fill(&mut d, &s(&["nope"])).is_err());
        let mut n = Draft::create(ProfileKind::Camera, &cfg.paths.cameras, "test-cam", None).unwrap();
        assert!(save(cfg, &n, now).is_err(), "a new camera needs its lists");
        fill(
            &mut n,
            &s(&[
                "file_formats=XAVC S",
                "default_format=XAVC S",
                "gamma=Rec.709",
                "default_gamma=Rec.709",
                "gamut=Rec.709",
                "default_gamut=Rec.709",
            ]),
        )
        .unwrap();
        // Valid: what it sends is applied as serve applies it (PLAN.md D51).
        let r = projects::Request::profile_save(&n).unwrap();
        let (said, _) = projects::apply(cfg, &srv.db, &srv.log, &r, "op").unwrap();
        assert!(said.starts_with("camera profile test-cam created by op"), "{said}");
        assert!(open(cfg, None, "nope").is_err());
        let _ = std::fs::remove_dir_all(&srv.root);
    }
}
