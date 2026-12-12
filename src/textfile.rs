//! Shared plain-text helpers: `key: value` parsing and atomic writes.

use crate::error::{Context, Result};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

/// Parse a config-style file (`path.conf`, `magvault.conf`, `.cam`, `.enc`).
/// - `#` at line start is a comment; ` #` after a value starts an inline comment
///   (PLAN.md's `.enc` example uses `type: 320p   # 320p | hq | custom`).
/// - Separator is `:`; `key=value` is also accepted (PLAN.md's telemetry example).
pub fn parse_config(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in text.lines() {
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
        out.push((key.to_string(), value.trim().to_string()));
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

/// Write via `<name>.tmp` + fsync + rename + fsync(dir).
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.tmp"));
    {
        // A temp name left over (or planted: a zmag is untrusted, security review
        // 2026-12-12, S3) is removed, never followed: `remove_file` unlinks a symlink itself,
        // and `create_new` (O_CREAT|O_EXCL) refuses one that appears in between.
        match std::fs::remove_file(&tmp) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).ctx(format!("cannot remove {}", tmp.display()));
            }
            _ => {}
        }
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .ctx(format!("cannot write {}", tmp.display()))?;
        f.write_all(data).ctx(format!("cannot write {}", tmp.display()))?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path).ctx(format!("cannot replace {}", path.display()))?;
    sync_dir(dir);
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
}
