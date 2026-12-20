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
pub const CAMERAS_FORMAT: &str = "magvault-cameras/1";
pub const ASSIGNMENTS_FORMAT: &str = "magvault-assignments/1";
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
}

impl From<&crate::profiles::CameraProfile> for ServerCamera {
    fn from(c: &crate::profiles::CameraProfile) -> ServerCamera {
        ServerCamera {
            id: c.id.clone(),
            formats: c.file_formats.clone(),
            gamma: c.gamma.clone(),
            gamut: c.gamut.clone(),
        }
    }
}

pub fn render_cameras(cams: &[ServerCamera]) -> String {
    std::iter::once(version_line(CAMERAS_FORMAT))
        .chain(cams.iter().map(|c| {
            format!("{} | {} | {} | {}\n", c.id, c.formats.join(", "), c.gamma.join(", "), c.gamut.join(", "))
        }))
        .collect()
}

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

/// Which project a mag is in (`assignments.txt`, PLAN.md "Assignment pull-back"), keyed by
/// the mag's UUID: `mag_uuid | project_uuid | project_name | kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub project: String,
    pub name: String,
    pub kind: Kind,
}

pub fn render_assignments(rows: &[(String, Assignment)]) -> String {
    std::iter::once(version_line(ASSIGNMENTS_FORMAT))
        .chain(rows.iter().map(|(mag, a)| format!("{mag} | {} | {} | {}\n", a.project, a.name, a.kind)))
        .collect()
}

/// A project name may hold ` | `: it is everything between the project's UUID and the kind.
pub fn parse_assignments(text: &str) -> BTreeMap<String, Assignment> {
    let Ok(text) = versioned(text, ASSIGNMENTS_FORMAT) else { return BTreeMap::new() };
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(" | ").collect();
            let [mag, project, name @ .., kind] = f.as_slice() else { return None };
            let name = name.join(" | ");
            let kind = Kind::parse(kind)?;
            (crate::util::uuid_ok(mag) && crate::util::uuid_ok(project) && !name.is_empty())
                .then(|| (mag.to_string(), Assignment { project: project.to_string(), name, kind }))
        })
        .collect()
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
        }];
        round_trip(render_cameras(&cams), CAMERAS_FORMAT, parse_cameras, cams, Vec::new());
        let a = Assignment { project: P.into(), name: "Bamba | Cutaways".into(), kind: Kind::Real };
        let rows = vec![(M.to_string(), a.clone())];
        round_trip(
            render_assignments(&rows),
            ASSIGNMENTS_FORMAT,
            parse_assignments,
            [(M.to_string(), a)].into(),
            BTreeMap::new(),
        );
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
