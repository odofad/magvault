//! Reading a client's copy of the catalogue (PLAN.md D41): opened so that the server's own
//! queries work on it (`as_live.sql`), with the lists it carries.

use super::build::FORMAT;
use crate::cliplog::Lists;
use crate::db::{Db, FromRow, NamedRow};
use crate::error::{Error, Result};
use crate::library::rows::LibMag;
use crate::lists::{species, Location, Person, State};
use crate::mag::store::{MagState, MagStatus};
use std::collections::BTreeMap;
use std::path::Path;

const AS_LIVE: &str = include_str!("as_live.sql");
/// What outside tools offer (PLAN.md D31), as the live database has it.
const IMPORTS: &str = "
CREATE TEMP VIEW imports AS
SELECT mag_uuid || source AS file, source, mag_uuid AS mag_id, created, '' AS sha256 FROM main.imports;
CREATE TEMP VIEW import_values AS
SELECT mag_uuid || source AS file, clip_uuid AS clip_id, species_id AS animal, confidence FROM main.import_values;";
/// The same for a copy from a server that takes no imports yet.
const NO_IMPORTS: &str = "
CREATE TEMP TABLE imports (file TEXT, source TEXT, mag_id TEXT, created TEXT, sha256 TEXT);
CREATE TEMP TABLE import_values (file TEXT, clip_id TEXT, animal TEXT, confidence INTEGER);";

/// What a photo has, in the clips' view; and the same for a copy from a server that knows no
/// photos yet.
const PHOTO: &str = "c.kind, c.files AS photo_files, c.taken_at, c.burst, c.camera_settings";
const NO_PHOTO: &str = "'video' AS kind, '' AS photo_files, '' AS taken_at, NULL AS burst, '' AS camera_settings";

/// Open the copy at `path`, read-only, under the live tables' names.
///
/// # Errors
/// No copy yet, one of another format, or one from a server before Logging on clients.
pub fn open(path: &Path) -> Result<Db> {
    if !path.exists() {
        crate::bail!("no copy of the server's catalogue yet: connect to the server once");
    }
    let db = Db::open_readonly(path)?;
    let says = db.query_one("SELECT value FROM meta WHERE key = 'format'", &[])?;
    let format = says.and_then(|r| r.first().map(crate::db::Value::s)).unwrap_or_default();
    if format != FORMAT {
        crate::bail!("the copy of the server's catalogue is {format:?}, not {FORMAT}: update this client");
    }
    let photos = db.query_one("SELECT 1 FROM pragma_table_info('clips') WHERE name = 'burst'", &[])?;
    db.exec(&AS_LIVE.replace("{photo}", if photos.is_some() { PHOTO } else { NO_PHOTO }))
        .and_then(|()| db.query("SELECT 1 FROM clips, clip_people, notes, mag_projects, main.claims LIMIT 0", &[]))
        .map_err(|e| Error::new(format!("the server is too old to log from a client: {}", e.msg())))?;
    let imports = db.query_one("SELECT 1 FROM main.sqlite_master WHERE name = 'import_values'", &[])?;
    db.exec(if imports.is_some() { IMPORTS } else { NO_IMPORTS })?;
    Ok(db)
}

/// When the server built this copy, by its clock: what it applied before then is in it.
///
/// # Errors
/// A database error, or no such time in the copy.
pub fn built_at(db: &Db) -> Result<i64> {
    let row = db.query_one("SELECT value FROM meta WHERE key = 'built_at'", &[])?;
    let at = row.and_then(|r| r.first().map(crate::db::Value::s)).unwrap_or_default();
    crate::time::parse_iso(&at).ok_or_else(|| Error::new(format!("the catalogue says it was built {at:?}")))
}

/// The people and the locations the copy carries. The animals are this Magvault's own list:
/// it comes with the package, on the server and on its clients (PLAN.md D61).
///
/// # Errors
/// A database error.
pub fn lists(db: &Db) -> Result<Lists> {
    Ok(Lists {
        people: db.query_as("SELECT id, name FROM main.people ORDER BY name", &[])?,
        locations: db.query_as("SELECT name, retired FROM main.locations ORDER BY name", &[])?,
        species: species::catalogue()?,
    })
}

/// Who was logging which mag when the copy was made.
///
/// # Errors
/// A database error.
pub fn claims(db: &Db) -> Result<Vec<crate::claims::Claim>> {
    db.query_as(
        "SELECT m.folder, c.holder, c.name, c.since, c.until
           FROM main.claims c JOIN main.mags m ON m.uuid = c.mag_uuid ORDER BY m.folder",
        &[],
    )
}

/// The catalogue's word for a cold mag whose folder is on the server too.
const WARM_AND_COLD: &str = "hot_and_cold";

impl FromRow for LibMag {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let said = r.text("state")?;
        let both = said == WARM_AND_COLD;
        let status = if both { MagStatus::Cold } else { r.parse("state")? };
        Ok(LibMag {
            mag: MagState { id: r.text("uuid")?, folder: r.text("folder")?, status },
            name: r.text("name")?,
            on_server: both || status == MagStatus::Online,
        })
    }
}

/// A project's mags as the Library lists them, newest folder first.
///
/// # Errors
/// A database error.
pub fn mags_of(db: &Db, project: &str) -> Result<Vec<LibMag>> {
    db.query_as(
        "SELECT m.uuid, m.folder, m.state, CASE l.display_name WHEN '' THEN m.folder ELSE l.display_name END AS name
           FROM main.mag_projects l JOIN main.mags m ON m.uuid = l.mag_uuid
          WHERE l.project_uuid = ?1 ORDER BY m.folder DESC",
        &[project.into()],
    )
}

/// A clip's id and the path of its 320p proxy.
struct Proxy(String, String);

impl FromRow for Proxy {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Proxy(r.text("clip")?, r.text("path")?))
    }
}

/// The 320p proxies and the photos' previews of a mag that are done: their paths below the server's `proxies/`, by clip.
///
/// # Errors
/// A database error.
pub fn proxies(db: &Db, mag: &str) -> Result<BTreeMap<String, String>> {
    let sql = "SELECT c.uuid AS clip, p.path AS path FROM main.clips c JOIN main.proxies p ON p.clip_uuid = c.uuid
                WHERE c.mag_uuid = ?1 AND p.kind IN ('320p', 'preview') AND p.path <> ''";
    Ok(db.query_as::<Proxy>(sql, &[mag.into()])?.into_iter().map(|Proxy(c, p)| (c, p)).collect())
}

/// Every 320p proxy and preview of the projects of these names, the newest mags' first.
///
/// # Errors
/// A database error.
pub fn proxies_of_projects(db: &Db, names: &[String]) -> Result<Vec<String>> {
    let sql = "SELECT m.uuid AS clip, pr.name AS path FROM main.mags m
                 JOIN main.mag_projects mp ON mp.mag_uuid = m.uuid JOIN main.projects pr ON pr.uuid = mp.project_uuid
                ORDER BY m.folder DESC, m.uuid";
    let mut mags: Vec<String> = Vec::new();
    for Proxy(mag, project) in db.query_as(sql, &[])? {
        if names.iter().any(|n| crate::projects::same_name(n, &project)) && !mags.contains(&mag) {
            mags.push(mag);
        }
    }
    let mut out = Vec::new();
    for m in &mags {
        let mut of = proxies(db, m)?.into_values().collect::<Vec<_>>();
        of.sort();
        out.extend(of);
    }
    Ok(out)
}

/// A mag's folder, its shoot day and its bytes.
pub struct MagSize {
    pub folder: String,
    pub day: String,
    pub bytes: u64,
}

impl FromRow for MagSize {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let bytes = u64::try_from(r.int("size_bytes")?).unwrap_or(0);
        Ok(MagSize { folder: r.text("folder")?, day: r.text("shoot_day")?, bytes })
    }
}

/// What each mag takes on a disk.
///
/// # Errors
/// A database error.
pub fn sizes(db: &Db) -> Result<Vec<MagSize>> {
    db.query_as("SELECT folder, shoot_day, size_bytes FROM main.mags", &[])
}

/// How many mags with clips are not signed off as logged.
///
/// # Errors
/// A database error.
pub fn to_log(db: &Db) -> Result<usize> {
    let sql = "SELECT COUNT(*) FROM main.mags m WHERE m.logging_complete = 0
                 AND EXISTS (SELECT 1 FROM main.clips c WHERE c.mag_uuid = m.uuid)";
    let n = db.query_one(sql, &[])?.and_then(|r| r.first().and_then(crate::db::Value::int));
    Ok(n.and_then(|n| usize::try_from(n).ok()).unwrap_or(0))
}

impl FromRow for Person {
    fn from_row(r: &NamedRow) -> Result<Self> {
        // Who added a name, and when, stays on the server.
        Ok(Person { id: r.text("id")?, name: r.text("name")?, added_at: String::new(), added_by: String::new() })
    }
}

impl FromRow for Location {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let state = if r.int("retired")? == 1 { State::Retired } else { State::InUse };
        Ok(Location { name: r.text("name")?, state, added_at: String::new(), added_by: String::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::super::build::FILE;
    use super::*;
    use crate::claims::Holder;
    use crate::cliplog::{view, ClipType, Note, Size, Value as Logged};
    use crate::mag::store;
    use crate::time::now_secs;

    const NOW: &str = "2026-12-25T10:00:00Z";
    const P: &str = "cce28b9f-0000-4000-8000-000000000001";
    const M: &str = "4f1c9a2e-0000-4000-8000-000000000001";

    /// A server with a mag of two clips, one of them logged, and its published catalogue.
    fn published() -> crate::testkit::Server {
        let s = crate::testkit::server("cat-copy");
        crate::testkit::project(&s.db, P, "Night", crate::projects::Kind::Real, Some(25));
        crate::testkit::project(&s.db, &P.replace("01", "02"), "Day", crate::projects::Kind::Real, Some(25));
        crate::testkit::mag_on_disk(&s, M, P, &[("C1.MP4", b"one"), ("C2.MP4", b"two")]);
        store::link_mag(&s.db, M, &P.replace("01", "02"), NOW, "op").unwrap();
        crate::lists::add_location(&s.cfg, "Mara", "anna", NOW).unwrap();
        crate::lists::people::add_person(&s.cfg, "Ana", "anna", NOW).unwrap();
        let ana = crate::lists::people(&s.cfg).unwrap()[0].id.clone();
        store::set_operator(&s.db, M, &ana, NOW).unwrap();
        let clip = crate::testkit::clip_id(M, 0);
        let lion = crate::testkit::animal(&crate::testkit::lists(), "Lion");
        let log = [
            Logged::Type(Some(ClipType::Interview)),
            Logged::Size(Some(Size::Tight)),
            Logged::People(vec![ana]),
            Logged::Animals(vec![lion]),
            Logged::Rating(Some(3)),
            Logged::Location("Mara".into()),
        ];
        store::save_values(&s.db, &clip, &log, "anna", NOW).unwrap();
        for on in [Some(clip.as_str()), None] {
            let note = Note { at: NOW.into(), by: "anna".into(), text: "windy".into() };
            store::add_note(&s.db, M, on, &note).unwrap();
        }
        crate::claims::take(
            &crate::claims::folder(&s.cfg).unwrap(),
            &crate::testkit::folder(M),
            &Holder::key("dit-a"),
            4,
            now_secs(),
        )
        .unwrap();
        super::super::once(&s.cfg, &crate::log::Log::new(&s.cfg.paths.logs));
        s
    }

    #[test]
    fn a_client_reads_the_same_logging_from_its_copy_as_the_server_does() {
        let s = published();
        let file = super::super::places(&s.cfg).unwrap().clients.join(FILE);
        let db = open(&file).unwrap();
        let cams = crate::profiles::load_cameras(&s.cfg.paths.cameras).profiles;
        let copy = view::read(&db, &crate::mag::names::short_names(&cams), lists(&db).unwrap())
            .unwrap()
            .with_claims(claims(&db).unwrap(), now_secs());
        let here = view::load(&s.cfg);
        assert_eq!((copy.mags.len(), here.error), (1, None));
        assert_eq!(copy.mags, here.mags);
        assert_eq!(copy.mags[0].project, "Night", "the project it joined first");
        assert_eq!(copy.mags[0].claim.as_ref().unwrap().holder, Holder::key("dit-a"));
        assert_eq!(
            view::read_clips(&db, &copy.mags[0].mag).unwrap(),
            view::load_clips(&s.cfg, &here.mags[0].mag).unwrap()
        );
        assert_eq!((copy.lists.people[0].name.as_str(), copy.lists.locations[0].name.as_str()), ("Ana", "Mara"));
        assert!(db.execute("DELETE FROM main.clips", &[]).is_err(), "the copy is never written");
    }

    #[test]
    fn no_copy_and_a_copy_of_another_kind_are_said_plainly() {
        let s = published();
        let to = super::super::places(&s.cfg).unwrap();
        assert!(open(&s.root.join("none")).err().unwrap().msg().contains("connect to the server once"));
        let e = open(&to.readers.join(FILE)).err().unwrap();
        assert!(e.msg().contains("too old"), "the general one has no people: {}", e.msg());
        let other = s.root.join("other.sqlite");
        let db = Db::create_unsynced(&other).unwrap();
        db.exec("CREATE TABLE meta (key TEXT, value TEXT); INSERT INTO meta VALUES ('format', 'magvault-catalogue/2')")
            .unwrap();
        assert!(open(&other).err().unwrap().msg().contains("update this client"));
    }
}
