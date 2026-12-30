//! The client terminal UI (ratatui): dashboard, Ingest, the Prepare and Clean
//! popups. It is a view over the same code as the CLI: the screens read a snapshot from
//! `data::gather`, and Pull / Sync / Prepare / Clean call `client_ingest::run`,
//! `sync::run`, `usb::prepare_master`, `usb::prepare_slave` and `usb::clean` with the
//! operator's choices.
//!
//! Those steps run on a worker thread while the TUI stays on screen: what the CLI would
//! print and its progress (hashing, rsync, verify, server wait) arrive through the
//! `out` sink and show as a progress bar and lines. Your password is asked in the TUI
//! and handed to `sudo -S` once (never logged). Ctrl-C cancels a running step.
//!
//! Files: `app` (state), `keys` (screen keys), `settings` (the Settings screen's keys and save), `popups/` (one file per popup: keys and drawing), `view/` (one file per screen),
//! `data` (the snapshot), `run` (the screen loop and the worker threads), `logging` (the shared
//! Logging screen on this client), `loglink` (its thread to the server), `playlink` (the player beside it),
//! `details` (Ingest's Details pane), `reads` (which reading of the lists is shown), `ready` (the checks before a shoot, and what waits here), `lately` (what happened to the mags), `refused` (the changes serve refused), `stages` (a pull's stages, and when the screen is free again), `fetchlink` (the thread that fetches the proxies it plays), `tests`
//! (fixtures; each file holds its own tests).

pub mod app;
mod autosync;
pub mod data;
mod details;
mod fetchlink;
mod keys;
mod lately;
mod logging;
mod loglink;
mod playlink;
mod popups;
mod reads;
mod ready;
mod refused;
mod run;
pub mod settings;
mod stages;
mod targets;
#[cfg(test)]
mod tests;
pub mod view;
pub mod welcome;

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
