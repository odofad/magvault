//! What the photos of a card say of themselves (PLAN.md D30, D40): one run of `exiftool`
//! over all of them, where a clip is read with `ffprobe`. Which files are one photo, and
//! which photos are one burst, is worked out in [`super::classify`].

use super::{ext_lower, file_name, is_photo_path, ProbedFile};
use crate::cmd::{self, Cmd};
use crate::time;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

/// Shown on screen and logged when a card holds photos and exiftool cannot be found.
pub const EXIFTOOL_MISSING: &str = "exiftool not found: photos have no preview, and their times, bursts and camera settings are not read. Install the package (sudo apt install libimage-exiftool-perl)";

/// One photo of a card: a still image, or the RAW and the JPEG of one shot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Photo {
    /// The kinds of its files: `RAW + JPEG`.
    pub files: String,
    /// When it was taken, by the camera's own clock: `2026-11-27T06:41:12`.
    pub taken_at: Option<String>,
    /// The first photo of its burst (an index into the card's clips).
    pub burst: Option<usize>,
    /// `200 mm · 1/2000 s · f/4 · ISO 800 · FE 200-600mm F5.6-6.3 G OSS`.
    pub settings: String,
    /// The camera's own name for its model.
    pub model: String,
}

/// What one photo file says, as exiftool reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exif {
    pub taken_at: Option<String>,
    /// The same moment in milliseconds, for telling photos apart; `fine` when the camera
    /// writes parts of a second.
    pub millis: Option<i64>,
    pub fine: bool,
    /// As the photo is shown: a turned one has its width and height changed over.
    pub size: Option<(i64, i64)>,
    pub model: String,
    pub burst_id: String,
    /// Its place in the camera's run of shots; 0 or nothing for a single one.
    pub sequence: Option<i64>,
    pub settings: String,
}

/// What is asked of exiftool, in the order of the columns it answers with.
const TAGS: [&str; 15] = [
    "-Directory",
    "-FileName",
    "-DateTimeOriginal",
    "-SubSecTimeOriginal",
    "-ImageSize",
    "-Orientation",
    "-Model",
    "-BurstUUID",
    "-BurstID",
    "-SequenceNumber",
    "-FocalLength",
    "-ExposureTime",
    "-FNumber",
    "-ISO",
    "-LensModel",
];

/// How long exiftool may take: a fixed part, and this much more for each photo.
const TIMEOUT: Duration = Duration::from_secs(120);
const TIMEOUT_EACH: Duration = Duration::from_secs(1);

pub fn exiftool_available() -> bool {
    Cmd::new("exiftool").arg("-ver").timeout(cmd::QUICK).output().is_ok_and(|o| o.status.success())
}

/// The kind of a still image, as a person calls it; the first is the photo's own file when
/// a shot has several.
pub(super) const KINDS: [&str; 4] = ["RAW", "HEIF", "TIFF", "JPEG"];
pub(super) const RAW: usize = 0;
pub(super) const HEIF: usize = 1;
const TIFF: usize = 2;
pub(super) const JPEG: usize = 3;

/// The place of a file's kind in [`KINDS`].
pub(super) fn kind_rank(rel: &str) -> usize {
    match ext_lower(&file_name(rel)).as_str() {
        "jpg" | "jpeg" => JPEG,
        "tif" | "tiff" => TIFF,
        "heic" | "heif" | "hif" => HEIF,
        _ => RAW,
    }
}

/// `RAW + JPEG` for the files of one photo, given by their ranks in order.
pub(super) fn kinds_label(ranks: &[usize]) -> String {
    ranks.iter().map(|r| KINDS[*r]).collect::<Vec<_>>().join(" + ")
}

/// Read every photo among `files`, by relative path. A photo that says nothing is not in the
/// answer, nor is any when exiftool is missing: it is a photo all the same.
pub fn read(files: &[ProbedFile]) -> HashMap<String, Exif> {
    let photos: Vec<&ProbedFile> = files.iter().filter(|f| is_photo_path(&f.rel) && f.abs.is_file()).collect();
    if photos.is_empty() {
        return HashMap::new();
    }
    let list: String = photos.iter().map(|f| format!("{}\n", f.abs.display())).collect();
    let out = Cmd::new("exiftool")
        .args(["-T", "-n", "-q", "-charset", "filename=utf8"])
        .args(TAGS)
        .args(["-@", "-"])
        .stdin_bytes(list)
        .c_locale()
        .timeout(TIMEOUT + TIMEOUT_EACH * photos.len() as u32)
        .output();
    let text = match out {
        // It exits with an error when one file cannot be read; the others are in the answer.
        Ok(o) => o.stdout_text(),
        Err(e) => {
            crate::log::dbg("ingest", &format!("exiftool: {e}"));
            return HashMap::new();
        }
    };
    let by_path: HashMap<&Path, &str> = photos.iter().map(|f| (f.abs.as_path(), f.rel.as_str())).collect();
    text.lines()
        .filter_map(|line| {
            let (path, exif) = parse_row(line)?;
            Some((by_path.get(path.as_path())?.to_string(), exif))
        })
        .collect()
}

/// One row of exiftool's table: the file and what it says. `-` stands for a tag that is not
/// there.
fn parse_row(line: &str) -> Option<(std::path::PathBuf, Exif)> {
    let mut row = line.split('\t').map(|v| if v == "-" { "" } else { v.trim() });
    let v: [&str; TAGS.len()] = std::array::from_fn(|_| row.next().unwrap_or(""));
    let [dir, name, taken, part, size, turn, model, uuid, burst, sequence, focal, shutter, aperture, iso, lens] = v;
    if name.is_empty() {
        return None;
    }
    let taken_at = camera_time(taken);
    let secs = taken_at.as_deref().and_then(|t| time::parse_iso(&format!("{t}Z")));
    let turned = matches!(turn, "5" | "6" | "7" | "8");
    let exif = Exif {
        millis: secs.map(|s| s * 1000 + thousandths(part)),
        fine: !part.is_empty(),
        taken_at,
        size: size.split_once(' ').and_then(|(w, h)| {
            let (w, h) = (w.parse().ok()?, h.parse().ok()?);
            Some(if turned { (h, w) } else { (w, h) })
        }),
        model: crate::camera_meta::normalise(model),
        burst_id: if uuid.is_empty() { burst } else { uuid }.to_string(),
        sequence: sequence.parse().ok(),
        settings: settings([focal, shutter, aperture, iso, lens]),
    };
    Some((Path::new(dir).join(name), exif))
}

/// EXIF's `2026:11:27 06:41:12` as `2026-11-27T06:41:12`; `None` for a clock never set
/// (`0000:00:00 00:00:00`).
fn camera_time(v: &str) -> Option<String> {
    let (day, clock) = v.get(..19)?.split_once(' ')?;
    let iso = format!("{}T{clock}", day.replace(':', "-"));
    time::parse_iso(&format!("{iso}Z")).filter(|_| !day.starts_with("0000")).map(|_| iso)
}

/// EXIF's part of a second (`87` is 0.87) in thousandths.
fn thousandths(part: &str) -> i64 {
    let digits: String = part.chars().take_while(char::is_ascii_digit).chain("000".chars()).take(3).collect();
    digits.parse().unwrap_or(0)
}

/// The camera settings in one line, what matters most first; what the camera does not say is
/// left out.
fn settings([focal, shutter, aperture, iso, lens]: [&str; 5]) -> String {
    let number = |v: &str| v.parse::<f64>().ok().filter(|n| *n > 0.0);
    let short = |n: f64| format!("{n:.1}").trim_end_matches(".0").to_string();
    let shutter = number(shutter).map(|s| match s {
        s if s < 0.3 => format!("1/{} s", (1.0 / s).round()),
        s => format!("{} s", short(s)),
    });
    let parts = [
        number(focal).map(|n| format!("{} mm", short(n))),
        shutter,
        number(aperture).map(|n| format!("f/{}", short(n))),
        number(iso).map(|n| format!("ISO {}", n.round())),
        Some(lens.to_string()).filter(|l| !l.is_empty()),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// Whether `b`, the next photo on the card, belongs to the burst `a` is in (D40): the camera
/// says so, or they were taken less than a second apart. A clock without parts of a second
/// cannot tell the last from up to two seconds: the camera's own count then decides, where
/// it has one.
pub(super) fn same_burst(a: &Exif, b: &Exif) -> bool {
    if !a.burst_id.is_empty() || !b.burst_id.is_empty() {
        return a.burst_id == b.burst_id;
    }
    let (Some(from), Some(to)) = (a.millis, b.millis) else { return false };
    let gap = to - from;
    if a.model != b.model || gap < 0 {
        return false;
    }
    if a.fine && b.fine {
        return gap < 1000;
    }
    match (a.sequence, b.sequence) {
        (Some(x), Some(y)) if gap == 1000 => x > 0 && y == x + 1,
        _ => gap <= 1000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str = "/card/DCIM/100MSDCF\tDSC_0142.ARW\t2026:11:27 06:41:12\t87\t6000 4000\t8\tILCE-7M3\t-\t-\t3\t200\t0.0005\t4\t800\tFE 200-600mm F5.6-6.3 G OSS";

    #[test]
    fn a_row_of_exiftool_is_read_and_a_turned_photo_is_as_it_is_shown() {
        let (path, e) = parse_row(ROW).unwrap();
        assert_eq!(path, Path::new("/card/DCIM/100MSDCF/DSC_0142.ARW"));
        assert_eq!(e.taken_at.as_deref(), Some("2026-11-27T06:41:12"));
        assert_eq!((e.millis.map(|m| m % 1000), e.fine), (Some(870), true));
        assert_eq!((e.size, e.sequence, e.model.as_str()), (Some((4000, 6000)), Some(3), "ILCE-7M3"));
        assert_eq!(e.settings, "200 mm · 1/2000 s · f/4 · ISO 800 · FE 200-600mm F5.6-6.3 G OSS");
    }

    #[test]
    fn a_photo_that_says_little_is_read_for_what_it_says() {
        let (_, e) =
            parse_row("/card/DCIM\tA.JPG\t0000:00:00 00:00:00\t-\t640 480\t-\t-\t-\t-\t-\t-\t2.5\t-\t-\t-").unwrap();
        let want = Exif { size: Some((640, 480)), settings: "2.5 s".into(), ..Exif::default() };
        assert_eq!(e, want);
        assert_eq!(parse_row(""), None);
    }

    #[test]
    fn a_burst_is_what_the_camera_says_or_less_than_a_second_apart() {
        let at = |ms: i64, fine| Exif { millis: Some(ms), fine, ..Exif::default() };
        assert!(same_burst(&at(1000, true), &at(1990, true)));
        assert!(!same_burst(&at(1000, true), &at(2000, true)));
        assert!(!same_burst(&at(2000, true), &at(1000, true)), "the clock went back");
        assert!(same_burst(&at(1000, false), &at(2000, false)), "whole seconds, no count to ask");
        let n = |ms, n| Exif { sequence: Some(n), ..at(ms, false) };
        assert!(same_burst(&n(1000, 3), &n(2000, 4)));
        assert!(!same_burst(&n(1000, 0), &n(2000, 0)), "two single shots");
        let id = |ms, id: &str| Exif { burst_id: id.into(), ..at(ms, true) };
        assert!(same_burst(&id(0, "x"), &id(5000, "x")));
        assert!(!same_burst(&id(0, "x"), &id(100, "")), "the burst ended");
        assert!(!same_burst(&Exif::default(), &Exif::default()), "no time, no burst");
    }
}
