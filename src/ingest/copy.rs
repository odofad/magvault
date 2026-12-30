//! The copy stage: rsync from the card (or staging) into a staging folder or the server's
//! spool, its progress relayed to the progress bar.

use super::*;

/// Copy `rels` from `src_root` into `dest` with rsync (PLAN.md "Copy method"). Stops on
/// Ctrl+C / SIGTERM (a SIGTERM to Magvault alone is passed on to rsync).
pub fn rsync_copy(src_root: &Path, rels: &[&str], dest: &Path, list_file: &Path, ui: &dyn Ui) -> Result<()> {
    rsync_to(src_root, rels, &dest.as_os_str().to_string_lossy(), list_file, Way::Copy, ui)
}

/// What an upload's progress is called.
const SENDING: &str = "uploading";

/// Which way rsync goes.
#[derive(Debug, Clone, Copy)]
pub enum Way<'a> {
    /// To a disk of this computer.
    Copy,
    /// To the server, with rsync's `-e …` (none: a test's server on this computer).
    Send(&'a [String]),
}

/// rsync into a local directory or a remote `host:path` destination. The file list is written to `list_file` and NUL-separated.
pub fn rsync_to(src_root: &Path, rels: &[&str], dest: &str, list_file: &Path, way: Way, ui: &dyn Ui) -> Result<()> {
    #[cfg(test)]
    if rels.iter().any(|r| crate::testkit::read_fault(&src_root.join(r)).is_err()) {
        return Err(rsync_failed("exit 23", ""));
    }
    let mut list = Vec::new();
    for r in rels {
        list.extend_from_slice(r.as_bytes());
        list.push(0);
    }
    std::fs::write(list_file, &list).ctx(format!("cannot write {}", list_file.display()))?;
    let mut src_arg = src_root.as_os_str().to_owned();
    src_arg.push("/");
    let dst_arg = if dest.ends_with('/') { dest.to_string() } else { format!("{dest}/") };
    ui.say(&format!("copying with rsync → {}", esc(&dst_arg)));
    let (label, extra) = match way {
        Way::Copy => ("copying", &[][..]),
        Way::Send(e) => (SENDING, e),
    };
    let started = std::time::Instant::now();
    crate::log::dbg(
        "rsync",
        &format!("start copying {files} → {}", esc(&dst_arg), files = crate::util::count(rels.len(), "file")),
    );
    let mut child = rsync_cmd(list_file, extra, &src_arg, &dst_arg)
        .spawn()
        .map_err(|e| Error::with(e.kind(), format!("cannot start rsync: {}", e.msg())))?;
    // rsync's progress (stdout) and messages (stderr) are passed on as they come: to the
    // terminal on the command line, as progress and lines in the TUI. The reader threads
    // hand them to this thread, which has the Ui.
    let (tx, rx) = std::sync::mpsc::channel::<Piece>();
    let out_thread = child.stdout.take().map(|o| {
        let tx = tx.clone();
        std::thread::spawn(move || read_progress(o, &tx))
    });
    let err_thread = child.stderr.take().map(|e| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(e).lines().map_while(|l| l.ok()) {
                if tx.send(Piece::Line(line)).is_err() {
                    break;
                }
            }
        })
    });
    drop(tx);
    let mut full = false;
    let mut pending = String::new();
    // Ctrl+C reaches rsync directly (same process group). A SIGTERM sent to Magvault
    // alone does not, so rsync is stopped here when a signal has been recorded.
    let status = loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(piece) => {
                full |= piece.says_full();
                relay(piece, &mut pending, label, ui);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            // Both pipes closed: rsync is ending.
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(100)),
        }
        if let Some(st) = child.try_wait().ctx("waiting for rsync")? {
            break st;
        }
        if interrupt::requested() {
            interrupt::stop_child(&mut child);
            crate::log::dbg("rsync", "stopped by an interrupt");
            return Err(interrupt::error());
        }
    };
    for t in [out_thread, err_thread].into_iter().flatten() {
        // A reader thread that panicked only loses the tool's output, not its exit status.
        let _ = t.join();
    }
    for piece in rx.try_iter() {
        full |= piece.says_full();
        relay(piece, &mut pending, label, ui);
    }
    crate::log::dbg(
        "rsync",
        &format!("end copying → {} ({status}, {:.1} s)", esc(&dst_arg), started.elapsed().as_secs_f64()),
    );
    interrupt::check()?;
    if !status.success() {
        let how = status.code().map_or("killed".into(), |c| format!("exit {c}"));
        let why = if full { full_words(way) } else { "" };
        return Err(rsync_failed(&how, why));
    }
    Ok(())
}

/// rsync ended with an error: `how` it ended, and `why` when that is known.
fn rsync_failed(how: &str, why: &str) -> Error {
    Error::with(ErrorKind::ToolFailed, format!("{why}rsync failed ({how}); nothing committed"))
}

/// A full disk, and whose it is.
fn full_words(way: Way) -> &'static str {
    match way {
        Way::Copy => "the disk copied to is full (or its quota): ",
        Way::Send(_) => "the server is full (its disk or its quota): ",
    }
}

/// The rsync a copy runs. Unit tests on a machine without rsync use the test double
/// `tests/fake-bin/rsync` (as tests/e2e.sh does).
/// The rsync command line for one copy or upload; the caller spawns it.
fn rsync_cmd(list_file: &Path, extra: &[String], src_arg: &std::ffi::OsStr, dst_arg: &str) -> Cmd {
    Cmd::new(rsync_program())
        .arg("-t")
        .arg("--no-links")
        .arg("--no-devices")
        .arg("--no-specials")
        // New folders 0770 and files 0660 (then the umask: 007 under the gate, so a client's
        // upload is group-writable all the way down). Without
        // --perms rsync takes these as the source's modes, so a card's 0755 is not kept.
        .arg("--chmod=Dug=rwx,Fug=rw,o=")
        .arg("--from0")
        .arg(format!("--files-from={}", list_file.display()))
        .arg("--info=progress2")
        .arg("--outbuf=L")
        .args(extra)
        .arg(src_arg)
        .arg(dst_arg)
        .c_locale()
        // Magvault's process group and stdin, as before: a Ctrl+C on the terminal reaches
        // rsync too. A copy has no wall-clock timeout; interrupts stop it (below).
        .same_group()
        .keep_stdin()
}

fn rsync_program() -> std::path::PathBuf {
    #[cfg(test)]
    {
        let on_path =
            std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("rsync").is_file()));
        if !on_path {
            return std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-bin/rsync"));
        }
    }
    "rsync".into()
}

/// What rsync wrote, handed from its reader threads to the thread that has the Ui.
enum Piece {
    /// Bytes of its `--info=progress2` output (stdout).
    Progress(Vec<u8>),
    /// A line of its messages (stderr).
    Line(String),
}

impl Piece {
    fn says_full(&self) -> bool {
        matches!(self, Piece::Line(l) if crate::util::says_full(l))
    }
}

/// Read rsync's progress output as it comes.
fn read_progress(mut o: std::process::ChildStdout, tx: &std::sync::mpsc::Sender<Piece>) {
    use std::io::Read;
    let mut buf = [0u8; 4096];
    while let Ok(n) = o.read(&mut buf) {
        if n == 0 || tx.send(Piece::Progress(buf[..n].to_vec())).is_err() {
            break;
        }
    }
}

/// Pass rsync's output on: its progress raw where the Ui passes it through (the command
/// line), else as progress (bytes, and the total worked out from the percentage); its
/// messages as lines.
fn relay(piece: Piece, pending: &mut String, label: &str, ui: &dyn Ui) {
    match piece {
        Piece::Line(line) => ui.say(&format!("rsync: {line}")),
        Piece::Progress(raw) => {
            if ui.pass_through(&raw) {
                return;
            }
            pending.push_str(&String::from_utf8_lossy(&raw));
            while let Some(i) = pending.find(['\r', '\n']) {
                let chunk: String = pending.drain(..=i).collect();
                if let Some((done, total)) = parse_progress2(&chunk) {
                    ui.progress(label, done, total);
                }
            }
        }
    }
}

/// `   1,234,567  45%   12.34MB/s    0:00:05 (xfr#3, to-chk=2/10)` → (bytes, total).
/// A newer rsync (3.5) writes the bytes with their unit: `1,234,567B`.
///
/// ```text
/// parse_progress2("     1,000,000  50%  1.00MB/s  0:00:01") == Some((1_000_000, 2_000_000))
/// ```
pub fn parse_progress2(line: &str) -> Option<(u64, u64)> {
    let mut it = line.split_whitespace();
    let bytes: u64 = it.next()?.trim_end_matches('B').replace(',', "").parse().ok()?;
    let pct: u64 = it.next()?.strip_suffix('%')?.parse().ok()?;
    let total = if pct == 0 { bytes.max(1) * 100 } else { bytes * 100 / pct.min(100) };
    Some((bytes, total.max(bytes)))
}

/// The sending to the server begins, said at once: rsync's first word on a slow line can
/// take a while.
pub fn sending_begins(ui: &dyn Ui, total: u64) {
    if ui.progress_every().is_some() {
        ui.progress(SENDING, 0, total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::Recorder;

    /// A front end that passes rsync's progress through raw (the command line).
    #[derive(Default)]
    struct Raw(Recorder, std::sync::Mutex<Vec<u8>>);
    impl Ui for Raw {
        fn say(&self, line: &str) {
            self.0.say(line);
        }
        fn progress_every(&self) -> Option<Duration> {
            self.0.progress_every()
        }
        fn progress(&self, label: &str, done: u64, total: u64) {
            self.0.progress(label, done, total);
        }
        fn progress_end(&self, label: &str, done: u64, total: u64) {
            self.0.progress_end(label, done, total);
        }
        fn pass_through(&self, raw: &[u8]) -> bool {
            self.1.lock().unwrap().extend_from_slice(raw);
            true
        }
        fn confirm(&self, question: &str) -> Result<bool> {
            self.0.confirm(question)
        }
        fn choose(&self, question: &str, options: &[&str]) -> Result<Option<usize>> {
            self.0.choose(question, options)
        }
    }

    #[test]
    fn a_full_disk_is_said_with_whose_it_is() {
        let line = r#"rsync: [receiver] write failed on "x": Disk quota exceeded (122)"#;
        assert!(Piece::Line(line.into()).says_full() && !Piece::Line("connection reset".into()).says_full());
        assert!(full_words(Way::Send(&[])).starts_with("the server is full"));
        assert!(full_words(Way::Copy).starts_with("the disk copied to is full"));
    }

    #[test]
    fn rsync_output_reaches_the_ui_as_lines_and_progress_or_raw_where_the_ui_passes_it_through() {
        let ui = Recorder::default();
        let mut pending = String::new();
        relay(Piece::Line("connection reset".into()), &mut pending, "copying", &ui);
        // A progress line split over two reads is drawn once it is complete.
        relay(Piece::Progress(b"   1,000  50%  1.00kB/s".to_vec()), &mut pending, "copying", &ui);
        assert!(ui.progress.lock().unwrap().is_empty());
        relay(Piece::Progress(b"  0:00:01\r   2,000 100%".to_vec()), &mut pending, "copying", &ui);
        assert_eq!(*ui.lines.lock().unwrap(), ["rsync: connection reset"]);
        assert_eq!(*ui.progress.lock().unwrap(), [("copying".to_string(), 1_000, 2_000)]);
        assert_eq!(pending, "   2,000 100%", "the unfinished line waits for the next read");

        let raw = Raw::default();
        let mut pending = String::new();
        relay(Piece::Progress(b"   1,000  50%\r".to_vec()), &mut pending, "copying", &raw);
        assert_eq!(*raw.1.lock().unwrap(), b"   1,000  50%\r", "passed through as it came");
        assert!(raw.0.progress.lock().unwrap().is_empty() && pending.is_empty(), "and not parsed");
    }

    #[test]
    fn a_card_file_s_modes_are_not_kept_files_lose_exec_and_others_get_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let root = crate::testkit::scratch("rsync-modes");
        let (src, dst) = (root.join("card"), root.join("mag"));
        std::fs::create_dir_all(src.join("A")).unwrap();
        std::fs::write(src.join("A/C1.MP4"), b"x").unwrap();
        // exFAT shows every file as 0755.
        std::fs::set_permissions(src.join("A/C1.MP4"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        rsync_copy(&src, &["A/C1.MP4"], &dst, &root.join("list"), &Recorder::default()).unwrap();
        let mode = |p: &str| std::fs::metadata(dst.join(p)).unwrap().permissions().mode() & 0o777;
        let file = mode("A/C1.MP4");
        assert_eq!((file & 0o111, file & 0o007, file & 0o600), (0, 0, 0o600), "{file:o}");
        assert_eq!(mode("A") & 0o007, 0, "{:o}", mode("A"));
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rsync_progress_lines_give_the_bytes_and_a_total_from_the_percentage() {
        let line = "     1,000,000  50%   12.34MB/s    0:00:05 (xfr#3, to-chk=2/10)\r";
        assert_eq!(parse_progress2(line), Some((1_000_000, 2_000_000)));
        assert_eq!(parse_progress2("  2,000,000 100%  1.00MB/s  0:00:01"), Some((2_000_000, 2_000_000)));
        assert_eq!(parse_progress2("  500   0%  0.00kB/s  0:00:00"), Some((500, 50_000)), "0 %: never below the bytes");
        let line = "    300,000,000B 100%  308MB/s    0:00:00 (xfr#1, to-chk=0/1)  \r";
        assert_eq!(parse_progress2(line), Some((300_000_000, 300_000_000)), "rsync 3.5 names the unit");
        assert_eq!(parse_progress2("sending incremental file list"), None);
        assert_eq!(parse_progress2(""), None);
    }
}
