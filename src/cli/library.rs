//! `magvault mags …` and `magvault exports …` (PLAN.md "Library module"; parity gap G8): the
//! Library screen from the command line, on the server and on a client. The server reads
//! its database the way the gate answers a client (the same `library::gate` texts), so both
//! print the same; a client asks the gate, sees where each 320p proxy is in its cache and
//! pulls the missing ones (`mags pull`). Export requests (`export-create`, `export-add`,
//! `export-start`) go to serve, from a client through the gate, as the screen sends them.
//!
//! Phase 8 extends these with the screen (D7, D11): `mags move|copy|remove|push` and
//! `magvault search` are added (D10a); the export folder names change in serve.

use super::args::Cli;
use crate::error::{Error, Result};
use crate::library::gate::LibProject;
use crate::library::gate::{LibClip, LibMag};
use crate::library::source::{Database, Source};
use crate::library::ExportName;
use crate::projects::Request;
use crate::{client, config, log, projects, util};
use std::time::Duration;

/// What the Library sends, on top of what it reads (`library::source`): serve, or the gate.
trait Lib {
    /// Where it reads from.
    fn read(&self) -> &dyn Source;
    /// Send a request; serve's answer.
    fn send(&self, r: &Request) -> Result<String>;
    /// The client's proxy cache (none on the server).
    fn cache(&self) -> Option<&std::path::Path>;
    /// Pull a mag's proxies into the cache (a client only).
    fn pull(&self, folder: &str, rels: &[String]) -> Result<()>;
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
    fn cache(&self) -> Option<&std::path::Path> {
        None
    }
    fn pull(&self, _: &str, _: &[String]) -> Result<()> {
        bail!("mags pull is for a client: the server has the proxies")
    }
}

struct Client<'a> {
    cc: &'a config::ClientConfig,
    t: client::Transport,
}

impl Lib for Client<'_> {
    fn read(&self) -> &dyn Source {
        &self.t
    }
    /// Through the gate, logged in the client's log as the client's Library logs it.
    fn send(&self, r: &Request) -> Result<String> {
        let args = crate::library::gate::request_words(r);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let log = log::Log::new(&self.cc.logs);
        let answer = self.t.export_request(r.action, &args);
        match &answer {
            Ok(m) => log.info("library", &format!("{}: {m}", r.action)),
            Err(e) => log.warn("library", &format!("{} not applied: {}", r.action, e.msg())),
        }
        answer
    }
    fn cache(&self) -> Option<&std::path::Path> {
        Some(&self.cc.proxy_cache)
    }
    /// Through the gate, logged in the client's log as the client's Library logs it.
    fn pull(&self, folder: &str, rels: &[String]) -> Result<()> {
        let log = log::Log::new(&self.cc.logs);
        let r = self.t.pull_proxies(folder, rels, &self.cc.proxy_cache);
        match &r {
            Ok(()) => log.info("library", &format!("pulled {} proxies of {folder}", rels.len())),
            Err(e) => log.warn("library", &format!("proxy pull of {folder} failed: {}", e.msg())),
        }
        r
    }
}

/// Server `magvault mags …` / `magvault exports …`.
pub(super) fn server(cmd: &str, cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let lib = Server { cfg, src: Database::open(cfg)?, wait };
    run(cmd, &lib, cli)
}

/// Client `magvault mags …` / `magvault exports …`, through the gate.
pub(super) fn client(cmd: &str, cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    let t = client::Transport::new(cc)
        .ok_or_else(|| Error::new("no server configured (server_host in path.conf)".into()))?;
    run(cmd, &Client { cc, t }, cli)
}

fn run(cmd: &str, lib: &dyn Lib, cli: &mut Cli) -> Result<()> {
    let project = cli.take("--project");
    cli.reject_unknown(&[])?;
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let args = &pos[pos.len().min(1)..];
    let lines = match (cmd, sub, args) {
        ("mags", "list", []) => mag_list(lib, project.as_deref())?,
        ("mags", "show", [m]) => mag_show(lib, m)?,
        ("mags", "pull", [m]) => mag_pull(lib, m)?,
        ("exports", "new", [name]) => {
            let p = project.ok_or_else(|| Error::new("exports new needs --project <project>".into()))?;
            vec![export_new(lib, name, &p)?]
        }
        _ if project.is_some() => bail!("--project is for `mags list` and `exports new`"),
        ("exports", "list", []) => export_list(lib)?,
        ("exports", "show", [e]) => export_show(lib, &find_export(lib, e)?)?,
        ("exports", "add", [e, m, clips @ ..]) if !clips.is_empty() => export_add(lib, e, m, clips)?,
        ("exports", "start", [e]) => {
            vec![lib.send(&Request::export_start(&find_export(lib, e)?.id)?)?]
        }
        ("mags", "list" | "show" | "pull", _) | ("exports", "list" | "show" | "new" | "add" | "start", _) => {
            bail!("{cmd} {sub}: wrong arguments (see `magvault {cmd} --help`)")
        }
        (_, other, _) => bail!("unknown {cmd} action {other:?} (see `magvault {cmd} --help`)"),
    };
    for l in lines {
        println!("{}", util::esc(&l));
    }
    Ok(())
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

/// The word for a mag's state: warm (online), cold, hot & cold, pulling.
fn state(m: &LibMag) -> String {
    use crate::mag::store::MagStatus;
    match m.mag.status {
        MagStatus::Online => "warm".into(),
        MagStatus::Cold if m.on_server => "hot & cold".into(),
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
    let mut out = vec![format!("{:<46}{:<12}project", "mag", "state")];
    for p in &chosen {
        // By display name: the shoot day first, then the camera and the mag number.
        let mut mags = lib.read().mags(&p.id)?;
        mags.sort_by(|a, b| a.name.cmp(&b.name));
        out.extend(mags.iter().map(|m| format!("{:<46}{:<12}{}", m.name, state(m), p.label())));
    }
    if out.len() == 1 {
        out.push("no mags".into());
    }
    Ok(out)
}

/// A mag's clips with the server's 320p proxy, and on a client where it is in the cache.
fn mag_show(lib: &dyn Lib, key: &str) -> Result<Vec<String>> {
    let (p, m) = find_mag(lib, key)?;
    let mut out = vec![
        format!("mag      {}", m.name),
        format!("folder   {}", m.mag.folder),
        format!("project  {}", p.label()),
        format!("state    {}", state(&m)),
        String::new(),
    ];
    let none = std::collections::BTreeSet::new();
    let clips = lib.read().clips(&m.mag.id)?;
    out.insert(4, format!("rate     {}", rates(&clips)));
    // The path column fits the longest path, so a state never runs into it.
    let w = clips.iter().map(|c| c.rel.chars().count()).max().unwrap_or(0).max(46) + 2;
    for c in clips {
        let here = lib
            .cache()
            .map(|cache| format!("  here: {}", crate::library::gate::proxy_of(cache, &m.mag.folder, &c, &none).word()));
        out.push(format!("{:<w$}320p {}{}", c.rel, c.proxy, here.unwrap_or_default()));
    }
    Ok(out)
}

/// The clips' frame rates as the Project manager says them (`25i fps`, `25i/50 fps`); `not
/// known` when none is.
fn rates(clips: &[LibClip]) -> String {
    let mut seen: Vec<String> = Vec::new();
    for r in clips.iter().filter_map(|c| crate::cliplog::view::fps_label(&c.fps)) {
        if !seen.contains(&r) {
            seen.push(r);
        }
    }
    if seen.is_empty() {
        "not known".into()
    } else {
        format!("{} fps", seen.join("/"))
    }
}

/// `mags pull <mag>` (client): the mag's 320p proxies the cache does not have yet.
fn mag_pull(lib: &dyn Lib, key: &str) -> Result<Vec<String>> {
    let Some(cache) = lib.cache() else { bail!("mags pull is for a client: the server has the proxies") };
    let (_, m) = find_mag(lib, key)?;
    let none = std::collections::BTreeSet::new();
    let rels: Vec<String> = lib
        .read()
        .clips(&m.mag.id)?
        .iter()
        .filter(|c| {
            crate::library::gate::proxy_of(cache, &m.mag.folder, c, &none) == crate::library::gate::ClipProxy::Missing
        })
        .filter_map(LibClip::proxy_rel)
        .collect();
    if rels.is_empty() {
        return Ok(vec![format!("nothing to pull: {} has every proxy the server has made", m.mag.folder)]);
    }
    lib.pull(&m.mag.folder, &rels)?;
    Ok(vec![format!("pulled {} proxies of {}", rels.len(), m.mag.folder)])
}

/// Every export: name and project.
fn export_list(lib: &dyn Lib) -> Result<Vec<String>> {
    let projects = lib.read().projects()?;
    let mut out = vec![format!("{:<40}project", "export")];
    for e in lib.read().exports()? {
        let p = projects.iter().find(|p| p.id == e.project_id).map(LibProject::label).unwrap_or_else(|| "—".into());
        out.push(format!("{:<40}{p}", e.name));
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

/// The export list as the screen shows it: its clips with their mag's state, and the cold
/// pulls of a started export.
fn export_show(lib: &dyn Lib, e: &ExportName) -> Result<Vec<String>> {
    let v = lib.read().export(&e.id)?.ok_or_else(|| Error::new(format!("the server has no export {:?}", e.name)))?;
    let started = if v.started.is_empty() { "not started (`exports start`)".to_string() } else { v.started.clone() };
    let mut out = vec![format!("export   {}", v.name), format!("started  {started}"), String::new()];
    out.push(format!("clips ({})", v.clips.len()));
    out.extend(v.clips.iter().map(|c| format!("  {:<46}{:<30}{}", c.mag_folder, c.original_filename, c.mag_status)));
    if !v.pulls.is_empty() {
        out.push("cold pulls".into());
        out.extend(v.pulls.iter().map(|p| format!("  {}  {}", p.mag_id, p.status)));
    }
    Ok(out)
}

/// `exports new <name> --project <p>`: a name the bins can take, not used yet.
fn export_new(lib: &dyn Lib, name: &str, key: &str) -> Result<String> {
    crate::library::check_name(name).map_err(Error::new)?;
    if lib.read().exports()?.iter().any(|e| e.name == name) {
        bail!("there is an export named {name} already (`exports add` adds to it)");
    }
    let p = project(&lib.read().projects()?, key)?;
    lib.send(&Request::export_create(&util::uuid_v4()?, &p.id, name)?)
}

/// `exports add <export> <mag> <clip>…`: each clip (its path in the mag) added in order.
fn export_add(lib: &dyn Lib, export: &str, mag: &str, clips: &[String]) -> Result<Vec<String>> {
    let e = find_export(lib, export)?;
    let (_, m) = find_mag(lib, mag)?;
    let all = lib.read().clips(&m.mag.id)?;
    let mut reqs = Vec::new();
    for k in clips {
        let c = all
            .iter()
            .find(|c| c.rel == *k || c.id == *k)
            .ok_or_else(|| Error::new(format!("no clip {k:?} in {} (see `mags show`)", m.mag.folder)))?;
        reqs.push(Request::export_add(&e.id, &c.id)?);
    }
    reqs.iter().map(|r| lib.send(r)).collect()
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
            Ok(vec![ExportName { id: X.into(), name: "Cuts".into(), project_id: P.into() }])
        }
        fn export(&self, _: &str) -> Result<Option<ExportView>> {
            Ok(Some(ExportView { id: X.into(), name: "Cuts".into(), ..Default::default() }))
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
        fn cache(&self) -> Option<&std::path::Path> {
            None
        }
        fn pull(&self, _: &str, _: &[String]) -> Result<()> {
            bail!("not here")
        }
    }

    fn fake() -> Fake {
        Fake { sent: RefCell::new(Vec::new()) }
    }

    #[test]
    fn the_library_reads_as_the_screen_shows_it() {
        let f = fake();
        let l = mag_list(&f, Some("Bamba")).unwrap();
        assert!(l[1].starts_with("2026_12_01_Bamba_FX6_Mag01") && l[1].contains("hot & cold"), "{l:?}");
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
        assert!(mag_pull(&f, M).unwrap_err().msg().contains("for a client"));
        assert!(export_list(&f).unwrap()[1].starts_with("Cuts"));
        let e = export_show(&f, &find_export(&f, "Cuts").unwrap()).unwrap().join("\n");
        assert!(e.contains("not started") && e.contains("clips (0)"), "{e}");
    }

    #[test]
    fn export_requests_are_checked_and_sent_in_order() {
        let f = fake();
        assert!(export_new(&f, "Cuts", "Bamba").unwrap_err().msg().contains("already"));
        assert!(export_new(&f, ".hidden", "Bamba").is_err());
        export_new(&f, "Dusk", "Bamba").unwrap();
        let clips = vec!["A/C1.MP4".to_string()];
        export_add(&f, "Cuts", "20261201_a", &clips).unwrap();
        assert!(export_add(&f, "Cuts", "20261201_a", &["A/C9.MP4".to_string()]).is_err());
        let sent = f.sent.borrow();
        assert_eq!(
            (sent[0].action, sent[0].library().unwrap().project.as_str(), sent[0].library().unwrap().name.as_str()),
            (RequestAction::ExportCreate, P, "Dusk")
        );
        assert_eq!(
            (sent[1].action, sent[1].library().unwrap().export.as_str(), sent[1].library().unwrap().clip.as_str()),
            (RequestAction::ExportAdd, X, C)
        );
    }
}
