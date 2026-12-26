//! Shared plain-text helpers: `key: value` parsing and atomic writes.

use crate::error::{Context, Result};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Parse a config-style file (`path.conf`, `magvault.conf`, `.cam`, `.enc`).
/// - `#` at line start is a comment; ` #` after a value starts an inline comment
///   (PLAN.md's `.enc` example uses `type: 320p   # 320p | hq | custom`).
/// - Separator is `:`; `key=value` is also accepted.
pub fn parse_config(text: &str) -> Vec<(String, String)> {
    parse_config_numbered(text).into_iter().map(|(_, k, v)| (k, v)).collect()
}

/// [`parse_config`] with each pair's line number (from 1), for errors that name the line.
pub fn parse_config_numbered(text: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim_end_matches('\r');
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let colon = t.find(':');
        let eq = t.find('=');
        let idx = match (colon, eq) {
            (Some(c), Some(e)) => c.min(e),
            (Some(c), None) => c,
            (None, Some(e)) => e,
            (None, None) => continue,
        };
        let key = t[..idx].trim();
        if key.is_empty() || key.contains(char::is_whitespace) {
            continue;
        }
        let mut value = &t[idx + 1..];
        if let Some(pos) = find_inline_comment(value) {
            value = &value[..pos];
        }
        out.push((i + 1, key.to_string(), value.trim().to_string()));
    }
    out
}

fn find_inline_comment(v: &str) -> Option<usize> {
    let b = v.as_bytes();
    (1..b.len()).find(|&i| b[i] == b'#' && (b[i - 1] == b' ' || b[i - 1] == b'\t'))
}

/// Comma-separated list, trimmed, empty items dropped.
pub fn split_list(v: &str) -> Vec<String> {
    v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// A file's version line (rulebook §17): `format: <name>/<version>`, its first line.
pub fn version_line(format: &str) -> String {
    format!("format: {format}\n")
}

/// What a reader reads of a file whose version line is `format`: the text after that line,
/// or the whole text when the file has none (every file written before Wave 6, which adds
/// the lines in two steps, readers first). A first line naming another format or version
/// is refused: this build cannot read that file.
pub fn versioned<'a>(text: &'a str, format: &str) -> std::result::Result<&'a str, String> {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let Some(named) = first.trim_end_matches('\r').strip_prefix("format:") else {
        return Ok(text);
    };
    let named = named.trim();
    if named == format {
        Ok(rest)
    } else {
        Err(format!("unknown format {named:?}: this build reads {format}"))
    }
}

/// The version line's format when it names a **newer** version of `format`'s own family
/// (`magvault-magcard/2` for `magvault-magcard/1`), else `None`. A program that rewrites a
/// card refuses such a file: it would drop what the newer version added (PLAN.md D3, the
/// version guard).
pub fn newer_version(text: &str, format: &str) -> Option<String> {
    let first = text.lines().next()?.trim_end_matches('\r').strip_prefix("format:")?.trim();
    let (family, have) = format.rsplit_once('/')?;
    let (named_family, named) = first.rsplit_once('/')?;
    let newer = named_family == family && named.parse::<u32>().ok()? > have.parse::<u32>().ok()?;
    newer.then(|| first.to_string())
}

/// What a program says when it will not rewrite a newer card: `<what> is <named>, newer than
/// this build writes (<format>): not changed; update Magvault on this machine`.
pub fn newer_refusal(what: &str, named: &str, format: &str) -> String {
    format!("{what} is {named}, newer than this build writes ({format}): not changed; update Magvault on this machine")
}

/// A value that will be written into a card (header value or list-section field).
/// Pipes and control characters are refused (PLAN.md Implementation defaults).
pub fn check_card_field(what: &str, v: &str) -> Result<()> {
    if v.contains('|') {
        crate::bail!("{what} contains '|', which is the card field separator: {v:?}");
    }
    if v.chars().any(|c| c.is_control()) {
        crate::bail!("{what} contains a control character (newline, tab, …): {v:?}");
    }
    Ok(())
}

/// Change a state file this program reads and writes back whole (`format` is its version
/// line): `change` runs holding an exclusive lock on `.<name>.lock` beside it, so two
/// processes (the TUI and a command) never write over each other's change, and only when
/// the file is missing or readable in this version. A file that cannot be read, or that a
/// newer build wrote, is never rewritten from an empty read: the error says why.
///
/// `change` gets the file's text, `None` when there is no file.
///
/// # Errors
/// The lock cannot be taken, the file cannot be read or is in another version, or
/// `change` fails.
pub fn rewrite<T>(path: &Path, format: &str, change: impl FnOnce(Option<&str>) -> Result<T>) -> Result<T> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).ctx(format!("cannot create {}", dir.display()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let lock_path = dir.join(format!(".{name}.lock"));
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .ctx(format!("cannot open {}", lock_path.display()))?;
    lock.lock().ctx(format!("cannot lock {}", lock_path.display()))?;
    let text = match std::fs::read_to_string(path) {
        Ok(text) => {
            versioned(&text, format)
                .map_err(|e| crate::error::Error::new(format!("{} not changed: {e}", path.display())))?;
            Some(text)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).ctx(format!("cannot read {}; not changed", path.display())),
    };
    change(text.as_deref())
}

/// Write via `<name>.tmp` + fsync + rename + fsync(dir).
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    write_replace(path, data, None, Durability::Synced)
}

/// [`atomic_write`] with the file's mode set on the temp file before the rename, so no
/// reader ever sees the file with the umask's mode (`0o640` for serve's group, `0o660` for a
/// request). A mode that cannot be set is an error, not ignored (maintainability audit
/// 2026-12-19, C13).
pub fn atomic_write_mode(path: &Path, data: &[u8], mode: u32) -> Result<()> {
    write_replace(path, data, Some(mode), Durability::Synced)
}

/// [`atomic_write_mode`] without the fsync, for a file rewritten every few seconds whose
/// loss in a crash costs nothing (serve's heartbeat): the same safe temp file and rename.
pub fn replace_quickly(path: &Path, data: &[u8], mode: u32) -> Result<()> {
    write_replace(path, data, Some(mode), Durability::Quick)
}

/// A list published for clients (or other readers) in `dir`: written with mode
/// [`crate::layout::SHARED_FILE`], and
/// only when its text changed, so a reader's rsync sees no change for nothing. A list that
/// is missing or cannot be read is written again.
pub fn publish(dir: &Path, name: &str, text: &str) -> Result<()> {
    let path = dir.join(name);
    match std::fs::read_to_string(&path) {
        Ok(old) if old == text => Ok(()),
        _ => atomic_write_mode(&path, text.as_bytes(), crate::layout::SHARED_FILE),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Durability {
    Synced,
    Quick,
}

/// Remove the temp files of writes whose process is gone (`.<name>.<pid>.<8 hex>.tmp`, see
/// [`atomic_write`]): a write killed between its temp file and its rename leaves one. A temp
/// file of a running process (or of a pid used again) is kept. Returns the names removed.
pub fn sweep_temps(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut gone = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(pid) = temp_pid(&name) else { continue };
        if !Path::new(&format!("/proc/{pid}")).exists() && std::fs::remove_file(e.path()).is_ok() {
            gone.push(name);
        }
    }
    gone.sort();
    gone
}

/// Remove the files of `dir` that `is` takes by name and that are older than `keep` seconds.
/// One that cannot be removed is tried again the next time.
pub fn remove_old(dir: &Path, keep: i64, now: i64, is: impl Fn(&str) -> bool) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let at = e.metadata().and_then(|m| m.modified()).map(crate::time::system_time_secs);
        if is(&e.file_name().to_string_lossy()) && at.is_ok_and(|t| now - t > keep) {
            // Tried again the next time.
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The pid in a temp file name of [`atomic_write`]; `None` for any other name.
fn temp_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix('.')?.strip_suffix(".tmp")?;
    let mut back = rest.rsplitn(3, '.');
    let (hex, pid, file) = (back.next()?, back.next()?, back.next()?);
    let hex_ok = hex.len() == 8 && hex.chars().all(|c| c.is_ascii_hexdigit());
    (hex_ok && !file.is_empty()).then(|| pid.parse().ok()).flatten()
}

/// A temp name beside `path` for this write alone: two processes replacing the same file (two
/// client TUIs refreshing one cache) must not remove each other's temp file. One left behind
/// is removed by [`sweep_temps`].
///
/// # Errors
/// No random bytes from the system.
pub fn temp_name(path: &Path) -> Result<PathBuf> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(path.with_file_name(format!(".{name}.{}.{}.tmp", std::process::id(), &crate::util::uuid_v4()?[..8])))
}

fn write_replace(path: &Path, data: &[u8], mode: Option<u32>, durability: Durability) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    // `create_new` (O_CREAT|O_EXCL) refuses a name that is there already, a planted symlink
    // included (a zmag is untrusted, security review 2026-12-12, S3).
    let tmp = temp_name(path)?;
    let written = (|| -> Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .ctx(format!("cannot write {}", tmp.display()))?;
        f.write_all(data).ctx(format!("cannot write {}", tmp.display()))?;
        if let Some(m) = mode {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(m))
                .ctx(format!("cannot set the mode of {}", tmp.display()))?;
        }
        if durability == Durability::Synced {
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path).ctx(format!("cannot replace {}", path.display()))
    })();
    if written.is_err() {
        // Ours alone, so ours to remove; already gone after a rename.
        let _ = std::fs::remove_file(&tmp);
    }
    written?;
    if durability == Durability::Synced {
        sync_dir(dir);
    }
    Ok(())
}

pub fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        // Durability hint after a rename; the rename itself already succeeded.
        let _ = d.sync_all();
    }
}

/// A `key: value` file with each changed key's line replaced (comments and other lines
/// kept; a key not there is added at the end).
pub fn set_keys(text: &str, changes: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut done: Vec<&str> = Vec::new();
    for line in text.lines() {
        let key = line.split_once(':').map(|(k, _)| k.trim()).filter(|_| !line.trim_start().starts_with('#'));
        match key.and_then(|k| changes.iter().find(|(c, _)| c == k)) {
            Some((k, v)) => {
                out.push_str(&format!("{k}: {}\n", v.trim()));
                done.push(k);
            }
            None => out.push_str(&format!("{line}\n")),
        }
    }
    for (k, v) in changes.iter().filter(|(k, _)| !done.contains(&k.as_str())) {
        out.push_str(&format!("{k}: {}\n", v.trim()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_files_of_gone_writes_are_swept_and_others_kept() {
        let d = std::env::temp_dir().join(format!("mv-sweep-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let me = std::process::id();
        let dead = ".people.cache.4194399.8d611e7b.tmp";
        for n in [dead, &format!(".people.cache.{me}.0123abcd.tmp"), "people.cache", ".people.cache.1.zz.tmp"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        assert_eq!(temp_pid(dead), Some(4_194_399));
        assert_eq!(temp_pid("people.cache"), None);
        assert_eq!(sweep_temps(&d), [dead], "pid 4194399 is not running");
        assert!(d.join(format!(".people.cache.{me}.0123abcd.tmp")).exists(), "a running write's file stays");
        assert!(d.join(".people.cache.1.zz.tmp").exists(), "not a temp name of ours");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rewrite_gives_the_text_and_refuses_an_unreadable_or_newer_file() {
        let d = crate::testkit::scratch("textfile-rewrite");
        let f = d.join("state.txt");
        assert_eq!(rewrite(&f, "x/1", |t| Ok(t.map(str::to_string))).unwrap(), None, "no file yet");
        std::fs::write(&f, "format: x/1\na\n").unwrap();
        assert_eq!(rewrite(&f, "x/1", |t| Ok(t.map(str::to_string))).unwrap().as_deref(), Some("format: x/1\na\n"));
        std::fs::write(&f, "format: x/2\na\n").unwrap();
        let mut ran = false;
        assert!(rewrite(&f, "x/1", |_| {
            ran = true;
            Ok(())
        })
        .is_err());
        assert!(!ran, "a newer file is never changed");
        std::fs::remove_file(&f).unwrap();
        std::fs::create_dir(&f).unwrap();
        assert!(rewrite(&f, "x/1", |_| Ok(())).unwrap_err().into_msg().starts_with("cannot read "));
        assert!(d.join(".state.txt.lock").exists(), "the lock file sits beside it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_planted_temp_symlink_is_removed_not_followed() {
        let dir = std::env::temp_dir().join(format!("mv-atomic-{}", std::process::id()));
        // ignore: absent the first time
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let precious = dir.join("precious.sqlite");
        std::fs::write(&precious, "keep me").unwrap();
        std::os::unix::fs::symlink(&precious, dir.join(".manifest.txt.tmp")).unwrap();
        atomic_write(&dir.join("manifest.txt"), b"new text").unwrap();
        assert_eq!(std::fs::read_to_string(&precious).unwrap(), "keep me");
        assert_eq!(std::fs::read_to_string(dir.join("manifest.txt")).unwrap(), "new text");
        assert!(!std::fs::symlink_metadata(dir.join("manifest.txt")).unwrap().file_type().is_symlink());
        // ignore: test scratch
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_writers_replacing_one_file_do_not_break_each_other() {
        let dir = std::env::temp_dir().join(format!("mv-atomic-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("locations.cache");
        let writers: Vec<_> = (0..4)
            .map(|w| {
                let path = path.clone();
                std::thread::spawn(move || {
                    (0..200).map(|i| atomic_write(&path, format!("{w} {i}\n").as_bytes())).collect::<Vec<_>>()
                })
            })
            .collect();
        for w in writers {
            assert!(w.join().unwrap().iter().all(Result::is_ok), "a writer failed");
        }
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["locations.cache"], "no temp file left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_parsing() {
        let t = "# comment\nname: default-320p\ntype: 320p          # 320p | hq | custom\n\
                 telemetry_live=/dev/shm/x.json\nnotes: Shot#3 stays\r\nbad line\n";
        let kv = parse_config(t);
        assert_eq!(kv[0], ("name".into(), "default-320p".into()));
        assert_eq!(kv[1], ("type".into(), "320p".into()));
        assert_eq!(kv[2], ("telemetry_live".into(), "/dev/shm/x.json".into()));
        assert_eq!(kv[3], ("notes".into(), "Shot#3 stays".into()));
        assert_eq!(kv.len(), 4);
    }

    #[test]
    fn a_newer_version_of_the_same_format_is_told_apart() {
        let f = "magvault-magcard/1";
        assert_eq!(
            newer_version("format: magvault-magcard/2\nmag_uuid: x\n", f).as_deref(),
            Some("magvault-magcard/2")
        );
        assert_eq!(newer_version("format: magvault-magcard/10\r\n", f).as_deref(), Some("magvault-magcard/10"));
        for same_or_other in ["format: magvault-magcard/1\n", "format: magvault-exportcard/2\n", "mag_uuid: x\n", ""] {
            assert_eq!(newer_version(same_or_other, f), None, "{same_or_other:?}");
        }
        assert!(newer_refusal("magcard.txt", "magvault-magcard/2", f).contains("update Magvault"));
    }

    #[test]
    fn version_line_is_read_with_or_without() {
        let body = "a | b\nc | d\n";
        assert_eq!(versioned(body, "magvault-x/1"), Ok(body));
        let with = format!("{}{body}", version_line("magvault-x/1"));
        assert_eq!(versioned(&with, "magvault-x/1"), Ok(body));
        assert_eq!(versioned("format: magvault-x/1\r\na | b\n", "magvault-x/1"), Ok("a | b\n"));
        assert_eq!(versioned("format: magvault-x/1", "magvault-x/1"), Ok(""));
        assert_eq!(versioned("", "magvault-x/1"), Ok(""));
        // Another version or another format: refused, never read as data.
        assert!(versioned("format: magvault-x/2\na | b\n", "magvault-x/1").unwrap_err().contains("magvault-x/2"));
        assert!(versioned("format: magvault-y/1\n", "magvault-x/1").is_err());
        // Only the first line can be the version line.
        assert_eq!(versioned("a | b\nformat: magvault-x/2\n", "magvault-x/1"), Ok("a | b\nformat: magvault-x/2\n"));
    }

    #[test]
    fn card_fields() {
        assert!(check_card_field("x", "fine value").is_ok());
        assert!(check_card_field("x", "a|b").is_err());
        assert!(check_card_field("x", "a\nb").is_err());
    }

    #[test]
    fn a_file_is_replaced_with_its_mode_and_a_list_only_when_it_changed() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let d = crate::testkit::scratch("textfile-mode");
        let p = d.join("list.txt");
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        atomic_write_mode(&p, b"one\n", 0o640).unwrap();
        assert_eq!((std::fs::read_to_string(&p).unwrap().as_str(), mode(&p)), ("one\n", 0o640));
        replace_quickly(&p, b"two\n", 0o660).unwrap();
        assert_eq!((std::fs::read_to_string(&p).unwrap().as_str(), mode(&p)), ("two\n", 0o660));
        assert!(!d.join(".list.txt.tmp").exists(), "no temp file left");
        // publish writes a changed list, and leaves an unchanged one alone (same inode).
        publish(&d, "list.txt", "three\n").unwrap();
        let ino = std::fs::metadata(&p).unwrap().ino();
        assert_eq!((std::fs::read_to_string(&p).unwrap().as_str(), mode(&p)), ("three\n", 0o640));
        publish(&d, "list.txt", "three\n").unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().ino(), ino, "not written again");
        let _ = std::fs::remove_dir_all(&d);
    }
}
