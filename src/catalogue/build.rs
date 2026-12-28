//! One catalogue file from the live database: the general one, then the fuller one made
//! from a copy of it. The names of people are only ever added, never taken out, so none can
//! be left behind in the general file.

use super::logging::{self, ClipNames};
use crate::config::Config;
use crate::db::{Db, NamedRow, Value};
use crate::error::{Context, Result};
use crate::layout::SHARED_FILE;
use crate::lists::people::Person;
use crate::lists::Location;
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The format, in `meta`.
pub const FORMAT: &str = "magvault-catalogue/1";
/// The file's name, for as long as the format is `/1`.
pub const FILE: &str = "catalogue-1.sqlite";
const TMP: &str = ".catalogue-1.sqlite.tmp";

const TABLES: &str = include_str!("tables.sql");
const FILL: &str = include_str!("fill.sql");
/// The tables the live database cannot fill: read from files, or worked out here.
const INPUTS: &str =
    "CREATE TEMP TABLE names (mag TEXT, project TEXT, name TEXT, first INTEGER, PRIMARY KEY (mag, project));
    CREATE TEMP TABLE here (folder TEXT PRIMARY KEY);
    CREATE TEMP TABLE proxy_files (clip TEXT PRIMARY KEY, path TEXT);
    CREATE TEMP TABLE places (name TEXT PRIMARY KEY, retired INTEGER);";

/// What the catalogue holds that is not in the database.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Files {
    pub locations: Vec<Location>,
    pub people: Vec<Person>,
    /// The mag folders in the mags root: a cold one there is `hot_and_cold`.
    pub here: Vec<String>,
    /// Camera profile id → short name (it is part of a mag's display name).
    pub cameras: BTreeMap<String, String>,
    /// Who is logging which mag now (PLAN.md D41).
    pub claims: Vec<crate::claims::Claim>,
}

impl Files {
    /// # Errors
    /// A list, or the mags root, that cannot be read.
    pub fn read(cfg: &Config) -> Result<Files> {
        let mut here = Vec::new();
        for e in std::fs::read_dir(&cfg.paths.mags).ctx("cannot read the mags root")? {
            let name = e.ctx("cannot read the mags root")?.file_name().to_string_lossy().into_owned();
            if crate::shared::rules::is_mag_folder(&name) {
                here.push(name);
            }
        }
        here.sort();
        let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
        Ok(Files {
            locations: crate::lists::locations(cfg)?,
            people: crate::lists::people::people(cfg)?,
            here,
            cameras: crate::mag::names::short_names(&cams),
            claims: crate::claims::folder(cfg)
                .map(|d| crate::claims::current(&d, crate::time::now_secs()))
                .unwrap_or_default(),
        })
    }
}

/// Where each finished 320p proxy is, kept between builds: a proxy stays where it was found
/// until its clip is no longer `ready`, so a build looks only for the new ones.
#[derive(Debug, Default)]
pub struct Proxies {
    /// Clip id → path below the proxies root.
    found: BTreeMap<String, String>,
}

impl Proxies {
    fn refresh(&mut self, db: &Db, root: &Path) -> Result<()> {
        struct Ready(String, String, String);
        impl crate::db::FromRow for Ready {
            fn from_row(r: &NamedRow) -> Result<Ready> {
                Ok(Ready(r.text("id")?, r.text("folder")?, r.text("relative_path")?))
            }
        }
        let ready: Vec<Ready> = db.query_as(
            "SELECT c.id, m.folder, c.relative_path FROM clips c JOIN mags m ON m.id = c.mag_id
             WHERE c.proxy_status = ?1 ORDER BY m.folder, c.relative_path",
            &[crate::mag::store::ProxyStatus::Ready.as_str().into()],
        )?;
        let mut old = std::mem::take(&mut self.found);
        // One listing per folder, not one per clip.
        let mut listed: (PathBuf, Vec<String>) = Default::default();
        for Ready(clip, folder, rel) in ready {
            if let Some(path) = old.remove(&clip) {
                self.found.insert(clip, path);
                continue;
            }
            let below = Path::new("db").join(&folder).join(&rel);
            let (Some(dir), Some(file)) = (below.parent(), below.file_name().and_then(|n| n.to_str())) else {
                continue;
            };
            if listed.0 != dir {
                listed = (dir.to_path_buf(), files_in(&root.join(dir))?);
            }
            if let Some(ext) = listed.1.iter().find_map(|n| crate::library::rows::proxy_ext_of(n, file)) {
                self.found.insert(clip, format!("{}.{ext}", below.display()));
            }
        }
        Ok(())
    }
}

/// The names in a proxy folder; a folder not there yet has none.
fn files_in(dir: &Path) -> Result<Vec<String>> {
    match std::fs::read_dir(dir) {
        Ok(rd) => Ok(rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => crate::bail!("cannot read {}: {e}", dir.display()),
    }
}

/// The folders the catalogue is published in, and the live database.
pub struct Places {
    pub live: PathBuf,
    pub readers: PathBuf,
    pub library: PathBuf,
    /// Where clients read what serve publishes: the fuller one again.
    pub clients: PathBuf,
}

/// Build both catalogues and put them in place. `None`: they would hold what the published
/// ones hold, so those stay (their generation too).
///
/// # Errors
/// A database error, or a file that cannot be written; the published ones stay.
pub fn publish(
    to: &Places,
    db: &Db,
    files: &Files,
    proxies: &mut Proxies,
    root: &Path,
    now: &str,
) -> Result<Option<i64>> {
    let (general, fuller) = (to.readers.join(TMP), to.library.join(TMP));
    let out = build_both(to, db, files, proxies, root, now);
    if !matches!(out, Ok(Some(_))) {
        for left in [general, fuller].iter().filter(|p| p.exists()) {
            std::fs::remove_file(left).ctx(format!("cannot remove {}", left.display()))?;
        }
    }
    out
}

fn build_both(
    to: &Places,
    db: &Db,
    files: &Files,
    proxies: &mut Proxies,
    root: &Path,
    now: &str,
) -> Result<Option<i64>> {
    let (general, fuller) = (to.readers.join(TMP), to.library.join(TMP));
    proxies.refresh(db, root)?;
    let names = crate::mag::names::Names::with_cameras(db, &files.cameras)?;
    let clips = ClipNames::read(db, files)?;
    for old in [&general, &fuller].into_iter().filter(|p| p.exists()) {
        std::fs::remove_file(old).ctx(format!("cannot remove {}", old.display()))?;
    }
    fill_general(&general, &to.live, files, &names, proxies, &clips)?;
    std::fs::copy(&general, &fuller).ctx(format!("cannot write {}", fuller.display()))?;
    add_people(&fuller, &to.live, files, &clips)?;
    let content = digest(&fuller)?;
    // serve makes the clients' folder when it starts; without it there is no client to serve.
    let clients = Some(&to.clients).filter(|d| d.is_dir());
    let mut before = vec![published(&to.library)?, published(&to.readers)?];
    if let Some(dir) = clients {
        before.push(published(dir)?);
    }
    if before.iter().all(|m| m.as_ref().is_some_and(|m| m.content == content)) {
        return Ok(None);
    }
    let generation = before.iter().flatten().map(|m| m.generation).max().unwrap_or(0) + 1;
    for (tmp, dir) in [(&general, &to.readers), (&fuller, &to.library)] {
        write_meta(tmp, generation, now, &content)?;
        if let Some(dir) = clients.filter(|_| tmp == &fuller) {
            let copy = dir.join(TMP);
            std::fs::copy(tmp, &copy).ctx(format!("cannot write {}", copy.display()))?;
            put_in_place(&copy, dir)?;
        }
        put_in_place(tmp, dir)?;
    }
    Ok(Some(generation))
}

fn fill_general(
    file: &Path,
    live: &Path,
    files: &Files,
    names: &crate::mag::names::Names,
    px: &Proxies,
    clips: &ClipNames,
) -> Result<()> {
    let db = Db::create_unsynced(file)?;
    db.exec(TABLES)?;
    db.exec(INPUTS)?;
    db.transaction(|db| {
        for (mag, project, name, first) in names.rows() {
            let row: [Value; 4] = [mag.into(), project.into(), name.into(), first.into()];
            db.execute("INSERT INTO temp.names VALUES (?1, ?2, ?3, ?4)", &row)?;
        }
        clips.insert(db)?;
        logging::add_lists(db)?;
        for folder in &files.here {
            db.execute("INSERT INTO temp.here VALUES (?1)", &[folder.into()])?;
        }
        for (clip, path) in &px.found {
            db.execute("INSERT INTO temp.proxy_files VALUES (?1, ?2)", &[clip.into(), path.into()])?;
        }
        for l in &files.locations {
            db.execute("INSERT INTO temp.places VALUES (?1, ?2)", &[(&l.name).into(), (!l.in_use()).into()])?;
        }
        Ok(())
    })?;
    db.attach_readonly(live, "live")?;
    db.exec(FILL)
}

/// The fuller file: the people list, each mag's camera operator (a person's id), and the
/// logging that names people.
fn add_people(file: &Path, live: &Path, files: &Files, clips: &ClipNames) -> Result<()> {
    let db = Db::create_unsynced(file)?;
    db.attach_readonly(live, "live")?;
    db.transaction(|db| {
        db.exec("CREATE TABLE people (id TEXT PRIMARY KEY, name TEXT NOT NULL) WITHOUT ROWID;")?;
        let mut sorted: Vec<&Person> = files.people.iter().collect();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));
        for p in sorted {
            db.execute("INSERT INTO people VALUES (?1, ?2)", &[(&p.id).into(), (&p.name).into()])?;
        }
        db.exec(
            "UPDATE mags SET camera_operator = (SELECT m.camera_operator FROM live.mags m WHERE m.id = mags.uuid)
             WHERE uuid IN (SELECT id FROM live.mags WHERE camera_operator <> '');",
        )?;
        logging::add_people(db, clips)?;
        logging::add_imports(db)?;
        logging::add_claims(db, &files.claims)
    })
}

/// The SHA-256 of the file as filled: the same content, built by the same Magvault, gives
/// the same file.
fn digest(file: &Path) -> Result<String> {
    let h = crate::hash::hash_file(file, false, &mut |_| true).ctx(format!("cannot read {}", file.display()))?;
    Ok(h.sha256)
}

/// What a published catalogue says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    pub generation: i64,
    pub built_at: String,
    content: String,
}

/// The catalogue now in `dir`; `None` when there is none, or it cannot be read as one (a
/// damaged file is replaced by the next build).
///
/// # Errors
/// The folder cannot be looked at.
pub fn published(dir: &Path) -> Result<Option<Meta>> {
    let file = dir.join(FILE);
    if !file.try_exists().ctx(format!("cannot look at {}", file.display()))? {
        return Ok(None);
    }
    let read = || -> Result<Meta> {
        let db = Db::open_readonly(&file)?;
        let get = |k: &str| -> Result<String> {
            let row = db.query_one("SELECT value FROM meta WHERE key = ?1", &[k.into()])?;
            Ok(row.and_then(|r| r.first().map(Value::s)).unwrap_or_default())
        };
        let generation = get("generation")?.parse().ctx("the catalogue has no generation")?;
        Ok(Meta { generation, built_at: get("built_at")?, content: get("content")? })
    };
    match read() {
        Ok(m) => Ok(Some(m)),
        Err(e) => {
            crate::log::dbg("catalogue", &format!("{} is not read: {}", file.display(), e.msg()));
            Ok(None)
        }
    }
}

fn write_meta(file: &Path, generation: i64, now: &str, content: &str) -> Result<()> {
    let db = Db::create_unsynced(file)?;
    let rows = [
        ("format", FORMAT.to_string()),
        ("generation", generation.to_string()),
        ("built_at", now.to_string()),
        ("magvault_version", env!("CARGO_PKG_VERSION").to_string()),
        ("content", content.to_string()),
    ];
    db.transaction(|db| {
        for (k, v) in rows {
            db.execute("INSERT INTO meta VALUES (?1, ?2)", &[k.into(), v.into()])?;
        }
        Ok(())
    })
}

/// Synced, given its mode, renamed: a reader sees the old file or the new one, never a part.
fn put_in_place(tmp: &Path, dir: &Path) -> Result<()> {
    let to = dir.join(FILE);
    let what = || format!("cannot put {} in place", to.display());
    std::fs::File::open(tmp).and_then(|f| f.sync_all()).ctx(what())?;
    std::fs::set_permissions(tmp, std::fs::Permissions::from_mode(SHARED_FILE)).ctx(what())?;
    std::fs::rename(tmp, &to).ctx(what())?;
    crate::textfile::sync_dir(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;

    const P: &str = "cce28b9f-0000-4000-8000-000000000001";
    const M: &str = "4f1c9a2e-0000-4000-8000-000000000001";
    const COLD: &str = "4f1c9a2e-0000-4000-8000-000000000002";
    const NOW: &str = "2026-12-23T10:00:00Z";

    fn places(s: &crate::testkit::Server) -> Places {
        super::super::places(&s.cfg).unwrap()
    }

    fn run(s: &crate::testkit::Server, live: &Path, px: &mut Proxies) -> Option<i64> {
        let files = Files::read(&s.cfg).unwrap();
        let to = Places { live: live.to_path_buf(), ..places(s) };
        publish(&to, &s.db, &files, px, &s.cfg.paths.proxies, NOW).unwrap()
    }

    fn rows(dir: &Path, sql: &str) -> Vec<String> {
        let db = Db::open_readonly(&dir.join(FILE)).unwrap();
        let line = |r: Vec<Value>| r.iter().map(Value::s).collect::<Vec<_>>().join("|");
        db.query(sql, &[]).unwrap().into_iter().map(line).collect()
    }

    #[test]
    fn a_cold_mag_is_pulling_only_while_it_is_copied_back() {
        use crate::library::store::{ask_pull, set_pull, PullStatus};
        let s = crate::testkit::server("cat-pulling");
        crate::testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        crate::testkit::mag(&s.db, COLD, P, &[("C2.MP4", b"two")]);
        crate::mag::store::set_status(&s.db, COLD, crate::mag::store::MagStatus::Cold, NOW).unwrap();
        ask_pull(&s.db, "r1", COLD, "program x", "", NOW).unwrap();
        let to = places(&s);
        let state = || {
            run(&s, &to.live, &mut Proxies::default());
            rows(&to.readers, "SELECT state FROM mags")
        };
        assert_eq!(state(), ["cold"], "asked for, not docked yet");
        set_pull(&s.db, "r1", PullStatus::Pulling, None, None, NOW).unwrap();
        assert_eq!(state(), ["pulling"]);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_catalogue_holds_what_the_server_holds_and_people_only_in_the_fuller_one() {
        let s = crate::testkit::server("cat-build");
        crate::testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        crate::testkit::mag_on_disk(&s, M, P, &[("CLIP/C1.MP4", b"one"), ("CLIP/C1.XML", b"<x/>")]);
        crate::testkit::mag_on_disk(&s, COLD, P, &[("C2.MP4", b"two")]);
        let cold = crate::mag::store::MagStatus::Cold;
        crate::mag::store::set_status(&s.db, COLD, cold, NOW).unwrap();
        let clip = crate::testkit::clip_id(M, 0);
        crate::mag::store::set_proxy_status(&s.db, &clip, crate::mag::store::ProxyStatus::Ready, NOW).unwrap();
        let px = s.cfg.paths.proxies.join("db").join(crate::testkit::folder(M)).join("CLIP");
        std::fs::create_dir_all(&px).unwrap();
        std::fs::write(px.join("C1.MP4.mp4"), b"proxy").unwrap();
        crate::lists::add_location(&s.cfg, "Mara", "anna", NOW).unwrap();
        crate::lists::people::add_person(&s.cfg, "Secret Name", "anna", NOW).unwrap();
        let person = crate::lists::people::people(&s.cfg).unwrap()[0].id.clone();
        s.db.execute("UPDATE mags SET camera_operator = ?1 WHERE id = ?2", &[(&person).into(), M.into()]).unwrap();

        // An interview with that person, a movement and an animal, and a note.
        use crate::cliplog::{ClipType, Movement, Note, Size, Value as Logged};
        let lion = crate::testkit::animal(&crate::testkit::lists(), "Lion");
        let log = [
            Logged::Type(Some(ClipType::Interview)),
            Logged::Size(Some(Size::Tight)),
            Logged::People(vec![person.clone()]),
            Logged::Animals(vec![lion.clone()]),
            Logged::Movements(vec![Movement::Pan]),
        ];
        crate::mag::store::save_values(&s.db, &clip, &log, "anna", NOW).unwrap();
        let note = Note { at: NOW.into(), by: "anna".into(), text: "windy".into() };
        crate::mag::store::add_note(&s.db, M, Some(&clip), &note).unwrap();

        let to = places(&s);
        assert_eq!(run(&s, &to.live, &mut Proxies::default()), Some(1));
        for dir in [&to.readers, &to.library] {
            assert_eq!(rows(dir, "SELECT value FROM meta WHERE key = 'format'"), [FORMAT]);
            assert_eq!(
                rows(dir, "SELECT name, kind, status FROM projects WHERE uuid LIKE 'cce%'"),
                ["Night|real|open"]
            );
            let states = rows(dir, "SELECT state, file_count FROM mags ORDER BY uuid");
            assert_eq!(states, ["online|2", "hot_and_cold|1"]);
            let names = rows(dir, "SELECT display_name FROM mags ORDER BY uuid");
            assert!(names[0].starts_with("2026_12_01_Night_") && names[0].ends_with("_Mag01"), "{names:?}");
            let sha = crate::testkit::sha256(b"one");
            assert_eq!(
                rows(dir, "SELECT sha256, clip_uuid FROM files WHERE path = 'CLIP/C1.MP4'"),
                [format!("{sha}|{clip}")]
            );
            let proxy = format!("db/{}/CLIP/C1.MP4.mp4|done", crate::testkit::folder(M));
            assert_eq!(rows(dir, "SELECT path, status FROM proxies ORDER BY path DESC"), [proxy, "|missing".into()]);
            assert_eq!(rows(dir, "SELECT name, retired FROM locations"), ["Mara|0"]);
            let of_clip = "SELECT number, type, size, notes FROM clips WHERE type <> ''";
            assert_eq!(rows(dir, of_clip), ["1|interview|tight|windy"]);
            assert_eq!(rows(dir, "SELECT movement FROM clip_movements"), ["pan"]);
            assert_eq!(rows(dir, "SELECT species_id, clips FROM project_species"), [format!("{lion}|1")]);
            let name = "SELECT name FROM species JOIN clip_animals ON species_id = id";
            assert_eq!(rows(dir, name), ["Lion"]);
            let wide = "SELECT label, key FROM logging_values WHERE value = 'wide'";
            assert_eq!(rows(dir, wide), ["Wide|2"]);
        }
        assert_eq!(rows(&to.library, "SELECT id, name FROM people"), [format!("{person}|Secret Name")]);
        assert_eq!(rows(&to.library, "SELECT camera_operator FROM mags ORDER BY uuid"), [person.as_str(), ""]);
        assert_eq!(rows(&to.readers, "SELECT camera_operator FROM mags"), ["", ""]);
        let name = "SELECT name FROM clips WHERE type <> ''";
        assert_eq!(rows(&to.readers, name), ["Interview_Tight_001"], "without the person");
        assert_eq!(rows(&to.library, name), ["Interview_Secret-Name_Tight_001"]);
        assert_eq!(rows(&to.library, "SELECT person_id FROM clip_people"), [person.as_str()]);
        assert_eq!(rows(&to.library, "SELECT by, text FROM notes"), ["anna|windy"]);
        let general = std::fs::read(to.readers.join(FILE)).unwrap();
        for secret in ["Secret Name", "Secret-Name", person.as_str()] {
            assert!(!general.windows(secret.len()).any(|w| w == secret.as_bytes()), "{secret} is in the general file");
        }
    }

    #[test]
    fn version_1_keeps_every_table_and_column_it_was_published_with() {
        // Other programs read these. A line may be added here; none may go or change.
        let s = crate::testkit::server("cat-v1");
        let to = places(&s);
        run(&s, &to.live, &mut Proxies::default());
        let sql =
            "SELECT m.name || ' ' || c.name FROM sqlite_master m, pragma_table_info(m.name) c WHERE m.type = 'table'";
        let have = rows(&to.library, sql);
        for (table, columns) in [
            ("meta", "key value"),
            ("projects", "uuid name kind status season created_at"),
            ("mags", "uuid folder display_name shoot_day location camera kind file_format gamma gamut state"),
            ("mags", "size_bytes file_count logging_complete ingested_at primary_project_uuid camera_operator"),
            ("mag_projects", "mag_uuid project_uuid number display_name"),
            ("files", "mag_uuid path size sha256 role clip_uuid"),
            ("clips", "uuid mag_uuid path kind duration_ms fps width height audio_channels"),
            ("clips", "description rating slow_motion"),
            ("proxies", "clip_uuid kind path status"),
            ("copies", "mag_uuid zmag role status verified_at"),
            ("exports", "name mag_uuid state"),
            ("locations", "name retired"),
            ("people", "id name"),
            ("mags", "logging_edited mixed_cameras notes"),
            ("mag_projects", "position"),
            ("claims", "mag_uuid holder name since until"),
            ("clips", "number name type size location notes slow_motion_set recorded_fps"),
            ("clip_movements", "clip_uuid position movement"),
            ("clip_animals", "clip_uuid position species_id"),
            ("clip_people", "clip_uuid position person_id"),
            ("notes", "mag_uuid clip_uuid position at by text"),
            ("imports", "mag_uuid source created"),
            ("import_values", "mag_uuid source clip_uuid species_id confidence"),
            ("species", "id name scientific other_names other_ids retired"),
            ("project_species", "project_uuid species_id clips"),
            ("logging_values", "field value label key position"),
        ] {
            for c in columns.split(' ') {
                assert!(have.contains(&format!("{table} {c}")), "{table}.{c} is gone");
            }
        }
        let general = rows(&to.readers, sql);
        for t in ["people ", "clip_people ", "notes ", "claims ", "imports ", "import_values "] {
            assert!(!general.iter().any(|c| c.starts_with(t)), "{t}is not in the general one");
        }
    }

    #[test]
    fn the_same_content_is_not_published_again_and_a_reader_keeps_the_file_it_opened() {
        let s = crate::testkit::server("cat-again");
        crate::testkit::project(&s.db, P, "Night", Kind::Real, Some(25));
        let to = places(&s);
        let mut px = Proxies::default();
        assert_eq!(run(&s, &to.live, &mut px), Some(1));
        assert_eq!(run(&s, &to.live, &mut px), None, "nothing changed");
        // A change of the database that the catalogue does not hold.
        s.db.execute("UPDATE projects SET notes = 'x' WHERE id = ?1", &[P.into()]).unwrap();
        assert_eq!(run(&s, &to.live, &mut px), None);
        let open = Db::open_readonly(&to.readers.join(FILE)).unwrap();
        crate::testkit::mag(&s.db, M, P, &[("C1.MP4", b"one")]);
        assert_eq!(run(&s, &to.live, &mut px), Some(2));
        assert!(open.query("SELECT uuid FROM mags", &[]).unwrap().is_empty(), "the version it opened");
        assert_eq!(rows(&to.readers, "SELECT uuid FROM mags"), [M]);
        // The clients' folder has the fuller one, and gets it again when it is gone.
        std::fs::remove_file(to.clients.join(FILE)).unwrap();
        assert_eq!(run(&s, &to.live, &mut px), Some(3));
        assert_eq!(std::fs::read(to.clients.join(FILE)).unwrap(), std::fs::read(to.library.join(FILE)).unwrap());
        assert_eq!(run(&s, &to.live, &mut px), None);
        // One of the two gone, or damaged: both again, the number still goes on.
        std::fs::write(to.readers.join(FILE), b"not a database").unwrap();
        assert_eq!(run(&s, &to.live, &mut px), Some(4));
    }

    #[test]
    fn a_build_that_fails_leaves_the_published_one_and_no_part() {
        let s = crate::testkit::server("cat-fails");
        let to = places(&s);
        assert_eq!(run(&s, &to.live, &mut Proxies::default()), Some(1));
        let files = Files::read(&s.cfg).unwrap();
        let gone = Places { live: s.root.join("none.sqlite"), ..places(&s) };
        assert!(publish(&gone, &s.db, &files, &mut Proxies::default(), &s.cfg.paths.proxies, NOW).is_err());
        for dir in [&to.readers, &to.library] {
            assert_eq!(published(dir).unwrap().unwrap().generation, 1);
            assert!(!dir.join(TMP).exists());
        }
    }
}
