//! Server `magvault ui` (PLAN.md "Producer key", "Project manager — Phase 2"): a read-only
//! dashboard and the Project manager. The producer reaches it by SSH login as
//! `magvault-producer`; the admin (`magvault`) also gets the Encoder, Settings, Key module
//! and Zmag manager.
//!
//! Read-only by construction: the database is opened read-only, and every change is a
//! Project manager request (`projects::Request`) that `serve` checks and applies. The
//! screen shows serve's answer when it arrives. Nothing is written to the local log (the
//! producer cannot write it; serve logs every request with the account that sent it).
//!
//! Logging (PLAN.md "Logging module") follows the same rule: a clip's autosave, the mag card
//! write, "logging complete" and revert are requests to serve. So does the Library (PLAN.md
//! "Library module"): an export, its card and its cold-pull requests. The Export bins
//! browser (PLAN.md "Export bins browser") only reads; it opens an export in the Library.
//! Settings (PLAN.md "Settings module", admin only) sends new `path.conf` roots to serve.
//! The Logs viewer (PLAN.md "Logs module") only reads the day files. The Key module
//! (PLAN.md "Key module", admin only) sends client keys to serve; a private key it
//! generates stays in the screen until it is written out. The Zmag manager (PLAN.md "Zmag
//! manager", admin only) sends copies and auto-backup to serve; pool and drive actions run
//! the root helper with the sudo password.
//!
//! Files: `app` (the state, and `MODULES`: each module's dashboard letter, name and who may
//! open it), `keys` (the dashboard, the shared keys and popups, then each screen's own),
//! `view` (the header, footer, dashboard and popups; each screen's frame and F1 help are in
//! its folder), `data` (what the dashboard shows), `requests` (what was sent to serve and
//! waits for its answer), `run` (the terminal loop), one folder per
//! screen with its state, keys and drawing (`project_manager`, `encoder`, `logging`,
//! `library`, `bins`, `settings`, `logs`, `clientkeys`, `zmag`, `profiles`), `tests`
//! (fixtures and the tests that span keys and screens).

use super::widgets::{bar, dim, good, pane, popup_frame, sel, warn};
use crate::cardinfo::{Gop, Requirements, Res, FPS_LIST};
use crate::config::Config;
use crate::db::Db;
use crate::encoder::queue::{JobStatus, JobType};
use crate::error::Result;
use crate::ingest::Kind;
use crate::projects::store::{LogLine, Project};
use crate::projects::{self, Outcome, Request, RequestAction, Status};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::time::{Duration, Instant};

mod app;
pub mod bins;
pub mod clientkeys;
mod data;
mod encoder;
mod keys;
pub mod library;
pub mod logging;
pub mod logs;
pub mod profiles;
mod project_manager;
pub(super) mod requests;
mod run;
pub mod settings;
mod view;
pub mod zmag;
pub use app::{Action, App, Counts, Data, Form, FormMode, Module, ModuleRow, NewJob, Popup, Screen, MODULES};
pub use data::{gather, mag_clips};
pub use requests::{Pending, Requests, WAITING};
pub use run::run;
pub use view::draw;

pub const MIN_W: u16 = 120;
pub const MIN_H: u16 = 36;
/// How long the screen waits for serve's answer before saying it is still queued.
const ANSWER_WAIT: Duration = Duration::from_secs(30);

#[cfg(test)]
mod tests;
