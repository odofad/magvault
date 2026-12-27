//! What the server's Library screen reads: the shared screen's one read
//! (`tui::library::load`) from the database, opened read-only, the way the gate answers a
//! client.

use super::{Back, ClipRow, Library};
use crate::config::Config;
use crate::library::source::Database;
use crate::tui::server::{App, Popup};

/// Read the lists again, keeping the selection on the same project, mag and clip.
pub fn load(cfg: &Config, lib: &mut Library) {
    let ask = lib.load_ask();
    match Database::open(cfg).and_then(|src| crate::tui::library::load(&src, &ask)) {
        Ok(l) => {
            lib.clips = lib.take(l).into_iter().map(|c| ClipRow { id: c.id, rel: c.rel }).collect();
        }
        Err(e) => lib.error = Some(e.into_msg()),
    }
}

/// `u`: the question, with what bringing `mags` back needs; the note says why it cannot be
/// read.
pub fn ask_back(cfg: &Config, app: &mut App, mags: Vec<String>, name: String) {
    match needs(cfg, mags, name) {
        Ok(b) => app.popup = Some(Popup::Back(b)),
        Err(e) => app.lib.note = Some(e.into_msg()),
    }
}

fn needs(cfg: &Config, mags: Vec<String>, name: String) -> crate::error::Result<Back> {
    let db = crate::db::Db::open_readonly(&cfg.paths.db_file())?;
    let needs = crate::zmag::asks::needs(cfg, &db, &mags)?;
    // Pools that cannot be read are "not known" in the question; serve looks again.
    let docked = crate::zmag::zfs::pools()
        .ok()
        .map(|p| p.zmags.into_iter().filter(|z| z.mountpoint.is_some()).map(|z| z.name).collect());
    Ok(Back { mags, name, needs, docked })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_reads_projects_mags_clips_and_a_mags_details_from_the_database() {
        use crate::projects::Request;
        use crate::testkit;
        const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
        const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
        const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";
        let s = testkit::server("lib-tui-load");
        testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        let mut lib = Library::default();
        load(&s.cfg, &mut lib);
        let names: Vec<&str> = lib.projects.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Bamba", "Unassigned"], "nothing unsorted: it is last");
        assert_eq!(lib.counts.get(P), Some(&1), "each project's mags are counted");
        lib.select = Some(crate::tui::library::Selected { project: P.into(), ..Default::default() });
        load(&s.cfg, &mut lib);
        assert_eq!((lib.psel, lib.mags.len(), lib.clips.len()), (0, 1, 2), "{:?}", lib.error);
        let f = &lib.facts[M];
        assert_eq!((f.number, f.clips, f.fps.as_slice()), (1, 2, ["25".to_string()].as_slice()));
        let d = lib.detail.as_ref().unwrap();
        assert_eq!((d.files, d.bytes, d.exports.len()), (2, 6, 0));
        assert!(lib.hot.is_empty() && lib.missing.contains(M), "online, and no folder");
        // Cold with its folder still on the server: warm & cold.
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[M.into()]).unwrap();
        std::fs::create_dir_all(s.cfg.paths.mags.join(&lib.mags[0].folder)).unwrap();
        load(&s.cfg, &mut lib);
        assert!(lib.hot.contains(M), "{:?}", lib.error);
        // serve creates the export and adds the mag; the next read shows it in the details.
        for r in [Request::export_create(X, P, "Cuts").unwrap(), Request::export_add(X, M).unwrap()] {
            crate::library::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "t").unwrap();
        }
        lib.csel = 1;
        load(&s.cfg, &mut lib);
        let d = lib.detail.as_ref().unwrap();
        assert_eq!((d.exports.len(), d.exports[0].name.as_str()), (1, "Cuts"));
        assert_eq!(d.exports[0].state, crate::library::store::ExportState::Pulling);
        assert_eq!(lib.exports.len(), 1);
        assert!(lib.csel == 1, "the selection is kept");
        // The search runs with the read once its words are typed.
        lib.search_open();
        lib.search.as_mut().unwrap().input.set("bamba fs5");
        lib.search.as_mut().unwrap().typing = false;
        load(&s.cfg, &mut lib);
        let hits = &lib.search.as_ref().unwrap().hits;
        assert_eq!((hits.len(), hits[0].mag_id.as_str(), hits[0].matched), (1, M, 2), "{:?}", lib.error);
        assert_eq!(lib.detail.as_ref().unwrap().mag.id, M, "the details of the mag found");
        lib.search.as_mut().unwrap().input.set("zebra");
        load(&s.cfg, &mut lib);
        assert!(lib.detail.is_none() && lib.clips.is_empty(), "nothing found: no mag shown");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
