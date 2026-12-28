//! Magvault's one window (PLAN.md D67, D71): the screens in a terminal on the left, the
//! player on the right, with nothing to arrange. sway draws it: as one window on a desktop,
//! as the whole screen on a computer without one. The package brings its layout and the
//! terminal's settings ([`FOLDER`]).
//!
//! `magvault window` starts it ([`open`]). Inside, [`layout`] sizes the text to the screen,
//! starts the terminal, gives the player its place, and ends all of it when the terminal or
//! the window goes. The screens ask here whether they are in it ([`kind`]), and for the video
//! large ([`video`]).

mod fit;
mod sway;

use crate::cmd::Cmd;
use crate::error::{Error, Result};
use crate::shared::setup_rules::PROGRAM;
use std::process::ExitCode;
use std::time::Duration;
use sway::{Sway, TERMINAL};

/// What the package puts there: the layout and the terminal's settings.
const FOLDER: &str = "/usr/share/magvault/window";
/// Says to the screens which window they are in.
const KIND: &str = "MAGVAULT_WINDOW";
/// The package that starts a computer straight into Magvault sets it so.
const ALONE: &str = "alone";
const ON_A_DESKTOP: &str = "desktop";

/// The terminal's ordinary page, its cursor, no colours.
const AS_BEFORE: &str = "\x1b[?1049l\x1b[?25h\x1b[0m";

/// Which window the screens are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One window on a person's desktop.
    Desktop,
    /// The whole screen: nothing is behind it.
    Alone,
}

fn kind_of(value: Option<&str>) -> Option<Kind> {
    match value {
        Some(ALONE) => Some(Kind::Alone),
        Some(ON_A_DESKTOP) => Some(Kind::Desktop),
        _ => None,
    }
}

/// The window these screens are in; `None` in any other terminal.
pub fn kind() -> Option<Kind> {
    kind_of(std::env::var(KIND).ok().as_deref())
}

/// Open the window: this program becomes it. Returns only when that is not possible.
///
/// # Errors
/// sway is not installed, or cannot start.
pub fn open() -> Result<ExitCode> {
    if kind().is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        bail!("there is no desktop here to open a window on; `magvault` alone opens the screens in this terminal");
    }
    let kind = if kind() == Some(Kind::Alone) { ALONE } else { ON_A_DESKTOP };
    let e = Cmd::new("sway").args(["--config", &format!("{FOLDER}/window.sway")]).env(KIND, kind).exec();
    Err(Error::new(format!("the window cannot be opened: {e}")))
}

/// Inside the window: the terminal with Magvault in it, to its end.
///
/// # Errors
/// This is not the inside of the window, or the terminal cannot start.
pub fn layout() -> Result<()> {
    let mut sway = Sway::connect()?;
    let fit = fit::of(sway.settled()?);
    sway.run(&sway::place(&fit))?;
    let font = format!("--override=main.font=DejaVu Sans Mono:pixelsize={}", fit.font);
    let settings = format!("--config={FOLDER}/foot.ini");
    if kind() == Some(Kind::Alone) {
        mount_cards();
    }
    let mut watch = Sway::connect()?;
    std::thread::spawn(move || watch.until_closed(&fit, kind()));
    // How the screens ended is theirs to say; the layout ends the window after this.
    Cmd::new("foot").args([&settings, &font, PROGRAM, "window", "--screens"]).status().map(drop)
}

/// Without a desktop nothing opens a card that is put in: this does, until the window goes.
fn mount_cards() {
    std::thread::spawn(|| {
        let ended = Cmd::new("udiskie").args(["--automount", "--no-notify", "--no-tray"]).status();
        crate::log::dbg("system", &format!("cards are not opened by themselves any more: {ended:?}"));
    });
}

/// In the window's terminal: the screens. What stopped them is left to be read.
///
/// # Errors
/// The program cannot be started.
pub fn screens() -> Result<ExitCode> {
    crate::interrupt::install();
    let ended = Cmd::new(PROGRAM).same_group().status()?;
    if !ended.success() && !crate::interrupt::closed() {
        // A program that was killed leaves the terminal as it was drawing it.
        let _ = Cmd::new("stty").arg("sane").same_group().status();
        crate::say!("{AS_BEFORE}\nMagvault stopped. What it said is above. Enter closes this window.");
        // Closed or read: it ends either way.
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    Ok(ended.code().and_then(|c| u8::try_from(c).ok()).map_or(ExitCode::FAILURE, ExitCode::from))
}

/// The video over the whole window, or in its place again. Without a player nothing happens:
/// the screens say why there is none.
///
/// # Errors
/// The window does not answer.
pub fn video() -> Result<()> {
    if !small()? {
        // Refused when there is no player.
        let _ = Sway::connect()?.run(&sway::large());
    }
    Ok(())
}

/// The keyboard to the screens, and a large video in its place again: whether it was large.
///
/// # Errors
/// The window does not answer.
pub fn small() -> Result<bool> {
    let mut sway = Sway::connect()?;
    let was = sway.run(sway::SMALL).is_ok();
    sway.run(&format!("{TERMINAL} focus"))?;
    Ok(was)
}

/// A clip begins to play: on a small screen, where the player is behind the screens, it is
/// shown large. Beside them it stays where it is.
///
/// # Errors
/// The window does not answer.
pub fn playing() -> Result<()> {
    // Refused when it is not behind them.
    let _ = Sway::connect()?.run(&sway::large_from_behind());
    Ok(())
}

/// Switch the computer off, or start it again.
///
/// # Errors
/// The system refuses.
pub fn power(verb: &str) -> Result<()> {
    Cmd::new("systemctl").arg(verb).timeout(Duration::from_secs(20)).run().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screens_know_which_window_they_are_in() {
        assert_eq!(kind_of(Some("alone")), Some(Kind::Alone));
        assert_eq!(kind_of(Some("desktop")), Some(Kind::Desktop));
        assert_eq!(kind_of(None), None);
        assert_eq!(kind_of(Some("")), None);
    }
}
