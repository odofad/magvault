//! What the client keeps of what the server publishes (projects, camera profiles, project
//! requirements, the producer role), each fetched through the gate when it answers and cached
//! in the config directory for offline use; and the project choice made from them (PLAN.md
//! "Offline temp project").

use super::{temps, Transport};
use crate::cardinfo::Requirements;
use crate::config::ClientConfig;
use crate::error::{Error, Result};
use crate::gate::Role;
use crate::ingest::{self};
use crate::lists::places::keep_own;
use crate::lists::{read_locations, render_locations, Location, State};
use crate::log::Log;
use crate::published::{
    parse_cameras, parse_projects, parse_requirements, render_cameras, render_projects, render_requirements,
    ServerCamera,
};
use crate::textfile::{atomic_write, versioned};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    // A photo mag has none of them (D40).
    if [format, gamma, gamut].iter().all(|v| v.is_empty()) {
        return Ok(());
    }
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

/// The lock of a cache that is fetched and written (`.<name>.lock` beside it), held from
/// before the server is asked until the answer is written. Two clients (a sync and a TUI's
/// timed read) then write in the order they asked, so an answer read before a commit cannot
/// replace one read after it. `None` when it cannot be taken: the cache is written anyway,
/// as before.
fn held(cache: &Path) -> Option<std::fs::File> {
    let name = cache.file_name()?.to_string_lossy();
    let lock = cache.with_file_name(format!(".{name}.lock"));
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(lock);
    match f {
        Ok(f) if f.lock().is_ok() => Some(f),
        Ok(_) | Err(_) => None,
    }
}

fn cameras_cache(cc: &ClientConfig) -> PathBuf {
    super::state::CAMERAS_CACHE.at(cc)
}

/// The server's camera profiles: fetched when online (and cached), else the cache.
/// `None` when nothing is known (no server list yet).
pub fn server_cameras(cc: &ClientConfig, t: Option<&Transport>) -> Option<Vec<ServerCamera>> {
    if let Some(t) = t {
        let _held = held(&cameras_cache(cc));
        if let Ok(Some(v)) = t.cameras() {
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cameras_cache(cc), render_cameras(&v).as_bytes());
            return Some(v);
        }
    }
    let v = parse_cameras(&std::fs::read_to_string(cameras_cache(cc)).ok()?);
    (!v.is_empty()).then_some(v)
}

/// This client's camera profiles with the server's short names (the cached list, PLAN.md
/// D2): the server names mags, so a card this client names says the same as the server's
/// screens. A profile the server does not list keeps its own.
pub fn with_server_short_names(cc: &ClientConfig, cams: &mut [crate::profiles::CameraProfile]) {
    let server = server_cameras(cc, None).unwrap_or_default();
    for c in cams.iter_mut() {
        if let Some(s) = server.iter().find(|s| s.id == c.id) {
            c.short_name = s.short_name.clone();
        }
    }
}

/// The server's locations as this client has them, and when it last synced them.
#[derive(Debug, Clone, PartialEq)]
pub struct Synced<T> {
    pub list: Vec<T>,
    /// When the list was last read from the server (the cache's time); `None`: never.
    pub synced: Option<std::time::SystemTime>,
    /// Why this read could not refresh the copy from the server, which is then the copy kept.
    pub refresh_failed: Option<String>,
}

impl<T> Default for Synced<T> {
    fn default() -> Synced<T> {
        Synced { list: Vec::new(), synced: None, refresh_failed: None }
    }
}

/// The server's locations as this client has them, and when it last synced them.
pub type Locations = Synced<crate::lists::Location>;
/// The server's people list as this client has it, and when it last synced it.
pub type People = Synced<crate::lists::Person>;

impl Locations {
    /// The names offered in pickers (retired ones are not).
    pub fn in_use(&self) -> impl Iterator<Item = &str> {
        self.list.iter().filter(|l| l.in_use()).map(|l| l.name.as_str())
    }
}

/// The locations (PLAN.md D37): read from the server when it answers, and kept for offline
/// work; else the copy kept. A cache that cannot be read counts as never synced, which
/// ingest refuses with "connect and sync".
pub fn locations(cc: &ClientConfig, t: Option<&Transport>) -> Result<Locations> {
    let path = super::state::LOCATIONS_CACHE.at(cc);
    let _held = t.and_then(|_| held(&path));
    // A copy that cannot be read has no place of its own to keep: the fresh list replaces it.
    let own = read_locations(&path);
    let with_own = |fresh| match &own {
        Ok(own) => keep_own(fresh, own),
        Err(_) => fresh,
    };
    let fresh = t.map(Transport::locations).map(|r| r.map(|l| l.map(with_own)));
    synced(&path, fresh, crate::lists::render_locations, crate::lists::parse_locations)
}

/// A place made with a mag on this client joins its own copy of the list, for the next card.
/// The copy keeps its time, which says when it was synced. A failure is logged only: the mag
/// carries the place.
pub fn remember_place(cc: &ClientConfig, new: Option<&str>, log: &Log) {
    let Some(name) = new else { return };
    let path = super::state::LOCATIONS_CACHE.at(cc);
    let _held = held(&path);
    let kept = (|| -> Result<()> {
        // Never synced: there is no copy, and one made here would say it was.
        let Ok(synced) = std::fs::metadata(&path).and_then(|m| m.modified()) else { return Ok(()) };
        let now = crate::time::iso_utc(crate::time::now_secs());
        let own =
            Location { name: name.into(), state: State::FromField, added_at: now, added_by: "this-computer".into() };
        let list = keep_own(read_locations(&path)?, &[own]);
        atomic_write(&path, render_locations(&list).as_bytes())?;
        let copy = std::fs::File::options().write(true).open(&path).and_then(|f| f.set_modified(synced));
        copy.map_err(|e| Error::new(format!("cannot set the time of {}: {e}", path.display())))
    })();
    if let Err(e) = kept {
        log.warn("ingest", &format!("the new place {name} was not kept for the next card: {}", e.msg()));
    }
}

/// The people list (PLAN.md D39), as [`locations`]: from the server when it answers, else
/// the copy kept.
pub fn people(cc: &ClientConfig, t: Option<&Transport>) -> Result<People> {
    let path = super::state::PEOPLE_CACHE.at(cc);
    let _held = t.and_then(|_| held(&path));
    let fresh = t.map(Transport::people);
    synced(&path, fresh, crate::lists::people::render_people, crate::lists::people::parse_people)
}

/// A fresh list is kept in `path` (its time is the sync's); then the copy kept is read. A
/// refresh that fails (the server's answer, or the write) leaves the copy kept, and says why
/// in `refresh_failed`: the next read tries again, so nothing sticks.
fn synced<T>(
    path: &Path,
    fresh: Option<Result<Option<Vec<T>>>>,
    render: fn(&[T]) -> String,
    parse: super::transport::ParseList<T>,
) -> Result<Synced<T>> {
    let refreshed = match fresh {
        Some(Ok(Some(list))) => atomic_write(path, render(&list).as_bytes()),
        Some(Err(e)) => Err(e),
        Some(Ok(None)) | None => Ok(()),
    };
    let refresh_failed = refreshed.err().map(crate::error::Error::into_msg);
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Synced { refresh_failed, ..Synced::default() });
        }
        Err(e) => crate::bail!("cannot read {}: {e}", path.display()),
    };
    let list = parse(&text).map_err(Error::new)?;
    let synced = match std::fs::metadata(path).and_then(|m| m.modified()) {
        Ok(t) => t,
        Err(e) => crate::bail!("cannot read the time of {}: {e}", path.display()),
    };
    Ok(Synced { list, synced: Some(synced), refresh_failed })
}

/// The locations and people this client has: from the server when it answers, else the
/// copies kept (D37: the SOP syncs them before a shoot; a missing location means connect
/// and sync, and the card stays on its SD card until then).
pub fn pick_lists(cc: &ClientConfig, t_online: Option<&Transport>) -> Result<ingest::PickLists> {
    let locations = locations(cc, t_online)?;
    let people = people(cc, t_online)?;
    let when = |t| crate::time::when(crate::time::system_time_secs(t));
    let why_short = match (locations.synced, &locations.refresh_failed) {
        (None, _) => {
            "never read from the server; they come by themselves once it answers. Keep the card until then".to_string()
        }
        (Some(t), Some(e)) => format!("this client's list, synced {}; the server's could not be read: {e}", when(t)),
        (Some(t), None) if t_online.is_none() => {
            format!("this client's list, synced {}: connect and sync for the server's", when(t))
        }
        (Some(_), None) => String::new(),
    };
    let synced = locations.synced.zip(people.synced).map(|(l, p)| crate::time::system_time_secs(l.min(p)));
    Ok(ingest::PickLists { locations: locations.list, people: people.list, why_short, synced })
}

fn req_cache_path(cc: &ClientConfig) -> PathBuf {
    super::state::REQUIREMENTS_CACHE.at(cc)
}

/// Requirements of known projects: the server's (fetched when online, else cached) plus
/// those of the temp projects this client created that the server does not list yet.
pub fn requirements(cc: &ClientConfig, t: Option<&Transport>) -> BTreeMap<String, Requirements> {
    let mut server = None;
    if let Some(t) = t {
        let _held = held(&req_cache_path(cc));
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

/// What this client's key may do: asked when online (and cached in
/// `<config>/role.cache`), else the cache; `None` when never known.
pub fn role(cc: &ClientConfig, t: Option<&Transport>) -> Option<Role> {
    let path = super::state::ROLE_CACHE.at(cc);
    if let Some(t) = t {
        if let Ok(r) = t.role() {
            // The cache only serves offline use; the fresh answer is returned either way.
            let _ = atomic_write(&path, role_text(r).as_bytes());
            return Some(r);
        }
    }
    std::fs::read_to_string(path).ok().and_then(|t| parse_role(&t))
}

/// `role.cache`: its version line (rulebook §17), then one word. The reader also accepts the
/// file without the line (written by an older build).
pub const ROLE_FORMAT: &str = "magvault-role/1";

fn role_text(r: Role) -> String {
    format!("{}{}\n", crate::textfile::version_line(ROLE_FORMAT), r.word())
}

/// The cached role; `None` for a file in another format version.
fn parse_role(text: &str) -> Option<Role> {
    versioned(text, ROLE_FORMAT).ok().and_then(|t| Role::parse(t.trim()))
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
        let _held = held(&cache_path(cc));
        if let Ok(p) = t.projects() {
            // The cache only serves offline use; the fresh list is returned either way.
            let _ = atomic_write(&cache_path(cc), render_projects(&p).as_bytes());
            server = Some(p);
        }
    }
    let from = if server.is_some() { temps::ListFrom::Server } else { temps::ListFrom::Cache };
    let list = server
        .unwrap_or_else(|| std::fs::read_to_string(cache_path(cc)).map(|t| parse_projects(&t)).unwrap_or_default());
    temps::merge(cc, list, from)
}

/// When the projects were last read from the server (the cache's time); none: never. A read
/// that failed leaves the cache and its time as they were.
pub fn projects_read_at(cc: &ClientConfig) -> Option<i64> {
    let written = std::fs::metadata(cache_path(cc)).and_then(|m| m.modified());
    written.ok().map(crate::time::system_time_secs)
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
/// project, then a new temp project (its frame rate from `--require-fps` or the card). Names match in any letter case
/// (D49). A local temp (not on the server yet) is sent as new: the server
/// creates it from the magcard.
pub fn choose_project(
    cc: &ClientConfig,
    a: &ingest::Args,
    known: &[temps::Known],
    reqs: &BTreeMap<String, Requirements>,
    card: &crate::cardinfo::Summary,
) -> Result<ingest::ProjectChoice> {
    let p = if let Some(id) = &a.project_id {
        let k = known.iter().find(|k| &k.id == id).ok_or_else(|| {
            Error::new(format!("project {id} is not an open project known to this client (connect once to refresh)"))
        })?;
        ingest::ProjectChoice::Existing {
            id: k.id.clone(),
            name: k.name.clone(),
            status: crate::projects::store::ProjectStatus::Open,
            kind: k.kind,
        }
    } else {
        let name = ingest::project_name_arg(a)?;
        let rows: Vec<ingest::Known> = known
            .iter()
            .filter(|k| crate::projects::same_name(&k.name, &name))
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
            let name = temps::check(known, &name, "", None)?;
            let req = ingest::new_temp(a.requirements.unwrap_or_default(), card)?;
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
    use crate::projects::Kind;
    use std::path::Path;

    #[test]
    fn two_writers_of_a_cache_write_in_the_order_they_asked() {
        let dir = std::env::temp_dir().join(format!("mv-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = dir.join("projects.cache");
        // A asks first (before a commit) and is slow to answer; B asks after the commit.
        let a = held(&cache).expect("the lock");
        let (path, (tx, rx)) = (cache.clone(), std::sync::mpsc::channel());
        let b = std::thread::spawn(move || {
            tx.send(()).unwrap();
            let _held = held(&path).expect("the lock");
            atomic_write(&path, b"new").unwrap();
        });
        rx.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        atomic_write(&cache, b"old").unwrap();
        drop(a);
        b.join().unwrap();
        assert_eq!(std::fs::read_to_string(&cache).unwrap(), "new", "the answer read after the commit stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_camera_list_roundtrip_and_check() {
        let cam = crate::profiles::parse_camera(
            Path::new("sony-a7siii.cam"),
            "name: Sony A7S III\nid: sony-a7siii\nvendor: Sony\nfile_formats: XAVC S, ProRes RAW\ndefault_format: XAVC S\n\
             gamma: S-Log3, Rec.709\ndefault_gamma: S-Log3\ngamut: S-Gamut3.Cine\ndefault_gamut: S-Gamut3.Cine\n",
        )
        .unwrap();
        let list = parse_cameras(&render_cameras(&[ServerCamera::from(&cam)]));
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
    /// it (as an older build wrote it): both read the same.
    fn both_forms(text: &str, format: &str) -> [String; 2] {
        let line = crate::textfile::version_line(format);
        assert!(text.starts_with(&line), "{text}");
        [text.to_string(), text[line.len()..].to_string()]
    }

    #[test]
    fn the_role_cache_reads_with_and_without_a_version_line() {
        for role in [Role::Operator, Role::Producer, Role::Admin] {
            for t in both_forms(&role_text(role), ROLE_FORMAT) {
                assert_eq!(parse_role(&t), Some(role), "{t}");
            }
        }
        assert_eq!(parse_role("format: magvault-role/2\nproducer\n"), None);
    }

    #[test]
    fn locations_offline_are_the_copy_kept_and_a_bad_copy_is_said() {
        let dir = crate::testkit::scratch("client-locations");
        let cc = ClientConfig::for_tests(&dir);
        assert_eq!(locations(&cc, None).unwrap(), Locations::default(), "never synced");
        let path = super::super::state::LOCATIONS_CACHE.at(&cc);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = "format: magvault-locations/1\nMara | in use | t | anna\nArusha | retired | t | anna\n";
        std::fs::write(&path, text).unwrap();
        let have = locations(&cc, None).unwrap();
        assert_eq!(have.in_use().collect::<Vec<_>>(), ["Mara"]);
        assert!(have.synced.is_some());
        let log = Log::new(&cc.logs);
        remember_place(&cc, Some("Tsavo"), &log);
        let own = locations(&cc, None).unwrap();
        assert_eq!(own.in_use().collect::<Vec<_>>(), ["Mara", "Tsavo"], "offered for the next card");
        assert_eq!(own.synced, have.synced, "it was not synced again");
        std::fs::write(&path, "format: magvault-locations/1\nMara\n").unwrap();
        assert!(locations(&cc, None).is_err(), "a list that cannot be read is not an empty list");
        assert_eq!(people(&cc, None).unwrap(), People::default(), "each list has its own copy");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_client_names_cameras_as_the_server_does() {
        let dir = crate::testkit::scratch("client-short-names");
        let cc = ClientConfig::for_tests(&dir);
        let cam = |id: &str, short: &str| {
            let text = format!(
                "name: X\nid: {id}\nshort_name: {short}\nvendor: Sony\nfile_formats: XAVC S\ndefault_format: XAVC S\n\
                 gamma: S-Log3\ndefault_gamma: S-Log3\ngamut: S-Gamut3\ndefault_gamut: S-Gamut3\n"
            );
            crate::profiles::parse_camera(Path::new(&format!("{id}.cam")), &text).unwrap()
        };
        let mut mine = vec![cam("sony-vg20", "VG20"), cam("sony-fx6", "FX6")];
        with_server_short_names(&cc, &mut mine);
        assert_eq!(mine[0].short_name, "VG20", "no server list yet: its own");
        // The server's profile has no short_name: it names the mag with the id, and so does
        // this client.
        let server = ServerCamera { short_name: "sony-vg20".into(), ..ServerCamera::from(&mine[0]) };
        std::fs::create_dir_all(cameras_cache(&cc).parent().unwrap()).unwrap();
        std::fs::write(cameras_cache(&cc), render_cameras(&[server])).unwrap();
        with_server_short_names(&cc, &mut mine);
        assert_eq!((mine[0].short_name.as_str(), mine[1].short_name.as_str()), ("sony-vg20", "FX6"));
        let _ = std::fs::remove_dir_all(&dir);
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
        assert_eq!(p[0].kind, Kind::Real);
        assert_eq!((p[1].name.as_str(), p[1].kind), ("A | b", Kind::Temp));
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
        let card = crate::cardinfo::summarize_stored(&[(Some("25".into()), None, None)]);
        let pick = |a: &ingest::Args| choose_project(&cc, a, &known, &reqs, &card);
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
        // A new name: a new temp. A name in another case is the same name (D49).
        assert!(
            matches!(pick(&args("Dusk", None)).unwrap(), ingest::ProjectChoice::New { req, .. } if req.fps == Some(25)),
            "the card's own"
        );
        let photos = crate::cardinfo::Summary { photos: 2, clips: 0, ..card.clone() };
        assert!(choose_project(&cc, &args("Dusk", None), &known, &reqs, &photos).is_ok(), "photos have no rate");
        assert!(
            matches!(pick(&args("Dusk", Some("50"))).unwrap(), ingest::ProjectChoice::New { req, .. } if req.fps == Some(50))
        );
        assert!(matches!(
            pick(&args("nIGHT", None)).unwrap(),
            ingest::ProjectChoice::Existing { kind: Kind::Real, .. }
        ));
        assert!(matches!(pick(&args("day", None)).unwrap(), ingest::ProjectChoice::Existing { kind: Kind::Temp, .. }));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
