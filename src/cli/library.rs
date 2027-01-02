//! `magvault mags …` and `magvault exports …` (PLAN.md "Library module"; parity gap G8): the
//! Library screen from the command line. The server reads its database, a client its copy
//! of the catalogue, brought up to date first, so both print the same. A client may list and
//! show mags, also without a server. Exports are the server admin's (D35):
//! their requests go to serve on the server only.
//!
//! `mags search` is the screen's `/` (D35), on the server. Phase 8a adds
//! `mags move|copy|remove|push` (D7).

use super::args::Cli;
use crate::error::{Error, Result};
use crate::library::rows::{LibClip, LibMag, LibProject};
use crate::library::source::{Copy, Database, Source};
use crate::library::store::{ColdPull, ExportMag, ExportState, PullStatus, Since};
use crate::library::ExportName;
use crate::projects::Request;
use crate::{client, config, projects, util};
use std::time::Duration;

/// What the Library sends, on top of what it reads (`library::source`): serve, or the gate.
trait Lib {
    /// Where it reads from.
    fn read(&self) -> &dyn Source;
    /// Send a request; serve's answer.
    fn send(&self, r: &Request) -> Result<String>;
    /// The basic search (D35): on the server only.
    fn search(&self, query: &str) -> Result<Vec<crate::library::search::Hit>>;
}

struct Server<'a> {
    cfg: &'a config::Config,
    src: Database<'a>,
    wait: Duration,
}

impl Lib for Server<'_> {
    fn read(&self) -> &dyn Source {
        &self.src
    }
    fn send(&self, r: &Request) -> Result<String> {
        Ok(projects::run(self.cfg, r, self.wait)?.message)
    }
    fn search(&self, query: &str) -> Result<Vec<crate::library::search::Hit>> {
        self.src.search(query)
    }
}

struct Client(Copy);

impl Lib for Client {
    fn read(&self) -> &dyn Source {
        &self.0
    }
    fn send(&self, r: &Request) -> Result<String> {
        bail!("{}: exports and sorting are the server admin's; nothing was sent", r.action)
    }
    fn search(&self, _: &str) -> Result<Vec<crate::library::search::Hit>> {
        bail!("the search runs on the server: run `magvault mags search` there")
    }
}

/// Server `magvault mags …` / `magvault exports …`.
pub(super) fn server(cmd: &str, cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let lib = Server { cfg, src: Database::open(cfg)?, wait };
    run(cmd, &lib, cli)
}

/// Client `magvault mags …`, from its copy of the catalogue.
pub(super) fn client(cmd: &str, cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    if cmd == "exports" {
        bail!("exports are made on the server, by its administrator");
    }
    let t = client::Transport::new(cc)
        .ok_or_else(|| Error::new("no server configured (server_host in path.conf)".into()))?;
    let fetched = client::logging::fetch(cc, &t);
    if client::logging::none_yet(cc) {
        fetched?;
        return Ok(());
    }
    let copy = Copy::open(&client::state::CATALOGUE.at(cc))?;
    if let Err(e) = fetched {
        crate::say!("{}; this is the list of {}", e.msg(), crate::time::iso_utc(copy.built_at()?));
    }
    run(cmd, &Client(copy), cli)
}

fn run(cmd: &str, lib: &dyn Lib, cli: &mut Cli) -> Result<()> {
    let project = cli.take("--project");
    let to = cli.take("--into");
    let all = cli.flag(&["--all"]);
    cli.reject_unknown(&["--all"])?;
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let args = &pos[pos.len().min(1)..];
    let lines = match (cmd, sub, args) {
        ("mags", "list", []) => mag_list(lib, project.as_deref())?,
        ("mags", "show", [m]) => mag_show(lib, m)?,
        ("mags", "search", words) if !words.is_empty() => mag_search(lib, &words.join(" "))?,
        ("mags", "move", ms @ [_, ..]) => {
            let (from, to) =
                (need(project, "mags move", "--project <from>")?, need(to, "mags move", "--into <project>")?);
            vec![mag_sort(lib, ms, Some(&from), Some(&to))?]
        }
        ("mags", "copy", ms @ [_, ..]) if project.is_none() => {
            vec![mag_sort(lib, ms, None, Some(&need(to, "mags copy", "--into <project>")?))?]
        }
        ("mags", "remove", ms @ [_, ..]) if to.is_none() => {
            vec![mag_sort(lib, ms, Some(&need(project, "mags remove", "--project <project>")?), None)?]
        }
        _ if to.is_some() => bail!("--into is for `mags move` and `mags copy`"),
        ("exports", "new", [name]) => {
            let p = project.ok_or_else(|| Error::new("exports new needs --project <project>".into()))?;
            vec![export_new(lib, name, &p)?]
        }
        _ if project.is_some() => bail!("--project is for `mags list`, `mags move`, `mags remove` and `exports new`"),
        ("exports", "add", [e]) if all => export_add_all(lib, e)?,
        _ if all => bail!("--all is for `exports add <export> --all`"),
        ("exports", "list", []) => export_list(lib)?,
        ("exports", "show", [e]) => export_show(lib, &find_export(lib, e)?)?,
        ("exports", "check", [e]) => vec![lib.send(&Request::export_check(&find_export(lib, e)?.id)?)?],
        ("exports", "add", [e, mags @ ..]) if !mags.is_empty() => export_add(lib, e, mags)?,
        ("mags", "list" | "show" | "search" | "move" | "copy" | "remove", _)
        | ("exports", "list" | "show" | "new" | "add" | "check", _) => {
            bail!("{cmd} {sub}: wrong arguments (see `magvault {cmd} --help`)")
        }
        (_, other, _) => bail!("unknown {cmd} action {other:?} (see `magvault {cmd} --help`)"),
    };
    for l in lines {
        println!("{}", util::esc(&l));
    }
    Ok(())
}

/// An option a command needs.
fn need(v: Option<String>, what: &str, opt: &str) -> Result<String> {
    v.ok_or_else(|| Error::new(format!("{what} needs {opt}")))
}

/// `mags move <mag> --project <from> --into <p>`, `mags copy <mag> --into <p>`, `mags remove <mag>
/// --project <p>`: the Library's `m`, `c` and `u` (PLAN.md D7), one request each. Several mags
/// go in the one request: all of them or none.
fn mag_sort(lib: &dyn Lib, keys: &[String], from: Option<&str>, to: Option<&str>) -> Result<String> {
    let ids: Vec<String> = keys.iter().map(|k| find_mag(lib, k).map(|(_, m)| m.mag.id)).collect::<Result<_>>()?;
    let Some((mag, also)) = ids.split_first() else { bail!("a mag is needed") };
    let all = lib.read().projects()?;
    let from = from.map(|k| project(&all, k)).transpose()?;
    let to = to.map(|k| project(&all, k)).transpose()?;
    let r = match (from, to) {
        (Some(f), Some(t)) => Request::mag_move(mag, &f.id, &t.id)?,
        (None, Some(t)) => Request::mag_copy(mag, &t.id)?,
        (Some(f), None) => Request::mag_remove(mag, &f.id)?,
        (None, None) => bail!("a project to leave or to join is needed"),
    };
    lib.send(&r.with_mags(also))
}

/// A project by its name or UUID.
fn project(list: &[LibProject], key: &str) -> Result<LibProject> {
    let hits: Vec<&LibProject> =
        list.iter().filter(|p| p.id == key || crate::projects::same_name(&p.name, key)).collect();
    match hits.as_slice() {
        [p] => Ok((*p).clone()),
        [] => bail!("no project {key:?} (see `magvault projects --all`)"),
        _ => bail!("{} projects are named {key:?}; use the UUID", hits.len()),
    }
}

/// A mag by its folder, UUID or display name (PLAN.md D3), in any project.
fn find_mag(lib: &dyn Lib, key: &str) -> Result<(LibProject, LibMag)> {
    let key = key.trim_end_matches('/');
    for p in lib.read().projects()? {
        let hit = |m: &LibMag| m.mag.folder == key || m.mag.id == key || m.name == key;
        if let Some(m) = lib.read().mags(&p.id)?.into_iter().find(hit) {
            return Ok((p, m));
        }
    }
    bail!("no mag {key:?} in any project")
}

/// The word for a mag's state: warm (online), missing (online, its folder gone), cold,
/// warm & cold, pulling.
fn state(m: &LibMag) -> String {
    use crate::mag::store::MagStatus;
    match m.mag.status {
        MagStatus::Online if !m.on_server => "missing".into(),
        MagStatus::Online => "warm".into(),
        MagStatus::Cold if m.on_server => "warm & cold".into(),
        s => s.to_string(),
    }
}

/// The projects' mags (one project with `--project`): name, state, project.
fn mag_list(lib: &dyn Lib, only: Option<&str>) -> Result<Vec<String>> {
    let all = lib.read().projects()?;
    let chosen = match only {
        Some(k) => vec![project(&all, k)?],
        None => all,
    };
    let mut rows = Vec::new();
    for p in &chosen {
        // By display name: the shoot day first, then the camera and the mag number.
        let mut mags = lib.read().mags(&p.id)?;
        mags.sort_by(|a, b| a.name.cmp(&b.name));
        rows.extend(mags.into_iter().map(|m| (state(&m), m.name, p.name.clone())));
    }
    let w = column(rows.iter().map(|(_, name, _)| name.as_str()), 44);
    let mut out = vec![format!("{:<w$}{:<12}project", "mag", "state")];
    out.extend(rows.iter().map(|(state, name, project)| format!("{name:<w$}{state:<12}{project}")));
    if out.len() == 1 {
        out.push("no mags".into());
    }
    Ok(out)
}

/// `mags search <words>…`: the mags found, with their project and how many clips matched.
fn mag_search(lib: &dyn Lib, query: &str) -> Result<Vec<String>> {
    let hits = lib.search(query)?;
    let projects = lib.read().projects()?;
    let label = |id: &str| projects.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
    let w = column(hits.iter().map(|h| h.name.as_str()), 44);
    let mut out = vec![format!("{:<w$}{:<12}{:<32}project", "mag", "state", "matched")];
    for h in &hits {
        let state = match h.status {
            crate::mag::store::MagStatus::Online => "warm",
            s => s.as_str(),
        };
        out.push(format!(
            "{:<w$}{state:<12}{:<32}{}",
            h.name,
            format!("{} of {} {}", h.matched, h.held.all(), h.held.name()),
            label(&h.project_id)
        ));
    }
    if hits.is_empty() {
        out.push(format!("no mags match {query:?} (words ANDed over what was logged and the mags' names)"));
    }
    Ok(out)
}

/// A mag's clips and photos with the server's 320p proxies and previews.
fn mag_show(lib: &dyn Lib, key: &str) -> Result<Vec<String>> {
    let (_, m) = find_mag(lib, key)?;
    // Every project it is in, with its name there (a mag copied with `c` is in several):
    // Unassigned last, as the Library's Details has them.
    let mut inn = Vec::new();
    for p in lib.read().projects()? {
        if let Some(x) = lib.read().mags(&p.id)?.into_iter().find(|x| x.mag.id == m.mag.id) {
            inn.push((p.kind == crate::projects::Kind::Unassigned, format!("{} ({})", p.name, x.name)));
        }
    }
    inn.sort_by_key(|(unassigned, _)| *unassigned);
    let inn: Vec<String> = inn.into_iter().map(|(_, l)| l).collect();
    let mut out = vec![
        format!("mag      {}", m.name),
        format!("folder   {}", m.mag.folder),
        format!("projects {}", inn.join(", ")),
        format!("state    {}", state(&m)),
        String::new(),
    ];
    let clips = lib.read().clips(&m.mag.id)?;
    out.insert(4, format!("rate     {}", rates(&clips)));
    let w = column(clips.iter().map(|c| c.rel.as_str()), 46);
    for c in clips {
        let what = if crate::probe::is_photo_path(&c.rel) { "preview" } else { "320p" };
        out.push(format!("{:<w$}{what} {}", c.rel, c.proxy));
    }
    Ok(out)
}

/// The clips' frame rates as the Project manager says them (`25i fps`, `25i/50 fps`); `not
/// known` when none is.
fn rates(clips: &[LibClip]) -> String {
    let seen = crate::cliplog::view::rate_labels(clips.iter().map(|c| c.fps.as_str()));
    if seen.is_empty() {
        "not known".into()
    } else {
        format!("{} fps", seen.join("/"))
    }
}

/// The width of a column of `names`, at least `least`, with two spaces after the longest: the
/// next column never runs into it.
fn column<'a>(names: impl Iterator<Item = &'a str>, least: usize) -> usize {
    names.map(|n| n.chars().count()).max().unwrap_or(0).max(least) + 2
}

/// Every export: name and project.
fn export_list(lib: &dyn Lib) -> Result<Vec<String>> {
    let projects = lib.read().projects()?;
    let exports = lib.read().exports()?;
    let w = column(exports.iter().map(|e| e.name.as_str()), 38);
    let mut out = vec![format!("{:<w$}project", "export")];
    for e in exports {
        let p = projects.iter().find(|p| p.id == e.project_id).map(|p| p.name.clone()).unwrap_or_else(|| "—".into());
        let removed = if e.removed { "  (removed from the bins)" } else { "" };
        out.push(format!("{:<w$}{p}{removed}", e.name));
    }
    if out.len() == 1 {
        out.push("no exports yet (`magvault exports new`)".into());
    }
    Ok(out)
}

/// An export by its name.
fn find_export(lib: &dyn Lib, name: &str) -> Result<ExportName> {
    lib.read()
        .exports()?
        .into_iter()
        .find(|e| e.name == name)
        .ok_or_else(|| Error::new(format!("no export {name:?} (see `magvault exports`)")))
}

/// Where a cold pull stands, in words.
fn pull_word(p: &ColdPull) -> String {
    match p.status {
        PullStatus::Pending => "serve looks for its zmag".into(),
        PullStatus::DockNeeded if p.held_by.is_empty() => {
            "its zmag must be docked (`magvault zmags pulls` on the server names it)".into()
        }
        PullStatus::DockNeeded => format!("waits for {}", p.held_by),
        PullStatus::Pulling => "coming back now".into(),
        PullStatus::Complete => "back on the server".into(),
        s @ (PullStatus::Failed | PullStatus::Cancelled) => s.as_str().into(),
    }
}

/// Where a mag's copy stands: `waits` until its cold pull begins.
fn copy_word(m: &ExportMag, pulls: &[ColdPull]) -> &'static str {
    let coming = |p: &ColdPull| p.mag_id == m.mag_id && p.status == PullStatus::Pulling;
    if m.state == ExportState::Pulling && !pulls.iter().any(coming) {
        return "waits";
    }
    let since = if m.changed.is_empty() { Since::Kept } else { Since::Changed };
    since.word(m.state)
}

/// An export as the screen shows it: its mags with where each copy stands, and the cold
/// pulls it asked for.
fn export_show(lib: &dyn Lib, e: &ExportName) -> Result<Vec<String>> {
    let v = lib.read().export(&e.id)?.ok_or_else(|| Error::new(format!("the server has no export {:?}", e.name)))?;
    let mut out = vec![
        format!("export   {}", v.name),
        // An empty line, or what became of its folder (D38).
        match e.removed {
            true => "removed  its folder was deleted from the bins; adding a mag brings it back with that mag".into(),
            false => String::new(),
        },
        format!("mags ({}: copy, on the server, folder)", v.mags.len()),
    ];
    for m in &v.mags {
        out.push(format!("  {:<9}{:<9}{}", copy_word(m, &v.pulls), state_word(m.mag_status), m.folder));
        // Why its copy failed, or how the copy differs now (D38).
        for why in [&m.error, &m.changed].into_iter().filter(|w| !w.is_empty()) {
            out.push(format!("           {}", crate::util::esc(why)));
        }
    }
    if v.mags.is_empty() {
        out.push("  none yet (`exports add`)".into());
    }
    if !v.pulls.is_empty() {
        out.push("cold pulls".into());
        let folder = |id: &str| v.mags.iter().find(|m| m.mag_id == id).map_or(id.to_string(), |m| m.folder.clone());
        out.extend(v.pulls.iter().map(|p| format!("  {}  {}", folder(&p.mag_id), pull_word(p))));
    }
    Ok(out)
}

/// A mag's state on the server as the Library says it.
fn state_word(s: crate::mag::store::MagStatus) -> &'static str {
    match s {
        crate::mag::store::MagStatus::Online => "warm",
        other => other.as_str(),
    }
}

/// `exports new <name> --project <p>`: a name the bins can take, not used yet.
fn export_new(lib: &dyn Lib, name: &str, key: &str) -> Result<String> {
    crate::library::check_name(name).map_err(Error::new)?;
    if lib.read().exports()?.iter().any(|e| e.name == name && !e.removed) {
        bail!("there is an export named {name} already (`exports add` adds to it)");
    }
    let p = project(&lib.read().projects()?, key)?;
    lib.send(&Request::export_create(&util::uuid_v4()?, &p.id, name)?)
}

/// `exports add <export> <mag>…`: the whole mags (by name, folder or UUID) in one request.
fn export_add(lib: &dyn Lib, export: &str, keys: &[String]) -> Result<Vec<String>> {
    let e = find_export(lib, export)?;
    let ids: Vec<String> = keys.iter().map(|k| find_mag(lib, k).map(|(_, m)| m.mag.id)).collect::<Result<_>>()?;
    send_add(lib, &e.id, &ids)
}

/// `exports add <export> --all`: every mag of the export's project not on it yet.
fn export_add_all(lib: &dyn Lib, export: &str) -> Result<Vec<String>> {
    let e = find_export(lib, export)?;
    // A removed export comes back with the mags added now: none is on it.
    let on: Vec<String> = match lib.read().export(&e.id)? {
        Some(v) if !e.removed => v.mags.into_iter().map(|m| m.mag_id).collect(),
        _ => Vec::new(),
    };
    let left: Vec<String> =
        lib.read().mags(&e.project_id)?.into_iter().map(|m| m.mag.id).filter(|id| !on.contains(id)).collect();
    if left.is_empty() {
        bail!("every mag of the project is on {} already", e.name);
    }
    send_add(lib, &e.id, &left)
}

/// All of the mags onto the export, or none.
fn send_add(lib: &dyn Lib, export: &str, mags: &[String]) -> Result<Vec<String>> {
    let Some((first, also)) = mags.split_first() else { bail!("no mag to add") };
    Ok(vec![lib.send(&Request::export_add(export, first)?.with_mags(also))?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{ExportName, ExportView};
    use crate::mag::store::{MagState, MagStatus, ProxyStatus};
    use crate::projects::RequestAction;
    use std::cell::RefCell;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const C: &str = "cce28b9f-0000-4000-8000-0000000000c1";
    const X: &str = "cce28b9f-0000-4000-8000-0000000000e1";

    /// A Library in memory that keeps what it is sent.
    struct Fake {
        sent: RefCell<Vec<Request>>,
    }

    impl Source for Fake {
        fn projects(&self) -> Result<Vec<LibProject>> {
            Ok(vec![LibProject {
                id: P.into(),
                name: "Bamba".into(),
                kind: crate::projects::Kind::Real,
                status: crate::projects::store::ProjectStatus::Open,
            }])
        }
        fn mags(&self, _: &str) -> Result<Vec<LibMag>> {
            let mag = MagState { id: M.into(), folder: "20261201_a".into(), status: MagStatus::Cold };
            let later = MagState { id: "m2".into(), folder: "20261202_b".into(), status: MagStatus::Cold };
            // Not in name order, as the store may give them.
            Ok(vec![
                LibMag { mag: later, name: "2026_12_02_Bamba_FX6_Mag02".into(), on_server: true },
                LibMag { mag, name: "2026_12_01_Bamba_FX6_Mag01".into(), on_server: true },
            ])
        }
        fn clips(&self, _: &str) -> Result<Vec<LibClip>> {
            let long = "PRIVATE/M4ROOT/CLIP/A039C001_261127_L34B_long_name_of_a_clip.MOV";
            Ok(vec![
                LibClip {
                    id: C.into(),
                    rel: "A/C1.MP4".into(),
                    proxy: ProxyStatus::Ready,
                    proxy_ext: "mp4".into(),
                    fps: "25/1i".into(),
                },
                LibClip {
                    id: "c2".into(),
                    rel: long.into(),
                    proxy: ProxyStatus::Ready,
                    proxy_ext: "mp4".into(),
                    fps: "25/1i".into(),
                },
            ])
        }
        fn exports(&self) -> Result<Vec<ExportName>> {
            Ok(vec![ExportName { id: X.into(), name: "Cuts".into(), project_id: P.into(), removed: false }])
        }
        fn export(&self, _: &str) -> Result<Option<ExportView>> {
            Ok(Some(ExportView { id: X.into(), name: "Cuts".into(), project_id: P.into(), ..Default::default() }))
        }
    }

    impl Lib for Fake {
        fn read(&self) -> &dyn Source {
            self
        }
        fn send(&self, r: &Request) -> Result<String> {
            self.sent.borrow_mut().push(r.clone());
            Ok(format!("{} applied", r.action))
        }
        fn search(&self, query: &str) -> Result<Vec<crate::library::search::Hit>> {
            let hit = crate::library::search::Hit {
                mag_id: M.into(),
                folder: "20261201_a".into(),
                status: MagStatus::Online,
                name: "2026_12_01_Bamba_FX6_Mag01".into(),
                project_id: P.into(),
                matched: 2,
                held: crate::cliplog::Held::of(5, 0),
            };
            Ok(if query == "lion" { vec![hit] } else { Vec::new() })
        }
    }

    fn fake() -> Fake {
        Fake { sent: RefCell::new(Vec::new()) }
    }

    #[test]
    fn the_library_reads_as_the_screen_shows_it() {
        let f = fake();
        let l = mag_list(&f, Some("Bamba")).unwrap();
        assert!(l[1].starts_with("2026_12_01_Bamba_FX6_Mag01") && l[1].contains("warm & cold"), "{l:?}");
        assert!(l[2].starts_with("2026_12_02_Bamba_FX6_Mag02"), "by display name: {l:?}");
        assert!(mag_list(&f, Some("Nope")).is_err());
        let s = mag_show(&f, "20261201_a/").unwrap().join("\n");
        assert!(s.starts_with("mag      2026_12_01_Bamba_FX6_Mag01\nfolder   20261201_a\n"), "{s}");
        assert!(mag_show(&f, "2026_12_01_Bamba_FX6_Mag01").is_ok(), "found by its name too (D3)");
        assert!(s.contains("\nrate     25i fps\n"), "the clips' frame rate, once\n{s}");
        assert!(s.contains("A/C1.MP4") && s.contains("320p ready") && !s.contains("here:"), "{s}");
        assert!(
            s.contains("_long_name_of_a_clip.MOV  320p ready"),
            "a long path keeps two spaces before its state\n{s}"
        );
        assert!(export_list(&f).unwrap()[1].starts_with("Cuts"));
        assert_eq!(column(["a", "abcd"].into_iter(), 3), 6, "two spaces after the longest");
        assert_eq!(column(std::iter::empty(), 3), 5);
        let e = export_show(&f, &find_export(&f, "Cuts").unwrap()).unwrap().join("\n");
        assert!(e.contains("mags (0: copy, on the server, folder)") && e.contains("none yet"), "{e}");
        let found = mag_search(&f, "lion").unwrap();
        assert!(found[1].starts_with("2026_12_01_Bamba_FX6_Mag01") && found[1].contains("warm"), "{found:?}");
        assert!(found[1].contains("2 of 5") && found[1].ends_with("Bamba"), "{found:?}");
        assert!(mag_search(&f, "zebra").unwrap()[1].starts_with("no mags match \"zebra\""));
    }

    #[test]
    fn a_cold_mag_on_an_export_waits_for_its_zmags_by_name() {
        let pull = |status, held: &str| ColdPull {
            id: String::new(),
            mag_id: M.into(),
            export_id: X.into(),
            status,
            held_by: held.into(),
        };
        let m = ExportMag {
            mag_id: M.into(),
            folder: "20261201_a".into(),
            mag_status: MagStatus::Cold,
            state: ExportState::Pulling,
            error: String::new(),
            added_at: String::new(),
            done_at: String::new(),
            changed: String::new(),
            hash_error: String::new(),
            check_asked: false,
        };
        let dock = pull(PullStatus::DockNeeded, "zmag-02 or zmag-05");
        assert_eq!(pull_word(&dock), "waits for zmag-02 or zmag-05");
        assert_eq!(copy_word(&m, &[dock]), "waits", "nothing is pulled until a zmag is docked");
        assert_eq!(copy_word(&m, &[pull(PullStatus::Pulling, "zmag-02")]), "pulling");
        assert!(pull_word(&pull(PullStatus::DockNeeded, "")).contains("zmags pulls"), "an older server's answer");
    }

    #[test]
    fn export_requests_are_checked_and_sent() {
        let f = fake();
        assert!(export_new(&f, "Cuts", "Bamba").unwrap_err().msg().contains("already"));
        assert!(export_new(&f, ".hidden", "Bamba").is_err());
        export_new(&f, "Dusk", "Bamba").unwrap();
        export_add(&f, "Cuts", &["20261201_a".to_string()]).unwrap();
        assert!(export_add(&f, "Cuts", &["nope".to_string()]).is_err(), "no such mag: nothing sent");
        // --all: every mag of the export's project, in the list's order.
        export_add_all(&f, "Cuts").unwrap();
        let sent = f.sent.borrow();
        assert_eq!(
            (sent[0].action, sent[0].library().unwrap().project.as_str(), sent[0].library().unwrap().name.as_str()),
            (RequestAction::ExportCreate, P, "Dusk")
        );
        assert_eq!(
            (sent[1].action, sent[1].library().unwrap().export.as_str(), sent[1].library().unwrap().mag.as_str()),
            (RequestAction::ExportAdd, X, M)
        );
        assert_eq!(sent.len(), 3, "one request for all of them");
        assert_eq!(sent[2].library().unwrap().mags().count(), 2);
    }

    #[test]
    fn a_mag_is_moved_copied_and_removed_by_its_name_and_the_projects() {
        let f = fake();
        let key = |k: &str| [k.to_string()];
        mag_sort(&f, &key("2026_12_01_Bamba_FX6_Mag01"), Some("Bamba"), Some(P)).unwrap();
        mag_sort(&f, &key("20261201_a"), None, Some("bamba")).unwrap();
        mag_sort(&f, &key(M), Some("Bamba"), None).unwrap();
        assert!(mag_sort(&f, &key(M), Some("Nope"), None).is_err(), "no such project: nothing sent");
        // Several mags are one request; one that is not found and nothing is sent.
        let two = ["20261201_a".to_string(), "20261202_b".to_string()];
        assert!(mag_sort(&f, &[two[0].clone(), "nope".into()], None, Some("Bamba")).is_err());
        assert_eq!(f.sent.borrow().len(), 3);
        mag_sort(&f, &two, None, Some("Bamba")).unwrap();
        let last = f.sent.borrow_mut().pop().unwrap();
        assert_eq!(last.library().unwrap().mags().collect::<Vec<_>>(), [M, "m2"]);
        let sent = f.sent.borrow();
        let got: Vec<(RequestAction, &str, &str, &str)> = sent
            .iter()
            .map(|r| {
                let b = r.library().unwrap();
                (r.action, b.mag.as_str(), b.project.as_str(), b.target.as_str())
            })
            .collect();
        assert_eq!(
            got,
            [
                (RequestAction::MagMove, M, P, P),
                (RequestAction::MagCopy, M, "", P),
                (RequestAction::MagRemove, M, P, "")
            ]
        );
    }
}
