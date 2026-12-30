//! The terminal UIs (ratatui): the client TUI (`client`: dashboard, Ingest, Prepare and
//! Clean) and the server TUI (`server`), with their look (`look`: the colours and marks), the
//! picture they open with (`splash`), the widgets they share (`widgets`, the text
//! field `input`, the Library screen `library`, the Logging screen
//! `logging`, the keys that move in a list `nav`) and the job pane
//! through which a step they run reports to the operator (`ui`).

pub mod client;
pub mod forms;
pub mod input;
pub mod library;
pub mod logging;
pub mod look;
pub mod manual;
pub mod nav;
pub mod password;
pub mod picture;
pub mod projects;
pub mod question;
pub mod restore;
pub mod server;
pub mod setup;
pub mod splash;
#[cfg(test)]
pub mod testing;
pub mod ui;
pub mod widgets;
pub mod words;

use crate::error::Result;
use ratatui::crossterm::event;
use std::time::Duration;

/// Whether a key (or another event) waits, within `time`. A terminal that has gone ends the
/// screens: crossterm would read its "the end" over and over, and never come back.
///
/// # Errors
/// The terminal cannot be read.
fn event_within(time: Duration) -> std::io::Result<bool> {
    if closed() {
        return Ok(false);
    }
    if event::poll(Duration::ZERO)? {
        return Ok(true);
    }
    // Woken by a key, by a signal (closed, or another size) or by the time.
    crate::sys::stdin_within(i32::try_from(time.as_millis()).unwrap_or(i32::MAX));
    if closed() {
        return Ok(false);
    }
    event::poll(Duration::ZERO)
}

/// Whether the next key waits already. Unlike [`event_within`] it only looks, and never ends
/// the screens.
fn key_waits() -> bool {
    crate::sys::stdin_within(0) != crate::sys::Stdin::Gone && event::poll(Duration::ZERO).is_ok_and(|waits| waits)
}

/// Whether the screens are to end: their window was closed, or the terminal has gone.
fn closed() -> bool {
    use crate::sys::{stdin_within, Stdin};
    if stdin_within(0) == Stdin::Gone {
        crate::interrupt::close();
    }
    crate::interrupt::closed()
}

/// The terminal could not be drawn on or read.
fn terminal_error(e: std::io::Error) -> crate::error::Error {
    crate::error::Error::new(format!("terminal: {e}"))
}

/// Give the terminal back as the screens end. When their window was closed there may be none
/// left to give back or to print on, and `res` is then no error of the screens.
fn leave(terminal: ratatui::DefaultTerminal, res: Result<()>) -> Result<()> {
    if !crate::interrupt::closed() {
        drop(terminal);
        ratatui::restore();
        return res;
    }
    // Dropping it prints on the terminal, which ends the program with a panic without one.
    std::mem::forget(terminal);
    if let Err(e) = ratatui::try_restore() {
        crate::log::dbg("system", &format!("the terminal has gone: {e}"));
    }
    if let Err(e) = res {
        crate::log::dbg("system", &format!("the screens ended: {}", e.msg()));
    }
    Ok(())
}
