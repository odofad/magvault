//! The preview of a photo (PLAN.md D30, D40): one JPEG with the longest side 1024 px, never
//! enlarged, upright, made in the mag's 320p job beside the proxies of its clips.

use super::ffmpeg::{encode_clip, ClipEnd};
use crate::probe::picture::{self, Grid, Picture};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// What a preview is written as; [`super::output_rel`] adds it to the photo's name.
pub(super) const CONTAINER: &str = "jpg";
const LONG_SIDE: u32 = 1024;

/// A photo to preview: its own file, the kinds of its files, and where the preview goes.
pub(super) struct Wanted<'a> {
    pub src: &'a Path,
    pub files: &'a str,
    pub out: &'a Path,
}

/// Make the preview. `go_on` is asked while ffmpeg runs; false cancels.
pub(super) fn make(ffmpeg: &Path, w: &Wanted, go_on: impl FnMut(f64) -> bool, stop: &AtomicBool) -> ClipEnd {
    let Some(name) = w.out.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return ClipEnd::Failed(format!("{} is no file name", w.out.display()));
    };
    let (work, tmp) = (w.out.with_file_name(format!(".{name}.work")), w.out.with_file_name(format!(".{name}.partial")));
    let end = match picture_in(w, &work) {
        Ok(p) => encode_clip(ffmpeg, &args(&p, &tmp), &tmp, None, go_on, stop),
        Err(e) => ClipEnd::Failed(e.into_msg()),
    };
    // What was taken out of the photo is not kept; a leftover is emptied before the next use.
    let _ = std::fs::remove_dir_all(&work);
    match end {
        ClipEnd::Done(frames) => match std::fs::rename(&tmp, w.out) {
            Ok(()) => ClipEnd::Done(frames),
            Err(e) => ClipEnd::Failed(format!("cannot move the preview into place: {e}")),
        },
        other => other,
    }
}

/// The picture to scale, with `work` as an empty folder for what is taken out of a RAW.
fn picture_in(w: &Wanted, work: &PathBuf) -> crate::error::Result<Picture> {
    use crate::error::Context;
    if work.exists() {
        std::fs::remove_dir_all(work).ctx("cannot empty the preview's work folder")?;
    }
    std::fs::create_dir_all(work).ctx("cannot create the preview's work folder")?;
    picture::open(&picture::best_file(w.src, w.files)?, work)
}

fn args(p: &Picture, out: &Path) -> Vec<String> {
    let mut a: Vec<String> =
        ["-hide_banner", "-loglevel", "level+error", "-nostdin", "-y", "-noautorotate", "-i"].map(String::from).into();
    a.push(p.file.to_string_lossy().into_owned());
    a.extend(["-filter_complex".to_string(), format!("{}[o]", filters(p)), "-map".into(), "[o]".into()]);
    let rest = ["-frames:v", "1", "-map_metadata", "-1", "-c:v", "mjpeg", "-q:v", "3", "-f", "image2", "-update", "1"];
    a.extend(rest.map(String::from));
    a.push(out.to_string_lossy().into_owned());
    a
}

/// Put together, turned upright, made smaller.
fn filters(p: &Picture) -> String {
    let start = p.grid.as_ref().map_or_else(|| "[0:v:0]".to_string(), whole);
    let turn = match p.turn {
        2 => "hflip,",
        3 => "hflip,vflip,",
        4 => "vflip,",
        5 => "transpose=cclock_flip,",
        6 => "transpose=clock,",
        7 => "transpose=clock_flip,",
        8 => "transpose=cclock,",
        _ => "",
    };
    format!(
        "{start}{turn}scale=w='min({LONG_SIDE},iw)':h='min({LONG_SIDE},ih)':force_original_aspect_ratio=decrease,\
         format=yuvj420p"
    )
}

/// The tiles laid out as one picture, without what the last ones have too much.
fn whole(g: &Grid) -> String {
    let cut = format!("crop={}:{}:0:0,", g.width, g.height);
    if let [(only, ..)] = g.tiles.as_slice() {
        return format!("[0:{only}]{cut}");
    }
    let inputs: String = g.tiles.iter().map(|(i, ..)| format!("[0:{i}]")).collect();
    let places: Vec<String> = g.tiles.iter().map(|(_, x, y)| format!("{x}_{y}")).collect();
    format!("{inputs}xstack=inputs={}:layout={},{cut}", g.tiles.len(), places.join("|"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_photo_is_made_upright_and_tiles_are_put_together() {
        let p = Picture { file: "/a.jpg".into(), turn: 6, grid: None };
        assert!(filters(&p).starts_with("[0:v:0]transpose=clock,scale=w='min(1024,iw)'"), "{}", filters(&p));
        let grid = Grid { tiles: vec![(0, 0, 0), (1, 512, 0)], width: 1000, height: 500 };
        let p = Picture { turn: 1, grid: Some(grid), ..p };
        assert!(
            filters(&p).starts_with("[0:0][0:1]xstack=inputs=2:layout=0_0|512_0,crop=1000:500:0:0,scale="),
            "{}",
            filters(&p)
        );
        let one = Grid { tiles: vec![(3, 0, 0)], width: 500, height: 400 };
        assert_eq!(whole(&one), "[0:3]crop=500:400:0:0,");
    }

    /// Needs ffmpeg and exiftool, as the encoder does: skipped without them.
    #[test]
    fn a_preview_is_upright_and_at_most_1024_px() {
        let Some(ffmpeg) = super::super::ffmpeg_path().filter(|_| crate::probe::photos::exiftool_available()) else {
            return;
        };
        let dir = crate::testkit::scratch("photo-preview");
        let run = |tool: &Path, args: &[&str]| {
            assert!(crate::cmd::Cmd::new(tool).args(args).output().unwrap().status.success(), "{args:?}");
        };
        let photo = |name: &str, size: &str, turn: &str| {
            let at = dir.join(name);
            let lavfi = format!("color=red:s={size}");
            let file = at.display().to_string();
            run(&ffmpeg, &["-v", "error", "-f", "lavfi", "-i", &lavfi, "-frames:v", "1", "-update", "1", &file]);
            run(Path::new("exiftool"), &["-q", "-n", "-overwrite_original", &format!("-Orientation={turn}"), &file]);
            at
        };
        let size = |src: &Path, files: &str| {
            let out = dir.join("out.jpg");
            let w = Wanted { src, files, out: &out };
            match make(&ffmpeg, &w, |_| true, &AtomicBool::new(false)) {
                ClipEnd::Done(_) => {}
                ClipEnd::Failed(e) => panic!("{e}"),
                _ => panic!("stopped"),
            }
            assert!(!dir.join(".out.jpg.work").exists() && !dir.join(".out.jpg.partial").exists());
            let i = crate::probe::ffprobe(&out);
            (i.width.unwrap(), i.height.unwrap())
        };
        assert_eq!(size(&photo("A.JPG", "3000x2000", "6"), "JPEG"), (683, 1024));
        assert_eq!(size(&photo("B.JPG", "800x600", "1"), "JPEG"), (800, 600), "never enlarged");
        // A RAW is previewed from the picture inside it, turned as the RAW says. This one is a
        // small JPEG by another name, which exiftool reads as it reads a RAW.
        let raw = photo("C.JPG", "64x48", "8");
        let inside = photo("inside.jpg", "2000x1000", "1");
        run(
            Path::new("exiftool"),
            &[
                "-q",
                "-overwrite_original",
                &format!("-ThumbnailImage<={}", inside.display()),
                &raw.display().to_string(),
            ],
        );
        let raw_named = dir.join("C.DNG");
        std::fs::rename(&raw, &raw_named).unwrap();
        assert_eq!(size(&raw_named, "RAW"), (512, 1024));
    }
}
