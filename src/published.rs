//! The lists serve publishes for clients, one owner per format (maintainability audit
//! 2026-12-19, B8): a typed row, one `render`, one `parse`. serve writes them
//! (`layout::List`), the gate hands them out and reads one, and the client keeps the same
//! text as its cache (`client::state`).
//!
//! Each starts with its version line (rulebook §17). Readers also accept a list without it
//! (written by an older build); a list in another version reads as empty, as does a line that is
//! not one of its rows.

use crate::cardinfo::Requirements;
use crate::projects::Kind;
use crate::textfile::{version_line, versioned};
use std::collections::BTreeMap;

pub const PROJECTS_FORMAT: &str = "magvault-projects/1";
pub const REQUIREMENTS_FORMAT: &str = "magvault-requirements/1";
pub const CAMERAS_FORMAT: &str = "magvault-cameras/2";
/// No short names (read too: an older server's; also a list with no version line).
pub const CAMERAS_FORMAT_1: &str = "magvault-cameras/1";
pub const ASSIGNMENTS_FORMAT: &str = "magvault-assignments/2";
/// One project a mag and no number (read too: an older server's; also a list with no version
/// line, written before lists had one).
pub const ASSIGNMENTS_FORMAT_1: &str = "magvault-assignments/1";
pub const PRODUCERS_FORMAT: &str = "magvault-producers/1";

/// One open project (`projects.txt`): `uuid | name | kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub kind: Kind,
}

pub fn render_projects(rows: &[ProjectRow]) -> String {
    std::iter::once(version_line(PROJECTS_FORMAT))
        .chain(rows.iter().map(|p| format!("{} | {} | {}\n", p.id, p.name, p.kind)))
        .collect()
}

/// `uuid | name | kind` lines (`uuid | name` from a Phase 1 server: every project there is
/// real).
pub fn parse_projects(text: &str) -> Vec<ProjectRow> {
    let Ok(text) = versioned(text, PROJECTS_FORMAT) else { return Vec::new() };
    text.lines()
        .filter_map(|l| {
            let (id, rest) = l.split_once(" | ")?;
            let (name, kind) = match rest.rsplit_once(" | ") {
                Some((n, k)) if Kind::parse(k).is_some() => (n, Kind::parse(k).expect("checked")),
                _ => (rest, Kind::Real),
            };
            (crate::util::uuid_ok(id) && !name.is_empty()).then(|| ProjectRow {
                id: id.to_string(),
                name: name.to_string(),
                kind,
            })
        })
        .collect()
}

/// The requirements of open projects (`requirements.txt`): `uuid | fps=25 res=HD`, only for
/// projects that set some.
pub fn render_requirements(rows: &BTreeMap<String, Requirements>) -> String {
    std::iter::once(version_line(REQUIREMENTS_FORMAT))
        .chain(rows.iter().filter(|(_, r)| !r.is_empty()).map(|(id, r)| format!("{id} | {}\n", r.render())))
        .collect()
}

pub fn parse_requirements(text: &str) -> BTreeMap<String, Requirements> {
    let Ok(text) = versioned(text, REQUIREMENTS_FORMAT) else { return BTreeMap::new() };
    text.lines()
        .filter_map(|l| l.split_once(" | "))
        .filter(|(id, _)| crate::util::uuid_ok(id))
        .map(|(id, r)| (id.to_string(), Requirements::parse(r)))
        .filter(|(_, r)| !r.is_empty())
        .collect()
}

/// One camera profile as the server publishes it (`cameras.txt`): `id | fmt, fmt | gamma,
/// gamma | gamut, gamut` (the `.cam` list values, which never contain commas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerCamera {
    pub id: String,
    pub formats: Vec<String>,
    pub gamma: Vec<String>,
    pub gamut: Vec<String>,
    /// The profile's `short_name:` on the server (its id when it has none): the camera in a
    /// mag's display name, so a client names mags as the server does (PLAN.md D2). The id
    /// from a `/1` list.
    pub short_name: String,
}

impl From<&crate::profiles::CameraProfile> for ServerCamera {
    fn from(c: &crate::profiles::CameraProfile) -> ServerCamera {
        ServerCamera {
            id: c.id.clone(),
            formats: c.file_formats.clone(),
            gamma: c.gamma.clone(),
            gamut: c.gamut.clone(),
            short_name: c.short_name.clone(),
        }
    }
}

/// `cameras.txt`: `id | formats | gammas | gamuts | short_name` (`/1` had no short name).
pub fn render_cameras(cams: &[ServerCamera]) -> String {
    let line = |c: &ServerCamera| {
        let (f, g, m) = (c.formats.join(", "), c.gamma.join(", "), c.gamut.join(", "));
        format!("{} | {f} | {g} | {m} | {}\n", c.id, c.short_name)
    };
    std::iter::once(version_line(CAMERAS_FORMAT)).chain(cams.iter().map(line)).collect()
}

pub fn parse_cameras(text: &str) -> Vec<ServerCamera> {
    let (text, named) = match (versioned(text, CAMERAS_FORMAT_1), versioned(text, CAMERAS_FORMAT)) {
        (Ok(t), _) => (t, false),
        (_, Ok(t)) => (t, true),
        _ => return Vec::new(),
    };
    let list = |s: &str| crate::textfile::split_list(s);
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split(" | ").collect();
            let (id, f, g, m, short) = match (named, p.as_slice()) {
                // Not checked as a short name: a profile without one gives its id, which may
                // be longer than a short name may be.
                (true, [id, f, g, m, short]) if !short.trim().is_empty() => (*id, *f, *g, *m, *short),
                (false, [id, f, g, m]) => (*id, *f, *g, *m, *id),
                _ => return None,
            };
            crate::profiles::valid_id(id).then(|| ServerCamera {
                id: id.to_string(),
                formats: list(f),
                gamma: list(g),
                gamut: list(m),
                short_name: short.to_string(),
            })
        })
        .collect()
}

/// One of the projects a mag is in (`assignments.txt`, PLAN.md "Assignment pull-back"):
/// `mag_uuid | project_uuid | mag_number | project_name | kind`, a line for each project of
/// each mag, a mag's in the order it joined them (PLAN.md D3). `/1` had one line a mag and no
/// number: `mag_uuid | project_uuid | project_name | kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub project: String,
    pub name: String,
    pub kind: Kind,
    /// The mag's number there; `None` from a `/1` list.
    pub number: Option<i64>,
}

/// Each mag's projects, in order.
pub type Assignments = BTreeMap<String, Vec<Assignment>>;

pub fn render_assignments(rows: &[(String, Assignment)]) -> String {
    let line = |mag: &str, a: &Assignment| {
        let n = a.number.map(|n| n.to_string()).unwrap_or_default();
        format!("{mag} | {} | {n} | {} | {}\n", a.project, a.name, a.kind)
    };
    std::iter::once(version_line(ASSIGNMENTS_FORMAT)).chain(rows.iter().map(|(mag, a)| line(mag, a))).collect()
}

/// A project name may hold ` | `: it is everything between the number (`/1`: the project's
/// UUID) and the kind.
pub fn parse_assignments(text: &str) -> Assignments {
    let (text, format) = match (versioned(text, ASSIGNMENTS_FORMAT_1), versioned(text, ASSIGNMENTS_FORMAT)) {
        (Ok(t), _) => (t, ASSIGNMENTS_FORMAT_1),
        (_, Ok(t)) => (t, ASSIGNMENTS_FORMAT),
        _ => return BTreeMap::new(),
    };
    let mut out = Assignments::new();
    for l in text.lines() {
        if let Some((mag, a)) = assignment_line(l, format) {
            out.entry(mag).or_default().push(a);
        }
    }
    out
}

/// A line of a list in `format` (`/2` has the number).
fn assignment_line(l: &str, format: &str) -> Option<(String, Assignment)> {
    let f: Vec<&str> = l.split(" | ").collect();
    let (mag, project, number, name, kind) = match (format == ASSIGNMENTS_FORMAT, f.as_slice()) {
        (true, [mag, project, number, name @ .., kind]) => {
            (*mag, *project, (!number.is_empty()).then(|| number.parse::<i64>()).transpose().ok()?, name, *kind)
        }
        (false, [mag, project, name @ .., kind]) => (*mag, *project, None, name, *kind),
        _ => return None,
    };
    let name = name.join(" | ");
    let kind = Kind::parse(kind)?;
    (crate::util::uuid_ok(mag) && crate::util::uuid_ok(project) && !name.is_empty())
        .then(|| (mag.to_string(), Assignment { project: project.to_string(), name, kind, number }))
}

/// The producer keys (`producers.txt`), one label per line: the gate's `role` answer.
pub fn render_producers(labels: &[String]) -> String {
    std::iter::once(version_line(PRODUCERS_FORMAT)).chain(labels.iter().map(|l| format!("{l}\n"))).collect()
}

pub fn parse_producers(text: &str) -> Vec<String> {
    let Ok(text) = versioned(text, PRODUCERS_FORMAT) else { return Vec::new() };
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = "cce28b9f-0000-4000-8000-000000000001";
    const M: &str = "cce28b9f-0000-4000-8000-0000000000a1";

    /// `render` then `parse` gives the rows back; the text without its version line reads
    /// the same; a newer version reads as empty.
    fn round_trip<T: PartialEq + std::fmt::Debug>(text: String, format: &str, parse: fn(&str) -> T, rows: T, empty: T) {
        let line = version_line(format);
        assert!(text.starts_with(&line), "{text}");
        assert_eq!(parse(&text), rows);
        assert_eq!(parse(&text[line.len()..]), rows, "a list from before Wave 6");
        let newer = format.replace("/1", "/2");
        assert_eq!(parse(&format!("format: {newer}\n{}", &text[line.len()..])), empty);
    }

    #[test]
    fn every_list_reads_back_what_it_wrote() {
        let projects = vec![
            ProjectRow { id: P.into(), name: "Night | shoot".into(), kind: Kind::Real },
            ProjectRow { id: M.into(), name: "Night shoot".into(), kind: Kind::Temp },
        ];
        round_trip(render_projects(&projects), PROJECTS_FORMAT, parse_projects, projects.clone(), Vec::new());
        let reqs: BTreeMap<String, Requirements> = [(P.to_string(), Requirements::parse("fps=25"))].into();
        round_trip(render_requirements(&reqs), REQUIREMENTS_FORMAT, parse_requirements, reqs, BTreeMap::new());
        let cams = vec![ServerCamera {
            id: "sony-fx6".into(),
            formats: vec!["XAVC-I".into(), "XAVC-L".into()],
            gamma: vec!["S-Log3".into()],
            gamut: vec!["S-Gamut3.Cine".into()],
            short_name: "FX6".into(),
        }];
        let text = render_cameras(&cams);
        assert!(text.starts_with("format: magvault-cameras/2\n"), "{text}");
        assert_eq!(parse_cameras(&text), cams);
        // An older server's list (/1, or no version line): no short name, so the id.
        let v1 = "sony-fx6 | XAVC-I, XAVC-L | S-Log3 | S-Gamut3.Cine\n";
        let old = vec![ServerCamera { short_name: "sony-fx6".into(), ..cams[0].clone() }];
        assert_eq!(parse_cameras(&format!("format: {CAMERAS_FORMAT_1}\n{v1}")), old);
        assert_eq!(parse_cameras(v1), old, "a list from before Wave 6");
        assert!(parse_cameras(&format!("format: magvault-cameras/3\n{v1}")).is_empty());
        let long = "panasonic-ag-cx350 | AVCHD | Rec.709 | Rec.709 | panasonic-ag-cx350\n";
        assert_eq!(parse_cameras(&format!("format: {CAMERAS_FORMAT}\n{long}")).len(), 1, "an id as the short name");
        let a = Assignment { project: P.into(), name: "Bamba | Cutaways".into(), kind: Kind::Real, number: Some(3) };
        let u = Assignment {
            project: crate::projects::store::UNASSIGNED_ID.into(),
            name: crate::projects::store::UNASSIGNED_NAME.into(),
            kind: Kind::Unassigned,
            number: Some(12),
        };
        let rows = vec![(M.to_string(), a.clone()), (M.to_string(), u.clone())];
        let text = render_assignments(&rows);
        assert!(text.starts_with("format: magvault-assignments/2\n"), "{text}");
        assert_eq!(parse_assignments(&text), [(M.to_string(), vec![a.clone(), u])].into());
        // An older server's list (/1, or no version line): one project a mag, no number.
        let v1 = format!("{M} | {P} | Bamba | Cutaways | real\n");
        let one: Assignments = [(M.to_string(), vec![Assignment { number: None, ..a }])].into();
        assert_eq!(parse_assignments(&format!("format: {ASSIGNMENTS_FORMAT_1}\n{v1}")), one);
        assert_eq!(parse_assignments(&v1), one, "a list from before Wave 6");
        assert!(parse_assignments(&format!("format: magvault-assignments/3\n{v1}")).is_empty());
        assert!(parse_assignments(&format!("format: {ASSIGNMENTS_FORMAT}\n{M} | {P} | x | B | real\n")).is_empty());
        let keys = vec!["dit-a".to_string(), "dit-b".to_string()];
        round_trip(render_producers(&keys), PRODUCERS_FORMAT, parse_producers, keys, Vec::new());
    }

    #[test]
    fn a_phase_1_project_line_is_a_real_project_and_bad_lines_are_skipped() {
        let text = format!("{P} | Old\nnot a line\nxyz | Bad | real\n");
        assert_eq!(parse_projects(&text), [ProjectRow { id: P.into(), name: "Old".into(), kind: Kind::Real }]);
        let none: BTreeMap<String, Requirements> = [(P.to_string(), Requirements::default())].into();
        assert_eq!(render_requirements(&none), version_line(REQUIREMENTS_FORMAT), "no requirements: no line");
    }
}
