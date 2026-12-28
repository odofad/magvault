//! Server `magvault ui` (PLAN.md "Producer key", "Project manager — Phase 2"): a read-only
//! dashboard and the Project manager. The producer reaches it by SSH login as
//! `magvault-producer`; the admin (`magvault`) also gets the Encoder, Settings, Access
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
//! The Logs viewer (PLAN.md "Logs module") only reads the day files. Access
//! (PLAN.md D72, admin only) lets people and computers in; a private key it generates for a
//! program stays in the screen until it is written out. The Zmag manager (PLAN.md "Zmag
//! manager", admin only) sends copies to serve; pool and drive actions run
//! the root helper with your password.
//!
//! Files: `app` (the state, and `MODULES`: each module's dashboard letter, name and who may
//! open it), `keys` (the dashboard, the shared keys and popups, then each screen's own),
//! `dashboard` (its panes; `plain`: the health lines in plain words), `view` (the header,
//! footer and popups; each screen's frame and F1 help are in
//! its folder), `data` (what the dashboard shows), `requests` (what was sent to serve and
//! waits for its answer), `run` (the terminal loop), one folder per
//! screen with its state, keys and drawing (`project_manager`, `encoder`, `logging`,
//! `library`, `bins`, `settings`, `logs`, `clientkeys`, `zmag`, `profiles`), `tests`
//! (fixtures and the tests that span keys and screens).

use super::widgets::{dim, pane, sel};
use crate::cardinfo::Requirements;
use crate::encoder::queue::{JobStatus, JobType};
use crate::projects::store::{LogLine, Project};
use crate::projects::Kind;
use crate::projects::{Outcome, Request, RequestAction};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::time::Duration;

pub mod access;
mod app;
pub mod bins;
pub mod clientkeys;
pub mod damaged;
mod dashboard;
mod data;
mod encoder;
mod keys;
pub mod library;
pub mod lists;
pub mod logging;
pub mod logs;
mod plain;
pub mod profiles;
mod project_manager;
pub mod readers;
pub(super) mod requests;
mod run;
pub mod settings;
pub mod snapshots;
mod view;
pub mod zmag;
pub use app::{Action, App, Data, Form, FormMode, Module, ModuleRow, Popup, Screen, MODULES};
pub use data::gather;
pub use requests::{Pending, Requests, WAITING};
pub use run::run;
pub use view::draw;

pub const MIN_W: u16 = 120;
pub const MIN_H: u16 = 36;
/// How long the screen waits for serve's answer before saying it is still queued.
const ANSWER_WAIT: Duration = Duration::from_secs(30);

#[cfg(test)]
pub(in crate::tui) mod tests;
