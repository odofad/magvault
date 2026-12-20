//! The `projects`, `project_log` and `mag_projects` tables (a mag's projects and its number
//! in each, PLAN.md D3). Only this module reads or writes them (rulebook §15); kinds and states are the enums below, bound as parameters (§14). The Project
//! manager (serve), ingest, serve's commits and exports, the catalog, the encoder, the CLI
//! and the TUI go through these functions.
//! A project's mag count comes from the mags owner ([`crate::mag::store`]).

use crate::cardinfo::Requirements;
use crate::db::{Db, FromRow, NamedRow, Value};
use crate::error::{Error, Result};
use crate::log::Level;

crate::text_enum! {
    /// `projects.kind` (PLAN.md "Phase 2 schema"): a temp project comes from ingest `n` (or a
    /// client's upload) and is never encoded; a real project is created in the Project
    /// manager.
    pub enum Kind {
        Temp = "temp",
        Real = "real",
        /// The one fixed project for mags not sorted yet (schema 7, PLAN.md D4).
        Unassigned = "unassigned",
    }
}

impl Kind {
    /// `temp` / `real` from a card or a server list (an older server or card may hold
    /// anything else: `None`, and the caller decides).
    pub fn parse(s: &str) -> Option<Kind> {
        s.trim().parse().ok()
    }

    /// The name suffix shown everywhere a project is listed (PLAN.md: temp shows `(T)`).
    pub fn suffix(self) -> &'static str {
        match self {
            Kind::Temp => " (T)",
            Kind::Real | Kind::Unassigned => "",
        }
    }
}

/// The fixed Unassigned project (PLAN.md D4): the same id on every machine, so an offline
/// client can use it. It is never renamed, closed, approved, merged or deleted.
pub const UNASSIGNED_ID: &str = "00000000-0000-4000-8000-000000000000";
/// Its name, as every list shows it.
pub const UNASSIGNED_NAME: &str = "Unassigned";

/// Make the Unassigned project if it is not there (every start, after the schema).
///
/// # Errors
/// A database error.
pub fn ensure_unassigned(db: &Db) -> Result<()> {
    let now = crate::time::iso_utc(crate::time::now_secs());
    db.execute(
        "INSERT OR IGNORE INTO projects(id, name, status, kind, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        &[UNASSIGNED_ID.into(), UNASSIGNED_NAME.into(), s(ProjectStatus::Open), s(Kind::Unassigned), now.into()],
    )
    .map(drop)
}

/// A mag's link to one project.
struct Link {
    number: i64,
    removed: bool,
}

impl FromRow for Link {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(Link { number: r.int("mag_number")?, removed: r.opt_text("removed_at")?.is_some() })
    }
}

/// Link `mag` to `project` (PLAN.md D3) and return its number there. A mag already linked
/// keeps its number; one that left and rejoins gets its old number back; a new one gets the
/// project's next number, which then goes up by one and never comes down.
///
/// # Errors
/// A database error (a mag or project that is not there among them).
pub fn link_mag(db: &Db, mag: &str, project: &str, at: &str, by: &str) -> Result<i64> {
    let link: Option<Link> = db.query_one_as(
        "SELECT mag_number, removed_at FROM mag_projects WHERE mag_id = ?1 AND project_id = ?2",
        &[mag.into(), project.into()],
    )?;
    match link {
        Some(Link { number, removed: false }) => Ok(number),
        Some(Link { number, removed: true }) => {
            db.execute(
                "UPDATE mag_projects SET removed_at = NULL, removed_by = NULL, added_at = ?3, added_by = ?4
                 WHERE mag_id = ?1 AND project_id = ?2",
                &[mag.into(), project.into(), at.into(), by.into()],
            )?;
            Ok(number)
        }
        None => {
            db.execute(
                "INSERT INTO mag_projects(mag_id, project_id, mag_number, added_at, added_by)
                 SELECT ?1, id, next_mag_number, ?3, ?4 FROM projects WHERE id = ?2",
                &[mag.into(), project.into(), at.into(), by.into()],
            )?;
            db.execute("UPDATE projects SET next_mag_number = next_mag_number + 1 WHERE id = ?1", &[project.into()])?;
            mag_number(db, mag, project)?.ok_or_else(|| Error::new(format!("project {project} not found")))
        }
    }
}

/// Mark `mag`'s link to `project` removed; the row and its number stay (PLAN.md D3).
///
/// # Errors
/// A database error.
pub fn unlink_mag(db: &Db, mag: &str, project: &str, at: &str, by: &str) -> Result<()> {
    db.execute(
        "UPDATE mag_projects SET removed_at = ?3, removed_by = ?4 WHERE mag_id = ?1 AND project_id = ?2 AND removed_at IS NULL",
        &[mag.into(), project.into(), at.into(), by.into()],
    )
    .map(drop)
}

/// `mag`'s number in `project`, while it is linked there.
///
/// # Errors
/// A database error.
pub fn mag_number(db: &Db, mag: &str, project: &str) -> Result<Option<i64>> {
    let link: Option<Link> = db.query_one_as(
        "SELECT mag_number, removed_at FROM mag_projects WHERE mag_id = ?1 AND project_id = ?2",
        &[mag.into(), project.into()],
    )?;
    Ok(link.filter(|l| !l.removed).map(|l| l.number))
}

crate::text_enum! {
    /// `projects.status`.
    pub enum ProjectStatus {
        Open = "open",
        Closed = "closed",
    }
}

fn s(v: impl std::fmt::Display) -> Value {
    v.to_string().into()
}

/// A project row.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub open: bool,
    pub requirements: Requirements,
    pub notes: String,
    pub created_at: String,
    pub approved_at: String,
    pub approved_by: String,
    pub mags: i64,
}

impl Project {
    pub fn label(&self) -> String {
        format!("{}{}", self.name, self.kind.suffix())
    }

    pub fn status(&self) -> ProjectStatus {
        if self.open {
            ProjectStatus::Open
        } else {
            ProjectStatus::Closed
        }
    }
}

impl FromRow for Project {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let text = |c: &str| r.opt_text(c).map(Option::unwrap_or_default);
        // E4: a missing or unknown kind or state is an error, never a default (a project
        // without a kind used to read as temp).
        Ok(Project {
            id: r.text("id")?,
            name: r.text("name")?,
            kind: r.parse("kind")?,
            open: r.parse::<ProjectStatus>("status")? == ProjectStatus::Open,
            requirements: Requirements::parse(&text("requirements")?),
            notes: text("notes")?,
            created_at: text("created_at")?,
            approved_at: text("approved_at")?,
            approved_by: text("approved_by")?,
            // Filled in from the mags store by the functions below.
            mags: 0,
        })
    }
}

const SELECT_PROJECT: &str =
    "SELECT p.id, p.name, p.kind, p.status, p.requirements, p.notes, p.created_at, p.approved_at, p.approved_by
   FROM projects p";

/// Each project's mag count, from the mags store.
fn with_mags(db: &Db, mut ps: Vec<Project>) -> Result<Vec<Project>> {
    let counts = crate::mag::store::count_by_project(db)?;
    for p in &mut ps {
        p.mags = counts.get(&p.id).copied().unwrap_or(0);
    }
    Ok(ps)
}

/// Every project, open real first, then temps, then closed; by name.
///
/// # Errors
/// A database error.
pub fn list(db: &Db) -> Result<Vec<Project>> {
    let ps = db.query_as(
        &format!(
            "{SELECT_PROJECT} ORDER BY p.status <> ?1, CASE p.kind WHEN ?3 THEN 0 WHEN ?2 THEN 1 ELSE 2 END, p.name, p.created_at"
        ),
        &[s(ProjectStatus::Open), s(Kind::Real), s(Kind::Unassigned)],
    )?;
    with_mags(db, ps)
}

/// # Errors
/// A database error.
pub fn by_id(db: &Db, id: &str) -> Result<Option<Project>> {
    let p: Option<Project> = db.query_one_as(&format!("{SELECT_PROJECT} WHERE p.id = ?1"), &[id.into()])?;
    Ok(with_mags(db, p.into_iter().collect())?.pop())
}

/// The projects with this name in any letter case (D49), oldest first.
///
/// # Errors
/// A database error.
pub fn by_name(db: &Db, name: &str) -> Result<Vec<Project>> {
    let mut ps: Vec<Project> = list(db)?.into_iter().filter(|p| super::same_name(&p.name, name)).collect();
    ps.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(ps)
}

/// The projects whose UUID or name is `key` (`project-log`).
///
/// # Errors
/// A database error.
pub fn by_id_or_name(db: &Db, key: &str) -> Result<Vec<Project>> {
    Ok(list(db)?.into_iter().filter(|p| p.id == key || super::same_name(&p.name, key)).collect())
}

/// # Errors
/// No such project, or a database error.
pub fn get(db: &Db, id: &str) -> Result<Project> {
    list(db)?.into_iter().find(|p| p.id == id).ok_or_else(|| Error::new(format!("project {id} not found")))
}

/// A project by UUID or name, in any letter case (one match).
///
/// # Errors
/// No match, several matches, or a database error.
pub fn find(db: &Db, key: &str) -> Result<Project> {
    let all = list(db)?;
    if let Some(p) = all.iter().find(|p| p.id == key) {
        return Ok(p.clone());
    }
    let named: Vec<&Project> = all.iter().filter(|p| super::same_name(&p.name, key)).collect();
    match named.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(Error::new(format!("no project {key:?}"))),
        many => {
            // An open one is what is meant when only one of them is open.
            let open: Vec<&&Project> = many.iter().filter(|p| p.open).collect();
            match open.as_slice() {
                [one] => Ok((**one).clone()),
                _ => Err(Error::new(format!(
                    "{} projects are named {key:?}; use the UUID ({})",
                    many.len(),
                    many.iter().map(|p| format!("{} {}", p.id, p.label())).collect::<Vec<_>>().join(", ")
                ))),
            }
        }
    }
}

/// An open project for clients' lists (`projects.txt`, `requirements.txt`).
#[derive(Debug, Clone)]
pub struct OpenProject {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub requirements: String,
}

impl FromRow for OpenProject {
    fn from_row(r: &NamedRow) -> Result<Self> {
        let text = |c: &str| r.opt_text(c).map(Option::unwrap_or_default);
        Ok(OpenProject {
            id: r.text("id")?,
            name: r.text("name")?,
            kind: r.parse("kind")?,
            requirements: text("requirements")?,
        })
    }
}

/// Open projects by name, then age (`projects.txt`). Unassigned is left out until clients
/// know it (PLAN.md D4; Phase 7 step 3 lists it to clients).
///
/// # Errors
/// A database error.
pub fn open_by_name(db: &Db) -> Result<Vec<OpenProject>> {
    db.query_as(
        "SELECT id, name, kind, requirements FROM projects WHERE status = ?1 AND kind <> ?2 ORDER BY name, created_at",
        &[s(ProjectStatus::Open), s(Kind::Unassigned)],
    )
}

/// Open projects that set requirements, by UUID (`requirements.txt`).
///
/// # Errors
/// A database error.
pub fn open_with_requirements(db: &Db) -> Result<Vec<OpenProject>> {
    db.query_as(
        "SELECT id, name, kind, requirements FROM projects
          WHERE status = ?1 AND requirements IS NOT NULL AND requirements != '' ORDER BY id",
        &[s(ProjectStatus::Open)],
    )
}

/// The next project's place in the order (`projects.seq`), for the Project manager's
/// projects and the temps made at ingest alike (PLAN.md D46).
///
/// # Errors
/// A database error.
pub fn next_order(db: &Db) -> Result<i64> {
    struct Seq {
        n: i64,
    }
    impl FromRow for Seq {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Seq { n: r.int("n")? })
        }
    }
    let seq: Option<Seq> = db.query_one_as("SELECT COALESCE(MAX(seq), 0) + 1 AS n FROM projects", &[])?;
    Ok(seq.map_or(1, |s| s.n))
}

/// A project to create: a real one (the Project manager, `approved` by its creator) or a
/// temp one (ingest, a client's upload).
pub struct NewProject<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub kind: Kind,
    pub notes: &'a str,
    pub requirements: &'a Requirements,
    /// Its place in the order: [`next_order`].
    pub order: i64,
    pub now: &'a str,
    /// `approved_at` / `approved_by` (now, by): a real project created in the Project manager.
    pub approved_by: Option<&'a str>,
}

/// Create an open project. Empty notes and requirements are stored as NULL (notes as given:
/// the Project manager trims them, ingest keeps a client's notes as they came).
///
/// # Errors
/// A database error.
pub fn create(db: &Db, p: &NewProject) -> Result<()> {
    let req = p.requirements.render();
    let opt = |v: &str| Value::from(Some(v).filter(|v| !v.is_empty()));
    db.execute(
        "INSERT INTO projects(id, name, notes, status, kind, created_at, updated_at, seq, requirements, approved_at, approved_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9, ?10)",
        &[
            p.id.into(),
            p.name.into(),
            opt(p.notes),
            s(ProjectStatus::Open),
            s(p.kind),
            p.now.into(),
            p.order.into(),
            opt(&req),
            Value::from(p.approved_by.map(|_| p.now)),
            Value::from(p.approved_by),
        ],
    )
    .map(drop)
}

/// A merged temp: closed, with the project it went into, who merged it and when.
///
/// # Errors
/// A database error.
pub fn close_merged(db: &Db, id: &str, into: &str, now: &str, by: &str) -> Result<()> {
    db.execute(
        "UPDATE projects SET status = ?4, merged_into = ?5, approved_at = ?2, approved_by = ?3, updated_at = ?2 WHERE id = ?1",
        &[id.into(), now.into(), by.into(), s(ProjectStatus::Closed), into.into()],
    )
    .map(drop)
}

/// A temp approved as a real project (under `name`).
///
/// # Errors
/// A database error.
pub fn approve(db: &Db, id: &str, name: &str, now: &str, by: &str) -> Result<()> {
    db.execute(
        "UPDATE projects SET kind = ?5, name = ?2, approved_at = ?3, approved_by = ?4, updated_at = ?3 WHERE id = ?1",
        &[id.into(), name.into(), now.into(), by.into(), s(Kind::Real)],
    )
    .map(drop)
}

/// # Errors
/// A database error.
pub fn rename(db: &Db, id: &str, name: &str, now: &str) -> Result<()> {
    db.execute("UPDATE projects SET name = ?2, updated_at = ?3 WHERE id = ?1", &[id.into(), name.into(), now.into()])
        .map(drop)
}

/// # Errors
/// A database error.
pub fn set_requirements(db: &Db, id: &str, req: &Requirements, now: &str) -> Result<()> {
    db.execute(
        "UPDATE projects SET requirements = ?2, updated_at = ?3 WHERE id = ?1",
        &[id.into(), req.render().into(), now.into()],
    )
    .map(drop)
}

/// Close or reopen.
///
/// # Errors
/// A database error.
pub fn set_status(db: &Db, id: &str, status: ProjectStatus, now: &str) -> Result<()> {
    db.execute("UPDATE projects SET status = ?2, updated_at = ?3 WHERE id = ?1", &[id.into(), s(status), now.into()])
        .map(drop)
}

// ---- project_log ------------------------------------------------------------------------------

/// One project log line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub at: String,
    pub level: String,
    pub message: String,
}

impl FromRow for LogLine {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(LogLine { at: r.text("at")?, level: r.text("level")?, message: r.text("message")? })
    }
}

/// Add a line to a project's log (`mag`: the mag it is about, if any).
///
/// # Errors
/// A database error.
pub fn add_log(db: &Db, project: &str, mag: Option<&str>, level: Level, msg: &str, now: &str) -> Result<()> {
    db.execute(
        "INSERT INTO project_log(project_id, mag_id, at, level, message) VALUES (?1, ?2, ?3, ?4, ?5)",
        &[project.into(), Value::from(mag), now.into(), level.as_str().into(), msg.into()],
    )
    .map(drop)
}

/// The last `n` log lines (newest last).
///
/// # Errors
/// A database error.
pub fn log_lines(db: &Db, id: &str, n: usize) -> Result<Vec<LogLine>> {
    let mut rows: Vec<LogLine> = db.query_as(
        "SELECT at, level, message FROM project_log WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2",
        &[id.into(), (n as i64).into()],
    )?;
    rows.reverse();
    Ok(rows)
}

/// Every log line, oldest first (`project-log`).
///
/// # Errors
/// A database error.
pub fn all_log_lines(db: &Db, id: &str) -> Result<Vec<LogLine>> {
    db.query_as("SELECT at, level, message FROM project_log WHERE project_id = ?1 ORDER BY id", &[id.into()])
}

/// How many WARN lines a project's log holds.
///
/// # Errors
/// A database error.
pub fn warning_count(db: &Db, id: &str) -> Result<i64> {
    struct Count {
        n: i64,
    }
    impl FromRow for Count {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Count { n: r.int("n")? })
        }
    }
    let c: Option<Count> = db.query_one_as(
        "SELECT COUNT(*) AS n FROM project_log WHERE project_id = ?1 AND level = ?2",
        &[id.into(), Level::Warn.as_str().into()],
    )?;
    Ok(c.map_or(0, |c| c.n))
}

/// The real project a merged temp went into (`projects.merged_into`, schema 6, PLAN.md D48).
///
/// # Errors
/// A database error.
pub fn merged_into(db: &Db, temp: &str) -> Result<Option<String>> {
    struct Target {
        id: Option<String>,
    }
    impl FromRow for Target {
        fn from_row(r: &NamedRow) -> Result<Self> {
            Ok(Target { id: r.opt_text("merged_into")? })
        }
    }
    let row: Option<Target> = db.query_one_as("SELECT merged_into FROM projects WHERE id = ?1", &[temp.into()])?;
    Ok(row.and_then(|r| r.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(name: &str) -> (Db, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("magvault-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.sqlite")).unwrap();
        crate::db::ensure_schema(&db).unwrap();
        (db, dir)
    }

    fn add(db: &Db, id: &str, name: &str, kind: Kind, req: &str, by: Option<&str>) {
        let req = Requirements::parse(req);
        let p = NewProject {
            id,
            name,
            kind,
            notes: "",
            requirements: &req,
            order: next_order(db).unwrap(),
            now: "2026-12-03T10:00:00Z",
            approved_by: by,
        };
        create(db, &p).unwrap();
    }

    #[test]
    fn projects_are_created_listed_found_and_changed() {
        let (db, dir) = db("life");
        add(&db, "t1", "Night", Kind::Temp, "", None);
        add(&db, "r1", "ACME", Kind::Real, "fps=25", Some("magvault-producer"));
        add(&db, "r2", "Zulu", Kind::Real, "fps=24 res=HD", Some("magvault-producer"));
        assert_eq!(next_order(&db).unwrap(), 4);
        let order: Vec<String> = list(&db).unwrap().into_iter().map(|p| p.label()).collect();
        assert_eq!(order, ["Unassigned", "ACME", "Zulu", "Night (T)"], "Unassigned, open real, then temps; by name");
        let acme = find(&db, "ACME").unwrap();
        assert_eq!((acme.kind, acme.open, acme.approved_by.as_str()), (Kind::Real, true, "magvault-producer"));
        assert_eq!(acme.requirements, Requirements::parse("fps=25"));
        let night = by_id(&db, "t1").unwrap().unwrap();
        assert_eq!((night.approved_at.as_str(), night.requirements), ("", Requirements::default()), "NULLs read empty");
        approve(&db, "t1", "Night Shoot", "t2", "magvault-producer").unwrap();
        assert_eq!(get(&db, "t1").unwrap().label(), "Night Shoot");
        rename(&db, "r2", "Yankee", "t3").unwrap();
        set_requirements(&db, "r2", &Requirements::parse("fps=50"), "t3").unwrap();
        set_status(&db, "r2", ProjectStatus::Closed, "t4").unwrap();
        let r2 = get(&db, "r2").unwrap();
        assert_eq!((r2.name.as_str(), r2.open, r2.status()), ("Yankee", false, ProjectStatus::Closed));
        assert_eq!(r2.requirements, Requirements::parse("fps=50"));
        assert_eq!(by_name(&db, "ACME").unwrap().len(), 1);
        assert_eq!(by_id_or_name(&db, "r2").unwrap().len(), 1);
        // D49: letter case does not count; the name stays as typed.
        assert_eq!(by_name(&db, "acme").unwrap()[0].name, "ACME");
        assert_eq!(by_id_or_name(&db, "yANKEE").unwrap()[0].id, "r2");
        assert_eq!(find(&db, "night shoot").unwrap().name, "Night Shoot");
        let open: Vec<String> =
            open_by_name(&db).unwrap().into_iter().map(|p| format!("{} {}", p.name, p.kind)).collect();
        assert_eq!(open, ["ACME real", "Night Shoot real"]);
        assert_eq!(open_with_requirements(&db).unwrap().len(), 1, "Night Shoot sets none");
        assert_eq!(merged_into(&db, "t1").unwrap(), None);
        close_merged(&db, "t1", "r1", "t5", "wium").unwrap();
        assert!(!get(&db, "t1").unwrap().open);
        assert_eq!(merged_into(&db, "t1").unwrap().as_deref(), Some("r1"), "D48: the target is kept");
        assert!(find(&db, "nope").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_project_without_a_kind_is_an_error_not_a_temp() {
        // Regression (E4): a NULL kind was read as "" and defaulted to temp.
        let (db, dir) = db("e4");
        let row = |kind: &str| {
            format!(
                "SELECT 'p' AS id, 'Night' AS name, {kind} AS kind, 'open' AS status, NULL AS requirements,
                        NULL AS notes, 't' AS created_at, NULL AS approved_at, NULL AS approved_by"
            )
        };
        let e = db.query_one_as::<Project>(&row("NULL"), &[]).unwrap_err();
        assert_eq!((e.kind(), e.msg()), (crate::error::ErrorKind::Parse, "database: column \"kind\" is NULL"));
        let e = db.query_one_as::<Project>(&row("'draft'"), &[]).unwrap_err();
        assert_eq!(e.msg(), "unknown Kind \"draft\"");
        let p = db.query_one_as::<Project>(&row("'temp'"), &[]).unwrap().unwrap();
        assert_eq!((p.kind, p.open), (Kind::Temp, true));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_project_log_is_written_read_and_counted() {
        let (db, dir) = db("log");
        add(&db, "t1", "Night", Kind::Temp, "", None);
        add(&db, "r1", "ACME", Kind::Real, "fps=25", Some("p"));
        add_log(&db, "t1", None, Level::Info, "Temp project created with mag x (by a@b)", "t1").unwrap();
        add_log(&db, "t1", Some("m1"), Level::Warn, "Camera footage does not meet project requirements.", "t2")
            .unwrap();
        assert_eq!(warning_count(&db, "t1").unwrap(), 1);
        let target = "cce28b9f-0000-4000-8000-0000000000d2";
        add_log(&db, "t1", None, Level::Info, &format!("Merged into ACME [{target}] by wium: 1 mag(s)"), "t3").unwrap();
        let last = log_lines(&db, "t1", 2).unwrap();
        assert_eq!(last.iter().map(|l| l.at.as_str()).collect::<Vec<_>>(), ["t2", "t3"], "the newest, oldest first");
        assert_eq!(last[0].level, "WARN");
        assert_eq!(all_log_lines(&db, "t1").unwrap().len(), 3);
        assert!(all_log_lines(&db, "r1").unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_mag_is_numbered_once_per_project_and_rejoins_with_its_old_number() {
        // PLAN.md D3: numbers only go up; a link is marked removed, never deleted.
        let s = crate::testkit::server("store-links");
        let (a, b) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000a2");
        crate::testkit::project(&s.db, a, "Field", Kind::Real, Some(25));
        crate::testkit::project(&s.db, b, "Night", Kind::Real, Some(25));
        let mags = ["cce28b9f-0000-4000-8000-0000000000c1", "cce28b9f-0000-4000-8000-0000000000c2"];
        for m in mags {
            crate::testkit::mag(&s.db, m, a, &[]);
        }
        assert_eq!(
            (mag_number(&s.db, mags[0], a).unwrap(), mag_number(&s.db, mags[1], a).unwrap()),
            (Some(1), Some(2))
        );
        assert_eq!(link_mag(&s.db, mags[1], b, "t", "op").unwrap(), 1, "a number in each project");
        assert_eq!(link_mag(&s.db, mags[1], b, "t", "op").unwrap(), 1, "linked again: the same");
        unlink_mag(&s.db, mags[1], a, "t", "op").unwrap();
        assert_eq!(mag_number(&s.db, mags[1], a).unwrap(), None);
        crate::testkit::mag(&s.db, "cce28b9f-0000-4000-8000-0000000000c3", a, &[]);
        assert_eq!(mag_number(&s.db, "cce28b9f-0000-4000-8000-0000000000c3", a).unwrap(), Some(3), "never lowered");
        assert_eq!(link_mag(&s.db, mags[1], a, "t2", "op").unwrap(), 2, "back with its old number");
        assert_eq!(get(&s.db, UNASSIGNED_ID).unwrap().kind, Kind::Unassigned, "made with the schema");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_merge_numbers_the_temps_mags_in_the_real_project_in_shoot_day_order() {
        let s = crate::testkit::server("store-merge-numbers");
        let (real, temp) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000a2");
        crate::testkit::project(&s.db, real, "Field", Kind::Real, Some(25));
        crate::testkit::project(&s.db, temp, "Night", Kind::Temp, Some(25));
        crate::testkit::mag(&s.db, "cce28b9f-0000-4000-8000-0000000000c1", real, &[]);
        let (late, early) = ("cce28b9f-0000-4000-8000-0000000000c2", "cce28b9f-0000-4000-8000-0000000000c3");
        crate::testkit::mag(&s.db, late, temp, &[]);
        crate::testkit::mag(&s.db, early, temp, &[]);
        s.db.execute("UPDATE mags SET shoot_date = '2026-11-01' WHERE id = ?1", &[early.into()]).unwrap();
        crate::mag::store::move_project(&s.db, temp, real, "t", "wium").unwrap();
        assert_eq!(mag_number(&s.db, early, real).unwrap(), Some(2), "the earlier shoot day first");
        assert_eq!(mag_number(&s.db, late, real).unwrap(), Some(3));
        assert_eq!(mag_number(&s.db, early, temp).unwrap(), None, "unlinked from the temp");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
