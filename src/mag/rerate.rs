//! serve's one-time re-read of half frame rates (PLAN.md D57): a clip probed before the
//! probe's fix for interlaced MXF (a CX350's 50i stored as `25/2i`, shown 12.5i) is probed
//! again from its file at serve's start, and the change logged. A clip whose mag is not on
//! the server keeps its rate until a start that finds it there.

use crate::db::Db;
use crate::error::Result;
use std::collections::BTreeMap;
use std::path::Path;

/// What a re-read did: per mag folder, the clips changed (`old → new`); how many could not
/// be read again.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rerated {
    pub changed: BTreeMap<String, Vec<String>>,
    pub left: usize,
}

/// Probe every half-rate clip again with `probe` (ffprobe in serve) and store its new rate.
///
/// # Errors
/// A database error.
pub fn rerate(db: &Db, mags: &Path, now: &str, probe: &dyn Fn(&Path) -> Option<String>) -> Result<Rerated> {
    let mut out = Rerated::default();
    for c in crate::mag::store::half_rates(db)? {
        let file = mags.join(&c.folder).join(&c.rel);
        match file.is_file().then(|| probe(&file)).flatten() {
            Some(new) if new != c.fps => {
                crate::mag::store::set_fps(db, &c.clip_id, &new, now)?;
                let line = format!("{} {} → {}", c.rel, shown(&c.fps), shown(&new));
                out.changed.entry(c.folder).or_default().push(line);
            }
            // Probed again to the same rate: nothing to change, and nothing to try again.
            Some(_) => {}
            None => out.left += 1,
        }
    }
    Ok(out)
}

fn shown(fps: &str) -> String {
    crate::cliplog::view::fps_label(fps).unwrap_or_else(|| fps.to_string())
}

/// serve's start: re-read and log. Nothing is said when there is nothing to re-read.
pub fn at_start(db: &Db, mags: &Path, log: &crate::log::Log) {
    let probe = |p: &Path| crate::probe::ffprobe(p).fps;
    let now = crate::time::iso_utc(crate::time::now_secs());
    match rerate(db, mags, &now, &probe) {
        Ok(r) => {
            for (folder, lines) in &r.changed {
                log.info("system", &format!("frame rate read again in {folder}: {}", lines.join("; ")));
            }
            if r.left > 0 {
                log.warn(
                    "system",
                    &format!(
                        "{} clip(s) keep a half frame rate (12.5i): not on the server, or ffprobe could not read them; read again at the next start",
                        r.left
                    ),
                );
            }
        }
        Err(e) => log.warn("system", &format!("half frame rates not read again: {}", e.msg())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_rate_is_probed_again_and_logged_and_a_mag_not_here_waits() {
        let s = crate::testkit::server("mag-rerate");
        let m = "cce28b9f-0000-4000-8000-0000000000f1";
        crate::testkit::project(&s.db, "p1", "ACME", crate::projects::Kind::Real, Some(25));
        crate::testkit::mag(&s.db, m, "p1", &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C3.MP4", b"three")]);
        let clips = crate::mag::store::clips_of(&s.db, m).unwrap();
        let folder = crate::mag::store::get(&s.db, m).unwrap().unwrap().folder;
        crate::mag::store::set_fps(&s.db, &clips[0].id, "25/2i", "t").unwrap();
        crate::mag::store::set_fps(&s.db, &clips[1].id, "25/2i", "t").unwrap();
        crate::mag::store::set_fps(&s.db, &clips[2].id, "50/1", "t").unwrap();
        assert_eq!(crate::mag::store::half_rates(&s.db).unwrap().len(), 2, "a progressive 50 is not one");
        // Only C1's file is here.
        let dir = s.cfg.paths.mags.join(&folder).join("A");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("C1.MP4"), b"one").unwrap();
        let probe = |_: &Path| Some("25/1i".to_string());
        let r = rerate(&s.db, &s.cfg.paths.mags, "now", &probe).unwrap();
        assert_eq!(r.changed[&folder], ["A/C1.MP4 12.5i → 25i"]);
        assert_eq!(r.left, 1, "C2 is not here");
        let after = crate::mag::store::clips_of(&s.db, m).unwrap();
        assert_eq!(after[0].fps.as_deref(), Some("25/1i"));
        assert_eq!(crate::mag::store::half_rates(&s.db).unwrap().len(), 1, "once: C1 is not read again");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
