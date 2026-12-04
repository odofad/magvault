//! The client side: the transport to the server's gate, the client ingest, sync, the
//! staging cache, temp projects, the caches of what the server publishes, and the issue
//! queue.
//!
//! Client issues (PLAN.md "Client issues on the server log"): operational problems and,
//! with debug on, DEBUG lines are queued in `<config>/issues.pending` and sent with the
//! gate's `log` verb when the gate answers. Bounded, identical lines rate-limited.

pub mod client_ingest;
pub mod staging;
pub mod sync;
pub mod temps;
mod transport;

pub use transport::{parse_serve, ServerStatus, Transport, COMMITTER_DOWN};

use crate::cardinfo::Requirements;
use crate::config::ClientConfig;
use crate::error::{Error, Result};
use crate::ingest::{self, Kind};
use crate::log::Level;
use crate::textfile::atomic_write;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

// ---- client issues → server log ----------------------------------------------------------

const ISSUES_FILE: &str = "issues.pending";
const ISSUES_MAX_LINES: usize = 200;
const SAME_LINE_SECONDS: u64 = 60;

struct Issues {
    path: PathBuf,
    recent: std::collections::HashMap<String, Instant>,
    dropped: usize,
}

static ISSUES: std::sync::Mutex<Option<Issues>> = std::sync::Mutex::new(None);

/// Start the client-issue queue for this run; DEBUG lines are queued too (log forwarder).
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn start_issues(cc: &ClientConfig) {
    *ISSUES.lock().unwrap() = Some(Issues { path: cc.dir.join(ISSUES_FILE), recent: Default::default(), dropped: 0 });
    crate::log::set_forward(Some(|level, module, msg| queue_issue(level, &format!("{module}: {msg}"))));
}

/// Queue an operational problem (or a DEBUG line) for the server log. Never secrets: the
/// callers pass Magvault's own messages; the server cleans each line again.
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn queue_issue(level: Level, msg: &str) {
    let mut g = ISSUES.lock().unwrap();
    let Some(q) = g.as_mut() else { return };
    let key = format!("{} {msg}", level.as_str());
    if q.recent.get(&key).is_some_and(|t| t.elapsed() < Duration::from_secs(SAME_LINE_SECONDS)) {
        return;
    }
    q.recent.insert(key, Instant::now());
    let existing = std::fs::read_to_string(&q.path).map(|t| t.lines().count()).unwrap_or(0);
    if existing >= ISSUES_MAX_LINES {
        q.dropped += 1;
        return;
    }
    let line = format!(
        "{} [{}] {}\n",
        level.as_str(),
        crate::time::iso_utc(crate::time::now_secs()),
        crate::gate::clean_line(msg)
    );
    use std::io::Write;
    // Best effort: the issue is already in the client log; only its copy for the server is lost.
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&q.path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}

/// Send queued lines with the gate's `log` verb (best effort; kept on failure).
#[expect(clippy::unwrap_used, reason = "rework: wave 5, invariant `expect` or an error (rulebook §4)")]
pub fn flush_issues(t: &Transport) {
    let (path, dropped) = {
        let mut g = ISSUES.lock().unwrap();
        let Some(q) = g.as_mut() else { return };
        (q.path.clone(), std::mem::take(&mut q.dropped))
    };
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    if dropped > 0 {
        text.push_str(&format!("WARN {dropped} more client line(s) dropped (client queue full)\n"));
    }
    if text.trim().is_empty() {
        return;
    }
    let sending = path.with_extension("sending");
    if std::fs::rename(&path, &sending).is_err() && dropped == 0 {
        return;
    }
    // Not through `call` (its DEBUG line would queue another line while sending).
    let ok = t.call_input("log", Some(&text)).is_ok();
    if ok {
        // Already sent; a leftover file is sent again next time (the server log may show it twice).
        let _ = std::fs::remove_file(&sending);
    } else {
        // Put the lines back in front of anything queued meanwhile.
        let newer = std::fs::read_to_string(&path).unwrap_or_default();
        // Best effort: the lines stay in the sending file, which is retried next time.
        let _ = std::fs::write(&path, format!("{}{newer}", std::fs::read_to_string(&sending).unwrap_or_default()));
        // Already sent; a leftover file is sent again next time (the server log may show it twice).
        let _ = std::fs::remove_file(&sending);
    }
}

/// End of a client command: send what is still queued if the server answers.
pub fn finish_issues(cc: &ClientConfig) {
    let has = std::fs::metadata(cc.dir.join(ISSUES_FILE)).map(|m| m.len() > 0).unwrap_or(false);
    if has {
        if let Some(t) = Transport::new(cc) {
            // Without the forwarder: a failed send must not queue more lines.
            crate::log::set_forward(None);
            flush_issues(&t);
        }
    }
}

/// `uuid | name | kind` lines (`uuid | name` from a Phase 1 server: every project there is
/// real).
pub fn parse_projects(text: &str) -> Vec<(String, String, Kind)> {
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
    cams.iter()
        .map(|c| {
            format!("{} | {} | {} | {}\n", c.id, c.file_formats.join(", "), c.gamma.join(", "), c.gamut.join(", "))
        })
        .collect()
}

pub fn parse_cameras(text: &str) -> Vec<ServerCamera> {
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
    cc.dir.join("cameras.cache")
}

/// The server's camera profiles: fetched when online (and cached), else the cache.
/// `None` when nothing is known (no server list yet).
pub fn server_cameras(cc: &ClientConfig, t: Option<&Transport>) -> Option<Vec<ServerCamera>> {
    if let Some(t) = t {
        if let Ok(Some(v)) = t.cameras() {
            let text: String = v
                .iter()
                .map(|c| {
                    format!("{} | {} | {} | {}\n", c.id, c.formats.join(", "), c.gamma.join(", "), c.gamut.join(", "))
                })
                .collect();
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cameras_cache(cc), text.as_bytes());
            return Some(v);
        }
    }
    let v = parse_cameras(&std::fs::read_to_string(cameras_cache(cc)).ok()?);
    (!v.is_empty()).then_some(v)
}

pub fn parse_requirements(text: &str) -> BTreeMap<String, Requirements> {
    text.lines()
        .filter_map(|l| l.split_once(" | "))
        .filter(|(id, _)| crate::util::uuid_ok(id))
        .map(|(id, r)| (id.to_string(), Requirements::parse(r)))
        .filter(|(_, r)| !r.is_empty())
        .collect()
}

fn req_cache_path(cc: &ClientConfig) -> PathBuf {
    cc.dir.join("requirements.cache")
}

/// Requirements of known projects: the server's (fetched when online, else cached) plus
/// those of the temp projects this client created that the server does not list yet.
pub fn requirements(cc: &ClientConfig, t: Option<&Transport>) -> BTreeMap<String, Requirements> {
    let mut server = None;
    if let Some(t) = t {
        if let Ok(r) = t.requirements() {
            let text: String = r.iter().map(|(id, q)| format!("{id} | {}\n", q.render())).collect();
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&req_cache_path(cc), text.as_bytes());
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
    let path = cc.dir.join("role.cache");
    if let Some(t) = t {
        if let Ok(p) = t.producer() {
            // The cache only serves offline use; the fresh answer is returned either way.
            let _ = atomic_write(&path, if p { b"producer\n" } else { b"operator\n" });
            return Some(p);
        }
    }
    std::fs::read_to_string(path).ok().map(|t| t.trim() == "producer")
}

fn cache_path(cc: &ClientConfig) -> PathBuf {
    cc.dir.join("projects.cache")
}

/// Open projects: from the server when reachable (and cached), else from the cache, plus the
/// temp projects this client created that the server does not list yet. No project is
/// ever matched by name (PLAN.md "Temp project names").
pub fn projects(cc: &ClientConfig, t: Option<&Transport>) -> Vec<temps::Known> {
    let mut server = None;
    if let Some(t) = t {
        if let Ok(p) = t.projects() {
            let text: String = p.iter().map(|(id, n, k)| format!("{id} | {n} | {}\n", k.as_str())).collect();
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cache_path(cc), text.as_bytes());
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
                .ok_or_else(|| Error::new(format!("temp project {id} vanished from {}", temps::FILE)))?;
            ingest::ProjectChoice::New { id: t.id, name: t.name, req: t.req, notes: t.notes }
        }
        ingest::ProjectChoice::New { name, .. } => {
            let req = a.requirements.unwrap_or_default();
            let name =
                temps::check(known, &name, &req, "", None).map_err(|e| match e.msg().contains("frame rate") {
                    true => Error::new(ingest::FPS_NEEDED.into()),
                    false => e,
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
        assert!(pick(&args("Dusk", None)).unwrap_err().msg().contains("--require-fps"));
        assert!(
            matches!(pick(&args("Dusk", Some("50"))).unwrap(), ingest::ProjectChoice::New { req, .. } if req.fps == Some(50))
        );
        assert!(pick(&args("night", Some("25"))).unwrap_err().msg().contains("already used"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rsync_progress2_lines() {
        assert_eq!(
            ingest::parse_progress2("     1,000,000  50%    1.00MB/s    0:00:01 (xfr#1, to-chk=1/2)"),
            Some((1_000_000, 2_000_000))
        );
        assert_eq!(ingest::parse_progress2("        32,768 100%  1.00MB/s"), Some((32_768, 32_768)));
        assert_eq!(ingest::parse_progress2("sending incremental file list"), None);
    }

    #[test]
    fn debug_setting_yes_no() {
        let f = Path::new("magvault.conf");
        assert!(!crate::config::debug_setting(None, f).unwrap());
        assert!(crate::config::debug_setting(Some("yes"), f).unwrap());
        assert!(!crate::config::debug_setting(Some("no"), f).unwrap());
        assert!(crate::config::debug_setting(Some("maybe"), f).is_err());
    }
}
