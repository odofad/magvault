//! The copy stage: rsync from the card (or staging) into a staging folder or the server's
//! spool, its progress relayed to the progress bar.

use super::*;

/// Copy `rels` from `src_root` into `dest` with rsync (PLAN.md "Copy method"). Stops on
/// Ctrl+C / SIGTERM (a SIGTERM to Magvault alone is passed on to rsync).
pub fn rsync_copy(src_root: &Path, rels: &[&str], dest: &Path, list_file: &Path) -> Result<()> {
    rsync_to(src_root, rels, &dest.as_os_str().to_string_lossy(), list_file, &[])
}

/// rsync into a local directory or a remote `host:path` destination (`extra` = e.g.
/// `-e ssh …`). The file list is written to `list_file` and NUL-separated.
pub fn rsync_to(src_root: &Path, rels: &[&str], dest: &str, list_file: &Path, extra: &[String]) -> Result<()> {
    let mut list = Vec::new();
    for r in rels {
        list.extend_from_slice(r.as_bytes());
        list.push(0);
    }
    std::fs::write(list_file, &list).ctx(format!("cannot write {}", list_file.display()))?;
    let mut src_arg = src_root.as_os_str().to_owned();
    src_arg.push("/");
    let dst_arg = if dest.ends_with('/') { dest.to_string() } else { format!("{dest}/") };
    crate::say!("copying with rsync → {}", esc(&dst_arg));
    let label = if extra.is_empty() { "copying" } else { "uploading" };
    let started = std::time::Instant::now();
    crate::log::dbg("rsync", &format!("start {label} {} file(s) → {}", rels.len(), esc(&dst_arg)));
    let mut child = Command::new("rsync")
        .arg("-t")
        .arg("--no-links")
        .arg("--no-devices")
        .arg("--no-specials")
        .arg("--from0")
        .arg(format!("--files-from={}", list_file.display()))
        .arg("--info=progress2")
        .arg("--outbuf=L")
        .args(extra)
        .arg(&src_arg)
        .arg(&dst_arg)
        .env("LC_ALL", "C")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ctx("cannot start rsync")?;
    // rsync's progress (stdout) and messages (stderr) are passed on as they come: to the
    // terminal on the command line, as progress and lines in the TUI.
    let out_thread = child.stdout.take().map(|o| std::thread::spawn(move || relay_rsync_progress(o, label)));
    let err_thread = child.stderr.take().map(|e| {
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(e).lines().map_while(|l| l.ok()) {
                crate::say!("rsync: {line}");
            }
        })
    });
    // Ctrl+C reaches rsync directly (same process group). A SIGTERM sent to Magvault
    // alone does not, so rsync is stopped here when a signal has been recorded.
    let status = loop {
        if let Some(st) = child.try_wait().ctx("waiting for rsync")? {
            break st;
        }
        if interrupt::requested() {
            interrupt::stop_child(&mut child);
            crate::log::dbg("rsync", "stopped by an interrupt");
            return Err(interrupt::error());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    for t in [out_thread, err_thread].into_iter().flatten() {
        // A reader thread that panicked only loses the tool's output, not its exit status.
        let _ = t.join();
    }
    crate::log::dbg(
        "rsync",
        &format!("end {label} → {} ({status}, {:.1} s)", esc(&dst_arg), started.elapsed().as_secs_f64()),
    );
    interrupt::check()?;
    if !status.success() {
        crate::bail!(
            "rsync failed ({}); nothing committed",
            status.code().map_or("killed".into(), |c| format!("exit {c}"))
        );
    }
    Ok(())
}

/// Pass rsync `--info=progress2` output on: raw to stdout on the command line; as progress
/// (bytes, and the total worked out from the percentage) into the TUI.
fn relay_rsync_progress(mut o: std::process::ChildStdout, label: &'static str) {
    use std::io::{Read, Write};
    let mut buf = [0u8; 4096];
    let mut pending = String::new();
    while let Ok(n) = o.read(&mut buf) {
        if n == 0 {
            break;
        }
        if !crate::out::active() {
            let mut so = std::io::stdout();
            // Progress echo to the terminal; a closed stdout must not stop the copy.
            let _ = so.write_all(&buf[..n]);
            // Progress echo to the terminal; a closed stdout must not stop the copy.
            let _ = so.flush();
            continue;
        }
        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
        while let Some(i) = pending.find(['\r', '\n']) {
            let chunk: String = pending.drain(..=i).collect();
            if let Some((done, total)) = parse_progress2(&chunk) {
                crate::out::send(crate::out::Msg::Progress { label: label.into(), done, total });
            }
        }
    }
}

/// `   1,234,567  45%   12.34MB/s    0:00:05 (xfr#3, to-chk=2/10)` → (bytes, total).
///
/// ```text
/// parse_progress2("     1,000,000  50%  1.00MB/s  0:00:01") == Some((1_000_000, 2_000_000))
/// ```
pub fn parse_progress2(line: &str) -> Option<(u64, u64)> {
    let mut it = line.split_whitespace();
    let bytes: u64 = it.next()?.replace(',', "").parse().ok()?;
    let pct: u64 = it.next()?.strip_suffix('%')?.parse().ok()?;
    let total = if pct == 0 { bytes.max(1) * 100 } else { bytes * 100 / pct.min(100) };
    Some((bytes, total.max(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsync_progress_lines_give_the_bytes_and_a_total_from_the_percentage() {
        let line = "     1,000,000  50%   12.34MB/s    0:00:05 (xfr#3, to-chk=2/10)\r";
        assert_eq!(parse_progress2(line), Some((1_000_000, 2_000_000)));
        assert_eq!(parse_progress2("  2,000,000 100%  1.00MB/s  0:00:01"), Some((2_000_000, 2_000_000)));
        assert_eq!(parse_progress2("  500   0%  0.00kB/s  0:00:00"), Some((500, 50_000)), "0 %: never below the bytes");
        assert_eq!(parse_progress2("sending incremental file list"), None);
        assert_eq!(parse_progress2(""), None);
    }
}
