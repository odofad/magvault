//! What the gate answers a client that asks for an export: no. A client reads the Library
//! from its copy of the catalogue ([`super::source::Copy`]), so the gate opens no database.

use crate::error::{Error, ErrorKind};
use crate::projects::{Group, RequestAction};

/// Exports are the server admin's (PLAN.md D35): a client's export request is refused, said
/// plainly rather than as an unknown command. `None` when `words` is not one.
pub fn refusal(words: &[&str]) -> Option<Error> {
    let action = words.first()?.parse::<RequestAction>().ok().filter(|a| a.group() == Group::Library)?;
    Some(Error::with(ErrorKind::Refused, format!("{action}: exports are the server admin's; nothing was sent")))
}
