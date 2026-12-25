//! ffmpeg: where it is (looked up again while missing, checked before each job) and one run
//! with progress and cancellation. Its command line is `args`.

use crate::cmd::Cmd;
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

/// The proxy / output file for a clip: the relative path with the container's extension
/// added (`A001.MOV` → `A001.MOV.mp4`), so two clips that differ only in extension do not
/// collide, and folders mirror the mag (PLAN.md "Directory layout": relative path preserved).
pub fn output_rel(rel: &str, container: &str) -> String {
    format!("{rel}.{container}")
}

/// The frames of a finished encode, as ffmpeg counted them: its `fps` filter (the gaps), and
/// its progress (what `-fps_mode cfr` repeats before a picture that starts late).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Frames {
    pub written: u64,
    /// Repeated where the source has a gap, and left out where it has too many (PLAN.md D58).
    pub repeated: u64,
    pub left_out: u64,
}

impl Frames {
    /// One line of ffmpeg's progress: `frame=100`, `dup_frames=5`, `drop_frames=0`.
    fn read(&mut self, line: &str) {
        let Some((k, v)) = line.split_once('=') else { return };
        let Ok(n) = v.trim().parse() else { return };
        match k {
            "frame" => self.written = n,
            "dup_frames" => self.repeated = n,
            "drop_frames" => self.left_out = n,
            _ => {}
        }
    }

    /// These and what the `fps` filter counted.
    fn with(mut self, filter: Frames) -> Frames {
        self.repeated += filter.repeated;
        self.left_out += filter.left_out;
        self
    }

    /// The source's own count, when the proxy's is another.
    pub fn source_when_other(&self) -> Option<u64> {
        let other = self.repeated + self.left_out > 0;
        other.then(|| (self.written + self.left_out).saturating_sub(self.repeated))
    }
}

/// What ffmpeg wrote to stderr, as far as it is needed (`-loglevel level+verbose`).
#[derive(Debug, Default, PartialEq, Eq)]
struct Said {
    /// The first error, without its level.
    error: Option<String>,
    /// The `fps` filter's counts, added up: a clip whose picture changes its size has two.
    filter: Frames,
}

impl Said {
    fn read(&mut self, line: &str) {
        let line = line.trim();
        let error = line.contains("[error] ") || line.contains("[fatal] ");
        let marked = error || LEVELS.iter().any(|l| line.contains(l));
        if self.error.is_none() && !line.is_empty() && (error || !marked) {
            self.error = Some(line.replacen("[error] ", "", 1).replacen("[fatal] ", "", 1));
        }
        if let Some((left_out, repeated)) = filter_counts(line) {
            self.filter.left_out += left_out;
            self.filter.repeated += repeated;
        }
    }

    /// Everything until ffmpeg closes its stderr.
    fn of(stderr: impl std::io::Read) -> Said {
        let mut said = Said::default();
        // Split on bytes: a file name need not be UTF-8, and reading must not stop at one.
        for line in BufReader::new(stderr).split(b'\n').map_while(|l| l.ok()) {
            said.read(&String::from_utf8_lossy(&line));
        }
        said
    }
}

/// The marks of the lines that are not errors.
const LEVELS: &[&str] = &["[warning]", "[info]", "[verbose]", "[debug]"];

/// `[Parsed_fps_0 @ 0x…] [verbose] 120 frames in, 125 frames out; 0 frames dropped, 5 frames
/// duplicated.`: the frames left out and repeated.
fn filter_counts(line: &str) -> Option<(u64, u64)> {
    let counts = line.strip_prefix("[Parsed_fps_")?.split_once(" frames out; ")?.1;
    let (left_out, repeated) = counts.split_once(" frames dropped, ")?;
    Some((left_out.parse().ok()?, repeated.strip_suffix(" frames duplicated.")?.parse().ok()?))
}

pub(super) enum ClipEnd {
    Done(Frames),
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
    let err_thread = std::thread::spawn(move || Said::of(stderr));
    let (tx, rx) = std::sync::mpsc::channel::<f64>();
    let dur = duration_ms.filter(|d| *d > 0);
    let out_thread = std::thread::spawn(move || {
        let mut frames = Frames::default();
        for line in BufReader::new(stdout).lines().map_while(|l| l.ok()) {
            if let (Some(v), Some(d)) =
                (line.strip_prefix("out_time_us=").or_else(|| line.strip_prefix("out_time_ms=")), dur)
            {
                if let Ok(us) = v.trim().parse::<i64>() {
                    // The encode loop has stopped listening (done or cancelled).
                    let _ = tx.send((us as f64 / 1000.0 / d as f64).clamp(0.0, 1.0));
                }
            }
            frames.read(&line);
        }
        frames
    });
    let mut last = Instant::now() - Duration::from_secs(5);
    let mut frac = 0.0;
    let mut end = loop {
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
            Ok(Some(st)) if st.success() => break ClipEnd::Done(Frames::default()),
            Ok(Some(st)) => {
                // The progress reader only feeds progress; a panic there loses only progress.
                let _ = out_thread.join();
                let first = err_thread.join().unwrap_or_default().error.unwrap_or_else(|| "no error output".into());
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
    // The progress reader feeds progress and the frame counts; a panic there loses only those.
    let counted = out_thread.join().unwrap_or_default();
    let said = err_thread.join().unwrap_or_default();
    if let ClipEnd::Done(frames) = &mut end {
        *frames = counted.with(said.filter);
    }
    if !matches!(end, ClipEnd::Done(_)) {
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
    fn the_frames_repeated_and_left_out_give_the_sources_count() {
        let mut f = Frames::default();
        for l in ["frame=40", "fps=99.5", "frame=105", "dup_frames=5", "drop_frames=0", "progress=end"] {
            f.read(l);
        }
        assert_eq!((f.written, f.source_when_other()), (105, Some(100)));
        assert_eq!(Frames { written: 100, ..Frames::default() }.source_when_other(), None, "the same count");
        assert_eq!(Frames { written: 90, repeated: 0, left_out: 10 }.source_when_other(), Some(100));
    }

    #[test]
    fn the_filters_counts_and_the_first_error_are_found_among_the_other_lines() {
        let text = "[Parsed_fps_0 @ 0x62] [verbose] 0 frames in, 0 frames out; 0 frames dropped, 0 frames duplicated.\n\
                    [h264 @ 0x61] [warning] an odd name\n\
                    [Parsed_fps_0 @ 0x71] [verbose] 120 frames in, 122 frames out; 3 frames dropped, 5 frames duplicated.\n";
        let said = Said::of(text.as_bytes());
        assert_eq!(said, Said { error: None, filter: Frames { written: 0, repeated: 5, left_out: 3 } });
        // With what is before a late picture (6), which ffmpeg's progress has.
        let all = Frames { written: 128, repeated: 6, left_out: 0 }.with(said.filter);
        assert_eq!((all.repeated, all.left_out, all.source_when_other()), (11, 3, Some(120)));
        let first = |t: &[u8]| Said::of(t).error;
        let e = first(b"[verbose] x\n\xff[VAAPI @ 0x5] [verbose] y\n[error] Device creation failed: -22.\n[fatal] z\n");
        assert_eq!(e.as_deref(), Some("Device creation failed: -22."), "as without the levels");
        let e = first(b"[in#0 @ 0x6] [error] Error opening input: No such file or directory\n");
        assert_eq!(e.as_deref(), Some("[in#0 @ 0x6] Error opening input: No such file or directory"));
        assert_eq!(first(b"\nunmarked\n").as_deref(), Some("unmarked"), "a line of no known level");
    }

    #[test]
    fn output_names_do_not_collide() {
        assert_eq!(output_rel("DCIM/100CANON/MVI_0001.MOV", "mp4"), "DCIM/100CANON/MVI_0001.MOV.mp4");
        assert_ne!(output_rel("A001.MOV", "mp4"), output_rel("A001.MP4", "mp4"));
    }
}
