//! What the Library screen reads (database opened read-only): every project, the selected
//! project's mags with their state, the selected mag's clips, and the export being built.

use super::{ClipRow, Library, Selected};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::library::card::ExportCard;
use crate::library::store as exports;
use crate::library::ExportView;
use crate::mag::store as mags;
use crate::tui::library::at;

/// Read the lists again, keeping the selection on the same project, mag and clip.
pub fn load(cfg: &Config, lib: &mut Library) {
    let keep = lib.keep();
    if let Err(e) = read(cfg, lib, &keep) {
        lib.error = Some(e.into_msg());
    }
}

fn read(cfg: &Config, lib: &mut Library, keep: &Selected) -> Result<()> {
    let db = Db::open_readonly(&cfg.paths.db_file())?;
    lib.error = None;
    lib.projects = crate::projects::store::list(&db)?;
    lib.psel = at(lib.projects.iter().map(|p| &p.id), &keep.project, lib.psel);
    let project = lib.project().map(|p| p.id.clone()).unwrap_or_default();
    lib.mags = mags::states_of_project(&db, &project)?;
    lib.hot = Default::default();
    for m in lib.mags.iter().filter(|m| m.status == mags::MagStatus::Cold) {
        if crate::mag::on_server(&cfg.paths.mags, &m.folder)? {
            lib.hot.insert(m.id.clone());
        }
    }
    lib.msel = at(lib.mags.iter().map(|m| &m.id), &keep.mag, 0);
    let mag = lib.mag().map(|m| m.id.clone()).unwrap_or_default();
    lib.clips = mags::clips_of(&db, &mag)?
        .into_iter()
        .map(|c| ClipRow { id: c.id, rel: c.relative_path, proxy: None })
        .collect();
    lib.csel = at(lib.clips.iter().map(|c| &c.id), &keep.clip, 0);
    lib.exports = exports::names(&db)?;
    // None until serve has created it (or when it refused the name: the next `a` asks again).
    lib.export = export(cfg, &db, &lib.export_id)?;
    Ok(())
}

fn export(cfg: &Config, db: &Db, id: &str) -> Result<Option<ExportView>> {
    let Some(e) = exports::get(db, id)? else { return Ok(None) };
    let card = ExportCard::load(&cfg.paths.bins.join(&e.name))
        .map_err(|err| crate::error::Error::new(format!("cannot read the export card of {}: {err}", e.name)))?;
    let started = card.map(|c| c.started).unwrap_or_default();
    Ok(Some(ExportView {
        clips: exports::clips(db, &e.id)?,
        pulls: exports::pulls_of(db, &e.id)?,
        id: e.id,
        name: e.name,
        project_id: e.project_id,
        started,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_reads_projects_mags_clips_and_the_export_from_the_database() {
        use crate::projects::{Request, RequestAction};
        use crate::testkit;
        const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
        const M: &str = "cce28b9f-0000-4000-8000-0000000000b1";
        const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";
        let s = testkit::server("lib-tui-load");
        testkit::project(&s.db, P, "Bamba", crate::ingest::Kind::Real, Some(25));
        testkit::mag(&s.db, M, P, &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two")]);
        let mut lib = Library::default();
        load(&s.cfg, &mut lib);
        assert_eq!((lib.projects.len(), lib.mags.len(), lib.clips.len()), (1, 1, 2), "{:?}", lib.error);
        assert!(lib.export.is_none() && lib.hot.is_empty());
        // Cold with its folder still on the server: hot & cold.
        s.db.execute("UPDATE mags SET status = 'cold' WHERE id = ?1", &[M.into()]).unwrap();
        std::fs::create_dir_all(s.cfg.paths.mags.join(&lib.mags[0].folder)).unwrap();
        load(&s.cfg, &mut lib);
        assert!(lib.hot.contains(M), "{:?}", lib.error);
        // serve creates the export and adds the second clip; the next read shows it.
        let apply = |action, fill: &dyn Fn(&mut Request)| {
            let mut r = Request::new(action).unwrap();
            r.library_mut().export = X.into();
            fill(&mut r);
            crate::library::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "t").unwrap();
        };
        apply(RequestAction::ExportCreate, &|r| {
            (r.library_mut().name, r.library_mut().project) = ("Cuts".into(), P.into())
        });
        apply(RequestAction::ExportAdd, &|r| r.library_mut().clip = testkit::clip_id(M, 1));
        lib.export_id = X.into();
        lib.csel = 1;
        load(&s.cfg, &mut lib);
        let e = lib.export.as_ref().unwrap();
        assert_eq!((e.name.as_str(), e.clips.len()), ("Cuts", 1));
        assert!(lib.listed(&testkit::clip_id(M, 1)) && lib.csel == 1, "the selection is kept");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
