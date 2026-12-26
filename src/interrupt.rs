//! Ctrl+C / SIGTERM during an ingest (PLAN.md Threat model: "Incoming cleaned on failure").
//!
//! The handler is installed only after the operator has confirmed the pull; before that
//! nothing has been written and the default behaviour (exit at once) is right, including at
//! the confirmation prompt. The handler only records the signal. Long loops (hashing,
//! verifying) and the rsync wait check it and stop; the ingest error path then removes the
//! staging folder and its list and lock files and logs ERROR. The rename into `mags/` and
//! the database commit do not check it, so a signal arriving there is held off until the
//! commit is done. SIGKILL cannot be caught: the leftover is reported by the next ingest.

use crate::error::Error;
use crate::sys;
use std::ffi::c_int;
use std::sync::atomic::{AtomicI32, Ordering};

static RECEIVED: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(sig: c_int) {
    // Async-signal-safe: a single atomic store.
    RECEIVED.store(sig, Ordering::SeqCst);
}

/// Catch SIGINT and SIGTERM from now on. Children started later get the default
/// disposition back on exec, so rsync still dies on Ctrl+C.
pub fn install() {
    sys::catch_signals(&[sys::SIGINT, sys::SIGTERM], on_signal);
}

/// Stop a child (rsync) with SIGTERM so it can stop its own helper processes, then wait;
/// SIGKILL only if it has not exited after 10 s.
pub fn stop_child(child: &mut std::process::Child) {
    sys::signal_process(child.id(), sys::SIGTERM);
    for _ in 0..100 {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // The child may have exited already; it is reaped just below.
    let _ = child.kill();
    // Reaping only; the caller already reports the interruption.
    let _ = child.wait();
}

/// Restore the default SIGPIPE action, so `magvault … | head` ends quietly instead of
/// panicking on a closed pipe (Rust ignores SIGPIPE by default).
pub fn default_sigpipe() {
    sys::set_signal_default(sys::SIGPIPE);
}

/// Ignore SIGPIPE for a write that must see a closed pipe as an error, then put the
/// default back with [`default_sigpipe`] (`keys generate`: a key that was not handed over
/// is revoked; the client TUI, which writes to its player).
pub fn ignore_sigpipe() {
    sys::set_signal_ignore(sys::SIGPIPE);
}

/// Ask the running step to stop, as Ctrl-C would (the TUI's Ctrl-C during a copy).
pub fn request() {
    RECEIVED.store(2, Ordering::SeqCst);
}

/// Forget an earlier signal (the TUI runs several ingests in one process).
pub fn reset() {
    RECEIVED.store(0, Ordering::SeqCst);
}

pub fn requested() -> bool {
    RECEIVED.load(Ordering::SeqCst) != 0
}

pub fn error() -> Error {
    let name = match RECEIVED.load(Ordering::SeqCst) {
        sys::SIGTERM => "SIGTERM",
        _ => "SIGINT",
    };
    Error::new(format!("interrupted by operator ({name}); nothing committed"))
}

/// `Err` if a signal has arrived.
pub fn check() -> crate::error::Result<()> {
    if requested() {
        Err(error())
    } else {
        Ok(())
    }
}
