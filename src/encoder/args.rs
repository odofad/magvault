//! The ffmpeg command line of one clip, by the proxy rules (PLAN.md "Proxy encoding rules",
//! D54, D58) and MagPlay's proxy sheet (`docs/proxy-spec.md` in odofad/MagPlay): square pixels
//! in the shape the source is shown, a constant frame rate, a keyframe every second, colour
//! tags, one mono stream for each audio channel, and the source's timecode.

use crate::error::Result;
use crate::probe::MediaInfo;
use crate::profiles::{EncoderProfile, RateControl};
use std::path::Path;

/// Where a VAAPI profile's clip is decoded. The GPU first: decode, scale and encode all stay
/// on the card, and the CPU only moves packets. The CPU decodes only a clip the card cannot
/// (a 4:2:2 or other profile its decoder lacks); the CPU profile is the last resort.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decode {
    Gpu,
    Cpu,
}

/// Whether the source is interlaced (ffprobe `field_order`): such a proxy is deinterlaced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scan {
    #[default]
    Progressive,
    Interlaced,
}

/// What the command line needs to know of a clip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// The size it is shown in, pixels square; `None` when ffprobe found no size.
    pub shown: Option<(i64, i64)>,
    /// Its pixels are not square: stretched when scaled.
    pub stretched: bool,
    /// Shown turned a quarter: ffmpeg turns it, on the CPU.
    pub turned: bool,
    /// The frame rate as a fraction, `30000/1001`.
    pub rate: Option<(u64, u64)>,
    pub scan: Scan,
    /// Each audio stream's channels, in order; `None` when ffprobe did not say.
    pub channels: Vec<Option<u32>>,
    pub colour: Colour,
    pub timecode: Option<String>,
}

/// The colour tags of the encode, by ffmpeg's names: the source's, BT.709 where it has none.
/// The range is always limited (`tv`): the pixels are converted to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colour {
    pub matrix: &'static str,
    pub primaries: &'static str,
    pub transfer: &'static str,
    pub full_range: bool,
    /// The source is RGB: its pixels are converted with the BT.709 matrix.
    pub rgb: bool,
}

const BT709: &str = "bt709";

impl Default for Colour {
    fn default() -> Self {
        Colour { matrix: BT709, primaries: BT709, transfer: BT709, full_range: false, rgb: false }
    }
}

/// The matrices, primaries and transfers ffprobe names and ffmpeg takes under the same name.
const MATRICES: &[&str] = &["bt709", "fcc", "bt470bg", "smpte170m", "smpte240m", "bt2020nc", "bt2020c", "ictcp"];
const PRIMARIES: &[&str] =
    &["bt709", "bt470m", "bt470bg", "smpte170m", "smpte240m", "film", "bt2020", "smpte428", "smpte431", "smpte432"];
const TRANSFERS: &[&str] = &[
    "bt709",
    "smpte170m",
    "smpte240m",
    "linear",
    "log100",
    "log316",
    "iec61966-2-4",
    "bt1361e",
    "iec61966-2-1",
    "bt2020-10",
    "bt2020-12",
    "smpte2084",
    "smpte428",
    "arib-std-b67",
];

/// `tag` as ffmpeg takes it; BT.709 when the source has none, or one that is not known here.
fn tag(known: &[&'static str], tag: Option<&str>) -> &'static str {
    known.iter().find(|k| Some(**k) == tag).copied().unwrap_or(BT709)
}

impl Colour {
    fn of(look: &crate::probe::Look) -> Colour {
        let transfer = match look.transfer.as_deref() {
            // ffprobe's names of the two plain gammas are not the ones ffmpeg takes.
            Some("bt470m") => "gamma22",
            Some("bt470bg") => "gamma28",
            t => tag(TRANSFERS, t),
        };
        Colour {
            matrix: tag(MATRICES, look.matrix.as_deref()),
            primaries: tag(PRIMARIES, look.primaries.as_deref()),
            transfer,
            full_range: look.range.as_deref() == Some("pc"),
            rgb: look.matrix.as_deref() == Some("gbr"),
        }
    }
}

impl Source {
    /// What ffprobe read of the clip. `recorded`: the size in the database, for a file
    /// ffprobe finds none in.
    pub fn of(info: &MediaInfo, recorded: Option<(i64, i64)>) -> Source {
        let stored = info.width.zip(info.height).or(recorded).filter(|(w, h)| *w > 0 && *h > 0);
        let (pw, ph) = info.look.pixel.unwrap_or((1, 1));
        let shown = stored.map(|(w, h)| ((w as f64 * pw as f64 / ph as f64).round() as i64, h));
        Source {
            shown: if info.look.turned { shown.map(|(w, h)| (h, w)) } else { shown },
            stretched: pw != ph,
            turned: info.look.turned,
            rate: rate(info),
            scan: if info.interlaced { Scan::Interlaced } else { Scan::Progressive },
            channels: channels(info),
            colour: Colour::of(&info.look),
            timecode: info.look.timecode.clone(),
        }
    }
}

/// The channels of each audio stream, from the counts ffprobe gives (`2,1`), never from a
/// layout's label (PLAN.md D54).
fn channels(info: &MediaInfo) -> Vec<Option<u32>> {
    let counts = info.audio_channels.as_deref().unwrap_or("");
    counts.split(',').filter(|c| !c.is_empty()).map(|c| c.parse().ok().filter(|n| *n > 0)).collect()
}

/// The rates cameras and phones record at.
const USUAL_RATES: &[(u64, u64)] = &[
    (24_000, 1001),
    (24, 1),
    (25, 1),
    (30_000, 1001),
    (30, 1),
    (48_000, 1001),
    (48, 1),
    (50, 1),
    (60_000, 1001),
    (60, 1),
    (100, 1),
    (120_000, 1001),
    (120, 1),
    (240, 1),
];

/// The clip's frame rate: the one the project's rules use. A phone's uneven rate is the
/// exception: ffprobe then gives the finest step between two frames as its rate (240 for a
/// clip of 30), far from the average, and the usual rate nearest the average is taken.
fn rate(info: &MediaInfo) -> Option<(u64, u64)> {
    let of = |text: &str| {
        let (n, d) = text.trim_end_matches('i').split_once('/').unwrap_or((text, "1"));
        Some((n.parse().ok()?, d.parse().ok()?)).filter(|(n, d): &(u64, u64)| *n > 0 && *d > 0)
    };
    let value = |(n, d): (u64, u64)| n as f64 / d as f64;
    let said = info.fps.as_deref().and_then(of)?;
    let average = info.look.average_fps.as_deref().and_then(of).map(value);
    match average {
        Some(a) if !info.interlaced && value(said) > 60.0 && value(said) > 1.5 * a => {
            let far = |r: &&(u64, u64)| (value(**r) - a).abs();
            USUAL_RATES.iter().min_by(|x, y| far(x).total_cmp(&far(y))).copied()
        }
        _ => Some(said),
    }
}

/// Output width for a height, keeping the source's shape, rounded to even.
pub fn even_width(src_w: i64, src_h: i64, h: u32) -> u32 {
    let w = (src_w as f64 * h as f64 / src_h as f64 / 2.0).round() as u32 * 2;
    w.max(2)
}

fn strings<const N: usize>(args: [&str; N]) -> [String; N] {
    args.map(str::to_string)
}

/// `verbose`, as the `fps` filter gives its counts nowhere else; `level` marks each line, so
/// that `ffmpeg` finds the errors among them.
const LOGLEVEL: &str = "level+verbose";

/// The ffmpeg command line for one clip (without the program name). `device`: the render
/// device for a VAAPI profile, and `decode` where its clips are decoded (a CPU profile always
/// decodes on the CPU).
///
/// # Errors
/// The card must scale a picture of unknown size, or an audio stream has an unknown number
/// of channels.
pub fn ffmpeg_args(
    p: &EncoderProfile,
    src: &Path,
    out: &Path,
    source: &Source,
    device: &Path,
    decode: Decode,
) -> Result<Vec<String>> {
    let device = device.display().to_string();
    let mut a: Vec<String> = strings(["-hide_banner", "-nostdin", "-y", "-loglevel", LOGLEVEL]).to_vec();
    if p.vaapi() && decode == Decode::Gpu {
        // Decoded frames stay in GPU memory; scale_vaapi and the encoder take them there.
        a.extend(strings(["-hwaccel", "vaapi", "-hwaccel_device", &device, "-hwaccel_output_format", "vaapi"]));
    } else if p.vaapi() {
        a.extend(strings(["-vaapi_device", &device]));
    }
    a.extend(strings(["-i", &src.display().to_string()]));
    // The first video stream, every audio channel, and nothing else.
    a.extend(strings(["-map", "0:v:0"]));
    a.extend(audio(&source.channels)?);
    a.extend(strings(["-map_metadata", "0", "-map_chapters", "-1"]));
    a.extend(timecode(source));
    a.extend(strings(["-vf", &video_filter(p, source, decode)?]));
    // The `fps` filter has filled the gaps; `cfr` fills only what is before a picture that
    // starts later than the sound, so that frame N is at N/fps.
    a.extend(strings(["-fps_mode", "cfr"]));
    if let Some((n, d)) = source.rate {
        a.extend(strings(["-r", &format!("{n}/{d}")]));
    }
    a.extend(video_codec(p, source));
    a.extend(strings(["-c:a", &p.audio_codec]));
    if let Some(b) = &p.audio_bitrate {
        a.extend(strings(["-b:a", b]));
    }
    let muxer = match p.container.as_str() {
        "mkv" => "matroska",
        c => c,
    };
    if muxer == "mp4" || muxer == "mov" {
        a.extend(strings(["-movflags", "+faststart"]));
    }
    a.extend(strings(["-f", muxer, "-progress", "pipe:1", "-nostats", &out.display().to_string()]));
    Ok(a)
}

/// Each channel of each audio stream as a mono stream of its own, in the source's order
/// (PLAN.md D54). `pan` takes channels by number, so a layout without a name (13 channels)
/// works as well.
fn audio(streams: &[Option<u32>]) -> Result<Vec<String>> {
    let (mut graph, mut maps) = (Vec::new(), Vec::new());
    for (i, n) in streams.iter().enumerate() {
        let Some(n) = *n else {
            crate::bail!("ffprobe does not say how many channels audio stream {} has", i + 1);
        };
        if n == 1 {
            maps.extend(strings(["-map", &format!("0:a:{i}")]));
            continue;
        }
        let split: String = (0..n).map(|c| format!("[s{i}c{c}]")).collect();
        graph.push(format!("[0:a:{i}]asplit={n}{split}"));
        for c in 0..n {
            graph.push(format!("[s{i}c{c}]pan=mono|c0=c{c}[a{i}c{c}]"));
            maps.extend(strings(["-map", &format!("[a{i}c{c}]")]));
        }
    }
    let mut out = Vec::new();
    if !graph.is_empty() {
        out.extend(strings(["-filter_complex", &graph.join(";")]));
    }
    out.extend(maps);
    Ok(out)
}

/// The source's start timecode, written on purpose; a clip without one gets none. One that
/// ffmpeg would refuse (it fails the whole encode) is mended or left out.
fn timecode(source: &Source) -> Vec<String> {
    match source.timecode.as_deref().and_then(|tc| clean_timecode(tc, source.rate)) {
        Some(tc) => strings(["-timecode", &tc]).to_vec(),
        None => strings(["-metadata", "timecode=", "-metadata:s:v:0", "timecode="]).to_vec(),
    }
}

/// `HH:MM:SS:FF`, with `;` before the frames where the rate can have drop-frame timecode.
fn clean_timecode(tc: &str, rate: Option<(u64, u64)>) -> Option<String> {
    let drop_frame = rate.is_some_and(|(n, d)| d == 1001 && n % 30_000 == 0);
    let (time, frames) = (tc.get(..8)?, tc.get(9..)?);
    let digits = |t: &str| !t.is_empty() && t.len() < 4 && t.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = time.split(':').collect();
    if parts.len() != 3 || !parts.iter().all(|p| p.len() == 2 && digits(p)) || !digits(frames) {
        return None;
    }
    let sep = match tc.get(8..9)? {
        ";" | "." if drop_frame => ";",
        ":" | ";" | "." => ":",
        _ => return None,
    };
    Some(format!("{time}{sep}{frames}"))
}

/// The codec, its quality, the keyframes and the colour tags.
fn video_codec(p: &EncoderProfile, source: &Source) -> Vec<String> {
    let mut a = strings(["-c:v", &p.codec]).to_vec();
    match &p.rate {
        RateControl::Crf(n) => a.extend(strings(["-crf", &n.to_string()])),
        RateControl::Bitrate(b) => a.extend(strings(["-b:v", b])),
        RateControl::Qp(n) => a.extend(strings(["-rc_mode", "CQP", "-qp", &n.to_string()])),
        RateControl::Own => {}
    }
    if let Some(preset) = &p.preset {
        a.extend(strings(["-preset", preset]));
    }
    // A keyframe every second, in whole frames, each one a place to start decoding. Without a
    // known rate, 24: a second or less at any camera's rate.
    let every = source.rate.map_or(24, |(n, d)| n.div_ceil(d));
    a.extend(strings(["-g", &every.to_string()]));
    if p.vaapi() {
        a.extend(strings(["-idr_interval", "0"]));
    } else if p.codec == "libx265" {
        // x265 lets frames after a keyframe lean on the group before it, unless told not to.
        a.extend(strings(["-x265-params", "open-gop=0"]));
    }
    let c = &source.colour;
    a.extend(strings(["-color_range", "tv", "-color_primaries", c.primaries]));
    a.extend(strings(["-color_trc", c.transfer, "-colorspace", c.matrix]));
    a
}

/// The `-vf` chain: 8-bit 4:2:0 (`EncoderProfile::eight_bit`), limited range, square pixels, at the profile's height, at a
/// constant rate. The `fps` filter repeats a frame for each one missing in a gap; `-fps_mode
/// cfr` alone repeats too many and drops others when the source has B-frames.
/// Decoded on the GPU, the frames are already on the card (no upload). Interlaced video is
/// deinterlaced first, one frame per frame, so the proxy keeps the source's frame rate
/// (25i → 25p).
fn video_filter(p: &EncoderProfile, source: &Source, decode: Decode) -> Result<String> {
    let interlaced = source.scan == Scan::Interlaced;
    let fps = source.rate.map(|(n, d)| format!("fps={n}/{d},")).unwrap_or_default();
    let c = &source.colour;
    let tags = format!(
        "setsar=1,setparams=range=tv:color_primaries={}:color_trc={}:colorspace={}",
        c.primaries, c.transfer, c.matrix
    );
    let matrix = if c.rgb { ":out_color_matrix=bt709" } else { "" };
    if !p.vaapi() {
        let deint = if interlaced { "bwdif=mode=send_frame," } else { "" };
        // `sar` and `dar` are 1 and the stored shape for square pixels. ffmpeg turns a turned
        // picture before this.
        let size = match p.height {
            Some(h) => format!("w=round(dar*{h}/2)*2:h={h}"),
            None => "w=round(iw*sar/2)*2:h=round(ih/2)*2".to_string(),
        };
        // Without `format`, ffmpeg takes the one nearest the source that the encoder has.
        let pixels = if p.eight_bit() { "format=yuv420p," } else { "" };
        return Ok(format!("{deint}{fps}scale={size}:out_range=tv{matrix},{pixels}{tags}"));
    }
    // 8-bit 4:2:0 for every camera, scaled on the GPU, width from the source's shape. Decoded
    // on the GPU, scale_vaapi also converts (10-bit P010 to nv12, full range to limited).
    let before = match (decode, interlaced) {
        (Decode::Gpu, false) => fps,
        // Bob: no reference frames held back, so no frame is lost at the clip's ends
        // (the default motion-adaptive mode gave 127 of 130).
        (Decode::Gpu, true) => format!("deinterlace_vaapi=mode=bob:rate=frame,{fps}"),
        (Decode::Cpu, false) => format!("{fps}scale=out_range=tv{matrix},format=nv12,hwupload,"),
        (Decode::Cpu, true) => format!("bwdif=mode=send_frame,{fps}scale=out_range=tv{matrix},format=nv12,hwupload,"),
    };
    let range = if decode == Decode::Gpu && c.full_range { ":out_range=tv" } else { "" };
    let size = match (p.height, source.shown) {
        (Some(h), Some((w0, h0))) => format!("w={}:h={h}:", even_width(w0, h0, h)),
        (Some(_), None) => {
            crate::bail!("source size unknown (ffprobe found no video size); the GPU needs it to scale")
        }
        // Its own size, stretched to square pixels where they are not.
        (None, Some((w, h))) if source.stretched => format!("w={}:h={}:", (w + 1) / 2 * 2, (h + 1) / 2 * 2),
        (None, _) => String::new(),
    };
    Ok(format!("{before}scale_vaapi={size}format=nv12{range},{tags}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::Look;
    use crate::profiles::parse_encoder;

    const TAGS: &str = "setsar=1,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709";

    fn prof(name: &str) -> EncoderProfile {
        let text = match name {
            "default-320p" => include_str!("../../share/encoders/default-320p.enc"),
            "default-320p-gpu" => include_str!("../../share/encoders/default-320p-gpu.enc"),
            _ => include_str!("../../share/encoders/default-hq.enc"),
        };
        parse_encoder(Path::new(&format!("{name}.enc")), text).unwrap()
    }

    fn info(w: i64, h: i64, fps: &str) -> MediaInfo {
        MediaInfo { width: Some(w), height: Some(h), fps: Some(fps.into()), ..MediaInfo::default() }
    }

    fn line(profile: &str, source: &Source, decode: Decode) -> String {
        let (src, out, device) = (Path::new("/m/C1.MP4"), Path::new("/p/o"), Path::new("/dev/dri/renderD128"));
        ffmpeg_args(&prof(profile), src, out, source, device, decode).unwrap().join(" ")
    }

    #[track_caller]
    fn has(line: &str, want: &str) {
        assert!(line.contains(want), "no {want:?} in\n{line}");
    }

    #[test]
    fn widths_keep_the_aspect_and_are_even() {
        assert_eq!(even_width(3840, 2160, 320), 568);
        assert_eq!(even_width(1920, 1080, 320), 568);
        assert_eq!(even_width(4096, 2160, 320), 606);
        assert_eq!(even_width(1080, 1920, 320), 180);
        assert_eq!(even_width(720, 576, 320), 400);
    }

    #[test]
    fn cpu_args_follow_the_proxy_rules() {
        let mut i = info(3840, 2160, "25/1");
        i.audio_channels = Some("2,1".into());
        i.look.timecode = Some("01:02:03:04".into());
        let s = line("default-320p", &Source::of(&i, None), Decode::Gpu);
        assert!(s.starts_with("-hide_banner -nostdin -y -loglevel level+verbose -i /m/C1.MP4 -map 0:v:0 "), "{s}");
        has(
            &s,
            "-filter_complex [0:a:0]asplit=2[s0c0][s0c1];[s0c0]pan=mono|c0=c0[a0c0];[s0c1]pan=mono|c0=c1[a0c1] \
             -map [a0c0] -map [a0c1] -map 0:a:1 -map_metadata 0 -map_chapters -1 -timecode 01:02:03:04",
        );
        has(&s, &format!("-vf fps=25/1,scale=w=round(dar*320/2)*2:h=320:out_range=tv,format=yuv420p,{TAGS}"));
        has(&s, "-fps_mode cfr -r 25/1 -c:v libx264 -crf 23 -preset veryfast -g 25 -color_range tv");
        has(&s, "-c:a aac -b:a 48k -movflags +faststart -f mp4");
        assert!(!s.contains(" -ac ") && !s.contains("vaapi") && !s.contains("idr_interval"), "{s}");
        assert!(s.ends_with("-f mp4 -progress pipe:1 -nostats /p/o"), "{s}");
        // Interlaced: deinterlaced one frame per frame first (25i stays 25).
        let i = MediaInfo { interlaced: true, ..info(1920, 1080, "25/1i") };
        let s = line("default-320p", &Source::of(&i, None), Decode::Cpu);
        has(&s, "-vf bwdif=mode=send_frame,fps=25/1,scale=w=round(");
        has(&s, "-r 25/1 ");
        assert!(!s.contains("filter_complex") && !s.contains("0:a"), "no sound: {s}");
        // HQ: the source's size, closed groups.
        let s = line("default-hq", &Source::of(&info(1920, 1080, "30000/1001"), None), Decode::Gpu);
        has(&s, "-vf fps=30000/1001,scale=w=round(iw*sar/2)*2:h=round(ih/2)*2:out_range=tv,format=yuv420p,");
        has(&s, "-c:v libx264 -b:v 40M -preset medium -g 30 -color_range tv");
        has(&s, "-b:a 192k");
        // Files for people: ProRes keeps the picture its encoder takes; H.265 closes its groups.
        let own = |codec: &str| {
            let text = include_str!("../../share/encoders/default-hq.enc").replace("type: hq ", "type: custom ");
            let text = text.replace("codec: libx264 ", &format!("codec: {codec} "));
            let text = text.replace("rate_control: bitrate", "# its own rate").replace("preset: medium", "");
            let p = parse_encoder(Path::new("default-hq.enc"), &text).unwrap();
            let source = Source::of(&info(1920, 1080, "25/1"), None);
            ffmpeg_args(&p, Path::new("/i"), Path::new("/o"), &source, Path::new("/d"), Decode::Cpu).unwrap().join(" ")
        };
        let s = own("prores_ks");
        has(&s, "out_range=tv,setsar=1,");
        has(&s, "-c:v prores_ks -g 25 -color_range tv");
        has(&own("libx265"), "out_range=tv,format=yuv420p,setsar=1,");
        has(&own("libx265"), "-c:v libx265 -g 25 -x265-params open-gop=0 ");
    }

    #[test]
    fn vaapi_args_decode_scale_and_encode_on_the_gpu_with_a_computed_width() {
        let p = Source::of(&info(1920, 1080, "50/1"), None);
        let i = Source { scan: Scan::Interlaced, ..p.clone() };
        // Interlaced: deinterlaced on the card when it decodes, with bwdif before the upload
        // when the CPU decodes; one frame per frame either way.
        let s = line("default-320p-gpu", &i, Decode::Gpu);
        has(&s, "-vf deinterlace_vaapi=mode=bob:rate=frame,fps=50/1,scale_vaapi=w=568:h=320:format=nv12,setsar=1,");
        let s = line("default-320p-gpu", &i, Decode::Cpu);
        has(&s, "-vf bwdif=mode=send_frame,fps=50/1,scale=out_range=tv,format=nv12,hwupload,scale_vaapi=w=568");
        let s = line("default-320p-gpu", &p, Decode::Gpu);
        has(&s, "-hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi -i /m/C1.MP4");
        has(&s, &format!("-vf fps=50/1,scale_vaapi=w=568:h=320:format=nv12,{TAGS}"));
        has(&s, "-c:v h264_vaapi -rc_mode CQP -qp 26 -g 50 -idr_interval 0 ");
        assert!(!s.contains("hwupload") && !s.contains("-vaapi_device"), "frames never leave the card: {s}");
        // A clip the card cannot decode: decoded on the CPU, uploaded, still scaled and encoded on the GPU.
        let s = line("default-320p-gpu", &p, Decode::Cpu);
        has(&s, "-vaapi_device /dev/dri/renderD128 -i /m/C1.MP4");
        has(&s, "-vf fps=50/1,scale=out_range=tv,format=nv12,hwupload,scale_vaapi=w=568:h=320:format=nv12,");
        assert!(!s.contains("-hwaccel") && !s.contains("-crf") && !s.contains("-preset"), "{s}");
        // Full range is converted by whoever scales.
        let mut full = p.clone();
        full.colour.full_range = true;
        has(&line("default-320p-gpu", &full, Decode::Gpu), "h=320:format=nv12:out_range=tv,setsar=1");
        let (none, x) = (Source::default(), Path::new("/x"));
        let no_size = ffmpeg_args(&prof("default-320p-gpu"), x, x, &none, x, Decode::Gpu);
        assert!(no_size.unwrap_err().msg().contains("source size unknown"));
    }

    #[test]
    fn the_shape_is_the_one_the_source_is_shown_in() {
        let shown = |pixel, turned| {
            let look = Look { pixel, turned, ..Look::default() };
            Source::of(&MediaInfo { look, ..info(1440, 1080, "25/1") }, None)
        };
        let wide = shown(Some((4, 3)), false);
        assert_eq!((wide.shown, wide.stretched), (Some((1920, 1080)), true), "HDV, XDCAM HD");
        has(&line("default-320p-gpu", &wide, Decode::Gpu), "scale_vaapi=w=568:h=320:");
        assert_eq!(shown(None, false).shown, Some((1440, 1080)));
        assert_eq!(shown(Some((1, 1)), true).shown, Some((1080, 1440)), "a phone held upright");
        let mut hq = prof("default-320p-gpu");
        hq.height = None;
        assert!(video_filter(&hq, &wide, Decode::Gpu)
            .unwrap()
            .starts_with("fps=25/1,scale_vaapi=w=1920:h=1080:format=nv12,"));
        assert!(video_filter(&hq, &shown(None, false), Decode::Gpu)
            .unwrap()
            .starts_with("fps=25/1,scale_vaapi=format=nv12,"));
        assert_eq!(Source::of(&MediaInfo::default(), Some((720, 576))).shown, Some((720, 576)), "as recorded");
    }

    #[test]
    fn every_channel_is_a_stream_of_its_own_whatever_the_count() {
        let a = audio(&[Some(1), Some(1)]).unwrap();
        assert_eq!(a, ["-map", "0:a:0", "-map", "0:a:1"], "mono streams stay as they are");
        let a = audio(&[Some(1), Some(13)]).unwrap();
        assert_eq!(a.iter().filter(|x| *x == "-map").count(), 14);
        assert!(a[1].starts_with("[0:a:1]asplit=13[s1c0]") && a[1].contains("[s1c12]pan=mono|c0=c12[a1c12]"), "{a:?}");
        assert_eq!((a[2].as_str(), a[3].as_str(), a[5].as_str()), ("-map", "0:a:0", "[a1c0]"), "in the source's order");
        assert!(audio(&[]).unwrap().is_empty());
        assert!(audio(&[Some(2), None]).unwrap_err().msg().contains("audio stream 2"), "never guessed");
        let i = MediaInfo { audio_channels: Some("2,?".into()), ..MediaInfo::default() };
        assert_eq!(channels(&i), [Some(2), None]);
    }

    #[test]
    fn the_rate_is_the_clips_and_a_phones_uneven_one_the_nearest_usual() {
        let r = |fps: &str, average: &str| {
            let look = Look { average_fps: Some(average.into()), ..Look::default() };
            rate(&MediaInfo { look, ..info(1920, 1080, fps) })
        };
        assert_eq!(r("30000/1001", "30000/1001"), Some((30_000, 1001)));
        assert_eq!(r("25/1", "500/21"), Some((25, 1)), "a dropout lowers the average only");
        assert_eq!(r("240/1", "864/29"), Some((30_000, 1001)), "a phone");
        assert_eq!(r("240/1", "240/1"), Some((240, 1)), "slow motion");
        assert_eq!(r("25", "0/0"), Some((25, 1)));
        assert_eq!(rate(&MediaInfo::default()), None);
        let i = MediaInfo { interlaced: true, ..info(1920, 1080, "25/1i") };
        assert_eq!(rate(&i), Some((25, 1)));
        has(
            &line("default-320p", &Source::default(), Decode::Cpu),
            "-fps_mode cfr -c:v libx264 -crf 23 -preset veryfast -g 24 ",
        );
    }

    #[test]
    fn colour_tags_are_the_sources_or_bt709_and_never_full_range() {
        let of = |m: &str, p: &str, t: &str, r: &str| {
            let s = |v: &str| (!v.is_empty()).then(|| v.to_string());
            Colour::of(&Look { matrix: s(m), primaries: s(p), transfer: s(t), range: s(r), ..Look::default() })
        };
        assert_eq!(of("", "", "", ""), Colour::default());
        let hlg = of("bt2020nc", "bt2020", "arib-std-b67", "tv");
        assert_eq!((hlg.matrix, hlg.primaries, hlg.transfer), ("bt2020nc", "bt2020", "arib-std-b67"));
        let sd = of("smpte170m", "bt470bg", "bt470bg", "pc");
        assert_eq!((sd.matrix, sd.primaries, sd.transfer, sd.full_range), ("smpte170m", "bt470bg", "gamma28", true));
        let odd = of("gbr", "ebu3213", "new-one", "pc");
        assert_eq!((odd.matrix, odd.primaries, odd.transfer, odd.rgb), (BT709, BT709, BT709, true));
        let s = Source { colour: sd, ..Source::default() };
        has(
            &line("default-320p", &s, Decode::Cpu),
            "-color_range tv -color_primaries bt470bg -color_trc gamma28 -colorspace smpte170m",
        );
        let s = Source { colour: odd, ..Source::default() };
        has(&line("default-320p", &s, Decode::Cpu), ":out_range=tv:out_color_matrix=bt709,format=yuv420p");
    }

    #[test]
    fn a_timecode_is_carried_mended_or_left_out() {
        const NTSC: Option<(u64, u64)> = Some((30_000, 1001));
        assert_eq!(clean_timecode("01:00:59;28", NTSC).as_deref(), Some("01:00:59;28"));
        assert_eq!(clean_timecode("01:00:59.28", NTSC).as_deref(), Some("01:00:59;28"));
        assert_eq!(
            clean_timecode("01:00:59;24", Some((25, 1))).as_deref(),
            Some("01:00:59:24"),
            "25 has no drop-frame"
        );
        for bad in ["", "1:2:3:4", "01:00:59", "01:00:59:", "01:00:59:xx", "01-00-59:01", "é1:00:59:01"] {
            assert_eq!(clean_timecode(bad, NTSC), None, "{bad:?}");
        }
        let with = |rate| Source { timecode: Some("10:00:00;02".into()), rate: Some(rate), ..Source::default() };
        assert_eq!(timecode(&with((60_000, 1001))), ["-timecode", "10:00:00;02"]);
        assert_eq!(timecode(&with((24_000, 1001))), ["-timecode", "10:00:00:02"]);
        assert_eq!(timecode(&Source::default())[1], "timecode=", "none in the source, none in the proxy");
    }
}
