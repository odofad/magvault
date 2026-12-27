//! What serve reads of photos at its start, for the mags on the server (PLAN.md D30, D40):
//! - Photos that came before Magvault knew photos are kept as "other" files, with no number,
//!   preview or logging. Each becomes a photo of its mag, numbered after the last one there is,
//!   so no number changes.
//! - Photos that were kept while exiftool was missing get their time, burst and settings.
//!
//! Without exiftool, or for a mag that is not on the server, it waits for a later start.

use super::commit::Item;
use crate::config::Config;
use crate::db::Db;
use crate::encoder::queue;
use crate::error::Result;
use crate::log::Log;
use crate::mag::store as mags;
use crate::probe::photos::Exif;
use crate::probe::{self, Clip, ProbedFile, Role};
use crate::{time, util};
use std::collections::HashMap;
use std::path::Path;

/// How the photos' own words are read: exiftool in serve.
type Read<'a> = &'a dyn Fn(&[ProbedFile]) -> HashMap<String, Exif>;

/// serve's start: read them, and log each mag.
pub fn at_start(cfg: &Config, db: &Db, log: &Log) {
    // serve warns of a missing exiftool itself.
    if !probe::photos::exiftool_available() {
        return;
    }
    each(cfg, log, mags::with_loose_files(db), "can be logged now", |m| take_up(cfg, db, m, &probe::photos::read));
    let read = |m: &mags::MagRef| read_again(cfg, db, m, &probe::photos::read);
    each(cfg, log, mags::with_unread_photos(db), "read: time, burst and camera settings", read);
}

/// Do `work` for every waiting mag that is on the server; it says how many photos it did.
fn each(
    cfg: &Config,
    log: &Log,
    waiting: Result<Vec<mags::MagRef>>,
    done: &str,
    work: impl Fn(&mags::MagRef) -> Result<usize>,
) {
    let waiting = match waiting {
        Ok(all) => all,
        Err(e) => return log.warn("system", &format!("photos not read: {}", e.msg())),
    };
    for m in waiting.iter().filter(|m| cfg.paths.mags.join(&m.folder).is_dir()) {
        match work(m) {
            Ok(0) => {}
            Ok(n) => log.info("system", &format!("{} of {} {done}", util::count(n, "photo"), m.folder)),
            Err(e) => log.warn("system", &format!("photos of {} not read: {}", m.folder, e.msg())),
        }
    }
}

/// What the photos of a mag say, for those of which nothing was read; how many said something.
fn read_again(cfg: &Config, db: &Db, m: &mags::MagRef, read: Read) -> Result<usize> {
    let mut files = probed(&cfg.paths.mags.join(&m.folder), &mags::files_of(db, &m.id)?);
    let exif = read(&files);
    let said = probe::classify(&mut files, &exif);
    let kept = mags::clips_of(db, &m.id)?;
    let by_rel: HashMap<&str, &mags::Clip> = kept.iter().map(|c| (c.relative_path.as_str(), c)).collect();
    let kept_as = |i: usize| by_rel.get(files[said[i].file].rel.as_str()).copied();
    let now = time::iso_utc(time::now_secs());
    db.transaction(|db| {
        let mut n = 0;
        for (i, c) in said.iter().enumerate() {
            let (Some(own), Some(p)) = (kept_as(i), &c.photo) else { continue };
            let Some(was) = own.photo.as_ref().filter(|was| own.width.is_none() && was.taken_at.is_empty()) else {
                continue;
            };
            if c.info.width.is_none() && p.taken_at.is_none() {
                continue;
            }
            let new = mags::Photo {
                files: was.files.clone(),
                taken_at: p.taken_at.clone().unwrap_or_default(),
                burst: p.burst.and_then(kept_as).map(|first| first.number),
                settings: p.settings.clone(),
            };
            mags::set_photo(db, &own.id, &new, (c.info.width, c.info.height), &now)?;
            n += 1;
        }
        Ok(n)
    })
}

/// Make the loose photo files of a mag its photos; how many photos.
fn take_up(cfg: &Config, db: &Db, m: &mags::MagRef, read: Read) -> Result<usize> {
    let kept = mags::files_of(db, &m.id)?;
    if !kept.iter().any(|f| f.role == Role::Other && probe::is_photo_path(&f.rel)) {
        return Ok(0);
    }
    let mut files = probed(&cfg.paths.mags.join(&m.folder), &kept);
    let exif = read(&files);
    let clips = probe::classify(&mut files, &exif);
    let loose = |c: &Clip| c.photo.is_some() && kept[c.file].role == Role::Other;
    let new: Vec<usize> = (0..clips.len()).filter(|&i| loose(&clips[i])).collect();
    let profile = super::commit::proxy_profile_id(cfg)?;
    let now = time::iso_utc(time::now_secs());
    db.transaction(|db| {
        let last = mags::clips_of(db, &m.id)?.iter().map(|c| c.number).max().unwrap_or(0);
        let number = |i: usize| last + new.partition_point(|&n| n < i) as i64 + 1;
        let mut ids = Vec::with_capacity(new.len());
        for &i in &new {
            let (c, f) = (&clips[i], &kept[clips[i].file]);
            let item = Item {
                mag: &m.id,
                rel: &f.rel,
                size: f.size,
                sha256: &f.sha256,
                clip: c,
                number: number(i),
                burst: c.photo.as_ref().and_then(|p| p.burst).map(number),
                recorded: None,
                proxy: mags::ProxyStatus::Pending,
                now: &now,
            };
            let id = item.insert(db)?;
            for (own, _) in files.iter().zip(&kept).filter(|(p, k)| p.clip == Some(i) && k.role == Role::Other) {
                mags::set_file_clip(db, &m.id, &own.rel, own.role, &id)?;
            }
            ids.push(id);
        }
        if !queue::more_clips(db, &m.id, &ids)? {
            queue::create_proxy_job(db, &m.id, &m.folder, &profile, "serve", &now, &ids)?;
        }
        Ok(new.len())
    })
}

/// The files as the database has them, for [`probe::classify`]: none has a clip yet.
fn probed(dir: &Path, kept: &[mags::File]) -> Vec<ProbedFile> {
    let of = |f: &mags::File| ProbedFile {
        rel: f.rel.clone(),
        abs: dir.join(&f.rel),
        size: f.size,
        mtime: time::parse_iso(&f.mtime).unwrap_or(0),
        role: Role::Other,
        clip: None,
    };
    kept.iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit;

    const M: &str = "cce28b9f-0000-4000-8000-0000000000f2";

    #[test]
    fn older_photo_files_become_photos_numbered_after_the_clips_once() {
        let s = testkit::server("late-photos");
        testkit::project(&s.db, "p1", "ACME", crate::projects::Kind::Real, Some(25));
        let files: [(&str, &[u8]); 5] = [
            ("DCIM/100MSDCF/DSC1.ARW", b"raw"),
            ("DCIM/100MSDCF/DSC1.JPG", b"jpeg"),
            ("DCIM/100MSDCF/DSC2.JPG", b"two"),
            ("DCIM/100MSDCF/DSC2.XMP", b"edits"),
            ("M4ROOT/CLIP/C1.MP4", b"clip"),
        ];
        testkit::mag_on_disk(&s, M, "p1", &files);
        // As it was kept before photos: the clip is number 1, the rest "other" files.
        s.db.execute("UPDATE files SET role = 'other', clip_id = NULL WHERE relative_path LIKE 'DCIM/%'", &[]).unwrap();
        s.db.execute("DELETE FROM clips WHERE kind = 'photo'", &[]).unwrap();
        s.db.execute("UPDATE clips SET clip_number = 1", &[]).unwrap();
        let m = mags::with_loose_files(&s.db).unwrap().remove(0);
        // Two shots within a second: one burst.
        let read = |files: &[ProbedFile]| {
            let exif = |f: &ProbedFile| Exif {
                taken_at: Some("2026-11-27T06:41:12".into()),
                millis: Some(if f.rel.contains("DSC1") { 1000 } else { 1300 }),
                fine: true,
                ..Exif::default()
            };
            files.iter().filter(|f| probe::is_photo_path(&f.rel)).map(|f| (f.rel.clone(), exif(f))).collect()
        };
        assert_eq!(take_up(&s.cfg, &s.db, &m, &read).unwrap(), 2);
        let clips = mags::clips_of(&s.db, M).unwrap();
        let of = |c: &mags::Clip| (c.number, c.photo.as_ref().map(|p| (p.files.clone(), p.burst)));
        let photo = |files: &str| Some((files.to_string(), Some(2)));
        assert_eq!(clips.iter().map(of).collect::<Vec<_>>(), [(2, photo("RAW + JPEG")), (3, photo("JPEG")), (1, None)]);
        let roles: Vec<Role> = mags::files_of(&s.db, M).unwrap().iter().map(|f| f.role).collect();
        assert_eq!(roles, [Role::Media, Role::Media, Role::Media, Role::Sidecar, Role::Media]);
        // Their previews are queued; a second start finds nothing.
        let job = queue::next_queued(&s.db).unwrap().expect("a job");
        assert_eq!(queue::clips_to_do(&s.db, &job).unwrap().len(), 2);
        assert_eq!(take_up(&s.cfg, &s.db, &m, &read).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn photos_kept_without_exiftool_are_read_once_it_is_there() {
        let s = testkit::server("unread-photos");
        testkit::project(&s.db, "p1", "ACME", crate::projects::Kind::Real, Some(25));
        let files: [(&str, &[u8]); 3] = [
            ("DCIM/100MSDCF/DSC1.ARW", b"raw"),
            ("DCIM/100MSDCF/DSC2.JPG", b"two"),
            ("DCIM/100MSDCF/DSC3.JPG", b"broken"),
        ];
        testkit::mag_on_disk(&s, M, "p1", &files);
        s.db.execute("UPDATE clips SET width = NULL, height = NULL, taken_at = '', burst = NULL", &[]).unwrap();
        let read = |files: &[ProbedFile]| {
            let exif = |_: &ProbedFile| Exif {
                taken_at: Some("2026-11-27T06:41:12".into()),
                millis: Some(1000),
                fine: true,
                size: Some((6000, 4000)),
                settings: "200 mm".into(),
                ..Exif::default()
            };
            files.iter().filter(|f| !f.rel.contains("DSC3")).map(|f| (f.rel.clone(), exif(f))).collect()
        };
        let m = mags::with_unread_photos(&s.db).unwrap().remove(0);
        assert_eq!(read_again(&s.cfg, &s.db, &m, &read).unwrap(), 2, "the broken one says nothing");
        let of = |c: &mags::Clip| {
            let p = c.photo.clone().unwrap();
            (c.number, c.width, p.files, p.taken_at, p.burst, p.settings)
        };
        let clips: Vec<_> = mags::clips_of(&s.db, M).unwrap().iter().map(of).collect();
        let at = "2026-11-27T06:41:12".to_string();
        assert_eq!(clips[0], (1, Some(6000), "JPEG".into(), at.clone(), Some(1), "200 mm".into()));
        assert_eq!(clips[1], (2, Some(6000), "JPEG".into(), at, Some(1), "200 mm".into()));
        assert_eq!((clips[2].0, clips[2].1), (3, None));
        assert_eq!(read_again(&s.cfg, &s.db, &m, &read).unwrap(), 0, "once");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
