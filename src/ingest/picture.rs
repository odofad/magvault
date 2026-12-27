//! The file format, gamma and gamut of a card (PLAN.md D63): facts where the card or its
//! camera's profile settles them, a question only where neither does. Sony cameras write
//! gamma and gamut beside each clip (`CaptureGammaEquation`, `CaptureColorPrimaries`); the
//! format follows from the clips' own files.

use crate::probe::{MediaInfo, Probe, Role};
use crate::profiles::CameraProfile;
use std::collections::BTreeSet;

/// How a value is known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Known {
    /// By a person.
    Given,
    Card,
    /// The camera has only this one.
    Profile,
    /// The profile's default: a person should look.
    #[default]
    Guess,
}

impl Known {
    /// Behind a value on the command line.
    pub fn note(self) -> &'static str {
        match self {
            Known::Given | Known::Profile => "",
            Known::Card => "  (from the card)",
            Known::Guess => "  (guessed)",
        }
    }

    /// Nobody needs to be asked.
    pub fn is_fact(self) -> bool {
        matches!(self, Known::Card | Known::Profile)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    pub value: String,
    pub known: Known,
}

/// What the clips of a card say about their picture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardSays {
    gamma: BTreeSet<String>,
    gamut: BTreeSet<String>,
    clips: BTreeSet<Kind>,
    /// A sidecar could not be read: what the others say is no fact.
    unread: bool,
}

/// What a file format is told by.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Kind {
    ext: String,
    codec: String,
    /// `None`: not read (no ffprobe).
    uhd: Option<bool>,
}

/// What the card's sidecars and clips say. A sidecar that cannot be read leaves gamma and
/// gamut a guess: a person looks.
pub fn read(p: &Probe) -> CardSays {
    let mut out = CardSays::default();
    for f in p.files.iter().filter(|f| f.role == Role::Sidecar && crate::probe::recorded::is_sidecar(&f.rel)) {
        let text = crate::probe::recorded::text(&f.abs);
        out.unread |= text.is_err();
        let Ok(Some(xml)) = text else { continue };
        out.gamma.extend(item(&xml, "CaptureGammaEquation").map(gamma_name));
        out.gamut.extend(item(&xml, "CaptureColorPrimaries").map(gamut_name));
    }
    out.clips = p.clips.iter().filter(|c| c.photo.is_none()).map(|c| Kind::of(&p.files[c.file].rel, &c.info)).collect();
    out
}

/// `<Item name="CaptureGammaEquation" value="s-log3-cine"/>`: the value.
fn item<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = xml.split_once(&format!("name=\"{name}\""))?;
    let (tag, _) = rest.split_once('>')?;
    let (_, v) = tag.split_once("value=\"")?;
    v.split_once('"').map(|(v, _)| v)
}

/// Sony's word as the camera profiles spell it. One not known here stays as it is, so it
/// matches no profile and is asked about.
fn gamma_name(said: &str) -> String {
    match said.to_lowercase().as_str() {
        "s-log3" | "s-log3-cine" => "S-Log3",
        "s-log2" => "S-Log2",
        "s-cinetone" => "S-Cinetone",
        "rec709" | "nxcam-std" => "Rec.709",
        _ => said,
    }
    .to_string()
}

fn gamut_name(said: &str) -> String {
    match said.to_lowercase().as_str() {
        "s-gamut3-cine" => "S-Gamut3.Cine",
        "s-gamut3" => "S-Gamut3",
        "s-gamut" => "S-Gamut",
        "rec709" => "Rec.709",
        _ => said,
    }
    .to_string()
}

impl Kind {
    fn of(rel: &str, info: &MediaInfo) -> Kind {
        let ext = rel.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
        Kind { ext, codec: info.codec.clone().unwrap_or_default(), uhd: info.height.map(|h| h >= 2160) }
    }

    /// Whether a clip can be of the format, by the profiles' names for them.
    fn fits(&self, format: &str) -> bool {
        let (name, size) = match format.rsplit_once(' ') {
            Some((n, "4K" | "QFHD")) => (n, Some(true)),
            Some((n, "HD")) => (n, Some(false)),
            _ => (format, None),
        };
        let file = match name {
            "AVCHD" => matches!(self.ext.as_str(), "mts" | "m2ts"),
            "P2" | "XAVC" => self.ext == "mxf",
            "XAVC S" => self.ext == "mp4" && self.codec != "hevc",
            "XAVC HS" => self.ext == "mp4" && self.codec != "h264",
            "MP4" => self.ext == "mp4",
            "MOV" => self.ext == "mov",
            "ProRes RAW" => self.ext == "mov",
            // A format this does not know can be anything.
            _ => true,
        };
        file && (size.is_none() || self.uhd.is_none() || size == self.uhd)
    }
}

impl CardSays {
    pub fn format(&self, cam: &CameraProfile) -> Settled {
        let fit: BTreeSet<String> = if self.clips.is_empty() {
            BTreeSet::new()
        } else {
            cam.file_formats.iter().filter(|f| self.clips.iter().all(|c| c.fits(f))).cloned().collect()
        };
        settle(&fit, &cam.file_formats, &cam.default_format)
    }

    pub fn gamma(&self, cam: &CameraProfile) -> Settled {
        self.as_read(settle(&self.gamma, &cam.gamma, &cam.default_gamma))
    }

    pub fn gamut(&self, cam: &CameraProfile) -> Settled {
        self.as_read(settle(&self.gamut, &cam.gamut, &cam.default_gamut))
    }

    /// `s`, but a guess where a sidecar could not be read.
    fn as_read(&self, s: Settled) -> Settled {
        Settled { known: if self.unread { Known::Guess } else { s.known }, ..s }
    }
}

/// `said` by the card, when it says one thing that the camera offers.
fn settle(said: &BTreeSet<String>, offered: &[String], default: &str) -> Settled {
    let one = said.first().filter(|_| said.len() == 1);
    match (one.filter(|v| offered.contains(v)), offered) {
        (Some(v), _) => Settled { value: v.clone(), known: Known::Card },
        // The card says something else than the only one there is: not a fact.
        (None, [only]) if said.is_empty() => Settled { value: only.clone(), known: Known::Profile },
        _ => Settled { value: default.to_string(), known: Known::Guess },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam(id: &str) -> CameraProfile {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("share/cameras");
        crate::profiles::load_cameras(&dir).profiles.into_iter().find(|c| c.id == id).unwrap()
    }

    fn says(gamma: &[&str], gamut: &[&str], clips: &[(&str, &str, i64)]) -> CardSays {
        let info = |codec: &str, h: i64| MediaInfo { codec: Some(codec.into()), height: Some(h), ..Default::default() };
        CardSays {
            gamma: gamma.iter().map(|g| gamma_name(g)).collect(),
            gamut: gamut.iter().map(|g| gamut_name(g)).collect(),
            clips: clips.iter().map(|(rel, codec, h)| Kind::of(rel, &info(codec, *h))).collect(),
            unread: false,
        }
    }

    fn is(s: Settled, value: &str, known: Known) {
        assert_eq!(s, Settled { value: value.into(), known });
    }

    #[test]
    fn an_a7iii_card_in_s_log3_is_not_taken_for_rec709() {
        let xml = r#"<Group name="CameraUnitMetadataSet"><Item name="CaptureGammaEquation" value="s-log3-cine"/>
            <Item name="CaptureColorPrimaries" value="s-gamut3-cine"/></Group>"#;
        assert_eq!(item(xml, "CaptureGammaEquation"), Some("s-log3-cine"));
        assert_eq!(item(xml, "CodingEquations"), None);
        let (c, a7) =
            (says(&["s-log3-cine"], &["s-gamut3-cine"], &[("C0001.MP4", "h264", 1080)]), cam("sony-ilce-7m3"));
        is(c.gamma(&a7), "S-Log3", Known::Card);
        is(c.gamut(&a7), "S-Gamut3.Cine", Known::Card);
        is(c.format(&a7), "XAVC S HD", Known::Card);
    }

    #[test]
    fn what_neither_card_nor_profile_settles_is_a_guess() {
        let fs7 = cam("sony-pxw-fs7");
        let c = says(&[], &[], &[("A001C001.MXF", "h264", 2160)]);
        is(c.gamma(&fs7), "Rec.709", Known::Guess);
        is(c.format(&fs7), "XAVC", Known::Card);
        is(says(&["s-log3", "rec709"], &[], &[]).gamma(&fs7), "Rec.709", Known::Guess);
        is(says(&["s-log2"], &[], &[]).gamma(&fs7), "Rec.709", Known::Guess);
        is(CardSays::default().format(&fs7), "XAVC", Known::Profile);
        // Clips of two sizes: no one format has both.
        let fs5 = says(&["nxcam-std"], &["rec709"], &[("a.MXF", "h264", 2160), ("b.MXF", "h264", 1080)]);
        is(fs5.format(&cam("sony-pxw-fs5")), "XAVC HD", Known::Guess);
        is(fs5.gamma(&cam("sony-pxw-fs5")), "Rec.709", Known::Card);
        // A camera with one gamma whose card says another.
        is(says(&["s-log3"], &[], &[]).gamma(&cam("generic-avchd")), "Rec.709", Known::Guess);
    }

    #[test]
    fn a_sidecar_that_cannot_be_read_leaves_a_guess() {
        let one = cam("generic-avchd");
        is(CardSays::default().gamma(&one), "Rec.709", Known::Profile);
        let mut c = CardSays { unread: true, ..CardSays::default() };
        is(c.gamma(&one), "Rec.709", Known::Guess);
        // Another sidecar was read: its word is offered, and a person looks.
        c.gamma.insert("S-Log3".into());
        is(c.gamma(&cam("sony-ilce-7m3")), "S-Log3", Known::Guess);
    }

    #[test]
    fn the_format_follows_from_the_clips_files() {
        let a7s = cam("sony-a7siii");
        for (rel, codec, want) in
            [("a.mov", "prores_raw", "ProRes RAW"), ("a.MP4", "h264", "XAVC S"), ("a.MP4", "hevc", "XAVC HS")]
        {
            is(says(&[], &[], &[(rel, codec, 2160)]).format(&a7s), want, Known::Card);
        }
        is(says(&[], &[], &[("00001.MTS", "h264", 1080)]).format(&cam("sony-fdr-ax33")), "AVCHD", Known::Card);
        // XAVC S HD or MP4: the file does not say.
        is(says(&[], &[], &[("a.MP4", "h264", 1080)]).format(&cam("sony-fdr-ax33")), "XAVC S 4K", Known::Guess);
    }
}
