//! A mag's display name (PLAN.md D1, D2): `YYYY_MM_DD_Project_Camera_MagNN`, for example
//! `2025_05_20_Lions_At_Home_FX6_Mag03`. Worked out each time it is shown, never stored, so
//! renaming a project or changing a profile's `short_name:` never leaves a stale name. The
//! folder (`YYYYMMDD_<uuid>`) and the UUID stay the mag's identity; a name is display only.

use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::profiles::CameraProfile;
use std::collections::BTreeMap;

/// The parts of a mag's name in one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts<'a> {
    /// The confirmed shoot day, `YYYY-MM-DD`.
    pub shoot_date: &'a str,
    /// The project's name (`Unassigned` for the fixed project); never `(T)`.
    pub project: &'a str,
    /// [`camera_part`].
    pub camera: &'a str,
    /// The mag's number in that project; `None` until serve has committed it.
    pub number: Option<i64>,
}

/// `YYYY_MM_DD_Project_Camera_MagNN`: the number has two digits at least (`Mag100` past
/// 99), `MagNew` before serve has committed the mag.
pub fn display_name(p: &Parts) -> String {
    let date = p.shoot_date.replace('-', "_");
    let number = p.number.map_or_else(|| "New".to_string(), |n| format!("{n:02}"));
    format!("{date}_{}_{}_Mag{number}", word(p.project), word(p.camera))
}

/// A name made before the mag had a number (`…_MagNew`) with its number `n`.
pub fn numbered(name: &str, n: i64) -> String {
    let base = name.strip_suffix("MagNew").unwrap_or(name);
    format!("{base}Mag{n:02}")
}

/// A part of a name (D1): no spaces; anything but letters, digits, `_` and `-` becomes `_`;
/// runs of `_` collapse, and none is left at either end.
pub fn word(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = if c.is_alphanumeric() || c == '-' { c } else { '_' };
        if !(c == '_' && (out.is_empty() || out.ends_with('_'))) {
            out.push(c);
        }
    }
    out.trim_end_matches('_').to_string()
}

/// The camera of a card of several cameras, in its names (D2) and folder name (D37).
pub const MIXED: &str = "Mixed";

/// What a mag's camera is, for its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Camera<'a> {
    /// Its camera profile's id.
    Profile(&'a str),
    /// A card of several cameras the operator accepted.
    Mixed,
    /// A mag from before profiles were required.
    Unknown,
}

/// The camera in a name: the profile's `short_name:`, `Mixed`, or `Unknown`; a profile no
/// longer installed shows its id.
pub fn camera_part(c: Camera, shorts: &BTreeMap<String, String>) -> String {
    match c {
        Camera::Profile(id) => shorts.get(id).cloned().unwrap_or_else(|| id.to_string()),
        Camera::Mixed => MIXED.into(),
        Camera::Unknown => "Unknown".into(),
    }
}

/// Each camera profile's `short_name:`, by id.
pub fn short_names(cams: &[CameraProfile]) -> BTreeMap<String, String> {
    cams.iter().map(|c| (c.id.clone(), c.short_name.clone())).collect()
}

/// Every mag's name in each of its projects, read once for a screen or a list.
#[derive(Debug, Clone, Default)]
pub struct Names {
    /// Mag id → its names, in the order it joined its projects: (project id, name).
    by_mag: BTreeMap<String, Vec<(String, String)>>,
}

impl Names {
    /// Read the links, the projects and the camera profiles.
    ///
    /// # Errors
    /// A database error.
    pub fn load(db: &Db, cams: &[CameraProfile]) -> Result<Names> {
        Names::with_cameras(db, &short_names(cams))
    }

    /// [`Names::load`] with the cameras' short names already read ([`short_names`]).
    ///
    /// # Errors
    /// A database error.
    pub fn with_cameras(db: &Db, shorts: &BTreeMap<String, String>) -> Result<Names> {
        let projects: BTreeMap<String, String> =
            crate::projects::store::list(db)?.into_iter().map(|p| (p.id, p.name)).collect();
        let mut by_mag: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for l in super::store::named_links(db)? {
            let c = match l.camera_profile_id.as_deref() {
                _ if l.mixed_cameras => Camera::Mixed,
                Some(id) => Camera::Profile(id),
                None => Camera::Unknown,
            };
            let camera = camera_part(c, shorts);
            let project = projects.get(&l.project_id).map_or("", String::as_str);
            let name = display_name(&Parts {
                shoot_date: &l.shoot_date,
                project,
                camera: &camera,
                number: Some(l.mag_number),
            });
            by_mag.entry(l.mag_id).or_default().push((l.project_id, name));
        }
        Ok(Names { by_mag })
    }

    /// The mag's name in `project` when it is there, else in its first project (D1); `None`
    /// for a mag with no links.
    pub fn get(&self, mag: &str, project: Option<&str>) -> Option<&str> {
        let names = self.by_mag.get(mag)?;
        let in_project = project.and_then(|p| names.iter().find(|(id, _)| id == p));
        in_project.or(names.first()).map(|(_, n)| n.as_str())
    }

    /// Every name the mag has, one per project.
    pub fn all(&self, mag: &str) -> impl Iterator<Item = &str> {
        self.by_mag.get(mag).into_iter().flatten().map(|(_, n)| n.as_str())
    }

    /// Every (mag, project, name), and whether it is the mag's first project.
    pub fn rows(&self) -> impl Iterator<Item = (&str, &str, &str, bool)> {
        self.by_mag.iter().flat_map(|(mag, names)| {
            names.iter().enumerate().map(|(i, (p, n))| (mag.as_str(), p.as_str(), n.as_str(), i == 0))
        })
    }

    /// The mag with this name in any of its projects (PLAN.md D3: a mag is found by any of
    /// its names).
    pub fn find(&self, name: &str) -> Option<&str> {
        self.by_mag.iter().find(|(_, names)| names.iter().any(|(_, n)| n == name)).map(|(m, _)| m.as_str())
    }

    /// The mag's name as [`Names::get`] has it, or its folder when it has none.
    pub fn or_folder<'a>(&'a self, mag: &str, folder: &'a str, project: Option<&str>) -> &'a str {
        self.get(mag, project).unwrap_or(folder)
    }
}

/// An answer of serve as a person reads it: each mag by its name in `shape` (as it is for a
/// command, [`super::shown::on_screen`] for a screen) where the answer has its folder.
pub fn in_answer(cfg: &Config, answer: &str, shape: fn(&str) -> String) -> String {
    let mut names = None;
    in_text(answer, |uuid| {
        // Read once, and only for an answer that names a mag.
        names.get_or_insert_with(|| read(cfg)).get(uuid, None).map(shape)
    })
}

fn read(cfg: &Config) -> Names {
    let cams = crate::profiles::load_cameras(&cfg.paths.cameras).profiles;
    let names = Db::open_readonly(&cfg.paths.db_file()).and_then(|db| Names::load(&db, &cams));
    // Without the names the answer still says which folder.
    names.unwrap_or_else(|e| {
        crate::log::dbg("names", &format!("no names for an answer: {}", e.msg()));
        Names::default()
    })
}

/// `text` with every mag folder in it replaced by what `name` gives for its UUID. A folder
/// that is part of a path stays: the path would be wrong without it.
fn in_text(text: &str, mut name: impl FnMut(&str) -> Option<String>) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/' | '.');
    let mut out = String::new();
    for piece in text.split_inclusive(|c| !part(c)) {
        let word = piece.trim_end_matches(|c| !part(c));
        let folder = word.trim_end_matches('.');
        let named = crate::shared::rules::mag_folder_uuid(folder).and_then(&mut name);
        match named {
            Some(n) => {
                out.push_str(&n);
                out.push_str(piece.get(folder.len()..).unwrap_or_default());
            }
            None => out.push_str(piece),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_has_the_mags_name_where_serve_wrote_its_folder() {
        let id = "a25b4c7b-0000-4000-8000-0000000000f2";
        let f = format!("20261127_{id}");
        let long = format!("20261127_Karoo_FX6_video_{id}");
        let said = |t: &str| in_text(t, |u| (u == id).then(|| "Mag 03".to_string()));
        assert_eq!(said(&format!("{f}: 2 files are put back")), "Mag 03: 2 files are put back");
        assert_eq!(said(&format!("no copy of {long}.")), "no copy of Mag 03.");
        assert_eq!(said(&format!("({f}, \"{long}\") — é {f}")), "(Mag 03, \"Mag 03\") — é Mag 03");
        for same in [format!("/data/mags/{f}/A.MP4 is gone"), "nothing here…".into(), String::new()] {
            assert_eq!(said(&same), same);
        }
        let other = "20261127_a25b4c7b-0000-4000-8000-0000000000f3 waits";
        assert_eq!(said(other), other, "one with no name keeps its folder");
    }

    #[test]
    fn a_name_joins_the_day_the_project_the_camera_and_the_number() {
        let p = |project, camera, number| display_name(&Parts { shoot_date: "2025-05-20", project, camera, number });
        assert_eq!(p("Lions At Home", "FX6", Some(3)), "2025_05_20_Lions_At_Home_FX6_Mag03");
        assert_eq!(p("Unassigned", "A7SIII", Some(100)), "2025_05_20_Unassigned_A7SIII_Mag100");
        assert_eq!(p("Night", "FS5", None), "2025_05_20_Night_FS5_MagNew", "before serve has committed it");
        assert_eq!(numbered(&p("Night", "FS5", None), 7), p("Night", "FS5", Some(7)));
        assert_eq!(numbered(&p("Night", "FS5", None), 123), p("Night", "FS5", Some(123)));
        assert_eq!(word("  Lions: at home / B-unit!! "), "Lions_at_home_B-unit");
        assert_eq!(word("Ödön (2026)"), "Ödön_2026", "letters beyond ASCII stay");
        let shorts = BTreeMap::from([("sony-ilme-fx6".to_string(), "FX6".to_string())]);
        assert_eq!(camera_part(Camera::Profile("sony-ilme-fx6"), &shorts), "FX6");
        assert_eq!(camera_part(Camera::Mixed, &shorts), "Mixed");
        assert_eq!(camera_part(Camera::Unknown, &shorts), "Unknown");
        assert_eq!(camera_part(Camera::Profile("gone-cam"), &shorts), "gone-cam", "a profile not installed: its id");
    }

    #[test]
    fn a_mag_is_named_in_the_project_in_context_else_its_first() {
        let s = crate::testkit::server("mag-names");
        let (a, b) = ("cce28b9f-0000-4000-8000-0000000000a1", "cce28b9f-0000-4000-8000-0000000000a2");
        crate::testkit::project(&s.db, a, "Lions At Home", crate::projects::Kind::Real, Some(25));
        crate::testkit::project(&s.db, b, "Night", crate::projects::Kind::Real, Some(25));
        let m = "cce28b9f-0000-4000-8000-0000000000c1";
        crate::testkit::mag(&s.db, m, a, &[]);
        crate::mag::store::link_mag(&s.db, m, b, "2026-12-02T10:00:00Z", "op").unwrap();
        let cams = crate::profiles::load_cameras(&s.cfg.paths.cameras).profiles;
        let names = Names::load(&s.db, &cams).unwrap();
        assert_eq!(names.get(m, None), Some("2026_12_01_Lions_At_Home_FS5_Mag01"), "its first project");
        assert_eq!(names.get(m, Some(b)), Some("2026_12_01_Night_FS5_Mag01"));
        assert_eq!(names.get(m, Some("elsewhere")), names.get(m, None));
        assert_eq!(names.or_folder("no-such-mag", "20261201_x", None), "20261201_x");
        s.db.execute("UPDATE mags SET mixed_cameras = 1 WHERE id = ?1", &[m.into()]).unwrap();
        let names = Names::load(&s.db, &cams).unwrap();
        assert_eq!(names.get(m, None), Some("2026_12_01_Lions_At_Home_Mixed_Mag01"), "a card of several cameras");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
