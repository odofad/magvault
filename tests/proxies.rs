//! A real encode with the CPU profiles, checked against MagPlay's proxy sheet
//! (`tests/proxy-check.py`; PLAN.md D58). The clips are made here with ffmpeg. The GPU
//! profile's encodes are checked with the same script in a hardware test.
//!
//! Without ffmpeg, ffprobe or python3 the tests say so and pass, as the e2e does.

// Setup helpers stop the test where a step fails (clippy.toml allows unwrap in #[test] fns).
#![allow(clippy::unwrap_used)]

use magvault::encoder::{ffmpeg_args, ffmpeg_path, Decode, Source};
use magvault::profiles::{parse_encoder, EncoderProfile};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A folder of its own, removed when the test ends.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The scratch folder and ffmpeg; `None` (said) where the tools are missing.
fn tools(name: &str) -> Option<(Dir, PathBuf)> {
    let python = Command::new("python3").arg("--version").output().is_ok_and(|o| o.status.success());
    let found = ffmpeg_path().filter(|_| python && magvault::probe::ffprobe_available());
    let Some(ffmpeg) = found else {
        eprintln!("SKIPPED: ffmpeg, ffprobe or python3 is missing");
        return None;
    };
    let dir = std::env::temp_dir().join(format!("magvault-proxies-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Some((Dir(dir), ffmpeg))
}

fn profile(name: &str) -> EncoderProfile {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("share/encoders").join(format!("{name}.enc"));
    let mut p = parse_encoder(&path, &std::fs::read_to_string(&path).unwrap()).unwrap();
    // The speed does not change what is checked.
    p.preset = Some("ultrafast".into());
    p
}

/// A profile for people: the encoder's own quality, the source's size.
fn for_people(codec: &str, sound: &str, container: &str) -> EncoderProfile {
    let text = format!(
        "name: own\nid: own\ntype: custom\ncodec: {codec}\nheight: source\naudio_codec: {sound}\ncontainer: {container}\n"
    );
    parse_encoder(Path::new("own.enc"), &text).unwrap()
}

fn run(program: &Path, args: &[String]) -> String {
    let out = Command::new(program).args(args).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{} {}\n{text}", program.display(), args.join(" "));
    text
}

/// A camera's clip, by ffmpeg's arguments (words, no quoting).
fn clip(ffmpeg: &Path, dir: &Dir, name: &str, args: &str) -> PathBuf {
    let out = dir.0.join(name);
    let mut a: Vec<String> = "-v error -y".split(' ').map(String::from).collect();
    a.extend(args.split_whitespace().map(String::from));
    a.push(out.display().to_string());
    run(ffmpeg, &a);
    out
}

/// Encode `src` as serve does; the proxy and what ffmpeg said of its frames.
fn encode(ffmpeg: &Path, src: &Path, profile: &EncoderProfile) -> (PathBuf, String) {
    let out = src.with_extension(format!("{}.{}", profile.id, profile.container));
    let source = Source::of(&magvault::probe::ffprobe(src), None);
    let args = ffmpeg_args(profile, src, &out, &source, Path::new("/nonexistent"), Decode::Cpu).unwrap();
    let said = run(ffmpeg, &args);
    (out, said)
}

/// Every rule of the sheet, and the proxy beside its source.
fn check(kind: &str, src: &Path, proxy: &Path) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/proxy-check.py");
    let args = [&script.display().to_string(), "--type", kind, "--source"].map(String::from);
    let files = [src, proxy].map(|p| p.display().to_string());
    let said = run(Path::new("python3"), &[args.to_vec(), files.to_vec()].concat());
    assert!(said.contains("ok   V6") && said.contains("ok   S1"), "{said}");
}

/// What the `fps` filter says it did (serve reads the same line).
fn filled(said: &str) -> &str {
    let last = said.lines().rfind(|l| l.starts_with("[Parsed_fps_")).unwrap_or_default();
    last.split_once("frames out; ").map_or("", |(_, counts)| counts)
}

const PICTURE: &str = "-c:v libx264 -preset ultrafast -pix_fmt yuv420p";

#[test]
fn a_320p_proxy_keeps_to_the_sheet_whatever_the_camera_wrote() {
    let Some((dir, ffmpeg)) = tools("320p") else { return };
    let tone = "-f lavfi -i sine=frequency=440:sample_rate=48000:duration=3";
    let clips = [
        // A stereo and a mono stream, and a timecode.
        (
            "plain.mov",
            format!(
                "-f lavfi -i testsrc2=s=1920x1080:r=25:d=3 {tone} {tone} -map 0 -map 1 -map 2 -ac:a:0 2 {PICTURE} \
                 -c:a pcm_s16le -timecode 01:02:03:04"
            ),
        ),
        // Drop-frame timecode, and a layout without a name.
        (
            "drop.mov",
            format!(
                "-f lavfi -i testsrc2=s=1280x720:r=30000/1001:d=3 -f s16le -ar 48000 -ac 13 -t 3 -i /dev/zero \
                 -map 0 -map 1 {PICTURE} -c:a pcm_s16le -timecode 01:00:59;28"
            ),
        ),
        // HDV: 1440x1080 shown as 16:9, interlaced, in a transport stream that starts late.
        (
            "hdv.mts",
            format!(
                "-f lavfi -i testsrc2=s=1440x1080:r=25:d=3 -vf setsar=4/3,setfield=tff -flags +ildct+ilme \
                 -x264-params tff=1 {PICTURE} -output_ts_offset 1.4 -f mpegts"
            ),
        ),
        // A full-range HDR picture held upright.
        (
            "phone.mov",
            format!(
                "-f lavfi -i testsrc2=s=1280x720:r=60000/1001:d=2 -vf scale=out_range=pc {PICTURE} -color_range pc \
                 -colorspace bt2020nc -color_primaries bt2020 -color_trc arib-std-b67"
            ),
        ),
    ];
    for (name, args) in clips {
        let mut src = clip(&ffmpeg, &dir, name, &args);
        if name == "phone.mov" {
            let args = format!("-display_rotation 90 -i {} -c copy", src.display());
            src = clip(&ffmpeg, &dir, "upright.mov", &args);
        }
        let (proxy, said) = encode(&ffmpeg, &src, &profile("default-320p"));
        check("320p", &src, &proxy);
        assert!(said.contains("dup_frames=0\ndrop_frames=0\n"), "{name}: every frame once\n{said}");
        assert_eq!(filled(&said), "0 frames dropped, 0 frames duplicated.", "{name}: every frame once\n{said}");
    }
}

#[test]
fn a_gap_in_the_source_is_filled_so_the_time_stays_right() {
    let Some((dir, ffmpeg)) = tools("gap") else { return };
    // 75 frames, 5 of them missing; with B-frames too, which `-fps_mode cfr` alone gets wrong.
    // The last one's picture starts 0.2 s after its sound: 5 more frames before it.
    let sound = "-f lavfi -i sine=duration=3.2 -map 0 -map 1 -c:a aac";
    let clips = [("gap", "", "", 75, 0), ("bframes", "", "-bf 2", 75, 0), ("late", "-itsoffset 0.2", sound, 80, 5)];
    for (name, before, after, frames, padded) in clips {
        let inputs = format!("{before} -f lavfi -i testsrc2=s=640x360:r=25:d=3");
        let (more, codec) = if after.starts_with("-f ") { (after, "-bf 2") } else { ("", after) };
        let args =
            format!("{inputs} {more} -vf select=not(between(n\\,40\\,44)) -fps_mode passthrough {PICTURE} {codec}");
        let src = clip(&ffmpeg, &dir, &format!("{name}.mov"), &args);
        let (proxy, said) = encode(&ffmpeg, &src, &profile("default-320p"));
        check("320p", &src, &proxy);
        assert!(said.contains(&format!("frame={frames}\n")), "{name}: {said}");
        assert_eq!(filled(&said), "0 frames dropped, 5 frames duplicated.", "{name}: {said}");
        assert!(said.contains(&format!("dup_frames={padded}\ndrop_frames=0\n")), "{name}: {said}");
    }
}

#[test]
fn an_hq_encode_has_the_shown_size_and_closed_groups() {
    let Some((dir, ffmpeg)) = tools("hq") else { return };
    let args = format!("-f lavfi -i testsrc2=s=720x576:r=25:d=2 -vf setsar=64/45 {PICTURE}");
    let src = clip(&ffmpeg, &dir, "sd.mov", &args);
    let (proxy, _) = encode(&ffmpeg, &src, &profile("default-hq"));
    check("hq", &src, &proxy);
    assert_eq!(magvault::probe::ffprobe(&proxy).width, Some(1024), "stretched, not squeezed");
}

#[test]
fn a_file_for_an_edit_keeps_ten_bits_and_every_channel() {
    let Some((dir, ffmpeg)) = tools("edit") else { return };
    let sound = "-f lavfi -i sine=duration=2 -af pan=stereo|c0=c0|c1=c0 -c:a pcm_s24le";
    let args =
        format!("-f lavfi -i testsrc2=s=640x360:r=25:d=2 {sound} -c:v libx264 -preset ultrafast -pix_fmt yuv422p10le");
    let src = clip(&ffmpeg, &dir, "camera.mov", &args);
    let (made, _) = encode(&ffmpeg, &src, &for_people("prores_ks", "pcm_s24le", "mov"));
    let info = magvault::probe::ffprobe(&made);
    assert_eq!((info.codec.as_deref(), info.width, info.height), (Some("prores"), Some(640), Some(360)));
    assert_eq!(info.audio_channels.as_deref(), Some("1,1"));
    let text = run(&ffmpeg, &["-hide_banner", "-i", &made.display().to_string(), "-f", "null", "-"].map(String::from));
    assert!(text.contains("yuv422p10le"), "{text}");
}

#[test]
fn an_h265_file_for_people_has_closed_groups() {
    let Some((dir, ffmpeg)) = tools("h265") else { return };
    let src = clip(&ffmpeg, &dir, "sd.mov", &format!("-f lavfi -i testsrc2=s=640x360:r=25:d=2 {PICTURE}"));
    let (proxy, _) = encode(&ffmpeg, &src, &for_people("libx265", "aac", "mp4"));
    // Every keyframe is an IDR frame (NAL types 19 and 20), none an open group's (21).
    let raw = clip(&ffmpeg, &dir, "sd.hevc", &format!("-i {} -map 0:v -c copy", proxy.display()));
    let bytes = std::fs::read(raw).unwrap();
    let nals: Vec<u8> = bytes.windows(4).filter(|w| w[..3] == [0, 0, 1]).map(|w| w[3] >> 1 & 0x3f).collect();
    let count = |kinds: &[u8]| nals.iter().filter(|n| kinds.contains(n)).count();
    assert!(count(&[19, 20]) >= 2 && count(&[21]) == 0, "{nals:?}");
}
