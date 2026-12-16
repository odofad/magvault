//! ffmpeg: where it is (looked up again while missing, checked before each job), the command
//! line of one clip under the proxy rules, and one run with progress and cancellation.

use crate::cmd::Cmd;
use crate::error::Result;
use crate::profiles::{EncoderProfile, RateControl};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static FFMPEG_CONF: OnceLock<PathBuf> = OnceLock::new();

static FFMPEG: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// `ffmpeg: <path>` from magvault.conf (set once at config load).
pub fn configure_ffmpeg(path: Option<&str>) {
    if let Some(p) = path.map(str::trim).filter(|p| !p.is_empty()) {
        // Set once at config load; a second load keeps the first value.
        let _ = FFMPEG_CONF.set(PathBuf::from(p));
    }
}

/// Where ffmpeg is: on PATH, else the `ffmpeg:` path, else the usual places (as ffprobe).
/// Looked up again while not found (D1), and checked before each job (it may be removed).
pub fn ffmpeg_path() -> Option<PathBuf> {
    crate::probe::cached_tool(&FFMPEG, || {
        crate::probe::search_tool(
            "ffmpeg",
            std::env::var_os("PATH"),
            FFMPEG_CONF.get(),
            &["/usr/bin", "/usr/local/bin", "/snap/bin"],
        )
    })
}

pub const FFMPEG_MISSING: &str = "ffmpeg not found (PATH, `ffmpeg:` in magvault.conf, /usr/bin, /usr/local/bin): encoder jobs stay queued until it is installed";

/// Output width for a height, keeping the source aspect, rounded to even.
pub fn even_width(src_w: i64, src_h: i64, h: u32) -> u32 {
    let w = (src_w as f64 * h as f64 / src_h as f64 / 2.0).round() as u32 * 2;
    w.max(2)
}

/// Where a VAAPI profile's clip is decoded. The GPU first: decode, scale and encode all stay
/// on the card, and the CPU only moves packets. The CPU decodes only a clip the card cannot
/// (a 4:2:2 or other profile its decoder lacks); the CPU profile is the last resort.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decode {
    Gpu,
    Cpu,
}

/// Whether the source is interlaced (ffprobe `field_order`): such a proxy is deinterlaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scan {
    Progressive,
    Interlaced,
}

/// The ffmpeg command line for one clip (without the program name). `src_wh`: the source
/// size (needed for VAAPI scaling). `device`: the render device for a VAAPI profile, and
/// `decode` where its clips are decoded (a CPU profile always decodes on the CPU).
pub fn ffmpeg_args(
    p: &EncoderProfile,
    src: &Path,
    out: &Path,
    src_wh: Option<(i64, i64)>,
    device: &Path,
    decode: Decode,
    scan: Scan,
) -> Result<Vec<String>> {
    let mut a: Vec<String> =
        ["-hide_banner", "-nostdin", "-y", "-loglevel", "error"].iter().map(|s| s.to_string()).collect();
    let gpu_decode = p.vaapi() && decode == Decode::Gpu;
    if gpu_decode {
        // Decoded frames stay in GPU memory; scale_vaapi and the encoder take them there.
        a.extend(
            ["-hwaccel", "vaapi", "-hwaccel_device", &device.display().to_string(), "-hwaccel_output_format", "vaapi"]
                .iter()
                .map(|s| s.to_string()),
        );
    } else if p.vaapi() {
        a.extend(["-vaapi_device".to_string(), device.display().to_string()]);
    }
    a.extend(["-i".to_string(), src.display().to_string()]);
    // First video stream, every audio stream (each keeps its channels: no -ac), nothing else.
    a.extend(
        ["-map", "0:v:0", "-map", "0:a?", "-map_metadata", "0", "-fps_mode", "passthrough"]
            .iter()
            .map(|s| s.to_string()),
    );
    let vf = video_filter(p, src_wh, decode, scan)?;
    a.extend(["-vf".to_string(), vf, "-c:v".to_string(), p.codec.clone()]);
    match &p.rate {
        RateControl::Crf(n) => a.extend(["-crf".to_string(), n.to_string()]),
        RateControl::Bitrate(b) => a.extend(["-b:v".to_string(), b.clone()]),
        RateControl::Qp(n) => a.extend(["-rc_mode".to_string(), "CQP".to_string(), "-qp".to_string(), n.to_string()]),
    }
    if let Some(pr) = &p.preset {
        a.extend(["-preset".to_string(), pr.clone()]);
    }
    a.extend(["-c:a".to_string(), p.audio_codec.clone()]);
    if let Some(b) = &p.audio_bitrate {
        a.extend(["-b:a".to_string(), b.clone()]);
    }
    let muxer = match p.container.as_str() {
        "mkv" => "matroska",
        c => c,
    };
    if muxer == "mp4" || muxer == "mov" {
        a.extend(["-movflags".to_string(), "+faststart".to_string()]);
    }
    a.extend([
        "-f".to_string(),
        muxer.to_string(),
        "-progress".to_string(),
        "pipe:1".to_string(),
        "-nostats".to_string(),
        out.display().to_string(),
    ]);
    Ok(a)
}

/// The `-vf` chain: 8-bit 4:2:0 at the profile's height. Decoded on the GPU, the frames are
/// already on the card (no upload). Interlaced video is deinterlaced first, one frame per
/// frame, so the proxy keeps the source's frame rate (25i → 25p; serval retest 5a74744).
fn video_filter(p: &EncoderProfile, src_wh: Option<(i64, i64)>, decode: Decode, scan: Scan) -> Result<String> {
    let interlaced = scan == Scan::Interlaced;
    Ok(if p.vaapi() {
        // PLAN.md: 8-bit 4:2:0 for every camera, scaled on the GPU, width from the source.
        // Decoded on the GPU, scale_vaapi also converts (10-bit P010 to nv12) on the card.
        let upload = match (decode, interlaced) {
            (Decode::Gpu, false) => "",
            // Bob: no reference frames held back, so no frame is lost at the clip's ends
            // (the default motion-adaptive mode gave 127 of 130; serval close-out a6e31e8).
            (Decode::Gpu, true) => "deinterlace_vaapi=mode=bob:rate=frame,",
            (Decode::Cpu, false) => "format=nv12,hwupload,",
            (Decode::Cpu, true) => "bwdif=mode=send_frame,format=nv12,hwupload,",
        };
        match (p.height, src_wh) {
            (Some(h), Some((w0, h0))) if w0 > 0 && h0 > 0 => {
                format!("{upload}scale_vaapi=w={}:h={h}:format=nv12", even_width(w0, h0, h))
            }
            (Some(_), _) => {
                crate::bail!("source size unknown (ffprobe found no video size); the GPU needs it to scale")
            }
            (None, _) => format!("{upload}scale_vaapi=format=nv12"),
        }
    } else {
        let deint = if interlaced { "bwdif=mode=send_frame," } else { "" };
        match p.height {
            Some(h) => format!("{deint}scale=-2:{h},format=yuv420p"),
            None => format!("{deint}format=yuv420p"),
        }
    })
}

/// The proxy / output file for a clip: the relative path with the container's extension
/// added (`A001.MOV` → `A001.MOV.mp4`), so two clips that differ only in extension do not
/// collide, and folders mirror the mag (PLAN.md "Directory layout": relative path preserved).
pub fn output_rel(rel: &str, container: &str) -> String {
    format!("{rel}.{container}")
}

pub(super) enum ClipEnd {
    Done,
    Failed(String),
    Cancelled,
    Stopped,
}

/// Kill ffmpeg's whole process group (it was started as its own group): nothing it started
/// keeps running or keeps its output pipes open.
fn kill_group(child: &mut std::process::Child) {
    crate::sys::signal_group(child.id(), crate::sys::SIGKILL);
    // The process group was killed above; the child may be gone already.
    let _ = child.kill();
}

/// One ffmpeg run, with progress (0.0–1.0 of the clip) and cancellation.
pub(super) fn encode_clip(
    ffmpeg: &Path,
    args: &[String],
    out_tmp: &Path,
    duration_ms: Option<i64>,
    mut on_progress: impl FnMut(f64) -> bool,
    stop: &AtomicBool,
) -> ClipEnd {
    // Its own process group: a Ctrl-C on serve's terminal reaches serve, which stops the
    // worker (the job goes back to the queue), not ffmpeg directly (which would fail the clip).
    // (Cmd::spawn: its own process group, an empty stdin, stdout and stderr piped.)
    let mut child = match Cmd::new(ffmpeg).args(args).spawn() {
        Ok(c) => c,
        Err(e) => return ClipEnd::Failed(e.into_msg()),
    };
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        // What was read is kept; ffmpeg's exit status says the rest.
        let _ = std::io::Read::read_to_string(&mut BufReader::new(stderr), &mut s);
        s
    });
    let (tx, rx) = std::sync::mpsc::channel::<f64>();
    let dur = duration_ms.filter(|d| *d > 0);
    let out_thread = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(|l| l.ok()) {
            if let (Some(v), Some(d)) =
                (line.strip_prefix("out_time_us=").or_else(|| line.strip_prefix("out_time_ms=")), dur)
            {
                if let Ok(us) = v.trim().parse::<i64>() {
                    // The encode loop has stopped listening (done or cancelled).
                    let _ = tx.send((us as f64 / 1000.0 / d as f64).clamp(0.0, 1.0));
                }
            }
        }
    });
    let mut last = Instant::now() - Duration::from_secs(5);
    let mut frac = 0.0;
    let end = loop {
        while let Ok(f) = rx.try_recv() {
            frac = f;
        }
        if stop.load(Ordering::SeqCst) {
            kill_group(&mut child);
            break ClipEnd::Stopped;
        }
        if last.elapsed() >= Duration::from_secs(1) {
            last = Instant::now();
            if !on_progress(frac) {
                kill_group(&mut child);
                break ClipEnd::Cancelled;
            }
        }
        match child.try_wait() {
            Ok(Some(st)) if st.success() => break ClipEnd::Done,
            Ok(Some(st)) => {
                // The progress reader only feeds progress; a panic there loses only progress.
                let _ = out_thread.join();
                let err = err_thread.join().unwrap_or_default();
                let first = err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("no error output").to_string();
                // Cleanup of the partial output; a leftover is replaced by the next run.
                let _ = std::fs::remove_file(out_tmp);
                return ClipEnd::Failed(format!(
                    "ffmpeg {}: {first}",
                    st.code().map(|c| format!("exit {c}")).unwrap_or_else(|| "killed".into())
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => break ClipEnd::Failed(format!("ffmpeg: {e}")),
        }
    };
    // Reaping only; the clip's result is already decided.
    let _ = child.wait();
    // The progress reader only feeds progress; a panic there loses only progress.
    let _ = out_thread.join();
    // Its text is only used on failure, which was handled above.
    let _ = err_thread.join();
    if !matches!(end, ClipEnd::Done) {
        // Cleanup of the partial output; a leftover is replaced by the next run.
        let _ = std::fs::remove_file(out_tmp);
    }
    end
}

/// ffmpeg's own words when the VAAPI device cannot be opened. Matched by wording because
/// ffmpeg's exit code does not say why it failed (rulebook §4 exception, kept on purpose).
const VAAPI_DEVICE_ERRORS: &[&str] =
    &["Device creation failed", "Failed to initialise VAAPI", "No VA display found", "vaInitialize failed"];

/// The render device itself could not be opened: no clip will run on the GPU, so the rest of
/// the job goes to the CPU profile at once.
pub(super) fn device_failed(err: &str) -> bool {
    VAAPI_DEVICE_ERRORS.iter().any(|m| err.contains(m))
}

/// A VAAPI encode's failure, with a hint when the device could not be opened (Slice 4
/// report: "ffmpeg exit 187: Device creation failed: -542398533." is accurate but hard to read).
pub(super) fn with_vaapi_hint(err: String, device: &Path) -> String {
    if device_failed(&err) {
        format!(
            "{err} (the VAAPI device {} could not be used: check vaapi_device in magvault.conf; is magvault in group render? check with vainfo)",
            device.display()
        )
    } else {
        err
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::parse_encoder;

    fn prof(name: &str) -> EncoderProfile {
        let text = match name {
            "default-320p" => include_str!("../../share/encoders/default-320p.enc"),
            "default-320p-gpu" => include_str!("../../share/encoders/default-320p-gpu.enc"),
            _ => include_str!("../../share/encoders/hevc-hq.enc"),
        };
        parse_encoder(Path::new(&format!("{name}.enc")), text).unwrap()
    }

    #[test]
    fn a_vaapi_device_failure_gets_a_hint() {
        let dev = Path::new("/dev/dri/renderD128");
        let e = with_vaapi_hint("ffmpeg exit 187: Device creation failed: -542398533.".into(), dev);
        assert_eq!(
            e,
            "ffmpeg exit 187: Device creation failed: -542398533. (the VAAPI device /dev/dri/renderD128 could not be used: check vaapi_device in magvault.conf; is magvault in group render? check with vainfo)"
        );
        // Any other failure keeps ffmpeg's words alone.
        let other = "ffmpeg exit 1: C0001.MP4: Invalid data found when processing input";
        assert_eq!(with_vaapi_hint(other.into(), dev), other);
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
        let a = ffmpeg_args(
            &prof("default-320p"),
            Path::new("/m/A001.MOV"),
            Path::new("/p/.A001.MOV.mp4.partial"),
            Some((3840, 2160)),
            Path::new("/dev/dri/renderD128"),
            Decode::Gpu,
            Scan::Progressive,
        )
        .unwrap();
        let s = a.join(" ");
        assert!(s.starts_with("-hide_banner -nostdin -y -loglevel error -i /m/A001.MOV -map 0:v:0 -map 0:a? "), "{s}");
        assert!(s.contains("-fps_mode passthrough"), "frame rate exact: {s}");
        assert!(s.contains("-vf scale=-2:320,format=yuv420p -c:v libx264 -crf 23 -preset veryfast"), "{s}");
        assert!(s.contains("-c:a aac -b:a 128k"), "{s}");
        assert!(!s.contains(" -ac ") && !s.contains(" -r ") && !s.contains("vaapi"), "no downmix, no rate change: {s}");
        assert!(s.ends_with("-f mp4 -progress pipe:1 -nostats /p/.A001.MOV.mp4.partial"), "{s}");
        // Interlaced: deinterlaced one frame per frame first (25i stays 25).
        let i = ffmpeg_args(
            &prof("default-320p"),
            Path::new("/m/x"),
            Path::new("/p/o"),
            None,
            Path::new("/d"),
            Decode::Cpu,
            Scan::Interlaced,
        )
        .unwrap()
        .join(" ");
        assert!(i.contains("-vf bwdif=mode=send_frame,scale=-2:320,format=yuv420p"), "{i}");
    }

    #[test]
    fn vaapi_args_decode_scale_and_encode_on_the_gpu_with_a_computed_width() {
        let scanned = |decode, scan| {
            ffmpeg_args(
                &prof("default-320p-gpu"),
                Path::new("/m/C0001.MP4"),
                Path::new("/p/o"),
                Some((1920, 1080)),
                Path::new("/dev/dri/renderD128"),
                decode,
                scan,
            )
            .unwrap()
            .join(" ")
        };
        let gpu = |decode| scanned(decode, Scan::Progressive);
        // Interlaced: deinterlaced on the card when it decodes, with bwdif before the upload
        // when the CPU decodes; one frame per frame either way.
        let s = scanned(Decode::Gpu, Scan::Interlaced);
        assert!(s.contains("-vf deinterlace_vaapi=mode=bob:rate=frame,scale_vaapi=w=568:h=320:format=nv12 "), "{s}");
        let s = scanned(Decode::Cpu, Scan::Interlaced);
        assert!(s.contains("-vf bwdif=mode=send_frame,format=nv12,hwupload,scale_vaapi=w=568"), "{s}");
        let s = gpu(Decode::Gpu);
        assert!(
            s.contains(
                "-hwaccel vaapi -hwaccel_device /dev/dri/renderD128 -hwaccel_output_format vaapi -i /m/C0001.MP4"
            ),
            "{s}"
        );
        assert!(
            s.contains("-vf scale_vaapi=w=568:h=320:format=nv12 -c:v h264_vaapi -rc_mode CQP -qp 26"),
            "frames never leave the card: {s}"
        );
        assert!(!s.contains("hwupload") && !s.contains("-vaapi_device"), "{s}");
        // A clip the card cannot decode: decoded on the CPU, uploaded, still scaled and encoded on the GPU.
        let s = gpu(Decode::Cpu);
        assert!(s.contains("-vaapi_device /dev/dri/renderD128 -i /m/C0001.MP4"), "{s}");
        assert!(!s.contains("-hwaccel"), "{s}");
        assert!(
            s.contains(
                "-vf format=nv12,hwupload,scale_vaapi=w=568:h=320:format=nv12 -c:v h264_vaapi -rc_mode CQP -qp 26"
            ),
            "{s}"
        );
        assert!(!s.contains("-crf") && !s.contains("-preset"), "{s}");
        let no_size = ffmpeg_args(
            &prof("default-320p-gpu"),
            Path::new("/m/x"),
            Path::new("/p/o"),
            None,
            Path::new("/d"),
            Decode::Gpu,
            Scan::Progressive,
        );
        assert!(no_size.unwrap_err().msg().contains("source size unknown"));
        let hq = ffmpeg_args(
            &prof("hevc-hq"),
            Path::new("/m/x"),
            Path::new("/p/o"),
            None,
            Path::new("/d"),
            Decode::Gpu,
            Scan::Progressive,
        )
        .unwrap()
        .join(" ");
        assert!(hq.contains("-vf format=yuv420p -c:v libx265 -b:v 40M -preset medium"), "source size, no scale: {hq}");
    }

    #[test]
    fn output_names_do_not_collide() {
        assert_eq!(output_rel("DCIM/100CANON/MVI_0001.MOV", "mp4"), "DCIM/100CANON/MVI_0001.MOV.mp4");
        assert_ne!(output_rel("A001.MOV", "mp4"), output_rel("A001.MP4", "mp4"));
    }
}
