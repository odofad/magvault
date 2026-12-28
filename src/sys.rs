//! The one place for libc calls (rulebook §10): each declaration once, each wrapped in a
//! safe function with its safety invariant stated next to the `unsafe` block.
//!
//! Callers never write `unsafe` or `extern "C"` themselves. The SQLite binding (`db.rs`)
//! is separate: a coherent binding of its own.
//!
//! **Compiled into the root helper too** (`src/bin/magvault-helper/main.rs`, `#[path]`): a
//! change here changes the binary that runs as root.

use std::ffi::{c_char, c_int, c_long};

pub const SIGHUP: c_int = 1;
pub const SIGINT: c_int = 2;
pub const SIGKILL: c_int = 9;
pub const SIGPIPE: c_int = 13;
pub const SIGTERM: c_int = 15;

/// `SIG_DFL` for [`set_signal_default`].
const SIG_DFL: usize = 0;

extern "C" {
    fn geteuid() -> u32;
    fn getegid() -> u32;
    fn umask(mask: u32) -> u32;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn signal(signum: c_int, handler: usize) -> usize;
    fn poll(fds: *mut PollFd, n: std::ffi::c_ulong, timeout_ms: c_int) -> c_int;
    fn eventfd(start: std::ffi::c_uint, flags: c_int) -> c_int;
    fn dup2(from: c_int, to: c_int) -> c_int;
    fn sigemptyset(set: *mut SigSet) -> c_int;
    fn sigaddset(set: *mut SigSet, signum: c_int) -> c_int;
    fn pthread_sigmask(how: c_int, set: *const SigSet, old: *mut SigSet) -> c_int;
    fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    fn tzset();
    fn access(path: *const c_char, mode: c_int) -> c_int;
    fn fgetxattr(fd: c_int, name: *const c_char, value: *mut u8, size: usize) -> isize;
    fn syncfs(fd: c_int) -> c_int;
    #[cfg_attr(target_pointer_width = "32", link_name = "posix_fadvise64")]
    fn posix_fadvise(fd: c_int, offset: i64, len: i64, advice: c_int) -> c_int;
    fn getsockopt(fd: c_int, level: c_int, name: c_int, value: *mut Peer, len: *mut u32) -> c_int;
    fn fsetxattr(fd: c_int, name: *const c_char, value: *const u8, size: usize, flags: c_int) -> c_int;
}

/// `struct ucred`: the process at the other end of a local socket, as it connected.
#[repr(C)]
#[derive(Default)]
struct Peer {
    pid: c_int,
    uid: u32,
    gid: u32,
}

/// The account of the process at the other end of a local socket; the kernel says it, not
/// the process.
///
/// # Errors
/// The socket has no other end.
pub fn peer(s: &std::os::unix::net::UnixStream) -> std::io::Result<u32> {
    use std::os::fd::AsRawFd;
    const SOL_SOCKET: c_int = 1;
    const SO_PEERCRED: c_int = 17;
    let mut p = Peer { uid: u32::MAX, ..Peer::default() };
    let mut len = std::mem::size_of::<Peer>() as u32;
    // SAFETY: s is open for the whole call; at most len bytes are written into p, which is
    // as the kernel lays it out.
    let rc = unsafe { getsockopt(s.as_raw_fd(), SOL_SOCKET, SO_PEERCRED, &mut p, &mut len) };
    if rc == 0 && p.uid != u32::MAX {
        Ok(p.uid)
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// `W_OK` for `access`.
const W_OK: c_int = 2;

/// May this process (its real uid and groups) write `path`? False when it does not exist.
pub fn writable(path: &std::path::Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: `c` is a NUL-terminated string that lives across the call; access only reads it.
    unsafe { access(c.as_ptr(), W_OK) == 0 }
}

/// Is this process running as root (effective uid 0)?
pub fn is_root() -> bool {
    // SAFETY: geteuid takes no arguments and cannot fail.
    unsafe { geteuid() == 0 }
}

/// This process's user and group (the effective ones).
pub fn own_ids() -> (u32, u32) {
    // SAFETY: neither takes an argument or can fail.
    unsafe { (geteuid(), getegid()) }
}

/// Set the file-creation mask; returns the previous one.
pub fn set_umask(mask: u32) -> u32 {
    // SAFETY: umask only changes this process's mask and cannot fail.
    unsafe { umask(mask) }
}

/// `ENODATA`: the attribute is not set. `ENOTSUP`: the file system has no such attributes.
const ENODATA: i32 = 61;
const ENOTSUP: i32 = 95;
/// `ELOOP`: a link where none may be followed.
const ELOOP: i32 = 40;
/// `O_NOFOLLOW` differs between machines; `O_NONBLOCK` so a FIFO is opened without waiting.
#[cfg(any(target_arch = "aarch64", target_arch = "arm"))]
const O_NOFOLLOW: c_int = 0o100_000;
#[cfg(not(any(target_arch = "aarch64", target_arch = "arm")))]
const O_NOFOLLOW: c_int = 0o400_000;
const O_NONBLOCK: c_int = 0o4000;

/// An extended attribute of an open file; `None` when it is not set, or the file system
/// has none of its kind.
///
/// # Errors
/// It cannot be read.
pub fn get_attribute(f: &std::fs::File, name: &std::ffi::CStr) -> std::io::Result<Option<Vec<u8>>> {
    use std::os::fd::AsRawFd;
    // An ACL of 500 entries; a longer one is an error (ERANGE).
    let mut buf = vec![0u8; 4096];
    // SAFETY: f is open and name a C string for the whole call; at most buf.len() bytes are
    // written into buf.
    let n = unsafe { fgetxattr(f.as_raw_fd(), name.as_ptr(), buf.as_mut_ptr(), buf.len()) };
    match usize::try_from(n) {
        Ok(n) => {
            buf.truncate(n);
            Ok(Some(buf))
        }
        Err(_) => match std::io::Error::last_os_error() {
            e if matches!(e.raw_os_error(), Some(ENODATA | ENOTSUP)) => Ok(None),
            e => Err(e),
        },
    }
}

/// Set an extended attribute of an open file.
///
/// # Errors
/// The file system refuses it, or this account may not.
pub fn set_attribute(f: &std::fs::File, name: &std::ffi::CStr, value: &[u8]) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: f is open, name a C string and value readable for its length, for the whole call.
    let rc = unsafe { fsetxattr(f.as_raw_fd(), name.as_ptr(), value.as_ptr(), value.len(), 0) };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Write everything the file system of `dir` still holds in memory to its drive, the drive's
/// own cache too, and wait for it.
///
/// # Errors
/// The folder cannot be opened, or something could not be written.
pub fn flush_file_system(dir: &std::path::Path) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let f = std::fs::File::open(dir)?;
    // SAFETY: f is open for the whole call; syncfs takes nothing else.
    if unsafe { syncfs(f.as_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Let go of what memory holds of an open file, so that the next read comes from the drive.
/// What is not written yet stays ([`flush_file_system`] first). ZFS has a cache of its
/// own that this does not reach: a zmag keeps no footage in it (`zmag_rules::CHECK_PROP`).
pub fn forget_cached(f: &std::fs::File) {
    use std::os::fd::AsRawFd;
    /// The same number on every machine but s390.
    const POSIX_FADV_DONTNEED: c_int = 4;
    // SAFETY: f is open for the whole call; posix_fadvise reads and writes no memory of ours.
    // Advice only, so its answer is not needed: a file system without it reads as before.
    unsafe {
        posix_fadvise(f.as_raw_fd(), 0, 0, POSIX_FADV_DONTNEED);
    }
}

/// The path of an open folder that stays its own, wherever its name goes meanwhile.
pub fn path_of(f: &std::fs::File) -> std::path::PathBuf {
    use std::os::fd::AsRawFd;
    std::path::PathBuf::from(format!("/proc/self/fd/{}", f.as_raw_fd()))
}

/// Open `path` for reading, but not when its last part is a link ([`is_link_error`]).
///
/// # Errors
/// As opening a file.
pub fn open_no_link(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).custom_flags(O_NOFOLLOW | O_NONBLOCK).open(path)
}

/// Did [`open_no_link`] refuse a link?
pub fn is_link_error(e: &std::io::Error) -> bool {
    e.raw_os_error() == Some(ELOOP)
}

/// Send `sig` to one process. Returns false if it could not be sent (e.g. it is gone).
pub fn signal_process(pid: u32, sig: c_int) -> bool {
    // SAFETY: kill(2) with a positive pid signals that process only; no memory is shared.
    unsafe { kill(pid as c_int, sig) == 0 }
}

/// Send `sig` to a whole process group (a child started with `process_group(0)` leads a
/// group whose id is its pid). Returns false if it could not be sent.
pub fn signal_group(pgid: u32, sig: c_int) -> bool {
    // SAFETY: kill(2) with a negative pid signals that process group; no memory is shared.
    unsafe { kill(-(pgid as c_int), sig) == 0 }
}

/// Route `signals` to `handler`. The handler must be async-signal-safe (an atomic store).
/// SIGHUP stays ignored where it was (`nohup`); the others are caught there too, as a shell
/// starts what runs in the background with Ctrl+C ignored.
pub fn catch_signals(signals: &[c_int], handler: extern "C" fn(c_int)) {
    for &s in signals {
        // SAFETY: installs a handler that the caller guarantees is async-signal-safe.
        if unsafe { signal(s, handler as usize) } == SIG_IGN && s == SIGHUP {
            set_signal_ignore(s);
        }
    }
}

/// One `struct pollfd` of `poll(2)`.
#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

/// `POLLIN` and `POLLHUP` for [`stdin_within`].
const POLLIN: i16 = 1;
const POLLHUP: i16 = 0x10;

/// What the terminal on stdin has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stdin {
    Quiet,
    Waits,
    /// The terminal has gone: every read says "the end" at once.
    Gone,
}

/// Wait up to `ms` for something on stdin; a signal ends the wait too.
pub fn stdin_within(ms: c_int) -> Stdin {
    let mut p = PollFd { fd: 0, events: POLLIN, revents: 0 };
    // SAFETY: `p` is one valid pollfd that lives through the call.
    let n = unsafe { poll(&mut p, 1, ms) };
    match (n, p.revents) {
        (1, r) if r & POLLHUP != 0 => Stdin::Gone,
        (1, r) if r & POLLIN != 0 => Stdin::Waits,
        _ => Stdin::Quiet,
    }
}

/// `EFD_NONBLOCK` for [`quiet_stdin`].
const EFD_NONBLOCK: c_int = 0o4000;

/// Put a file in stdin's place of which every read says "nothing yet". For a signal handler:
/// it makes two system calls and nothing else.
pub fn quiet_stdin() {
    // SAFETY: neither call takes a pointer; without a new file stdin stays as it was.
    unsafe {
        dup2(eventfd(0, EFD_NONBLOCK), 0);
    }
}

/// `SIG_IGN` for [`set_signal_ignore`].
const SIG_IGN: usize = 1;

/// Ignore `sig` (SIGPIPE: a write to a closed pipe then fails with EPIPE instead of ending
/// the process).
pub fn set_signal_ignore(sig: c_int) {
    // SAFETY: setting a signal's disposition to SIG_IGN has no other effect.
    unsafe {
        signal(sig, SIG_IGN);
    }
}

/// glibc's `sigset_t`: 1024 bits.
#[repr(C)]
struct SigSet([u64; 16]);

/// `SIG_BLOCK` for [`block_signal_here`].
const SIG_BLOCK: c_int = 0;

/// Hold `sig` back from this thread, to its end (SIGPIPE: a write to a closed pipe then fails
/// with EPIPE on this thread, whatever the rest of the process does with the signal).
pub fn block_signal_here(sig: c_int) {
    let mut set = SigSet([0; 16]);
    // SAFETY: `set` is as large as glibc's sigset_t and lives through the calls; a null `old`
    // is allowed, and only this thread's mask changes.
    unsafe {
        sigemptyset(&mut set);
        sigaddset(&mut set, sig);
        pthread_sigmask(SIG_BLOCK, &set, std::ptr::null_mut());
    }
}

/// Give `sig` its default action back (e.g. SIGPIPE, which Rust ignores by default).
pub fn set_signal_default(sig: c_int) {
    // SAFETY: setting a signal's disposition to SIG_DFL has no other effect.
    unsafe {
        signal(sig, SIG_DFL);
    }
}

#[repr(C)]
struct Tm {
    tm_sec: c_int,
    tm_min: c_int,
    tm_hour: c_int,
    tm_mday: c_int,
    tm_mon: c_int,
    tm_year: c_int,
    tm_wday: c_int,
    tm_yday: c_int,
    tm_isdst: c_int,
    tm_gmtoff: c_long,
    tm_zone: *const c_char,
}

/// Local (year, month, day, hour, minute, second) of an epoch second in the machine's time
/// zone, or `None` if libc cannot convert it.
pub fn localtime(secs: i64) -> Option<(i64, u32, u32, u32, u32, u32)> {
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    // SAFETY: tzset and localtime_r are thread-safe; localtime_r writes only into `tm`,
    // which lives for the whole call.
    let ok = unsafe {
        tzset();
        !localtime_r(&secs, &mut tm).is_null()
    };
    ok.then(|| {
        (
            tm.tm_year as i64 + 1900,
            tm.tm_mon as u32 + 1,
            tm.tm_mday as u32,
            tm.tm_hour as u32,
            tm.tm_min as u32,
            tm.tm_sec as u32,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umask_round_trips() {
        let old = set_umask(0o027);
        assert_eq!(set_umask(old), 0o027);
    }

    #[test]
    fn signals_reach_a_child_and_its_group() {
        use std::os::unix::process::CommandExt;
        let mut c = std::process::Command::new("sleep").arg("30").process_group(0).spawn().expect("sleep runs");
        assert!(signal_group(c.id(), SIGKILL), "the group is signalled");
        let st = c.wait().expect("child reaped");
        assert!(!st.success(), "killed, not finished");
        assert!(!signal_process(c.id(), 0), "a reaped child is gone");
    }

    #[test]
    fn a_signal_is_held_back_from_one_thread_only() {
        let blocked = || {
            let status = std::fs::read_to_string("/proc/thread-self/status").expect("proc");
            let mask = status.lines().find_map(|l| l.strip_prefix("SigBlk:")).expect("SigBlk").trim().to_string();
            u64::from_str_radix(&mask, 16).expect("hex") & (1 << (SIGPIPE - 1)) != 0
        };
        let there = std::thread::spawn(move || {
            block_signal_here(SIGPIPE);
            blocked()
        });
        assert!(there.join().expect("joined") && !blocked());
    }

    #[test]
    fn localtime_converts_epoch() {
        let (y, mo, d, ..) = localtime(86_400 * 365).expect("libc converts");
        assert!(y == 1970 || y == 1971, "{y}-{mo}-{d}");
    }
}
