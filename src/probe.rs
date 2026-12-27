//! Probe a card (or folder): walk files and sidecars, classify them, ffprobe the media,
//! and guess camera / shoot day for the operator to confirm (PLAN.md "Ingest flow" 1-3).

use crate::cmd::{self, Cmd};
use crate::error::{Context, Result};
use crate::profiles::{glob_match, CameraProfile};
use crate::time;
use crate::util::esc;
use std::collections::HashMap;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod recorded;
pub use recorded::slowed;

// No junk filter (PLAN.md "Mag rules"): every file on the card is copied, including
// SALVAGE.TMP, AppleDouble `._*` and `.DS_Store`. Only Magvault's own additions
// (magcard.txt, ascmhl/, .magvault/) are told apart, and only inside a mag folder.

/// Extensions treated as media (one media file = one clip in v1). Everything else is a
/// sidecar (same folder, same stem as a media file) or "other". `mpg`: Sony MPEG-2 PS
/// (NEX-VG20 `MP_ROOT/…/M2U00001.MPG`).
const MEDIA_EXT: &[&str] =
    &["mov", "mp4", "m4v", "mxf", "avi", "mts", "m2ts", "mkv", "r3d", "braw", "crm", "ari", "insv", "360", "mpg"];

/// Sony clip sidecars: `<clip stem>M01.XML` (NonRealTimeMeta) and `<clip stem>R01.BIM`
/// sit next to the clip but do not share its stem.
const SONY_SIDECAR_SUFFIXES: &[&str] = &["m01", "r01"];

pub fn is_media_name(name: &str) -> bool {
    MEDIA_EXT.contains(&ext_lower(name).as_str())
}

/// Still images: JPEG, HEIF and the cameras' RAW formats.
const STILL_EXT: &[&str] = &[
    "jpg", "jpeg", "heic", "heif", "hif", "tif", "tiff", "dng", "arw", "srf", "sr2", "cr2", "cr3", "crw", "nef", "nrw",
    "raf", "rw2", "orf", "pef", "srw", "x3f", "3fr", "iiq",
];

/// A photo on a card: a still image in its `DCIM` folder (the DCF layout every stills camera
/// writes). Stills elsewhere are a video camera's thumbnails (`THMBNL/C0001T01.JPG`).
pub fn is_photo_path(rel: &str) -> bool {
    let name = file_name(rel);
    STILL_EXT.contains(&ext_lower(&name).as_str())
        && !name.starts_with("._")
        && Path::new(rel).components().any(|c| c.as_os_str().eq_ignore_ascii_case("DCIM"))
}

/// A clip on a card (by extension; an AppleDouble `._` file is not).
pub fn is_video_path(rel: &str) -> bool {
    let name = file_name(rel);
    is_media_name(&name) && !name.starts_with("._")
}

/// `rel` (one or more `/`-separated parts) under `root`, matching each part
/// case-insensitively (cards are FAT/exFAT; profiles write `PRIVATE/M4ROOT`).
pub fn find_dir_ci(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut cur = root.to_path_buf();
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        let next = std::fs::read_dir(&cur).ok()?.flatten().find(|e| {
            e.file_type().map(|t| t.is_dir()).unwrap_or(false)
                && e.file_name().to_string_lossy().eq_ignore_ascii_case(part)
        })?;
        cur = next.path();
    }
    Some(cur)
}

/// Whether a folder holds at least one media file (searched a few levels deep): an
/// empty `PRIVATE/M4ROOT` left by a format does not count as a live tree.
pub fn holds_media(dir: &Path) -> bool {
    fn go(dir: &Path, depth: usize, budget: &mut usize) -> bool {
        let Ok(rd) = std::fs::read_dir(dir) else { return false };
        for e in rd.flatten() {
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().into_owned();
            if ft.is_file() && is_media_name(&name) && !name.starts_with("._") {
                return true;
            }
            if ft.is_dir() && depth < 6 && go(&e.path(), depth + 1, budget) {
                return true;
            }
        }
        false
    }
    go(dir, 0, &mut 20_000)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role {
    Media,
    Sidecar,
    Other,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Media => "media",
            Role::Sidecar => "sidecar",
            Role::Other => "other",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProbedFile {
    pub rel: String,
    pub abs: PathBuf,
    pub size: u64,
    pub mtime: i64,
    pub role: Role,
    /// For media: index into `Probe::clips`. For sidecars: the clip they belong to.
    pub clip: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub duration_ms: Option<i64>,
    pub fps: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub audio_streams: Option<i64>,
    pub audio_channels: Option<String>,
    pub creation_time: Option<i64>,
    /// Video codec and profile (ffprobe `codec_name`, `profile`), for the GOP check.
    pub codec: Option<String>,
    pub profile: Option<String>,
    /// Interlaced video (ffprobe `field_order` tt, bb, tb or bt): `fps` is then the frame
    /// rate with an `i` (`25/1i`), never the field rate.
    pub interlaced: bool,
    /// What only an encode needs.
    pub look: Look,
    pub probe_error: Option<String>,
}

/// How a clip's picture is to be shown, and its start timecode, as ffprobe reads them;
/// `None` where the file does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    /// The shape of a pixel (`4:3` on HDV and XDCAM HD's 1440x1080).
    pub pixel: Option<(i64, i64)>,
    /// Shown turned a quarter (a phone held upright): width and height change places.
    pub turned: bool,
    pub average_fps: Option<String>,
    pub range: Option<String>,
    pub matrix: Option<String>,
    pub primaries: Option<String>,
    pub transfer: Option<String>,
    pub timecode: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Clip {
    pub file: usize,
    pub info: MediaInfo,
}

#[derive(Debug)]
pub struct Probe {
    pub root: PathBuf,
    pub files: Vec<ProbedFile>,
    pub clips: Vec<Clip>,
    pub total_bytes: u64,
}

fn ext_lower(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn stem_lower(name: &str) -> String {
    Path::new(name).file_stem().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Walk the source tree. Refuses symlinks, devices, FIFOs, sockets, non-UTF-8 names and
/// names with `|` or control characters (they cannot be written to the text cards).
pub fn walk(root: &Path) -> Result<Vec<ProbedFile>> {
    let mut files = Vec::new();
    let mut problems = Vec::new();
    walk_dir(root, root, &mut files, &mut problems)?;
    if !problems.is_empty() {
        let shown: Vec<String> = problems.iter().take(20).cloned().collect();
        crate::bail!(
            "the source contains {items} that cannot be ingested:\n  {}{}",
            shown.join("\n  "),
            if problems.len() > 20 { "\n  …" } else { "" },
            items = crate::util::count(problems.len(), "item")
        );
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(files)
}

fn walk_dir(root: &Path, dir: &Path, files: &mut Vec<ProbedFile>, problems: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .ctx(format!("cannot read {}", dir.display()))?
        .collect::<std::io::Result<Vec<_>>>()
        .ctx(format!("cannot read {}", dir.display()))?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let rel_path = path.strip_prefix(root).unwrap_or(&path);
        let Some(rel) = rel_path.to_str().map(str::to_string) else {
            problems.push(format!("{} (name is not valid UTF-8)", esc(&rel_path.to_string_lossy())));
            continue;
        };
        let name = e.file_name().to_string_lossy().into_owned();
        if name.contains('|') || name.chars().any(char::is_control) {
            problems.push(format!("{} (name contains '|' or a control character)", esc(&rel)));
            continue;
        }
        let ft = e.file_type().ctx(format!("cannot stat {}", path.display()))?;
        if ft.is_symlink() {
            problems.push(format!("{} (symbolic link)", esc(&rel)));
        } else if ft.is_dir() {
            walk_dir(root, &path, files, problems)?;
        } else if ft.is_file() {
            let md = e.metadata().ctx(format!("cannot stat {}", path.display()))?;
            let mtime = md.modified().map(time::system_time_secs).unwrap_or(0);
            files.push(ProbedFile { rel, abs: path, size: md.len(), mtime, role: Role::Other, clip: None });
        } else if ft.is_block_device() || ft.is_char_device() || ft.is_fifo() || ft.is_socket() {
            problems.push(format!("{} (device, FIFO or socket)", esc(&rel)));
        }
    }
    Ok(())
}

/// The file name of a card-relative path (`PRIVATE/M4ROOT/CLIP/C0001.MP4` → `C0001.MP4`).
/// The paths come from walking the card, so each ends in a file name.
pub fn file_name(rel: &str) -> String {
    Path::new(rel).file_name().expect("a card file's path ends in its name").to_string_lossy().into_owned()
}

/// Classify files: media by extension; sidecars share folder and stem with a media file,
/// or are Sony `<stem>M01.XML` / `<stem>R01.BIM` next to the clip.
pub fn classify(files: &mut [ProbedFile]) -> Vec<Clip> {
    let mut clips = Vec::new();
    let mut by_key: HashMap<(String, String), usize> = HashMap::new();
    for (i, f) in files.iter_mut().enumerate() {
        let name = file_name(&f.rel);
        // AppleDouble `._X.mov` is copied (no junk filter) but is not a clip.
        if MEDIA_EXT.contains(&ext_lower(&name).as_str()) && !name.starts_with("._") {
            f.role = Role::Media;
            f.clip = Some(clips.len());
            let parent = Path::new(&f.rel).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            by_key.entry((parent, stem_lower(&name))).or_insert(clips.len());
            clips.push(Clip { file: i, info: MediaInfo::default() });
        }
    }
    for f in files.iter_mut().filter(|f| f.role != Role::Media) {
        let name = file_name(&f.rel);
        let parent = Path::new(&f.rel).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = stem_lower(&name);
        let sony = SONY_SIDECAR_SUFFIXES
            .iter()
            .find_map(|suf| stem.strip_suffix(suf).filter(|s| !s.is_empty()).map(str::to_string));
        let hit = by_key.get(&(parent.clone(), stem)).or_else(|| sony.and_then(|s| by_key.get(&(parent, s))));
        if let Some(&c) = hit {
            f.role = Role::Sidecar;
            f.clip = Some(c);
        }
    }
    clips
}

static FFPROBE_CONF: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
static FFPROBE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// `ffprobe: <path>` from magvault.conf (set once at config load, before any probe).
pub fn configure_ffprobe(path: Option<&str>) {
    if let Some(p) = path.map(str::trim).filter(|p| !p.is_empty()) {
        // Set once at config load; a second load keeps the first value.
        let _ = FFPROBE_CONF.set(PathBuf::from(p));
    }
}

fn runs(p: &Path) -> bool {
    Cmd::new(p).arg("-version").timeout(cmd::QUICK).output().is_ok_and(|o| o.status.success())
}

/// How long ffprobe may read one file's headers before it is stopped (a stuck card).
const FFPROBE_TIMEOUT: Duration = Duration::from_secs(120);

/// Where ffprobe is: `ffprobe` on PATH, else the `ffprobe:` path from magvault.conf, else
/// the usual install places (non-interactive sessions often have a short PATH).
pub fn ffprobe_path() -> Option<PathBuf> {
    cached_tool(&FFPROBE, || {
        search_tool(
            "ffprobe",
            std::env::var_os("PATH"),
            FFPROBE_CONF.get(),
            &["/usr/bin", "/usr/local/bin", "/snap/bin"],
        )
    })
}

/// Where tool `name` is: in the `path_var` folders (PATH), else at `conf` (the config's
/// path), else in the usual install `places`; the first that runs `-version`.
pub fn search_tool(
    name: &str,
    path_var: Option<std::ffi::OsString>,
    conf: Option<&PathBuf>,
    places: &[&str],
) -> Option<PathBuf> {
    let mut tries: Vec<PathBuf> = path_var
        .map(|p| std::env::split_paths(&p).map(|d| d.join(name)).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    tries.extend(conf.cloned());
    tries.extend(places.iter().map(|d| Path::new(d).join(name)));
    tries.into_iter().find(|p| runs(p))
}

/// The cached path of a tool. Only a found path is cached, and it is checked on every look:
/// a tool installed while serve runs is picked up (D1), and one removed while serve runs is
/// searched for again instead of being run from a path that is gone (Wave 2 retest: a job
/// failed with "cannot run /usr/bin/ffmpeg" instead of waiting).
pub fn cached_tool(
    cell: &std::sync::Mutex<Option<PathBuf>>,
    search: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    // A panic while the lock was held leaves at worst a stale path, which is checked below.
    let mut cached = cell.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(p) = cached.as_ref().filter(|p| p.is_file()) {
        return Some(p.clone());
    }
    *cached = search();
    cached.clone()
}

pub fn ffprobe_available() -> bool {
    ffprobe_path().is_some()
}

/// Shown on screen and logged when ffprobe cannot be found.
pub const FFPROBE_MISSING: &str = "ffprobe not found (not on PATH, no `ffprobe:` in magvault.conf, not in /usr/bin, /usr/local/bin, /snap/bin): frame rate, resolution, GOP and clip times are not read; project requirements cannot be checked. Install the ffmpeg package (sudo apt install ffmpeg) or set `ffprobe: <path>` in magvault.conf";

/// Fingerprint of a card's content: every file's relative path, size and mtime (seconds).
/// The same card read again gives the same fingerprint; a card with new clips does not.
pub fn card_fingerprint(files: &[ProbedFile]) -> String {
    let mut v: Vec<(&str, u64, i64)> = files.iter().map(|f| (f.rel.as_str(), f.size, f.mtime)).collect();
    v.sort();
    let mut h = crate::hash::Sha256::new();
    for (rel, size, mtime) in v {
        h.update(format!("{rel}\t{size}\t{mtime}\n").as_bytes());
    }
    crate::hash::hex(&h.finalize())
}

/// What is asked of ffprobe.
const QUERY: &str = "format=duration:format_tags=creation_time,timecode:\
stream=codec_type,codec_name,profile,width,height,sample_aspect_ratio,r_frame_rate,avg_frame_rate,field_order,\
color_range,color_space,color_primaries,color_transfer,channels:stream_tags=timecode:stream_side_data=rotation";

/// Run ffprobe on one file. Failures are recorded, not fatal (RAW formats may be unknown).
pub fn ffprobe(path: &Path) -> MediaInfo {
    let Some(bin) = ffprobe_path() else {
        return MediaInfo { probe_error: Some(FFPROBE_MISSING.to_string()), ..Default::default() };
    };
    let out = Cmd::new(bin)
        .args(["-v", "error", "-show_entries", QUERY, "-of", "flat"])
        .arg(path)
        .c_locale()
        .timeout(FFPROBE_TIMEOUT)
        .output();
    let out = match out {
        Ok(o) => o,
        Err(e) => return MediaInfo { probe_error: Some(format!("ffprobe: {e}")), ..Default::default() },
    };
    if out.timed_out {
        let why = format!("ffprobe did not finish within {} s; stopped", FFPROBE_TIMEOUT.as_secs());
        return MediaInfo { probe_error: Some(why), ..Default::default() };
    }
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("ffprobe failed").to_string();
        return MediaInfo { probe_error: Some(err), ..Default::default() };
    }
    parse_flat(&out.stdout_text())
}

pub fn parse_flat(text: &str) -> MediaInfo {
    let mut kv: HashMap<String, String> = HashMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            kv.insert(k.trim().to_string(), v.trim().trim_matches('"').to_string());
        }
    }
    let mut info = MediaInfo {
        duration_ms: kv.get("format.duration").and_then(|d| d.parse::<f64>().ok()).map(|d| (d * 1000.0).round() as i64),
        creation_time: kv.get("format.tags.creation_time").and_then(|t| time::parse_iso(t)),
        ..Default::default()
    };
    info.look.timecode = kv.get("format.tags.timecode").cloned();
    let mut audio: Vec<String> = Vec::new();
    for i in 0.. {
        let p = format!("streams.stream.{i}.");
        let Some(kind) = kv.get(&format!("{p}codec_type")) else { break };
        // Of the file, else of its first stream that has one (the video's, or a timecode track).
        info.look.timecode = info.look.timecode.or_else(|| kv.get(&format!("{p}tags.timecode")).cloned());
        match kind.as_str() {
            "video" if info.width.is_none() => {
                info.width = kv.get(&format!("{p}width")).and_then(|v| v.parse().ok());
                info.height = kv.get(&format!("{p}height")).and_then(|v| v.parse().ok());
                let field = kv.get(&format!("{p}field_order")).map(String::as_str).unwrap_or("");
                info.interlaced = matches!(field, "tt" | "bb" | "tb" | "bt");
                let rate = |k: &str| kv.get(&format!("{p}{k}")).filter(|v| v.as_str() != "0/0").cloned();
                // r_frame_rate of interlaced video can be the field rate (50/1 for 1080i25);
                // avg_frame_rate is the frame rate. In an MXF whose material track ffprobe
                // cannot read, avg_frame_rate is half the frame rate (25/2 on a CX350's 50i,
                // whose r_frame_rate is 25/1): no camera records interlaced video below 20
                // frames a second, so r_frame_rate is taken then.
                info.fps = if info.interlaced {
                    let avg = rate("avg_frame_rate").filter(|r| fraction(r).is_some_and(|f| f >= 20.0));
                    avg.or_else(|| rate("r_frame_rate")).map(|r| format!("{r}i"))
                } else {
                    rate("r_frame_rate")
                };
                info.codec = kv.get(&format!("{p}codec_name")).filter(|v| !v.is_empty()).cloned();
                look(&kv, &p, &mut info.look);
                info.profile =
                    kv.get(&format!("{p}profile")).filter(|v| !v.is_empty() && v.as_str() != "unknown").cloned();
            }
            "audio" => audio.push(kv.get(&format!("{p}channels")).cloned().unwrap_or_else(|| "?".into())),
            _ => {}
        }
    }
    info.audio_streams = Some(audio.len() as i64);
    if !audio.is_empty() {
        info.audio_channels = Some(audio.join(","));
    }
    info
}

/// The video stream `p`'s part of [`Look`].
fn look(kv: &HashMap<String, String>, p: &str, look: &mut Look) {
    let known = |k: &str| {
        let unset = |v: &&String| matches!(v.as_str(), "" | "unknown" | "reserved" | "N/A" | "0/0" | "0:1");
        kv.get(&format!("{p}{k}")).filter(|v| !unset(v)).cloned()
    };
    look.pixel = known("sample_aspect_ratio").and_then(|v| {
        let (w, h) = v.split_once(':')?;
        Some((w.parse().ok()?, h.parse().ok()?)).filter(|(w, h)| *w > 0 && *h > 0)
    });
    let turn = |i: usize| kv.get(&format!("{p}side_data_list.side_data.{i}.rotation"));
    let degrees = (0..8).find_map(turn).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    look.turned = degrees.rem_euclid(180) == 90;
    look.average_fps = known("avg_frame_rate");
    look.range = known("color_range");
    look.matrix = known("color_space");
    look.primaries = known("color_primaries");
    look.transfer = known("color_transfer");
}

/// Probe a mag folder (Magvault's own `magcard.txt`, `ascmhl/`, `.magvault/` left out).
pub fn probe_mag(root: &Path) -> Result<Probe> {
    let files = walk(root)?;
    let mut files: Vec<ProbedFile> = files
        .into_iter()
        .filter(|f| f.rel != "magcard.txt" && !f.rel.starts_with("ascmhl/") && !f.rel.starts_with(".magvault/"))
        .collect();
    let mut clips = classify(&mut files);
    if ffprobe_available() {
        for c in clips.iter_mut() {
            c.info = ffprobe(&files[c.file].abs);
        }
    }
    let total_bytes = files.iter().map(|f| f.size).sum();
    Ok(Probe { root: root.to_path_buf(), files, clips, total_bytes })
}

pub fn probe(root: &Path, run_ffprobe: bool) -> Result<Probe> {
    let mut files = walk(root)?;
    let mut clips = classify(&mut files);
    if run_ffprobe {
        for c in clips.iter_mut() {
            c.info = ffprobe(&files[c.file].abs);
        }
    }
    let total_bytes = files.iter().map(|f| f.size).sum();
    Ok(Probe { root: root.to_path_buf(), files, clips, total_bytes })
}

/// Guess the camera profile: every `card_layout` folder present at the card root, and/or
/// `filename_pattern` matching a media file. Highest score wins; a tie means no guess.
/// Camera guess from the card (docs/audits/camera-identification-findings.md):
///
/// - a profile whose `model:` names a model hint read next to live media scores 10 (the
///   strongest evidence; a card with clips of several cameras gives no such score); a
///   specific profile whose `model:` names none of the hints is contradicted and scores 0;
/// - otherwise `card_layout` is a requirement (every folder present; a nested entry such
///   as `PRIVATE/M4ROOT` must hold media), and when the profile has `filename_pattern`,
///   a media file must match one (+2; layout alone +1);
/// - a generic profile (`vendor: Generic`) is only a fallback when no specific profile
///   scores;
/// - the highest score wins; a tie is no guess.
pub fn score_camera<'a>(
    probe: &Probe,
    cams: &'a [CameraProfile],
    hints: &[crate::camera_meta::Hint],
) -> Option<&'a CameraProfile> {
    let media_names: Vec<String> = probe.clips.iter().map(|c| file_name(&probe.files[c.file].rel)).collect();
    let one_model = match hints {
        [h] => Some(h.model.as_str()),
        _ => None,
    };
    let names_any = |c: &CameraProfile| {
        hints.iter().any(|h| c.models.iter().any(|m| crate::camera_meta::model_matches(&h.model, m)))
    };
    let score = |c: &CameraProfile| -> u32 {
        if let Some(h) = one_model {
            if c.models.iter().any(|m| crate::camera_meta::model_matches(h, m)) {
                return 10;
            }
        }
        // The card names its camera and this specific profile is another model: the
        // metadata contradicts it, whatever the folders say.
        if !hints.is_empty() && !c.is_generic() && !c.models.is_empty() && !names_any(c) {
            return 0;
        }
        if !layout_matches(&probe.root, &c.card_layout) {
            return 0;
        }
        let names = c.filename_pattern.iter().any(|p| media_names.iter().any(|n| glob_match(p, n)));
        match (c.filename_pattern.is_empty(), names) {
            (false, true) => 3,
            (false, false) => 0,
            (true, _) if !c.card_layout.is_empty() => 1,
            _ => 0,
        }
    };
    let pick = |generic: bool| -> Option<&'a CameraProfile> {
        let mut scored: Vec<(u32, &CameraProfile)> =
            cams.iter().filter(|c| c.is_generic() == generic).map(|c| (score(c), c)).filter(|(s, _)| *s > 0).collect();
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        match scored.as_slice() {
            [] => None,
            [(_, c)] => Some(c),
            [(a, c), (b, _), ..] if a > b => Some(c),
            _ => None,
        }
    };
    let specific_scored = cams.iter().any(|c| !c.is_generic() && score(c) > 0);
    if specific_scored {
        pick(false)
    } else {
        pick(true)
    }
}

/// Every `card_layout` entry is present: a top-level name exists; a nested path
/// (`PRIVATE/M4ROOT`) exists and holds media.
pub fn layout_matches(root: &Path, layout: &[String]) -> bool {
    !layout.is_empty()
        && layout.iter().all(|d| match find_dir_ci(root, d) {
            Some(dir) => !d.contains('/') || holds_media(&dir),
            None => false,
        })
}

/// Shoot-day guess (PLAN.md Mag rules): earliest media date. Uses the container's
/// creation_time when ffprobe reports one, otherwise the file's modification time
/// ("camera date-modified"). Returned as the local calendar date, `YYYY-MM-DD`.
pub fn guess_shoot_day(probe: &Probe) -> Option<(String, &'static str)> {
    let from_meta = probe.clips.iter().filter_map(|c| c.info.creation_time).min();
    let (secs, src) = match from_meta {
        Some(s) => (s, "earliest media creation time"),
        None => {
            let pool: Vec<i64> = if probe.clips.is_empty() {
                probe.files.iter().map(|f| f.mtime).collect()
            } else {
                probe.clips.iter().map(|c| probe.files[c.file].mtime).collect()
            };
            (pool.into_iter().min()?, "earliest file modification time")
        }
    };
    let (y, m, d) = time::local_date(secs);
    Some((format!("{y:04}-{m:02}-{d:02}"), src))
}

/// An ffprobe rate (`25/1`, `30000/1001`) as a number; `None` when it is not one.
pub fn fraction(r: &str) -> Option<f64> {
    let (n, d) = r.split_once('/')?;
    let (n, d): (f64, f64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    (d != 0.0).then(|| n / d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_fingerprint_is_order_free_and_bound_to_paths_sizes_and_times() {
        let f = |rel: &str, size, mtime| ProbedFile {
            rel: rel.into(),
            abs: PathBuf::from("/card").join(rel),
            size,
            mtime,
            role: Role::Media,
            clip: None,
        };
        let a = [f("A.MP4", 10, 1), f("B.MP4", 20, 2)];
        let b = [f("B.MP4", 20, 2), f("A.MP4", 10, 1)];
        assert_eq!(card_fingerprint(&a), card_fingerprint(&b));
        assert_ne!(card_fingerprint(&a), card_fingerprint(&[f("A.MP4", 10, 1), f("B.MP4", 21, 2)]));
    }

    #[test]
    fn a_missing_tool_is_looked_up_again_and_a_found_one_is_cached() {
        // Regression (D1): "not found" was cached for the life of the process.
        let cell = std::sync::Mutex::new(None);
        assert_eq!(cached_tool(&cell, || None), None);
        assert_eq!(cached_tool(&cell, || Some(PathBuf::from("/bin/sh"))), Some(PathBuf::from("/bin/sh")));
        assert_eq!(
            cached_tool(&cell, || panic!("a found tool that is still there is not searched for again")),
            Some(PathBuf::from("/bin/sh"))
        );
    }

    #[test]
    fn a_tool_removed_after_it_was_found_is_searched_for_again() {
        // Regression (Wave 2 hardware retest): serve kept the ffmpeg path it found at start;
        // once ffmpeg was renamed, the next job failed with "cannot run /usr/bin/ffmpeg" instead
        // of staying queued. The worker looks up ffmpeg before each job, as here.
        let dir = std::env::temp_dir().join(format!("magvault-tool-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tool = dir.join("ffmpeg");
        // A stand-in that runs `-version` (a link: no file open for writing while tests fork).
        std::os::unix::fs::symlink("/bin/true", &tool).unwrap();
        let cell = std::sync::Mutex::new(None);
        let look = || cached_tool(&cell, || search_tool("ffmpeg", Some(dir.clone().into()), None, &[]));
        assert_eq!(look(), Some(tool.clone()), "found at serve start");
        std::fs::rename(&tool, dir.join("ffmpeg.off")).unwrap();
        assert_eq!(look(), None, "renamed before the next job: missing, so the job stays queued");
        std::fs::rename(dir.join("ffmpeg.off"), &tool).unwrap();
        assert_eq!(look(), Some(tool), "restored: found again without a restart");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_mxf_with_half_its_frame_rate_as_average_takes_the_real_one() {
        // The CX350's 50i MXF: ffprobe gives r_frame_rate 25/1 and avg_frame_rate 25/2.
        let t = "streams.stream.0.codec_type=\"video\"\nstreams.stream.0.r_frame_rate=\"25/1\"\n\
streams.stream.0.avg_frame_rate=\"25/2\"\nstreams.stream.0.field_order=\"tt\"\n";
        assert_eq!(parse_flat(t).fps.as_deref(), Some("25/1i"));
        assert_eq!(fraction("30000/1001").map(|f| (f * 100.0).round()), Some(2997.0));
        assert_eq!(fraction("25/0"), None);
    }

    #[test]
    fn interlaced_video_is_its_frame_rate_with_an_i() {
        // 1080i25 AVCHD as ffprobe prints it: 50/1 is the field rate.
        let t = "streams.stream.0.codec_type=\"video\"\nstreams.stream.0.r_frame_rate=\"50/1\"\n\
streams.stream.0.avg_frame_rate=\"25/1\"\nstreams.stream.0.field_order=\"tt\"\n";
        let i = parse_flat(t);
        assert_eq!((i.fps.as_deref(), i.interlaced), (Some("25/1i"), true));
        let p = parse_flat(&t.replace("\"tt\"", "\"progressive\""));
        assert_eq!((p.fps.as_deref(), p.interlaced), (Some("50/1"), false));
    }

    #[test]
    fn flat_parse() {
        let t = "streams.stream.0.codec_type=\"video\"\nstreams.stream.0.width=320\nstreams.stream.0.height=180\n\
streams.stream.0.r_frame_rate=\"24000/1001\"\nstreams.stream.0.codec_name=\"h264\"\nstreams.stream.0.profile=\"High 4:2:2 Intra\"\nstreams.stream.1.codec_type=\"audio\"\nstreams.stream.1.channels=2\n\
streams.stream.1.r_frame_rate=\"0/0\"\nstreams.stream.2.codec_type=\"audio\"\nstreams.stream.2.channels=1\n\
format.duration=\"1.001000\"\nformat.tags.creation_time=\"2025-05-20T14:02:11.000000Z\"\n";
        let i = parse_flat(t);
        assert_eq!(i.width, Some(320));
        assert_eq!(i.fps.as_deref(), Some("24000/1001"));
        assert_eq!((i.codec.as_deref(), i.profile.as_deref()), (Some("h264"), Some("High 4:2:2 Intra")));
        assert_eq!(i.audio_streams, Some(2));
        assert_eq!(i.audio_channels.as_deref(), Some("2,1"));
        assert_eq!(i.duration_ms, Some(1001));
        assert!(i.creation_time.is_some());
    }

    fn pf(rel: &str) -> ProbedFile {
        ProbedFile { rel: rel.into(), abs: PathBuf::from(rel), size: 1, mtime: 0, role: Role::Other, clip: None }
    }

    #[test]
    fn sidecars_by_stem() {
        let mut files = vec![
            pf("DCIM/100GOPRO/GX010412.MP4"),
            pf("DCIM/100GOPRO/GX010412.THM"),
            pf("DCIM/100GOPRO/GX010412.LRV"),
            pf("DCIM/101GOPRO/GX010412.THM"),
            pf("INFO.TXT"),
        ];
        let clips = classify(&mut files);
        assert_eq!(clips.len(), 1);
        assert_eq!(files[1].role, Role::Sidecar);
        assert_eq!(files[2].role, Role::Sidecar);
        assert_eq!(files[3].role, Role::Other); // different folder
        assert_eq!(files[4].role, Role::Other);
    }

    #[test]
    fn a_card_files_name_is_the_last_part_of_its_path() {
        assert_eq!(file_name("PRIVATE/M4ROOT/CLIP/C0001.MP4"), "C0001.MP4");
        assert_eq!(file_name("A001C003_230101_R1AB.mov"), "A001C003_230101_R1AB.mov");
        assert_eq!(file_name("DCIM/._C0002.MP4"), "._C0002.MP4");
    }
}
