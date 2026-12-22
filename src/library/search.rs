//! The Library's basic search (PLAN.md D35): words, ANDed, matched without case against what
//! Logging holds of each clip (description, technical note, shot type, tags, people) and the
//! mag's own words (its names, folder, location, camera and projects). The results are mags,
//! each with how many of its clips matched. Nothing beyond what was logged.

use crate::db::Db;
use crate::error::Result;
use crate::mag::store::{self, MagStatus};
use std::collections::BTreeMap;

/// A mag the search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub mag_id: String,
    pub folder: String,
    pub status: MagStatus,
    /// Its display name in its first project (its folder without one).
    pub name: String,
    /// Its first project (the screen opens it there).
    pub project_id: String,
    /// Its clips that matched, and all its clips.
    pub matched: usize,
    pub clips: usize,
}

/// The words of a query, lower case; none for a blank one.
pub fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Search every mag. A mag is found when each word is in its own words or in one clip's
/// logging together with them; one whose own words hold every word is found with all its
/// clips. By name.
///
/// # Errors
/// A database error.
pub fn run(db: &Db, cams: &[crate::profiles::CameraProfile], query: &str) -> Result<Vec<Hit>> {
    let words = words(query);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let names = crate::mag::names::Names::load(db, cams)?;
    let mut clips: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in store::search_clips(db)? {
        clips.entry(c.mag_id).or_default().push(c.text.to_lowercase());
    }
    let mut hits = Vec::new();
    for m in store::search_mags(db)? {
        let own: Vec<&str> = names.all(&m.id).collect();
        let mine = format!("{}\n{}\n{}\n{}\n{}", own.join("\n"), m.folder, m.location, m.camera_profile_id, m.projects)
            .to_lowercase();
        let theirs = clips.get(&m.id).map(Vec::as_slice).unwrap_or_default();
        let all = |text: &str| words.iter().all(|w| mine.contains(w.as_str()) || text.contains(w.as_str()));
        let matched = theirs.iter().filter(|t| all(t)).count();
        if matched == 0 && !all("") {
            continue;
        }
        let first = store::projects_of(db, &m.id)?.into_iter().next().map(|p| p.project_id).unwrap_or_default();
        hits.push(Hit {
            name: names.or_folder(&m.id, &m.folder, None).to_string(),
            mag_id: m.id,
            folder: m.folder,
            status: m.status,
            project_id: first,
            matched,
            clips: theirs.len(),
        });
    }
    hits.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Kind;
    use crate::testkit;

    const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    const Q: &str = "cce28b9f-0000-4000-8000-0000000000a2";
    const LIONS: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const BIRDS: &str = "cce28b9f-0000-4000-8000-0000000000b2";

    fn found(s: &testkit::Server, q: &str) -> Vec<(String, usize, usize)> {
        let cams = crate::profiles::load_cameras(&s.cfg.paths.cameras).profiles;
        run(&s.db, &cams, q).unwrap().into_iter().map(|h| (h.mag_id, h.matched, h.clips)).collect()
    }

    #[test]
    fn words_are_anded_over_the_logging_and_the_mags_own_words() {
        let s = testkit::server("lib-search");
        testkit::project(&s.db, P, "Bamba", Kind::Real, Some(25));
        testkit::project(&s.db, Q, "Karoo", Kind::Real, Some(25));
        testkit::mag(&s.db, LIONS, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C3.MP4", b"three")]);
        testkit::mag(&s.db, BIRDS, Q, &[("B/C1.MP4", b"four")]);
        let set = |rel: &str, desc: &str| {
            s.db.execute("UPDATE clips SET description = ?2 WHERE relative_path = ?1", &[rel.into(), desc.into()])
                .unwrap();
        };
        set("A/C1.MP4", "Lion at dusk");
        set("A/C2.MP4", "lion cubs playing");
        set("B/C1.MP4", "weaver birds at dusk");
        s.db.execute("UPDATE mags SET location = 'Maasai-Mara' WHERE id = ?1", &[LIONS.into()]).unwrap();
        assert_eq!(found(&s, "lion"), [(LIONS.into(), 2, 3)], "two of its three clips");
        assert_eq!(found(&s, "LION dusk"), [(LIONS.into(), 1, 3)], "both words, one clip, any case");
        assert_eq!(found(&s, "dusk").len(), 2);
        assert_eq!(found(&s, "lion karoo"), [], "words are ANDed");
        assert_eq!(found(&s, "maasai cubs"), [(LIONS.into(), 1, 3)], "a mag word and a clip word together");
        assert_eq!(found(&s, "bamba"), [(LIONS.into(), 3, 3)], "the project: every clip");
        assert_eq!(found(&s, "fs5 karoo"), [(BIRDS.into(), 1, 1)], "the camera in its name");
        assert_eq!(found(&s, "   "), []);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
