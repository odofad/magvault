//! Which of a card's files are clips and photos, which files belong to one of them, and
//! which photos are one burst (PLAN.md D30, D40).

use super::photos::{self, Exif, Photo};
use super::{file_name, is_photo_path, is_video_path, stem_lower, Clip, MediaInfo, ProbedFile, Role};
use crate::time;
use std::collections::HashMap;
use std::path::Path;

/// Sony clip sidecars: `<clip stem>M01.XML` (NonRealTimeMeta) and `<clip stem>R01.BIM`
/// sit next to the clip but do not share its stem.
const SONY_SIDECAR_SUFFIXES: &[&str] = &["m01", "r01"];

/// A file's folder and stem: what the files of one shot share.
type Key = (String, String);

fn key(rel: &str) -> Key {
    let parent = Path::new(rel).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    (parent, stem_lower(&file_name(rel)))
}

/// Classify files: media by extension, a RAW and a JPEG of one shot as one photo; sidecars
/// share folder and stem with a media file, or are Sony `<stem>M01.XML` / `<stem>R01.BIM`
/// next to the clip. `exif` is what the photos say ([`photos::read`]); without it a pair is
/// known by its names and no burst is.
pub fn classify(files: &mut [ProbedFile], exif: &HashMap<String, Exif>) -> Vec<Clip> {
    let shots = shots(files, exif);
    let mut clips = Vec::new();
    let mut by_key: HashMap<Key, usize> = HashMap::new();
    for i in 0..files.len() {
        // AppleDouble `._X.mov` is copied (no junk filter) but is not a clip.
        if is_video_path(&files[i].rel) {
            // Beside a photo of the same name (a phone's moving photo) a sidecar is the clip's.
            let first = by_key.entry(key(&files[i].rel)).or_insert(clips.len());
            if clips.get(*first).is_some_and(|c: &Clip| c.photo.is_some()) {
                *first = clips.len();
            }
            take(files, &[i], clips.len());
            clips.push(Clip { file: i, info: MediaInfo::default(), photo: None });
        } else if let Some(shot) = shots.get(&i) {
            by_key.entry(key(&files[i].rel)).or_insert(clips.len());
            take(files, shot, clips.len());
            clips.push(photo_of(files, shot, exif));
        }
    }
    bursts(files, &mut clips, exif);
    sidecars(files, &by_key);
    clips
}

/// The files `of` are clip number `clip`.
fn take(files: &mut [ProbedFile], of: &[usize], clip: usize) {
    for &i in of {
        files[i].role = Role::Media;
        files[i].clip = Some(clip);
    }
}

/// The photos: their files, by the one that comes first on the card. Two files of one name
/// are one photo, unless they say that they were taken at different times.
fn shots(files: &[ProbedFile], exif: &HashMap<String, Exif>) -> HashMap<usize, Vec<usize>> {
    let time = |i: usize| exif.get(&files[i].rel).and_then(|e| e.taken_at.as_deref());
    let mut by_name: HashMap<Key, Vec<Vec<usize>>> = HashMap::new();
    for i in (0..files.len()).filter(|&i| is_photo_path(&files[i].rel)) {
        let of_name = by_name.entry(key(&files[i].rel)).or_default();
        let same = |shot: &&mut Vec<usize>| match (time(shot[0]), time(i)) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        };
        match of_name.iter_mut().find(same) {
            Some(shot) => shot.push(i),
            None => of_name.push(vec![i]),
        }
    }
    by_name.into_values().flatten().map(|shot| (shot[0], shot)).collect()
}

/// The photo made of these files: its own file is the RAW where there is one, and what one
/// file does not say another may.
fn photo_of(files: &[ProbedFile], shot: &[usize], exif: &HashMap<String, Exif>) -> Clip {
    let mut own = shot.to_vec();
    own.sort_by_key(|&i| photos::kind_rank(&files[i].rel));
    let ranks: Vec<usize> = own.iter().map(|&i| photos::kind_rank(&files[i].rel)).collect();
    // The JPEG's size is the picture's; a RAW can give that of its sensor.
    let size = own.iter().rev().find_map(|&i| exif.get(&files[i].rel)?.size);
    let read: Vec<&Exif> = own.iter().filter_map(|&i| exif.get(&files[i].rel)).collect();
    let taken_at = read.iter().find_map(|e| e.taken_at.clone());
    let info = MediaInfo {
        width: size.map(|s| s.0),
        height: size.map(|s| s.1),
        creation_time: taken_at.as_deref().and_then(|t| time::parse_iso(&format!("{t}Z"))).map(time::from_local),
        ..MediaInfo::default()
    };
    let said = |of: fn(&Exif) -> &str| read.iter().map(|e| of(e)).find(|s| !s.is_empty()).unwrap_or("").to_string();
    let photo = Photo {
        files: photos::kinds_label(&ranks),
        taken_at,
        burst: None,
        settings: said(|e| &e.settings),
        model: said(|e| &e.model),
    };
    Clip { file: own[0], info, photo: Some(photo) }
}

/// Mark the runs of photos that are one burst. The photos are in the card's order, which is
/// the order they were taken in; a clip between two does not end a burst.
fn bursts(files: &[ProbedFile], clips: &mut [Clip], exif: &HashMap<String, Exif>) {
    let mut before: Option<(usize, &Exif)> = None;
    for i in 0..clips.len() {
        if clips[i].photo.is_none() {
            continue;
        }
        let Some(e) = exif.get(&files[clips[i].file].rel) else {
            before = None;
            continue;
        };
        if let Some((b, _)) = before.filter(|(_, was)| photos::same_burst(was, e)) {
            let first = clips[b].photo.as_ref().and_then(|p| p.burst).unwrap_or(b);
            for n in [b, i] {
                clips[n].photo.as_mut().expect("both are photos").burst = Some(first);
            }
        }
        before = Some((i, e));
    }
}

fn sidecars(files: &mut [ProbedFile], by_key: &HashMap<Key, usize>) {
    for f in files.iter_mut().filter(|f| f.role != Role::Media) {
        let (parent, stem) = key(&f.rel);
        let sony = SONY_SIDECAR_SUFFIXES
            .iter()
            .find_map(|suf| stem.strip_suffix(suf).filter(|s| !s.is_empty()).map(str::to_string));
        let hit = by_key.get(&(parent.clone(), stem)).or_else(|| sony.and_then(|s| by_key.get(&(parent, s))));
        if let Some(&c) = hit {
            f.role = Role::Sidecar;
            f.clip = Some(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn card(rels: &[&str]) -> Vec<ProbedFile> {
        let file = |rel: &&str| ProbedFile {
            rel: rel.to_string(),
            abs: PathBuf::from(rel),
            size: 1,
            mtime: 0,
            role: Role::Other,
            clip: None,
        };
        rels.iter().map(file).collect()
    }

    fn taken(at: &str, millis: i64) -> Exif {
        Exif { taken_at: Some(at.into()), millis: Some(millis), fine: true, ..Exif::default() }
    }

    #[test]
    fn sidecars_by_stem() {
        let mut files = card(&[
            "DCIM/100GOPRO/GX010412.MP4",
            "DCIM/100GOPRO/GX010412.THM",
            "DCIM/100GOPRO/GX010412.LRV",
            "DCIM/101GOPRO/GX010412.THM",
            "INFO.TXT",
        ]);
        let clips = classify(&mut files, &HashMap::new());
        assert_eq!(clips.len(), 1);
        assert_eq!(files[1].role, Role::Sidecar);
        assert_eq!(files[2].role, Role::Sidecar);
        assert_eq!(files[3].role, Role::Other); // different folder
        assert_eq!(files[4].role, Role::Other);
    }

    #[test]
    fn a_raw_and_its_jpeg_are_one_photo_and_their_sidecar_is_its_own() {
        let mut files = card(&[
            "DCIM/100/._A1.JPG",
            "DCIM/100/A1.ARW",
            "DCIM/100/A1.JPG",
            "DCIM/100/A1.XMP",
            "DCIM/100/A2.JPG",
            "DCIM/100/C3.MP4",
            "PRIVATE/M4ROOT/THMBNL/C0001T01.JPG",
        ]);
        let clips = classify(&mut files, &HashMap::new());
        let of: Vec<Option<usize>> = files.iter().map(|f| f.clip).collect();
        assert_eq!(of, [None, Some(0), Some(0), Some(0), Some(1), Some(2), None]);
        assert_eq!([files[1].role, files[2].role, files[3].role], [Role::Media, Role::Media, Role::Sidecar]);
        let kinds: Vec<&str> = clips.iter().filter_map(|c| c.photo.as_ref()).map(|p| p.files.as_str()).collect();
        assert_eq!(kinds, ["RAW + JPEG", "JPEG"]);
        assert_eq!((clips[0].file, clips[2].photo.is_none()), (1, true), "the RAW is the photo's own file");
    }

    #[test]
    fn two_files_of_one_name_taken_at_different_times_are_two_photos() {
        let mut files = card(&["DCIM/A1.ARW", "DCIM/A1.JPG"]);
        let mut exif = HashMap::from([("DCIM/A1.ARW".to_string(), taken("2026-11-27T06:41:12", 0))]);
        assert_eq!(classify(&mut files, &exif).len(), 1, "the JPEG does not say");
        exif.insert("DCIM/A1.JPG".into(), taken("2026-11-27T09:00:00", 0));
        assert_eq!(classify(&mut files, &exif).len(), 2);
    }

    #[test]
    fn a_burst_is_known_by_its_first_photo_and_a_single_shot_has_none() {
        let mut files =
            card(&["DCIM/A1.JPG", "DCIM/A2.JPG", "DCIM/A3.JPG", "DCIM/A3X.MP4", "DCIM/A4.JPG", "DCIM/A5.JPG"]);
        let at = |rel: &str, ms| (rel.to_string(), taken("2026-11-27T06:41:12", ms));
        let exif = HashMap::from([
            at("DCIM/A1.JPG", 0),
            at("DCIM/A2.JPG", 5000),
            at("DCIM/A3.JPG", 5100),
            at("DCIM/A4.JPG", 5900),
        ]);
        let clips = classify(&mut files, &exif);
        let burst: Vec<Option<usize>> = clips.iter().map(|c| c.photo.as_ref().and_then(|p| p.burst)).collect();
        assert_eq!(burst, [None, Some(1), Some(1), None, Some(1), None]);
    }
}
