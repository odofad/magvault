//! `magvault` with no command: the screens, whichever side this computer is; on a server
//! that is not set up yet, its setup. And the way in for a server's administrators
//! (`crate::bridge`).

use super::{args::Cli, commands, help};
use crate::bridge;
use crate::config::{self, Mode};
use crate::error::{Error, ErrorKind, Result};
use crate::fieldset::Secret;
use crate::setup::End;
use crate::shared::setup_rules::ACCOUNT;
use crate::tui;
use std::path::PathBuf;
use std::process::ExitCode;

/// What `magvault` alone opens.
#[derive(Debug, PartialEq, Eq)]
enum Opens {
    Screens(Mode),
    Setup,
    /// Nothing is set up here, and this is no server's package.
    Help,
}

pub(super) fn no_command(cli: Cli) -> Result<ExitCode> {
    let asked = cli.flag(&["--help", "-h"]);
    if asked || super::need_terminal().is_err() {
        print!("{}", help::TOP);
        return Ok(if asked { ExitCode::SUCCESS } else { ExitCode::from(2) });
    }
    if crate::setup::is_server() && crate::setup::is_older() {
        return set_up();
    }
    let mut held = None;
    if crate::setup::is_server() && cli.config.is_none() && crate::setup::drives_are_closed() {
        match open_the_drives()? {
            Opened::Left => return Ok(ExitCode::SUCCESS),
            Opened::Here(password) => held = password,
        }
    }
    let mut dir = config::resolve_dir(cli.config.as_deref());
    if dir.is_err() && crate::setup::is_client() {
        dir = crate::init::new_client();
    }
    let me = crate::projects::person();
    if dir.is_ok() && cli.config.is_none() && crate::setup::is_unled() && crate::setup::may_name_one(&me) {
        // Left without an answer, the archive's own account goes on; it is asked again next time.
        match tui::setup::run(&me)? {
            End::Left if me != ACCOUNT => return Ok(ExitCode::SUCCESS),
            End::Ready(password) => held = password,
            End::Left => {}
        }
    }
    if dir.is_ok() && bridge::needed() {
        return through_the_bridge(held);
    }
    let shut = |d: &PathBuf| std::fs::read_dir(d).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    let theirs = !dir.as_ref().is_ok_and(shut);
    let mode = dir.as_ref().ok().map(|d| config::read_mode(d));
    let server = crate::setup::is_server();
    let here = if server { Opens::Setup } else { Opens::Help };
    match (opens(mode.as_ref().map(|m| m.as_ref().ok().copied()), here), dir, commands::find("ui")) {
        (Opens::Setup, ..) => set_up(),
        (Opens::Screens(Mode::Client), Ok(dir), Some(ui)) => super::client::client_command(ui, cli, &dir),
        (Opens::Screens(Mode::Server), Ok(dir), Some(ui)) => super::server::server_command(ui, cli, &dir),
        _ if server => match mode {
            Some(Err(e)) if theirs => Err(e),
            Some(Err(e)) => Err(not_theirs(&e)),
            _ => bail!("Magvault cannot be opened here"),
        },
        _ => {
            print!("{}", help::TOP);
            Ok(ExitCode::from(2))
        }
    }
}

/// The settings of this server are another person's.
fn not_theirs(e: &Error) -> Error {
    crate::log::dbg("system", e.msg());
    let who = crate::projects::person();
    Error::new(format!(
        "{who} may not open Magvault on this server; the person who set it up opens it with their own account"
    ))
}

/// `mode`: there is a config folder, and what it says when it can be read. `bare`: what a
/// computer without one opens.
fn opens(mode: Option<Option<Mode>>, bare: Opens) -> Opens {
    match mode {
        Some(Some(m)) => Opens::Screens(m),
        Some(None) => Opens::Help,
        None => bare,
    }
}

/// How asking to open the drives ended.
enum Opened {
    Left,
    /// They are open, with this password (none as root).
    Here(Option<Secret>),
}

/// The server's own drives are closed: what its settings, and so its screens, are on. Ask for
/// the password and open them, until they are open or the person gives up.
fn open_the_drives() -> Result<Opened> {
    let why = format!("{} Your password opens them.", crate::setup::CLOSED);
    let mut wrong: Option<String> = None;
    loop {
        let password = match crate::fieldset::is_root() {
            true => None,
            false => match tui::password::ask("Open the server's drives", &why, wrong.as_deref())? {
                Some(p) => Some(p),
                None => return Ok(Opened::Left),
            },
        };
        let start = crate::zmag::helper::Op::Start;
        match crate::zmag::helper::call(&start, password.clone()).0 {
            Ok(_) => return Ok(Opened::Here(password)),
            // The drives are open, only the server does not run: its screens say why.
            Err(_) if !crate::setup::drives_are_closed() => return Ok(Opened::Here(password)),
            Err(e) if crate::fieldset::is_root() => return Err(e),
            Err(e) => wrong = Some(e.into_msg()),
        }
    }
}

/// The setup, and then the dashboard with the password that was given: it is asked once.
fn set_up() -> Result<ExitCode> {
    match tui::setup::run(&crate::projects::person())? {
        End::Left => Ok(ExitCode::SUCCESS),
        End::Ready(password) if bridge::needed() => through_the_bridge(password),
        // The archive's account itself, on an older server.
        End::Ready(_) => match config::resolve_dir(None).and_then(|dir| config::load(&dir)) {
            Ok(cfg) => crate::tui::server::run(&cfg).map(|()| ExitCode::SUCCESS),
            Err(e) => Err(e),
        },
    }
}

/// Run the same command as the archive's account, with the person's own password: `held`
/// from the setup, else asked for.
pub(super) fn through_the_bridge(held: Option<Secret>) -> Result<ExitCode> {
    super::need_terminal()?;
    if !crate::fieldset::is_root() && !let_in(held)? {
        return Ok(ExitCode::SUCCESS);
    }
    bridge::cross(&std::env::args().skip(1).collect::<Vec<_>>())
}

/// Ask until the password is right; `false` when the person gives up.
fn let_in(held: Option<Secret>) -> Result<bool> {
    let mut password = held;
    let mut wrong: Option<String> = None;
    loop {
        // Over SSH "this computer" is the one they sit at.
        let why = "Magvault opens with your own password for this server.";
        let given = match password.take() {
            Some(p) => p,
            None => match tui::password::ask("Open Magvault", why, wrong.as_deref())? {
                Some(p) => p,
                None => return Ok(false),
            },
        };
        match bridge::vouch(&given) {
            Ok(()) => return Ok(true),
            Err(e) if e.kind() == ErrorKind::Refused => wrong = Some(e.into_msg()),
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magvault_alone_opens_the_screens_the_setup_or_the_help() {
        assert_eq!(opens(Some(Some(Mode::Client)), Opens::Help), Opens::Screens(Mode::Client));
        assert_eq!(opens(Some(Some(Mode::Server)), Opens::Setup), Opens::Screens(Mode::Server));
        assert_eq!(opens(None, Opens::Setup), Opens::Setup);
        assert_eq!(opens(None, Opens::Help), Opens::Help);
        assert_eq!(opens(Some(None), Opens::Setup), Opens::Help, "settings that cannot be read are never set up over");
    }
}
