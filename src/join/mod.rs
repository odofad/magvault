//! Letting a new computer in with a code that works once. Its design is in the document that
//! PLAN.md D72 names, §3.
//!
//! The administrator's screen makes the code and holds everything about it: when that screen
//! goes, so does the code ([`door`]). The new computer logs in as [`ACCOUNT`] with the key that
//! the code makes ([`ask`]); all it can run there is [`gate`], which carries letters
//! ([`letter`]) between the two through a mailbox and knows no secret.

use crate::access::steps::{free_label, let_in, Hands, Step};
use crate::access::User;
use crate::config::Config;
use crate::error::Result;
use crate::log::{Level, Log};
use crate::projects::Request;
use crate::util;

pub mod ask;
pub mod code;
pub mod door;
pub mod gate;
pub mod keep;
pub mod letter;
pub mod scrypt;

/// The account a new computer knocks as: no password, in no group, and no key but the waiting
/// code's.
pub const ACCOUNT: &str = "magvault-join";
/// How long a code works.
pub const WORKS_FOR: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// The administrator said that the words are the same: `guest` becomes a computer of `user`,
/// and hears it. What it is called here.
///
/// A key of before that this computer had ([`key_of_before`]) goes: it has its own now.
///
/// # Errors
/// A step of [`let_in`] did not work, or it went away. It waits on, so trying again is possible.
pub fn admit(door: &mut door::Door, guest: &door::Guest, user: &User, hands: &Hands<'_>) -> Result<String> {
    let label = free_label(hands.cfg, &crate::keys::all(&hands.cfg.dir)?, user, &guest.computer)?;
    hands.take(&let_in(hands.cfg, user, &label, &guest.public)?)?;
    let before = key_of_before(hands.cfg, guest)?;
    door.let_in(&user.account, &label)?;
    if let Some(old) = before {
        // It is let in either way, and the list still shows the key of before.
        if let Err(e) = hands.take(&[Step::Ask(Request::key_revoke(&old)?)]) {
            log(hands, &format!("the key of before of {label}, {old}, could not be taken away: {}", e.msg()))?;
        }
    }
    Ok(label)
}

/// The key of before that goes when `guest` is let in: the one with the computer's own name.
/// The administrator is told before they say yes.
///
/// # Errors
/// The keys cannot be read.
pub fn key_of_before(cfg: &Config, guest: &door::Guest) -> Result<Option<String>> {
    let keys = crate::keys::all(&cfg.dir)?;
    Ok(keys.into_iter().find(|k| k.account.is_none() && k.label == guest.computer).map(|k| k.label))
}

/// The words were not the same: `guest` hears that it is refused, and the log keeps it.
///
/// # Errors
/// It went away, or the answer or the log cannot be written.
pub fn turn_away(door: &mut door::Door, guest: &door::Guest, hands: &Hands<'_>) -> Result<()> {
    door.refuse()?;
    log(hands, &format!("{} had a code and was not let in, by {}", util::esc(&guest.computer), hands.by))
}

fn log(hands: &Hands<'_>, line: &str) -> Result<()> {
    Ok(Log::new(&hands.cfg.paths.logs).try_write(Level::Warn, "keys", line, &[])?)
}
