//! serve's side of taking a whole mag's import (`log-import`, PLAN.md D31): the animals a
//! person was shown are added to the clips they kept, all or none. It is ordinary logging:
//! nothing a person logged is replaced or removed.

use super::{file, folder, store};
use crate::cliplog::{Lists, Value};
use crate::config::Config;
use crate::db::Db;
use crate::error::{Context, Error, Result};
use crate::mag::store as mags;
use crate::projects::LogBody;

/// Which import a person applies: the file as it was shown, and how sure it must be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub source: String,
    pub sha256: String,
    pub least: u8,
}

impl Shown {
    /// As the request's `import:` line has it.
    pub fn render(&self) -> String {
        format!("{} {} {}", self.source, self.sha256, file::shown(Some(self.least)))
    }

    /// # Errors
    /// Not a source, a SHA-256 and a confidence.
    pub fn parse(s: &str) -> Result<Shown> {
        let bad = || Error::new(format!("import: {s:?} is not a source, a SHA-256 and a confidence"));
        let f: Vec<&str> = s.split(' ').collect();
        let [source, sha256, least] = f.as_slice() else { return Err(bad()) };
        let hex = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
        match file::confidence(least) {
            Ok(Some(least)) if hex && file::is_source(source) => {
                Ok(Shown { source: source.to_string(), sha256: sha256.to_string(), least })
            }
            _ => Err(bad()),
        }
    }
}

/// Add what the import offers to the clips the request names; how many values and clips.
///
/// # Errors
/// The file is gone or is not the one that was shown, a clip is of another mag, or a
/// database error.
pub fn apply(cfg: &Config, db: &Db, b: &LogBody, m: &mags::Mag, (by, now): (&str, &str)) -> Result<(usize, usize)> {
    let shown = b.import.as_ref().ok_or_else(|| Error::new("log-import names no import".to_string()))?;
    let dir = folder(cfg).ok_or_else(|| Error::new("this server has no imports folder".to_string()))?;
    let name = file::name_of(&shown.source, &m.folder);
    let c = super::check(db, &Lists::load(cfg)?, &dir, &name)
        .map_err(|e| Error::with(e.kind(), format!("the import {name}: {}", e.msg())))?;
    if c.import.sha256 != shown.sha256 {
        crate::bail!("the import from {} changed since it was shown: look at it again", shown.source);
    }
    let by = format!("{by} (import {})", shown.source);
    let (mut values, mut clips) = (0, 0);
    for clip in &b.items {
        if mags::clip_place(db, clip)?.is_none_or(|p| p.mag != m.id) {
            crate::bail!("the clips are not all of one mag");
        }
        let mut animals = mags::clip_log(db, clip)?.unwrap_or_default().animals;
        let new: Vec<String> = c.import.adds(clip, &animals, shown.least).map(|o| o.animal.clone()).collect();
        if new.is_empty() {
            continue;
        }
        (values, clips) = (values + new.len(), clips + 1);
        animals.extend(new);
        mags::save_values(db, clip, &[Value::Animals(animals)], &by, now)?;
    }
    store::remove(db, &name)?;
    Ok((values, clips))
}

/// Once that is committed: the file goes.
///
/// # Errors
/// It cannot be removed: it would be offered again.
pub fn after(cfg: &Config, b: &LogBody, m: &mags::Mag) -> Result<()> {
    let (Some(dir), Some(shown)) = (folder(cfg), &b.import) else { return Ok(()) };
    let path = dir.join(file::name_of(&shown.source, &m.folder));
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done.ctx(format!("cannot remove {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::{install, offer, M};
    use super::*;
    use crate::imports::Watch;
    use crate::projects::{ApplyCtx, Request};
    use crate::testkit::{animal, clip_id, lists, Server};

    fn send(s: &Server, r: &Request, id: &str) -> Result<String> {
        let cx = ApplyCtx { cfg: &s.cfg, db: &s.db, log: &s.log, by: "op", id, now: "2026-12-26T10:00:00Z" };
        let done = s.db.transaction(|_| crate::cliplog::apply::apply_tx(&cx, r))?;
        crate::cliplog::apply::after(&cx, r)?;
        Ok(done.message)
    }

    #[test]
    fn the_shown_import_is_added_to_the_kept_clips_and_its_file_goes() {
        let (s, dir) = install("imports-apply");
        let (lion, bird) = (animal(&lists(), "Lion"), animal(&lists(), "Bird"));
        let (one, two) = (clip_id(M, 0), clip_id(M, 1));
        mags::save_values(&s.db, &one, &[Value::Animals(vec![bird.clone()])], "op", "t").unwrap();
        let body = "A/C1.MP4\tanimal\tLion\t0.97\nA/C1.MP4\tanimal\tBird\t0.99\nA/C2.MP4\tanimal\tLion\t0.60\n";
        let name = offer(&dir, "speciesnet", body);
        Watch::default().look(&s.cfg, &s.db, &s.log);
        let i = store::of_mag(&s.db, M).unwrap().remove(0);
        let ask = |sha: &str, clips: Vec<String>, least| {
            Request::log_import(M, clips, Shown { source: i.source.clone(), sha256: sha.into(), least }).unwrap()
        };
        let other = ask(&"0".repeat(64), vec![one.clone()], 80);
        assert!(send(&s, &other, "uid:1").unwrap_err().msg().contains("look at it again"));
        let e = send(
            &s,
            &ask(&i.sha256, vec![one.clone(), clip_id("cce28b9f-0000-4000-8000-00000000dead", 0)], 80),
            "uid:1",
        );
        assert!(e.unwrap_err().msg().contains("not all of one mag"));
        let animals = |c: &str| mags::clip_log(&s.db, c).unwrap().unwrap().animals;
        assert_eq!(animals(&one), std::slice::from_ref(&bird), "all or none");
        let said = send(&s, &ask(&i.sha256, vec![one.clone(), two.clone()], 80), "uid:1").unwrap();
        assert!(said.contains("1 value(s) added to 1 clip(s)"), "{said}");
        assert_eq!((animals(&one), animals(&two)), (vec![bird, lion], vec![]), "added after what was logged");
        let by = s.db.query("SELECT edited_by FROM clip_field_times WHERE field = 'animals'", &[]).unwrap();
        assert_eq!(by[0][0].s(), "op (import speciesnet)");
        assert!(!dir.join(name).exists() && store::of_mag(&s.db, M).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn a_request_names_the_file_it_was_shown() {
        let s = Shown { source: "speciesnet".into(), sha256: "ab".repeat(32), least: 80 };
        assert_eq!(Shown::parse(&s.render()).unwrap(), s);
        for bad in ["", "speciesnet", "speciesnet x 0.80", &format!("speciesnet {} -", "ab".repeat(32))] {
            assert!(Shown::parse(bad).is_err(), "{bad}");
        }
    }
}
