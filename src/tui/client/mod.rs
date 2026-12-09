//! The client terminal UI (ratatui): dashboard, Ingest, the Prepare and Clean
//! popups. It is a view over the same code as the CLI: the screens read a snapshot from
//! `data::gather`, and Pull / Sync / Prepare / Clean call `client_ingest::run`,
//! `sync::run`, `usb::prepare_master`, `usb::prepare_slave` and `usb::clean` with the
//! operator's choices.
//!
//! Those steps run on a worker thread while the TUI stays on screen: what the CLI would
//! print and its progress (hashing, rsync, verify, server wait) arrive through the
//! `out` sink and show as a progress bar and lines. The sudo password is asked in the TUI
//! and handed to `sudo -S` once (never logged). Ctrl-C cancels a running step.
//!
//! Files: `app` (state), `keys` (screen keys), `library` (the Library screen's state and
//! keys), `settings` (the Settings screen's keys and save), `popups/` (one file per popup: keys and drawing), `view/` (one file per screen),
//! `data` (the snapshot), `run` (the screen loop and the worker threads), `tests`
//! (fixtures; each file holds its own tests).

pub mod app;
pub mod data;
mod keys;
pub mod library;
mod popups;
mod run;
pub mod settings;
#[cfg(test)]
mod tests;
pub mod view;

pub use run::run;

use crate::client;
use crate::client::client_ingest;
use crate::client::sync;
use crate::config::ClientConfig;
use crate::error::Result;
use crate::fieldset;
use crate::fieldset::usb;
use crate::interrupt;
use crate::log::{Level, Log};
use crate::out;
use app::{Action, App, Secret};
use data::{Preview, Snapshot};
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// The client log line for a Job card change, the same from the CLI and the TUI:
/// `Job card of <project>: <serve's message>` or `Job card of <project> not changed: <why>`.
pub fn jobcard_log_line(label: &str, r: std::result::Result<&str, &str>) -> String {
    match r {
        Ok(m) => format!("Job card of {label}: {m}"),
        Err(e) => format!("Job card of {label} not changed: {e}"),
    }
}
