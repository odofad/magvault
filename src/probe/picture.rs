//! What a preview of a photo is made from (PLAN.md D40): the picture itself, or the largest one
//! inside a RAW file; how it must be turned; and the tiles of a phone's or camera's HEIF, which
//! ffmpeg does not put together by itself.

use super::photos::{kind_rank, EXIFTOOL_MISSING, HEIF, JPEG, RAW};
use super::{ext_lower, ffprobe_path, file_name, stem_lower, FFPROBE_MISSING};
use crate::cmd::Cmd;
use crate::error::{Context, Error, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a tool may take to read one photo.
const TIMEOUT: Duration = Duration::from_secs(120);

/// A picture to scale: where it is, and what must be done to see it upright and whole.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub file: PathBuf,
    /// EXIF's orientation, 1 to 8; 1 is upright.
    pub turn: u8,
    /// The parts it is stored in; none for a whole one.
    pub grid: Option<Grid>,
}

/// The tiles of a HEIF picture: each stream's place, and the size of the whole.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grid {
    pub tiles: Vec<(usize, i64, i64)>,
    pub width: i64,
    pub height: i64,
}

/// The file of a photo that is read for its preview: the JPEG beside a RAW, else its own.
/// `files` is what the photo has (`RAW + JPEG`).
///
/// # Errors
/// The photo's folder cannot be read.
pub fn best_file(photo: &Path, files: &str) -> Result<PathBuf> {
    let own = file_name(&photo.to_string_lossy());
    let paired = files.contains(super::photos::KINDS[JPEG]) && kind_rank(&own) != JPEG;
    let Some(dir) = photo.parent().filter(|_| paired) else { return Ok(photo.to_path_buf()) };
    for e in std::fs::read_dir(dir).ctx("the photo's folder cannot be read")? {
        let name = e.ctx("the photo's folder cannot be read")?.file_name().to_string_lossy().into_owned();
        let jpeg = matches!(ext_lower(&name).as_str(), "jpg" | "jpeg");
        if jpeg && stem_lower(&name) == stem_lower(&own) {
            return Ok(dir.join(name));
        }
    }
    Ok(photo.to_path_buf())
}

/// Find the picture of `photo`. The one inside a RAW is written into the empty folder `into`.
///
/// # Errors
/// exiftool or ffprobe is missing or cannot read the file, or a RAW has no picture inside.
pub fn open(photo: &Path, into: &Path) -> Result<Picture> {
    let kind = kind_rank(&file_name(&photo.to_string_lossy()));
    // Each tag into a file of its own; a `%` in the path would be read as a code.
    let to = format!("{}/%t.%s", into.display().to_string().replace('%', "%%"));
    let mut ask = Cmd::new("exiftool").args(["-q", "-n", "-b", "-W", &to, "-Orientation"]);
    if kind == RAW {
        ask = ask.args(["-JpgFromRaw", "-PreviewImage", "-OtherImage", "-ThumbnailImage"]);
    }
    let said = ask.arg(photo).c_locale().timeout(TIMEOUT).output().map_err(|_| Error::new(EXIFTOOL_MISSING.into()))?;
    if said.timed_out {
        crate::bail!("exiftool did not finish within {} s", TIMEOUT.as_secs());
    }
    let says = into.join("Orientation.txt");
    let turn = if says.is_file() {
        let t = std::fs::read_to_string(says).ctx("what exiftool found cannot be read")?;
        t.trim().parse().ok().filter(|t| (1..=8).contains(t))
    } else {
        None
    };
    let file = if kind == RAW { largest(into)? } else { photo.to_path_buf() };
    let grid = if kind == HEIF { grid_of(photo)? } else { None };
    // A photo that does not say is upright.
    Ok(Picture { file, turn: turn.unwrap_or(1), grid })
}

/// The largest of the pictures taken out of a RAW: cameras keep a full one beside small ones.
fn largest(dir: &Path) -> Result<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;
    for e in std::fs::read_dir(dir).ctx("what exiftool found cannot be read")? {
        let e = e.ctx("what exiftool found cannot be read")?;
        let len = e.metadata().ctx("what exiftool found cannot be read")?.len();
        if ext_lower(&e.file_name().to_string_lossy()) == "jpg" && best.as_ref().is_none_or(|(b, _)| len > *b) {
            best = Some((len, e.path()));
        }
    }
    best.map(|(_, p)| p).ok_or_else(|| Error::new("the RAW file has no picture inside to make a preview of".into()))
}

fn grid_of(photo: &Path) -> Result<Option<Grid>> {
    let bin = ffprobe_path().ok_or_else(|| Error::new(FFPROBE_MISSING.into()))?;
    let out = Cmd::new(bin)
        .args(["-v", "error", "-show_stream_groups"])
        .arg(photo)
        .c_locale()
        .timeout(TIMEOUT)
        .output()
        .ctx("ffprobe")?;
    Ok(parse_grid(&out.stdout_text()))
}

/// The first tile grid ffprobe names: the picture; later ones are its depth or light maps.
fn parse_grid(text: &str) -> Option<Grid> {
    let group = text.split("[STREAM_GROUP]").find(|g| g.contains("type=Tile Grid"))?;
    let (head, tiles) = group.split_once("[SUBCOMPONENT]")?;
    let number = |part: &str, key: &str| -> Option<i64> {
        part.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')?.parse().ok())
    };
    let tiles = tiles
        .split("[SUBCOMPONENT]")
        .map(|t| {
            let at = |k| number(t, k);
            Some((
                usize::try_from(at("stream_index")?).ok()?,
                at("tile_horizontal_offset")?,
                at("tile_vertical_offset")?,
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Grid { tiles, width: number(head, "width")?, height: number(head, "height")? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_grid_of_a_heif_is_its_picture() {
        let group = |n: i64, x: i64| {
            format!(
                "[STREAM_GROUP]\nindex=0\nnb_streams=2\ntype=Tile Grid\n[COMPONENT]\ncoded_width=1024\nwidth={n}\nheight=500\n\
                 [SUBCOMPONENT]\nstream_index=0\ntile_horizontal_offset=0\ntile_vertical_offset=0\n[/SUBCOMPONENT]\n\
                 [SUBCOMPONENT]\nstream_index=1\ntile_horizontal_offset={x}\ntile_vertical_offset=0\n[/SUBCOMPONENT]\n\
                 [/COMPONENT]\n[/STREAM_GROUP]\n"
            )
        };
        let got = parse_grid(&(group(1000, 512) + &group(300, 150))).unwrap();
        assert_eq!(got, Grid { tiles: vec![(0, 0, 0), (1, 512, 0)], width: 1000, height: 500 });
        assert_eq!(parse_grid(""), None, "one whole picture");
    }

    #[test]
    fn a_pair_is_previewed_from_its_jpeg() {
        let dir = crate::testkit::scratch("photo-best");
        for f in ["DSC_1.ARW", "DSC_1.jpg", "DSC_2.ARW", "DSC_2.xmp"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let best = |own: &str, files: &str| best_file(&dir.join(own), files).unwrap();
        assert_eq!(best("DSC_1.ARW", "RAW + JPEG"), dir.join("DSC_1.jpg"));
        assert_eq!(best("DSC_1.ARW", "RAW"), dir.join("DSC_1.ARW"), "the JPEG of that name is another photo");
        assert_eq!(best("DSC_2.ARW", "RAW + JPEG"), dir.join("DSC_2.ARW"));
        assert_eq!(best("DSC_1.jpg", "JPEG"), dir.join("DSC_1.jpg"));
    }

    #[test]
    fn a_raw_without_a_picture_says_so_and_the_largest_one_is_taken() {
        let dir = crate::testkit::scratch("photo-largest");
        std::fs::write(dir.join("Orientation.txt"), b"6").unwrap();
        assert!(largest(&dir).unwrap_err().msg().contains("no picture inside"));
        std::fs::write(dir.join("PreviewImage.jpg"), b"xxx").unwrap();
        std::fs::write(dir.join("OtherImage.jpg"), b"x").unwrap();
        assert_eq!(largest(&dir).unwrap(), dir.join("PreviewImage.jpg"));
    }
}
