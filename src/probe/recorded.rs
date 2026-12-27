//! The rate a clip was recorded at, where the camera says it (PLAN.md D39: slow motion is
//! worked out, not ticked). Sony cameras write it beside the clip (`C0001M01.XML`:
//! `captureFps="100p" formatFps="25p"`); a clip with no such file has none, and is slow
//! motion only when the logger says so.

use std::path::Path;

/// A sidecar bigger than this is not read: Sony's are a few kilobytes.
const SIDECAR_MAX: u64 = 1 << 20;

/// The recorded rate in a Sony sidecar, as a clip's `fps` is stored (`100/1`; `25/1i` for
/// fifty fields a second). `None`: the file does not say, or cannot be read. A best-effort
/// fact: an ingest never stops for it.
pub fn of_sidecar(xml: &Path) -> Option<String> {
    text(xml).ok().flatten().and_then(|t| capture_fps(&t))
}

/// A sidecar's text; `None` when it is too big to be one.
///
/// # Errors
/// It cannot be read.
pub fn text(xml: &Path) -> std::io::Result<Option<String>> {
    if std::fs::metadata(xml)?.len() > SIDECAR_MAX {
        return Ok(None);
    }
    std::fs::read(xml).map(|b| Some(String::from_utf8_lossy(&b).into_owned()))
}

/// Whether a file is such a sidecar, by its name.
pub fn is_sidecar(rel: &str) -> bool {
    super::ext_lower(rel) == "xml"
}

fn capture_fps(xml: &str) -> Option<String> {
    let (_, rest) = xml.split_once("captureFps=\"")?;
    let (rate, _) = rest.split_once('"')?;
    let shot = rate.trim().to_lowercase();
    let interlaced = shot.ends_with('i');
    let n: f64 = shot.trim_end_matches(['p', 'i']).parse().ok()?;
    if !(1.0..=2000.0).contains(&n) {
        return None;
    }
    let frames = if interlaced { n / 2.0 } else { n };
    // 59.94, 23.98 and their kin are thousandths under a whole rate.
    let whole = frames.round();
    let rate = if (whole - frames).abs() < 0.001 {
        format!("{whole:.0}/1")
    } else if (whole / 1.001 - frames).abs() < 0.01 {
        format!("{:.0}/1001", whole * 1000.0)
    } else {
        return None;
    };
    Some(if interlaced { format!("{rate}i") } else { rate })
}

/// Whether a clip plays slower than it was recorded; `None` when a rate is not known.
pub fn slowed(recorded: Option<&str>, playback: Option<&str>) -> Option<bool> {
    let frames = |r: &str| {
        let r = r.trim_end_matches('i');
        super::fraction(r).or_else(|| r.parse().ok()).filter(|n: &f64| *n > 0.0)
    };
    Some(frames(recorded?)? > frames(playback?)? * 1.02)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sony_sidecar_says_the_recorded_rate() {
        let xml = |v: &str| format!("<VideoFrame videoCodec=\"AVC\" captureFps=\"{v}\" formatFps=\"25p\"/>");
        for (said, rate) in
            [("100p", "100/1"), ("25p", "25/1"), ("50i", "25/1i"), ("119.88p", "120000/1001"), ("23.98p", "24000/1001")]
        {
            assert_eq!(capture_fps(&xml(said)).as_deref(), Some(rate), "{said}");
        }
        for bad in ["", "fast", "0p", "33.3p"] {
            assert_eq!(capture_fps(&xml(bad)), None, "{bad:?}");
        }
        assert_eq!(capture_fps("<NonRealTimeMeta/>"), None);
        assert_eq!(of_sidecar(Path::new("/no/such/file.XML")), None);
        assert!(is_sidecar("CLIP/C0001M01.XML") && !is_sidecar("CLIP/C0001R01.BIM"));
    }

    #[test]
    fn a_clip_is_slowed_when_it_plays_below_its_recorded_rate() {
        assert_eq!(slowed(Some("100/1"), Some("25/1")), Some(true));
        assert_eq!(slowed(Some("25/1i"), Some("25/1i")), Some(false));
        assert_eq!(slowed(Some("24000/1001"), Some("24/1")), Some(false));
        assert_eq!(slowed(Some("60000/1001"), Some("60")), Some(false), "a rounded rate is no slow motion");
        assert_eq!((slowed(None, Some("25/1")), slowed(Some("50/1"), None)), (None, None));
    }
}
