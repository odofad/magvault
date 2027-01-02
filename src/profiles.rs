//! Camera (`.cam`) and encoder (`.enc`) profiles. Files are the source of truth; they
//! are parsed into memory (no table, tech spec M13). Rules from PLAN.md
//! "`.cam` file schema (locked)" and "Encoder profiles".

use crate::textfile::{parse_config, split_list, versioned};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct CameraProfile {
    pub id: String,
    pub name: String,
    /// `short_name:` (PLAN.md D3), the camera in a mag's display name (`FX6`, `A7SIII`);
    /// the `id` when the file has none.
    pub short_name: String,
    /// `vendor` key (Detection); lets a recognised card layout (Sony, Canon, …) name the
    /// camera when only one profile has that vendor.
    pub vendor: String,
    /// `model` key: the model string(s) the camera writes in its metadata (comma list for
    /// spellings, e.g. `AG-CX350, CX350`). Matched against live-media model hints.
    pub models: Vec<String>,
    /// `card_layout` folders; nested paths such as `PRIVATE/M4ROOT` allowed.
    pub card_layout: Vec<String>,
    pub filename_pattern: Vec<String>,
    pub file_formats: Vec<String>,
    pub default_format: String,
    pub gamma: Vec<String>,
    pub default_gamma: String,
    pub gamut: Vec<String>,
    pub default_gamut: String,
}

#[derive(Debug, Clone)]
pub struct EncoderProfile {
    pub id: String,
    pub name: String,
    pub kind: String, // 320p | hq | custom
    /// ffmpeg video encoder; a proxy's is one of `PROXY_CODECS`.
    pub codec: String,
    /// Output height; None = "source" (no resize). Width keeps the aspect, rounded to even.
    pub height: Option<u32>,
    pub rate: RateControl,
    /// libx264 / libx265 only.
    pub preset: Option<String>,
    pub audio_codec: String,
    pub audio_bitrate: Option<String>,
    /// `mp4` (default), or for a file for people another of `CONTAINERS`.
    pub container: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RateControl {
    Crf(u32),
    Bitrate(String),
    /// VAAPI constant quality (`-rc_mode CQP -qp N`).
    Qp(u32),
    /// The encoder's own choice, as ProRes makes it. Files for people only.
    Own,
}

impl EncoderProfile {
    /// Encodes on the GPU (VAAPI): decoded there too where the card can, else on the CPU and
    /// uploaded (`hwupload`); scaled with `scale_vaapi`.
    pub fn vaapi(&self) -> bool {
        self.codec.ends_with("_vaapi")
    }
    /// It makes the proxies of mags, which is what the archive plays and registers (PLAN.md
    /// D82).
    pub fn library(&self) -> bool {
        self.kind == LIBRARY
    }
    /// Its pictures are H.264 or H.265: always encoded as 8-bit 4:2:0, whatever the source.
    /// Another encoder takes the format that suits it and the source (ProRes: 10-bit 4:2:2).
    pub fn eight_bit(&self) -> bool {
        self.vaapi() || matches!(self.codec.as_str(), "libx264" | "libx265")
    }
    /// "H.264 · 320p · qp 26" for screens.
    pub fn summary(&self) -> String {
        let h = self.height.map(|h| format!("{h}p")).unwrap_or_else(|| "source size".into());
        let r = match &self.rate {
            RateControl::Crf(n) => format!("crf {n}"),
            RateControl::Bitrate(b) => format!("{b}b/s"),
            RateControl::Qp(n) => format!("qp {n}"),
            RateControl::Own => "the encoder's own quality".into(),
        };
        format!("{} · {h} · {r} · {}", self.codec, self.container)
    }
}

pub struct Loaded<T> {
    pub profiles: Vec<T>,
    pub invalid: Vec<(PathBuf, String)>,
}

impl<T> Loaded<T> {
    /// `: <reason>` when the profile's file is there and was refused, else nothing.
    pub fn why_refused(&self, id: &str) -> String {
        self.invalid.iter().find(|(f, _)| stem(f) == id).map(|(_, why)| format!(": {why}")).unwrap_or_default()
    }
}

fn files_with_ext(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == ext) && p.is_file())
            .collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A camera's `short_name:`: letters, digits and `-`, a letter or digit first, at most 12, so
/// it fits a mag folder name whole (PLAN.md D37; owner, 21 December 2026).
pub fn valid_short_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= crate::shared::rules::FOLDER_CAMERA_MAX
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
}

pub fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// Version lines (rulebook §17) of `.cam` and `.enc` files, on their first line (every
/// shipped file has it). Readers also accept a file without it: profiles installed or
/// written before Wave 6.
pub const CAMERA_FORMAT: &str = "magvault-camera/1";
pub const ENCODER_FORMAT: &str = "magvault-encoder/1";

pub fn parse_camera(path: &Path, text: &str) -> Result<CameraProfile, String> {
    let text = versioned(text, CAMERA_FORMAT)?;
    let kv: BTreeMap<String, String> = parse_config(text).into_iter().collect();
    let get = |k: &str| kv.get(k).cloned().unwrap_or_default();
    let req = ["name", "id", "file_formats", "default_format", "gamma", "default_gamma", "gamut", "default_gamut"];
    let missing: Vec<&str> = req.iter().copied().filter(|k| get(k).is_empty()).collect();
    if !missing.is_empty() {
        return Err(format!("missing required keys: {}", missing.join(", ")));
    }
    let id = get("id");
    if !valid_id(&id) {
        return Err(format!("id {id:?} must be lowercase letters, digits and '-'"));
    }
    if id != stem(path) {
        return Err(format!("id {id:?} does not match file name {:?}", path.file_name().unwrap_or_default()));
    }
    let short_name = match get("short_name") {
        s if s.is_empty() => id.clone(),
        s if valid_short_name(&s) => s,
        s => {
            return Err(format!(
                "short_name {s:?} must be letters, digits and '-', at most {}",
                crate::shared::rules::FOLDER_CAMERA_MAX
            ))
        }
    };
    let p = CameraProfile {
        id,
        name: get("name"),
        short_name,
        vendor: get("vendor"),
        models: split_list(&get("model")),
        card_layout: split_list(&get("card_layout")),
        filename_pattern: split_list(&get("filename_pattern")),
        file_formats: split_list(&get("file_formats")),
        default_format: get("default_format"),
        gamma: split_list(&get("gamma")),
        default_gamma: get("default_gamma"),
        gamut: split_list(&get("gamut")),
        default_gamut: get("default_gamut"),
    };
    for (what, list, def) in [
        ("default_format", &p.file_formats, &p.default_format),
        ("default_gamma", &p.gamma, &p.default_gamma),
        ("default_gamut", &p.gamut, &p.default_gamut),
    ] {
        if !list.contains(def) {
            return Err(format!("{what} {def:?} is not in its list"));
        }
    }
    for v in p.file_formats.iter().chain(&p.gamma).chain(&p.gamut).chain([&p.name]) {
        if v.contains('|') || v.chars().any(char::is_control) {
            return Err(format!("value {v:?} contains '|' or a control character"));
        }
    }
    Ok(p)
}

/// `type:` of the profiles that make every mag's 320p proxies.
const LIBRARY: &str = "320p";
/// `type:` of a file for people, such as ProRes for an edit: any encoder of the installed
/// ffmpeg. It stays in `custom_encode/` and is never registered, fetched or played as a proxy.
pub const FOR_PEOPLE: &str = "custom";

/// A profile of this `type:` makes proxies: files that Magvault and MagPlay play.
pub fn is_proxy(kind: &str) -> bool {
    [LIBRARY, "hq"].contains(&kind)
}

/// Why a proxy profile of another format is refused (PLAN.md D82).
pub const PROXY_LOCK: &str = "A proxy is always H.264, 8-bit. For another format, make it a file for people.";
/// The encoders of a proxy: H.264 on the CPU and on the card. With the 8-bit 4:2:0 that both
/// convert to, a player has one kind of picture to decode and no more.
const PROXY_CODECS: [&str; 2] = ["libx264", "h264_vaapi"];
const CONTAINERS: [&str; 5] = ["mp4", "mov", "mkv", "mxf", "webm"];

/// Refuses a proxy that would not come out as 8-bit 4:2:0 H.264 with AAC sound in MP4.
fn check_proxy(p: &EncoderProfile) -> Result<(), String> {
    if !PROXY_CODECS.contains(&p.codec.as_str()) || p.audio_codec != "aac" || p.container != "mp4" {
        return Err(PROXY_LOCK.into());
    }
    match p.rate {
        // At crf 0 x264 leaves the usual H.264 profiles for one that few players decode.
        RateControl::Crf(n) if !(1..=51).contains(&n) => Err(format!("crf {n} must be 1 to 51")),
        RateControl::Own => Err("missing required keys: rate_control".into()),
        _ => Ok(()),
    }
}

/// The `rate_control` of a profile and its value.
fn rate_control(get: &dyn Fn(&str) -> String) -> Result<RateControl, String> {
    let num = |k: &str| get(k).parse::<u32>().map_err(|_| format!("{k} {:?} must be a whole number", get(k)));
    match get("rate_control").as_str() {
        "" => Ok(RateControl::Own),
        "crf" if !get("crf").is_empty() => Ok(RateControl::Crf(num("crf")?)),
        "bitrate" if !get("bitrate").is_empty() => Ok(RateControl::Bitrate(get("bitrate"))),
        "qp" if !get("qp").is_empty() => Ok(RateControl::Qp(num("qp")?)),
        "crf" | "bitrate" | "qp" => Err("rate_control needs its matching crf, bitrate or qp value".into()),
        other => Err(format!("rate_control {other:?} must be crf, bitrate or qp")),
    }
}

pub fn parse_encoder(path: &Path, text: &str) -> Result<EncoderProfile, String> {
    let text = versioned(text, ENCODER_FORMAT)?;
    let kv: BTreeMap<String, String> = parse_config(text).into_iter().collect();
    let get = |k: &str| kv.get(k).cloned().unwrap_or_default();
    let missing: Vec<&str> =
        ["name", "id", "type", "codec", "height", "audio_codec"].into_iter().filter(|k| get(k).is_empty()).collect();
    if !missing.is_empty() {
        return Err(format!("missing required keys: {}", missing.join(", ")));
    }
    let id = get("id");
    if !valid_id(&id) {
        return Err(format!("id {id:?} must be lowercase letters, digits and '-'"));
    }
    if id != stem(path) {
        return Err(format!("id {id:?} does not match file name {:?}", path.file_name().unwrap_or_default()));
    }
    let kind = get("type");
    if !is_proxy(&kind) && kind != FOR_PEOPLE {
        return Err(format!("type {kind:?} must be 320p, hq or custom"));
    }
    let height = get("height");
    if height != "source" && height.parse::<u32>().map_or(true, |h| h == 0) {
        return Err(format!("height {height:?} must be a positive integer or 'source'"));
    }
    let rate = rate_control(&get)?;
    let codec = get("codec");
    // PLAN.md "Encoder profiles": crf and preset are for libx264 (and libx265); a VAAPI
    // profile has its own rate control (qp or bitrate).
    if codec.ends_with("_vaapi") {
        if !get("crf").is_empty() || !get("preset").is_empty() || matches!(rate, RateControl::Crf(_)) {
            return Err(format!(
                "{codec} is a VAAPI encoder: crf and preset are not used; use rate_control: qp (or bitrate)"
            ));
        }
    } else if matches!(rate, RateControl::Qp(_)) {
        return Err(format!("rate_control: qp is for VAAPI encoders (h264_vaapi); {codec} uses crf or bitrate"));
    }
    for (k, v) in [
        ("codec", &codec),
        ("audio_codec", &get("audio_codec")),
        ("audio_bitrate", &get("audio_bitrate")),
        ("preset", &get("preset")),
        ("bitrate", &get("bitrate")),
    ] {
        if !v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.') {
            return Err(format!("{k} {v:?} must be letters, digits, '_', '-' or '.'"));
        }
    }
    let container = match get("container").as_str() {
        "" | "mp4" => "mp4".to_string(),
        c if CONTAINERS.contains(&c) => c.to_string(),
        other => return Err(format!("container {other:?} must be one of {}", CONTAINERS.join(", "))),
    };
    let p = EncoderProfile {
        id,
        name: get("name"),
        kind,
        codec,
        height: height.parse::<u32>().ok(),
        rate,
        preset: Some(get("preset")).filter(|p| !p.is_empty()),
        audio_codec: get("audio_codec"),
        audio_bitrate: Some(get("audio_bitrate")).filter(|b| !b.is_empty()),
        container,
    };
    if is_proxy(&p.kind) {
        check_proxy(&p)?;
    }
    Ok(p)
}

pub fn load_cameras(dir: &Path) -> Loaded<CameraProfile> {
    load(dir, "cam", parse_camera)
}

pub fn load_encoders(dir: &Path) -> Loaded<EncoderProfile> {
    load(dir, "enc", parse_encoder)
}

fn load<T>(dir: &Path, ext: &str, parse: fn(&Path, &str) -> Result<T, String>) -> Loaded<T> {
    let mut profiles = Vec::new();
    let mut invalid = Vec::new();
    for f in files_with_ext(dir, ext) {
        match std::fs::read_to_string(&f) {
            Ok(text) => match parse(&f, &text) {
                Ok(p) => profiles.push(p),
                Err(e) => invalid.push((f, e)),
            },
            Err(e) => invalid.push((f, e.to_string())),
        }
    }
    Loaded { profiles, invalid }
}

/// Case-insensitive glob with `*` and `?`.
impl CameraProfile {
    /// The format, gamma and gamut of a clip mag are this camera's.
    ///
    /// # Errors
    /// The first one it does not offer.
    pub fn offers(&self, format: &str, gamma: &str, gamut: &str) -> crate::error::Result<()> {
        let all =
            [("format", format, &self.file_formats), ("gamma", gamma, &self.gamma), ("gamut", gamut, &self.gamut)];
        match all.into_iter().find(|(_, v, list)| !list.iter().any(|x| x == v)) {
            Some((what, v, _)) => {
                crate::bail!("{what} {v:?} is not offered by the server's camera profile {}", self.id)
            }
            None => Ok(()),
        }
    }

    /// A fallback profile (`vendor: Generic`, e.g. generic-avchd): guessed only when no
    /// specific profile matches.
    pub fn is_generic(&self) -> bool {
        self.vendor.eq_ignore_ascii_case("generic")
    }
}

/// `*` any run, `?` one character, `#` one digit (`A###C###_*.MXF`); case-insensitive.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni] || (p[pi] == '#' && n[ni].is_ascii_digit())) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_profiles_read_with_and_without_a_version_line() {
        let share = Path::new(env!("CARGO_MANIFEST_DIR")).join("share");
        let mut n = 0;
        // As shipped (the version line first), and without the line (from an older build).
        for f in files_with_ext(&share.join("cameras"), "cam") {
            let with = std::fs::read_to_string(&f).unwrap();
            let now = with.strip_prefix(&crate::textfile::version_line(CAMERA_FORMAT)).unwrap().to_string();
            let a = parse_camera(&f, &now).unwrap();
            assert_eq!(format!("{:?}", parse_camera(&f, &with).unwrap()), format!("{a:?}"));
            assert!(parse_camera(&f, &format!("format: magvault-camera/2\n{now}")).unwrap_err().contains("/2"));
            assert_ne!(a.short_name, a.id, "{}: every shipped profile has its short_name (D3)", a.id);
            n += 1;
        }
        for f in files_with_ext(&share.join("encoders"), "enc") {
            let with = std::fs::read_to_string(&f).unwrap();
            let now = with.strip_prefix(&crate::textfile::version_line(ENCODER_FORMAT)).unwrap().to_string();
            let a = parse_encoder(&f, &now).unwrap();
            assert_eq!(format!("{:?}", parse_encoder(&f, &with).unwrap()), format!("{a:?}"));
            assert!(parse_encoder(&f, &format!("format: magvault-encoder/2\n{now}")).is_err());
            n += 1;
        }
        assert_eq!(n, 13, "10 camera and 3 encoder profiles ship");
    }

    const SONY: &str = "# Magvault camera profile\nname: Sony A7S III\nid: sony-a7siii\n\nvendor: Sony\nmodel: A7S III\n\
card_layout: DCIM, PRIVATE\nfilename_pattern: A001_C*.mov\nfile_formats: ProRes RAW, XAVC S, XAVC HS\ndefault_format: ProRes RAW\n\
gamma: S-Log3, S-Log2, S-Cinetone, Rec.709\ndefault_gamma: S-Log3\ngamut: S-Gamut3.Cine, S-Gamut3, Rec.709\ndefault_gamut: S-Gamut3.Cine\n";

    #[test]
    fn parses_plan_example() {
        let p = parse_camera(Path::new("cameras/sony-a7siii.cam"), SONY).unwrap();
        assert_eq!(p.card_layout, vec!["DCIM", "PRIVATE"]);
        assert_eq!(p.default_gamma, "S-Log3");
        assert!(parse_camera(Path::new("cameras/other.cam"), SONY).is_err());
        let bad = SONY.replace("default_gamma: S-Log3", "default_gamma: HLG");
        assert!(parse_camera(Path::new("cameras/sony-a7siii.cam"), &bad).is_err());
    }

    #[test]
    fn encoder_rate_controls_and_vaapi_rules() {
        let gpu = include_str!("../share/encoders/default-320p-gpu.enc");
        let p = parse_encoder(Path::new("default-320p-gpu.enc"), gpu).unwrap();
        assert!(p.vaapi() && p.rate == RateControl::Qp(26) && p.height == Some(320) && p.preset.is_none());
        assert_eq!(p.summary(), "h264_vaapi · 320p · qp 26 · mp4");
        let cpu =
            parse_encoder(Path::new("default-320p.enc"), include_str!("../share/encoders/default-320p.enc")).unwrap();
        assert!(!cpu.vaapi() && cpu.rate == RateControl::Crf(23) && cpu.preset.as_deref() == Some("veryfast"));
        let hq = parse_encoder(Path::new("default-hq.enc"), include_str!("../share/encoders/default-hq.enc")).unwrap();
        assert!(hq.height.is_none() && hq.rate == RateControl::Bitrate("40M".into()));
        let e = |t: &str| parse_encoder(Path::new("default-320p-gpu.enc"), t).unwrap_err();
        assert!(e(&gpu.replace("qp: 26", "qp: 26\npreset: fast")).contains("VAAPI"));
        assert!(e(&gpu.replace("rate_control: qp", "rate_control: crf\ncrf: 23")).contains("VAAPI"));
        assert!(e(&gpu.replace("qp: 26\n", "")).contains("matching"));
        assert!(e(&gpu.replace("qp: 26", "qp: high")).contains("whole number"));
        assert!(e(&gpu.replace("container: mp4", "container: avi")).contains("container"));
        let x264 = include_str!("../share/encoders/default-320p.enc");
        assert!(parse_encoder(
            Path::new("default-320p.enc"),
            &x264.replace("rate_control: crf", "rate_control: qp\nqp: 20")
        )
        .unwrap_err()
        .contains("VAAPI encoders"));
        assert!(
            parse_encoder(Path::new("default-320p.enc"), &x264.replace("codec: libx264", "codec: libx264 -vf x"))
                .is_err(),
            "no ffmpeg options smuggled in"
        );
    }

    #[test]
    fn a_proxy_is_h264_8_bit_and_a_file_for_people_is_free() {
        let x264 = include_str!("../share/encoders/default-320p.enc");
        let gpu = include_str!("../share/encoders/default-320p-gpu.enc");
        let read = |file: &str, text: &str, kind: &str, from: &str, to: &str| {
            let text = text.replace("type: 320p", &format!("type: {kind}"));
            assert!(text.contains(from), "{from}");
            parse_encoder(Path::new(file), &text.replace(from, to))
        };
        for kind in ["320p", "hq"] {
            let cpu = |from: &str, to: &str| read("default-320p.enc", x264, kind, from, to);
            let card = |to: &str| read("default-320p-gpu.enc", gpu, kind, "codec: h264_vaapi", to);
            assert!(cpu("codec: libx264", "codec: libx264").is_ok() && card("codec: h264_vaapi").is_ok());
            for codec in ["libx265", "prores_ks", "libsvtav1", "libx264rgb", "LIBX264", "copy"] {
                assert_eq!(cpu("codec: libx264", &format!("codec: {codec}")).unwrap_err(), PROXY_LOCK, "{kind}");
            }
            for codec in ["hevc_vaapi", "av1_vaapi"] {
                assert_eq!(card(&format!("codec: {codec}")).unwrap_err(), PROXY_LOCK, "{kind}");
            }
            assert_eq!(cpu("container: mp4", "container: mov").unwrap_err(), PROXY_LOCK);
            assert_eq!(cpu("audio_codec: aac", "audio_codec: pcm_s16le").unwrap_err(), PROXY_LOCK);
            for crf in ["0", "52"] {
                assert!(cpu("crf: 23", &format!("crf: {crf}")).unwrap_err().contains("1 to 51"));
            }
            assert!(cpu("rate_control: crf ", "# ").unwrap_err().contains("rate_control"));
        }
        let own = |from: &str, to: &str| read("default-320p.enc", x264, FOR_PEOPLE, from, to);
        for codec in ["libx265", "prores_ks", "dnxhd", "libsvtav1"] {
            assert_eq!(own("codec: libx264", &format!("codec: {codec}")).unwrap().codec, codec);
        }
        assert_eq!(own("container: mp4", "container: mxf").unwrap().container, "mxf");
        assert_eq!(own("rate_control: crf ", "# ").unwrap().rate, RateControl::Own);
        assert_eq!(own("crf: 23", "crf: 0").unwrap().rate, RateControl::Crf(0));
    }

    #[test]
    fn parses_encoder_example() {
        let t = "name: default-320p\nid: default-320p\ntype: 320p          # 320p | hq | custom\ncodec: libx264\n\
height: 320         # width calculated\nrate_control: crf   # crf | bitrate\ncrf: 23\npreset: veryfast\naudio_codec: aac\n";
        let p = parse_encoder(Path::new("default-320p.enc"), t).unwrap();
        assert_eq!(p.kind, "320p");
        assert!(parse_encoder(Path::new("default-320p.enc"), &t.replace("crf: 23\n", "")).is_err());
    }

    #[test]
    fn globbing() {
        assert!(glob_match("A001_C*.mov", "a001_c002_0101r7.MOV"));
        assert!(glob_match("GX??????.MP4", "GX010412.MP4"));
        assert!(!glob_match("A001_C*.mov", "B001_C001.mov"));
        assert!(glob_match("*", "anything"));
    }

    #[test]
    fn a_short_name_is_letters_digits_and_dashes_and_else_the_id() {
        let cam = |extra: &str| {
            parse_camera(
                Path::new("sony-ilme-fx6.cam"),
                &format!(
                    "name: FX6\nid: sony-ilme-fx6\n{extra}file_formats: XAVC\ndefault_format: XAVC\ngamma: S-Log3\n\
                     default_gamma: S-Log3\ngamut: S-Gamut3\ndefault_gamut: S-Gamut3\n"
                ),
            )
        };
        assert_eq!(cam("short_name: FX6\n").unwrap().short_name, "FX6");
        assert_eq!(cam("").unwrap().short_name, "sony-ilme-fx6", "the id when there is none");
        assert_eq!(cam("short_name: ABCDEFGHIJKL\n").unwrap().short_name, "ABCDEFGHIJKL", "12 fits a folder name");
        for bad in ["FX 6", "-FX6", "FX6_A", "ABCDEFGHIJKLM"] {
            assert!(cam(&format!("short_name: {bad}\n")).unwrap_err().contains("short_name"), "{bad}");
        }
    }
}
