//! Small helpers: UUIDs, identity, free space, prompts, formatting.

use crate::cmd::{self, Cmd};
use crate::error::{Context, Result};
use std::io::Read;
use std::path::Path;

/// A number as a person reads it: `1,480`.
pub fn number(n: impl std::fmt::Display) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// `1 mag`, `3 mags`, `1,480 photos`; `2 copies`. Nothing is written "mag(s)".
pub fn count(n: impl TryInto<u64> + std::fmt::Display + Copy, what: &str) -> String {
    if n.try_into().is_ok_and(|n| n == 1) {
        return format!("{n} {what}");
    }
    match what.strip_suffix('y') {
        Some(stem) if !stem.ends_with(['a', 'e', 'o', 'u']) => format!("{} {stem}ies", number(n)),
        _ => format!("{} {what}s", number(n)),
    }
}

/// Random (version 4) UUID, lowercase canonical form.
pub fn uuid_v4() -> Result<String> {
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).ctx("cannot read /dev/urandom")?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = crate::hash::hex(&b);
    Ok(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
}

/// Canonical lowercase UUID (8-4-4-4-12 hex).
pub fn uuid_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_hexdigit() && !c.is_ascii_uppercase(),
        })
}

pub fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "localhost".into())
}

/// What to type on another computer to reach this one: its name, which stays when an address
/// changes; and its address, for a network that does not know its computers by name.
pub fn reached_at() -> (String, Option<std::net::IpAddr>) {
    (hostname(), network_address())
}

/// The address this computer goes out with; `None` without a network. The far one is an
/// address kept for documentation, and nothing is sent to it.
fn network_address() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
}

/// Who did it (tech spec M12): `<user>@<host>`. On the server the user is `magvault`.
pub fn identity() -> String {
    let user = std::env::var("USER")
        .ok()
        .filter(|u| !u.is_empty())
        .or_else(|| {
            Cmd::new("id").arg("-un").timeout(cmd::QUICK).output().ok().map(|o| o.stdout_text().trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    format!("{user}@{}", hostname())
}

/// Make untrusted text safe for a terminal or a log line: every control character
/// (newline, tab, ESC, …) is replaced by its Rust escape (`\n`, `\t`, `\u{1b}`).
/// Card file names and volume labels come from the card and are not trusted.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// Bytes available to this user on the filesystem holding `path` (`df`, coreutils).
pub fn free_bytes(path: &Path) -> Result<u64> {
    let out = Cmd::new("df").args(["-B1", "--output=avail"]).arg(path).c_locale().timeout(cmd::QUICK).output()?;
    if !out.status.success() {
        crate::bail!("df failed for {}: {}", path.display(), String::from_utf8_lossy(&out.stderr).trim());
    }
    out.stdout_text()
        .lines()
        .nth(1)
        .and_then(|l| l.trim().parse().ok())
        .ok_or_else(|| crate::error::Error::new(format!("cannot parse df output for {}", path.display())))
}

/// Remove `dir` when it is an empty folder; keep it otherwise.
pub fn remove_if_empty(dir: &Path) {
    // An error means not empty (another ingest is using it), gone or not a folder: kept.
    let _ = std::fs::remove_dir(dir);
}

/// `dir` as the root helper takes a folder: its full path without links. One that cannot be
/// followed goes as written, and the helper refuses it by name.
pub fn full_path(dir: &Path) -> String {
    match std::fs::canonicalize(dir) {
        Ok(real) => real.display().to_string(),
        Err(_) => dir.display().to_string(),
    }
}

/// Do these words of the system (or of a tool) say that a disk or a quota is full? By the
/// words, as rsync passes on what the other machine said.
pub fn says_full(text: &str) -> bool {
    ["No space left on device", "Disk quota exceeded"].iter().any(|w| text.contains(w))
}

pub fn human(bytes: u64) -> String {
    const U: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1000.0 && i < U.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

/// A closed set of names stored as text (states, kinds, actions): `as_str()` for SQL and
/// files, `FromStr` (kind [`crate::error::ErrorKind::Parse`] for anything else), `Display`,
/// and `ALL` (rulebook §14: no string literal for them outside their definition).
#[macro_export]
macro_rules! text_enum {
    ($(#[$m:meta])* $vis:vis enum $name:ident { $($(#[$vm:meta])* $var:ident = $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name { $($(#[$vm])* $var),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn as_str(self) -> &'static str {
                match self { $($name::$var => $s),+ }
            }
        }
        impl std::str::FromStr for $name {
            type Err = $crate::error::Error;
            fn from_str(s: &str) -> $crate::error::Result<Self> {
                match s {
                    $($s => Ok($name::$var),)+
                    other => Err($crate::error::Error::with(
                        $crate::error::ErrorKind::Parse,
                        format!(concat!("unknown ", stringify!($name), " {:?}"), other),
                    )),
                }
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                // `pad` honours a width (`{:<6}`), as a `&str` does.
                f.pad(self.as_str())
            }
        }
    };
}

/// Lock a mutex. A poisoned lock means a thread panicked while holding it: the program is
/// already failing, so this panics too and says why (as `unwrap` did, with a reason).
pub fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().expect("a thread panicked while holding this lock")
}

/// `s` cut to `w` characters, `…` at the end when it did not fit.
pub fn cut(s: &str, w: usize) -> String {
    if s.chars().count() <= w {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(w.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// A line for one row of `w` cells: a mag folder's UUID shortened to its first 8 characters
/// (`…_video_a25b4c7b…`), then, if it still does not fit, `…` in its middle, so its end
/// (what happened, where to) stays on screen.
pub fn fit_line(s: &str, w: usize) -> String {
    if s.chars().count() <= w {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find(|c: char| c.is_ascii_hexdigit()) {
        let cand = rest.get(at..at + 36).unwrap_or("");
        let before_ok = at == 0 || !rest.as_bytes()[at - 1].is_ascii_alphanumeric();
        if before_ok && crate::shared::rules::mag_folder(&format!("20000101_{cand}")).is_some() {
            out.push_str(&rest[..at + 8]);
            out.push('…');
            rest = &rest[at + 36..];
        } else {
            let next = at + rest[at..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&rest[..next]);
            rest = &rest[next..];
        }
    }
    out.push_str(rest);
    if out.chars().count() <= w {
        return out;
    }
    let out = cut_long_words(said_once(&out), w);
    let n = out.chars().count();
    if n <= w {
        return out;
    }
    let keep = w.saturating_sub(1);
    let front: String = out.chars().take(keep / 2).collect();
    let back: String = out.chars().skip(n - (keep - keep / 2)).collect();
    format!("{front}…{back}")
}

/// A long name said a second time (a folder in a path after the same folder) is `…` there:
/// `to custom_encode/…/default-320p/`.
fn said_once(line: &str) -> String {
    let mut out = String::new();
    for (i, word) in line.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let parts: Vec<String> = word
            .split('/')
            .map(|p| if p.chars().count() >= 20 && out.contains(p) { "…".to_string() } else { p.to_string() })
            .collect();
        out.push_str(&parts.join("/"));
    }
    out
}

/// The longest words cut at their start until the line fits: names of 20 characters or more
/// first, down to 10 (`…0633749d…`), then paths, down to 16 (`…/default-320p/`). What happened
/// ("queued") and where to (`custom_encode/…`) stay whole as long as they can.
fn cut_long_words(mut line: String, w: usize) -> String {
    let kept = |word: &str| if word.contains('/') { 16 } else { 10 };
    loop {
        let over = line.chars().count().saturating_sub(w);
        let longer = |path: bool| {
            line.split(' ')
                // A short word ("default-320p,") is said whole: only names of 20 and more.
                .filter(|t| t.contains('/') == path && t.chars().count() > kept(t).max(if path { 0 } else { 19 }))
                .max_by_key(|t| t.chars().count())
                .map(str::to_string)
        };
        let Some(longest) = longer(false).or_else(|| longer(true)) else { return line };
        if over == 0 {
            return line;
        }
        let len = longest.chars().count();
        let keep = len.saturating_sub(over).max(kept(&longest)) - 1;
        let cut: String = std::iter::once('…').chain(longest.chars().skip(len - keep)).collect();
        line = line.replacen(&longest, &cut, 1);
    }
}

/// The end of a text that does not fit, `…` in front: a path keeps its file name
/// (`…STREAM/00000.MTS`).
pub fn cut_left(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n <= w {
        return s.to_string();
    }
    let keep: String = s.chars().skip(n + 1 - w.max(1)).collect();
    format!("…{keep}")
}

/// A word as the operator types it in a command: quoted when it holds a space or a shell
/// character (`"Big Cat Diary"`), as is otherwise.
pub fn shell_word(w: &str) -> String {
    if !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || "-_.,/:@+".contains(c)) {
        w.to_string()
    } else {
        format!("\"{}\"", w.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_reached_at_its_name_first() {
        let (name, address) = reached_at();
        assert_eq!(name, hostname());
        assert!(address.is_none_or(|a| !a.is_unspecified() && !a.is_loopback()));
    }

    #[test]
    fn a_word_with_a_space_is_quoted_for_a_command() {
        assert_eq!(shell_word("FieldTests"), "FieldTests");
        assert_eq!(shell_word("Big Cat Diary"), "\"Big Cat Diary\"");
        assert_eq!(shell_word("a\"b"), "\"a\\\"b\"");
    }

    #[test]
    fn a_long_line_shortens_its_uuids_then_cuts_its_middle() {
        let f = "20261127_Olduvai-Gorge_A7III_video_a25b4c7b-fce1-411f-8ace-5babb81035cc";
        let line =
            format!("custom job b49385ed for {f} queued: 1 clip, to custom_encode/{f}/default-320p/ (not a proxy)");
        assert_eq!(fit_line("short", 10), "short");
        let fit = fit_line(&line, 180);
        assert_eq!(
            fit,
            "custom job b49385ed for 20261127_Olduvai-Gorge_A7III_video_a25b4c7b… queued: 1 clip, to custom_encode/20261127_Olduvai-Gorge_A7III_video_a25b4c7b…/default-320p/ (not a proxy)"
        );
        // Narrower: the long words lose their start, the verb stays.
        let cut = fit_line(&line, 119);
        assert!(cut.chars().count() <= 119, "{cut}");
        assert!(cut.starts_with("custom job b49385ed for ") && cut.contains(" queued: 1 clip, to "), "{cut}");
        assert_eq!(
            cut,
            "custom job b49385ed for …vai-Gorge_A7III_video_a25b4c7b… queued: 1 clip, to custom_encode/…/default-320p/ (not a proxy)",
            "the folder said once, then cut at its start"
        );
        // The run's line at 120x36: the name is cut before the path.
        let f = "20261127_Olduvai-Gorge_A7III_video_0633749d-d09d-4155-b3f4-80f23f86eaa5";
        let enc =
            format!("custom job a5aaf08a for {f} queued: 1 clip to custom_encode/{f}/default-320p/ (not a proxy)");
        assert_eq!(
            fit_line(&enc, 119),
            "custom job a5aaf08a for …uvai-Gorge_A7III_video_0633749d… queued: 1 clip to custom_encode/…/default-320p/ (not a proxy)"
        );
        let tiny = fit_line(&line, 60);
        assert_eq!(tiny.chars().count(), 60, "past the words, the middle: {tiny}");
    }

    #[test]
    fn a_text_is_cut_at_its_end_or_its_start() {
        assert_eq!((cut("abcdef", 4), cut("abc", 4)), ("abc…".to_string(), "abc".to_string()));
        assert_eq!(cut_left("PRIVATE/STREAM/00000.MTS", 12), "…M/00000.MTS");
    }

    #[test]
    fn uuid_format() {
        let u = uuid_v4().unwrap();
        assert!(uuid_ok(&u), "{u}");
        assert_eq!(&u[14..15], "4");
        assert!(!uuid_ok("3F6C2A1E-9B0D-4C55-8E21-A3F9C2D41B77"));
    }

    #[test]
    fn escapes_controls() {
        assert_eq!(esc("a\u{1b}[2Jb\nc\td"), "a\\u{1b}[2Jb\\nc\\td");
        assert_eq!(esc("plain ünïcode"), "plain ünïcode");
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human(999), "999 B");
        assert_eq!(human(42_700_000_000), "42.7 GB");
    }

    #[test]
    fn an_empty_folder_is_removed_and_one_in_use_kept() {
        // Wave 1 retest: ingest and Clean left an empty incoming/ folder on set drives.
        let dir = crate::testkit::scratch("util-empty");
        let (empty, used) = (dir.join("empty/.incoming"), dir.join("used/.incoming"));
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(used.join("20261201_x")).unwrap();
        remove_if_empty(&empty);
        remove_if_empty(&used);
        remove_if_empty(&dir.join("missing"));
        assert!(!empty.exists());
        assert!(used.join("20261201_x").is_dir(), "a folder with content stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lock_gives_its_value_and_a_poisoned_lock_says_why_it_stops() {
        let m = std::sync::Arc::new(std::sync::Mutex::new(1));
        *lock(&m) += 1;
        assert_eq!(*lock(&m), 2);
        let m2 = m.clone();
        let _ = std::thread::spawn(move || {
            let _g = lock(&m2);
            panic!("a worker fails while holding the lock");
        })
        .join();
        let r = std::panic::catch_unwind(|| *lock(&m));
        let msg = r.unwrap_err();
        assert_eq!(
            msg.downcast_ref::<String>().map(String::as_str),
            Some("a thread panicked while holding this lock: PoisonError { .. }")
        );
    }

    #[test]
    fn free_space_is_read_from_df_and_a_missing_path_is_an_error() {
        let free = free_bytes(&std::env::temp_dir()).expect("df answers for the temp folder");
        assert!(free > 0);
        let e = free_bytes(Path::new("/magvault-no-such-path")).unwrap_err();
        assert!(e.msg().starts_with("df failed for /magvault-no-such-path: df: "), "{}", e.msg());
    }

    #[test]
    fn the_identity_is_user_at_host() {
        let id = identity();
        let (user, host) = id.split_once('@').expect("user@host");
        assert!(!user.is_empty() && user != "unknown" && host == hostname(), "{id}");
    }
}
