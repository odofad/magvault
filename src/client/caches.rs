//! What the client keeps of what the server publishes (projects, camera profiles, project
//! requirements, the producer role), each fetched through the gate when it answers and cached
//! in the config directory for offline use; and the project choice made from them (PLAN.md
//! "Offline temp project").

use super::{temps, Transport};
use crate::cardinfo::Requirements;
use crate::config::ClientConfig;
use crate::error::{Error, ErrorKind, Result};
use crate::ingest::{self, Kind};
use crate::textfile::{atomic_write, version_line, versioned};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Version lines (rulebook §17) of what the server publishes, for the export
/// (`results/<name>.txt`, sent by the gate) and the client's cache of it alike. Writers
/// put the line first; readers also accept a file without it (written before Wave 6).
pub const PROJECTS_FORMAT: &str = "magvault-projects/1";
pub const REQUIREMENTS_FORMAT: &str = "magvault-requirements/1";
pub const CAMERAS_FORMAT: &str = "magvault-cameras/1";

/// `uuid | name | kind` lines (`uuid | name` from a Phase 1 server: every project there is
/// real). A list in another format version reads as empty.
pub fn parse_projects(text: &str) -> Vec<(String, String, Kind)> {
    let Ok(text) = versioned(text, PROJECTS_FORMAT) else { return Vec::new() };
    text.lines()
        .filter_map(|l| {
            let (id, rest) = l.split_once(" | ")?;
            let (name, kind) = match rest.rsplit_once(" | ") {
                Some((n, k)) if Kind::parse(k).is_some() => (n, Kind::parse(k).expect("checked")),
                _ => (rest, Kind::Real),
            };
            (crate::util::uuid_ok(id) && !name.is_empty()).then(|| (id.to_string(), name.to_string(), kind))
        })
        .collect()
}

/// One camera profile as the server publishes it (`results/cameras.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCamera {
    pub id: String,
    pub formats: Vec<String>,
    pub gamma: Vec<String>,
    pub gamut: Vec<String>,
}

/// `id | fmt, fmt | gamma, gamma | gamut, gamut` per line (the `.cam` list values, which
/// never contain commas).
pub fn render_cameras(cams: &[crate::profiles::CameraProfile]) -> String {
    std::iter::once(version_line(CAMERAS_FORMAT))
        .chain(cams.iter().map(|c| {
            format!("{} | {} | {} | {}\n", c.id, c.file_formats.join(", "), c.gamma.join(", "), c.gamut.join(", "))
        }))
        .collect()
}

/// The client's cache of the server's list: the same lines.
fn render_server_cameras(cams: &[ServerCamera]) -> String {
    std::iter::once(version_line(CAMERAS_FORMAT))
        .chain(cams.iter().map(|c| {
            format!("{} | {} | {} | {}\n", c.id, c.formats.join(", "), c.gamma.join(", "), c.gamut.join(", "))
        }))
        .collect()
}

/// The server's list (`render_cameras`). A list in another format version reads as empty.
pub fn parse_cameras(text: &str) -> Vec<ServerCamera> {
    let Ok(text) = versioned(text, CAMERAS_FORMAT) else { return Vec::new() };
    let list = |s: &str| crate::textfile::split_list(s);
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split(" | ").collect();
            let [id, f, g, m] = p.as_slice() else { return None };
            crate::profiles::valid_id(id).then(|| ServerCamera {
                id: id.to_string(),
                formats: list(f),
                gamma: list(g),
                gamut: list(m),
            })
        })
        .collect()
}

/// Camera values a mag will carry, checked against the server's profiles before anything
/// is uploaded (the server checks again on commit; it is authoritative).
pub fn check_server_camera(
    cams: &[ServerCamera],
    id: &str,
    format: &str,
    gamma: &str,
    gamut: &str,
) -> std::result::Result<(), String> {
    let Some(c) = cams.iter().find(|c| c.id == id) else {
        return Err(format!(
            "camera profile {id:?} is not on the server (the server has: {}); ask the admin to install it there, or pick a profile the server has",
            cams.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", ")
        ));
    };
    for (what, v, list) in [("format", format, &c.formats), ("gamma", gamma, &c.gamma), ("gamut", gamut, &c.gamut)] {
        if !list.iter().any(|x| x == v) {
            return Err(format!(
                "{what} {v:?} is not offered by the server's camera profile {id} (server: {})",
                list.join(", ")
            ));
        }
    }
    Ok(())
}

fn cameras_cache(cc: &ClientConfig) -> PathBuf {
    super::state::CAMERAS_CACHE.at(cc)
}

/// The server's camera profiles: fetched when online (and cached), else the cache.
/// `None` when nothing is known (no server list yet).
pub fn server_cameras(cc: &ClientConfig, t: Option<&Transport>) -> Option<Vec<ServerCamera>> {
    if let Some(t) = t {
        if let Ok(Some(v)) = t.cameras() {
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cameras_cache(cc), render_server_cameras(&v).as_bytes());
            return Some(v);
        }
    }
    let v = parse_cameras(&std::fs::read_to_string(cameras_cache(cc)).ok()?);
    (!v.is_empty()).then_some(v)
}

/// `uuid | fps=25 res=HD` lines. A list in another format version reads as empty.
pub fn parse_requirements(text: &str) -> BTreeMap<String, Requirements> {
    let Ok(text) = versioned(text, REQUIREMENTS_FORMAT) else { return BTreeMap::new() };
    text.lines()
        .filter_map(|l| l.split_once(" | "))
        .filter(|(id, _)| crate::util::uuid_ok(id))
        .map(|(id, r)| (id.to_string(), Requirements::parse(r)))
        .filter(|(_, r)| !r.is_empty())
        .collect()
}

/// The client's cache of the server's requirements.
fn render_requirements(r: &BTreeMap<String, Requirements>) -> String {
    std::iter::once(version_line(REQUIREMENTS_FORMAT))
        .chain(r.iter().map(|(id, q)| format!("{id} | {}\n", q.render())))
        .collect()
}

fn req_cache_path(cc: &ClientConfig) -> PathBuf {
    super::state::REQUIREMENTS_CACHE.at(cc)
}

/// Requirements of known projects: the server's (fetched when online, else cached) plus
/// those of the temp projects this client created that the server does not list yet.
pub fn requirements(cc: &ClientConfig, t: Option<&Transport>) -> BTreeMap<String, Requirements> {
    let mut server = None;
    if let Some(t) = t {
        if let Ok(r) = t.requirements() {
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&req_cache_path(cc), render_requirements(&r).as_bytes());
            server = Some(r);
        }
    }
    let mut all =
        server.unwrap_or_else(|| parse_requirements(&std::fs::read_to_string(req_cache_path(cc)).unwrap_or_default()));
    for t in temps::load(cc) {
        all.entry(t.id).or_insert(t.req);
    }
    all
}

/// Whether this client's key is a producer key: asked when online (and cached in
/// `<config>/role.cache`), else the cache; `None` when never known.
pub fn producer_role(cc: &ClientConfig, t: Option<&Transport>) -> Option<bool> {
    let path = super::state::ROLE_CACHE.at(cc);
    if let Some(t) = t {
        if let Ok(p) = t.producer() {
            // The cache only serves offline use; the fresh answer is returned either way.
            let _ = atomic_write(&path, if p { PRODUCER_ROLE } else { OPERATOR_ROLE }.as_bytes());
            return Some(p);
        }
    }
    std::fs::read_to_string(path).ok().and_then(|t| parse_role(&t))
}

/// `role.cache`: its version line (rulebook §17), then one word. The reader also accepts the
/// file without the line (written before Wave 6).
pub const ROLE_FORMAT: &str = "magvault-role/1";
const PRODUCER_ROLE: &str = "format: magvault-role/1\nproducer\n";
const OPERATOR_ROLE: &str = "format: magvault-role/1\noperator\n";

/// Whether the cached role is the producer's; `None` for a file in another format version.
fn parse_role(text: &str) -> Option<bool> {
    versioned(text, ROLE_FORMAT).ok().map(|t| t.trim() == "producer")
}

/// The client's cache of the server's open projects.
fn render_projects(p: &[(String, String, Kind)]) -> String {
    std::iter::once(version_line(PROJECTS_FORMAT))
        .chain(p.iter().map(|(id, n, k)| format!("{id} | {n} | {}\n", k.as_str())))
        .collect()
}

fn cache_path(cc: &ClientConfig) -> PathBuf {
    super::state::PROJECTS_CACHE.at(cc)
}

/// Open projects: from the server when reachable (and cached), else from the cache, plus the
/// temp projects this client created that the server does not list yet. No project is
/// ever matched by name (PLAN.md "Temp project names").
pub fn projects(cc: &ClientConfig, t: Option<&Transport>) -> Vec<temps::Known> {
    let mut server = None;
    if let Some(t) = t {
        if let Ok(p) = t.projects() {
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cache_path(cc), render_projects(&p).as_bytes());
            server = Some(p);
        }
    }
    let online = server.is_some();
    let list = server
        .unwrap_or_else(|| std::fs::read_to_string(cache_path(cc)).map(|t| parse_projects(&t)).unwrap_or_default());
    temps::merge(cc, list, online)
}

/// Keep a new temp chosen on the command line (`--project <new name> --require-fps …`).
pub fn remember_project(cc: &ClientConfig, project: &ingest::ProjectChoice) -> Result<()> {
    if let ingest::ProjectChoice::New { id, name, req, notes } = project {
        temps::remember(cc, id, name, *req, notes)?;
    }
    Ok(())
}

/// Client project choice (PLAN.md "Producer key"): `--project-id` must be a known open
/// project; `--project` takes the open real project with that name, then a known temp
/// project, then a new temp project (needs `--require-fps`; refused when the name is in use
/// in another letter case). A local temp (not on the server yet) is sent as new: the server
/// creates it from the magcard.
pub fn choose_project(
    cc: &ClientConfig,
    a: &ingest::Args,
    known: &[temps::Known],
    reqs: &BTreeMap<String, Requirements>,
) -> Result<ingest::ProjectChoice> {
    let p = if let Some(id) = &a.project_id {
        let k = known.iter().find(|k| &k.id == id).ok_or_else(|| {
            Error::new(format!("project {id} is not an open project known to this client (connect once to refresh)"))
        })?;
        ingest::ProjectChoice::Existing { id: k.id.clone(), name: k.name.clone(), status: "open".into(), kind: k.kind }
    } else {
        let name = ingest::project_name_arg(a)?;
        let rows: Vec<ingest::Known> = known
            .iter()
            .filter(|k| k.name == name)
            .map(|k| ingest::Known { id: k.id.clone(), name: k.name.clone(), open: true, kind: k.kind })
            .collect();
        ingest::pick_project(&name, &rows)?
    };
    let p = match p {
        ingest::ProjectChoice::Existing { id, .. } if known.iter().any(|k| k.id == id && k.local()) => {
            let t = temps::get(cc, &id)
                .ok_or_else(|| Error::new(format!("temp project {id} vanished from {}", super::state::TEMPS.name)))?;
            ingest::ProjectChoice::New { id: t.id, name: t.name, req: t.req, notes: t.notes }
        }
        ingest::ProjectChoice::New { name, .. } => {
            let req = a.requirements.unwrap_or_default();
            // A missing frame rate is said with the CLI's flag.
            let name = temps::check(known, &name, &req, "", None).map_err(|e| match e.kind() {
                ErrorKind::Missing => Error::with(ErrorKind::Missing, ingest::FPS_NEEDED),
                _ => e,
            })?;
            return Ok(ingest::ProjectChoice::New { id: crate::util::uuid_v4()?, name, req, notes: String::new() });
        }
        p => p,
    };
    // Flags on a project that exists (here or on the server) must match its requirements.
    let current = reqs.get(p.id()).copied().unwrap_or_default();
    if let Some(r) = &a.requirements {
        if *r != current {
            crate::bail!(
                "project {} already exists with requirements {}; requirements are set when a project is created (given: {})",
                p.name(),
                current.display(),
                r.display()
            );
        }
    }
    Ok(p)
}

/// Requirements of the chosen project (a new one: its own).
pub fn project_requirements(p: &ingest::ProjectChoice, reqs: &BTreeMap<String, Requirements>) -> Requirements {
    match p {
        ingest::ProjectChoice::New { req, .. } => *req,
        ingest::ProjectChoice::Existing { id, .. } => reqs.get(id).copied().unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn server_camera_list_roundtrip_and_check() {
        let cam = crate::profiles::parse_camera(
            Path::new("sony-a7siii.cam"),
            "name: Sony A7S III\nid: sony-a7siii\nvendor: Sony\nfile_formats: XAVC S, ProRes RAW\ndefault_format: XAVC S\n\
             gamma: S-Log3, Rec.709\ndefault_gamma: S-Log3\ngamut: S-Gamut3.Cine\ndefault_gamut: S-Gamut3.Cine\n",
        )
        .unwrap();
        let list = parse_cameras(&render_cameras(&[cam]));
        assert_eq!(list[0].formats, vec!["XAVC S".to_string(), "ProRes RAW".to_string()]);
        assert!(check_server_camera(&list, "sony-a7siii", "XAVC S", "S-Log3", "S-Gamut3.Cine").is_ok());
        assert!(check_server_camera(&list, "sony-fx6", "XAVC S", "S-Log3", "S-Gamut3.Cine")
            .unwrap_err()
            .contains("not on the server"));
        assert!(check_server_camera(&list, "sony-a7siii", "XAVC S", "HLG", "S-Gamut3.Cine")
            .unwrap_err()
            .contains("gamma \"HLG\""));
        let r = parse_requirements("cce28b9f-0000-4000-8000-000000000001 | fps=25 res=HD\nnot-a-uuid | fps=25\n");
        assert_eq!(r.len(), 1);
    }

    /// The text as written, which starts with its version line, and the same text without
    /// it (as written before Wave 6): both read the same.
    fn both_forms(text: &str, format: &str) -> [String; 2] {
        let line = crate::textfile::version_line(format);
        assert!(text.starts_with(&line), "{text}");
        [text.to_string(), text[line.len()..].to_string()]
    }

    #[test]
    fn client_caches_roundtrip_with_and_without_a_version_line() {
        let projects = vec![
            ("cce28b9f-0000-4000-8000-000000000001".to_string(), "Night | shoot".to_string(), Kind::Real),
            ("cce28b9f-0000-4000-8000-000000000002".to_string(), "Day".to_string(), Kind::Temp),
        ];
        let reqs: BTreeMap<String, Requirements> =
            [("cce28b9f-0000-4000-8000-000000000001".to_string(), Requirements::parse("fps=25 res=HD"))].into();
        let cams = vec![ServerCamera {
            id: "sony-fx6".into(),
            formats: vec!["XAVC S".into(), "XAVC HS".into()],
            gamma: vec!["S-Log3".into()],
            gamut: vec!["S-Gamut3".into(), "S-Gamut3.Cine".into()],
        }];
        for t in both_forms(&render_projects(&projects), PROJECTS_FORMAT) {
            assert_eq!(parse_projects(&t), projects, "{t}");
        }
        for t in both_forms(&render_requirements(&reqs), REQUIREMENTS_FORMAT) {
            assert_eq!(parse_requirements(&t), reqs, "{t}");
        }
        for t in both_forms(&render_server_cameras(&cams), CAMERAS_FORMAT) {
            assert_eq!(parse_cameras(&t), cams, "{t}");
        }
        for (role, producer) in [(PRODUCER_ROLE, true), (OPERATOR_ROLE, false)] {
            for t in both_forms(role, ROLE_FORMAT) {
                assert_eq!(parse_role(&t), Some(producer), "{t}");
            }
        }
        assert_eq!(parse_role("format: magvault-role/2\nproducer\n"), None);
        // Another version is not read as data.
        let newer = format!("format: magvault-projects/2\n{}", render_projects(&projects));
        assert!(parse_projects(&newer).is_empty());
    }

    #[test]
    fn project_resolution_real_then_temp_then_new_temp() {
        use crate::client::temps::{Known, Lock};
        let dir = std::env::temp_dir().join(format!("mv-choose-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cc = ClientConfig::for_tests(&dir);
        // Phase 1 server lines (no kind) are real; Phase 2 lines carry it.
        let p = parse_projects(
            "cce28b9f-0000-4000-8000-000000000001 | Old\ncce28b9f-0000-4000-8000-000000000002 | A | b | temp\n",
        );
        assert_eq!(p[0].2, Kind::Real);
        assert_eq!((p[1].1.as_str(), p[1].2), ("A | b", Kind::Temp));
        let local =
            crate::client::temps::create(&cc, &[], "Local", Requirements { fps: Some(25), ..Default::default() }, "n")
                .unwrap();
        let known = vec![
            Known {
                id: "cce28b9f-0000-4000-8000-000000000001".into(),
                name: "Night".into(),
                kind: Kind::Real,
                lock: Lock::Real,
            },
            Known {
                id: "cce28b9f-0000-4000-8000-000000000002".into(),
                name: "Night".into(),
                kind: Kind::Temp,
                lock: Lock::OnServer,
            },
            Known {
                id: "cce28b9f-0000-4000-8000-000000000003".into(),
                name: "Day".into(),
                kind: Kind::Temp,
                lock: Lock::OnServer,
            },
            Known { id: local.id.clone(), name: "Local".into(), kind: Kind::Temp, lock: Lock::Free },
        ];
        let reqs = BTreeMap::new();
        let args = |name: &str, fps: Option<&str>| ingest::Args {
            project: Some(name.into()),
            requirements: fps.map(|f| Requirements::from_flags(Some(f), None, None).unwrap()),
            ..Default::default()
        };
        let pick = |a: &ingest::Args| choose_project(&cc, a, &known, &reqs);
        // Real first, then a known temp.
        assert!(matches!(
            pick(&args("Night", None)).unwrap(),
            ingest::ProjectChoice::Existing { kind: Kind::Real, .. }
        ));
        assert!(matches!(pick(&args("Day", None)).unwrap(), ingest::ProjectChoice::Existing { kind: Kind::Temp, .. }));
        // A local temp is sent as new, with its stored requirements and notes.
        match pick(&args("Local", None)).unwrap() {
            ingest::ProjectChoice::New { id, req, notes, .. } => {
                assert_eq!((id, req.render(), notes), (local.id.clone(), "fps=25".into(), "n".into()))
            }
            p => panic!("{p:?}"),
        }
        // A new name: a new temp, FPS required; a name in another case is in use.
        let e = pick(&args("Dusk", None)).unwrap_err();
        assert_eq!((e.kind(), e.msg()), (ErrorKind::Missing, ingest::FPS_NEEDED), "said with the CLI's flag");
        assert!(
            matches!(pick(&args("Dusk", Some("50"))).unwrap(), ingest::ProjectChoice::New { req, .. } if req.fps == Some(50))
        );
        assert!(pick(&args("night", Some("25"))).unwrap_err().msg().contains("already used"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
