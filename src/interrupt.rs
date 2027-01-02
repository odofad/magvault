//! Ctrl+C / SIGTERM / a closed window (SIGHUP) during an ingest (PLAN.md Threat model: "Incoming cleaned on failure").
//!
//! The handler is installed only after the operator has confirmed the pull; before that
//! nothing has been written and the default behaviour (exit at once) is right, including at
//! the confirmation prompt. The handler only records the signal. Long loops (hashing,
//! verifying) and the rsync wait check it and stop; the ingest error path then removes the
//! staging folder and its list and lock files and logs ERROR. The rename into `mags/` and
//! the database commit do not check it, so a signal arriving there is held off until the
//! commit is done. The screens end on SIGTERM and SIGHUP, after the step that runs has
//! stopped, as an abort and then a quit would (PLAN.md D67). SIGKILL cannot be caught: the leftover is reported by the next ingest.

use crate::error::Error;
use crate::sys;
use std::ffi::c_int;
use std::sync::atomic::{AtomicI32, Ordering};

/// The signal that came, or 0. One that ends the program is never taken back.
static RECEIVED: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(sig: c_int) {
    // Async-signal-safe: atomic stores, and two system calls.
    if sig == sys::SIGHUP {
        // A reader (crossterm) would read "the end" of a closed terminal over and over, and
        // never come back to see that it was closed.
        sys::quiet_stdin();
    }
    record(sig);
}

fn record(sig: c_int) {
    if !ends(RECEIVED.load(Ordering::SeqCst)) || ends(sig) {
        RECEIVED.store(sig, Ordering::SeqCst);
    }
}

/// The window was closed, or the person logged out: not only "stop this step".
const fn ends(sig: c_int) -> bool {
    matches!(sig, sys::SIGHUP | sys::SIGTERM)
}

/// Catch SIGINT, SIGTERM and SIGHUP from now on. Children started later get the default
/// disposition back on exec, so rsync still dies on Ctrl+C.
pub fn install() {
    sys::catch_signals(&[sys::SIGINT, sys::SIGTERM, sys::SIGHUP], on_signal);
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
    record(sys::SIGINT);
}

/// End the screens, as closing their window does: the terminal has gone.
pub fn close() {
    record(sys::SIGHUP);
}

/// The screens are to end now.
pub fn closed() -> bool {
    ends(RECEIVED.load(Ordering::SeqCst))
}

/// Forget an earlier signal (the TUI runs several ingests in one process); not that the
/// window was closed.
pub fn reset() {
    if !closed() {
        RECEIVED.store(0, Ordering::SeqCst);
    }
}

pub fn requested() -> bool {
    RECEIVED.load(Ordering::SeqCst) != 0
}

pub fn error() -> Error {
    let name = match RECEIVED.load(Ordering::SeqCst) {
        sys::SIGTERM => "SIGTERM",
        sys::SIGHUP => "window closed",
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// In a process of its own: what is received here would stop the other tests' work.
    #[test]
    fn a_closed_window_is_not_forgotten_and_a_stop_is() {
        const ALONE: &str = "MAGVAULT_TEST_INTERRUPT";
        if std::env::var_os(ALONE).is_none() {
            let me = std::env::current_exe().unwrap();
            let name = "interrupt::tests::a_closed_window_is_not_forgotten_and_a_stop_is";
            let run = crate::cmd::Cmd::new(me).args(["--exact", name]).env(ALONE, "1").output().unwrap();
            assert!(run.status.success(), "{}", run.stdout_text());
            return;
        }
        // Whatever the one who started this had set: a build under `nohup` ignores SIGHUP.
        let hang_up = || assert!(sys::signal_process(std::process::id(), sys::SIGHUP));
        sys::set_signal_ignore(sys::SIGHUP);
        install();
        hang_up();
        std::thread::sleep(Duration::from_millis(50));
        assert!(!requested(), "what was started to outlive its terminal does");
        sys::set_signal_default(sys::SIGHUP);
        install();
        request();
        assert!(requested() && !closed(), "a stop is of one step");
        reset();
        assert!(!requested());
        hang_up();
        let end = Instant::now() + Duration::from_secs(20);
        while !closed() {
            assert!(Instant::now() < end, "the closed window was not seen");
            std::thread::sleep(Duration::from_millis(1));
        }
        request();
        reset();
        assert!(requested() && closed(), "the next step does not start either");
        assert!(check().unwrap_err().msg().contains("window closed"));
        assert_eq!(sys::stdin_within(0), sys::Stdin::Quiet, "nothing is read from a terminal that has gone");
    }
}
