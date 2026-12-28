//! Clip logging (PLAN.md D39, D42, D60): the absolutes a logger records per clip, picked from
//! lists. The fields and their values are here ([`values`]), the shared lists they come from
//! and a clip's readable name in [`names`]. The database keeps them ([`crate::mag::store`]),
//! serve writes them (Logging requests, [`apply`]), and the server's Logging screen and
//! `magvault logging` set them.

pub mod apply;
pub mod closed;
pub mod gate;
pub mod kind;
pub mod names;
pub mod recent;
pub mod values;
pub mod view;

pub use kind::{Held, Kind};
pub use names::{clip_name, Lists};
pub use values::{ClipLog, ClipType, Field, Movement, Size, SlowMotion, Subject, Value};

use crate::textfile::check_card_field;

/// The longest description or note, in characters.
pub const TEXT_MAX: usize = 400;

/// A mag's "logging complete" mark (D39: a manual sign-off, only when every clip is logged).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagLogging {
    Open,
    Complete,
}

/// A note on a clip or on a whole mag. Notes are only ever added (D41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub at: String,
    pub by: String,
    pub text: String,
}

/// A description or a note as a mag card line can hold it.
///
/// # Errors
/// Too long, spaces at an end, or a character the card cannot hold.
pub fn check_text(what: &str, v: &str) -> Result<(), String> {
    if v.chars().count() > TEXT_MAX {
        return Err(format!("the {what} is longer than {TEXT_MAX} characters"));
    }
    if v.trim() != v {
        return Err(format!("the {what} starts or ends with a space"));
    }
    check_card_field(what, v).map_err(crate::error::Error::into_msg)
}
