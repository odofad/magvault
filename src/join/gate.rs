//! `magvault gate --join`: the one command that the key of a waiting code runs, as the account
//! [`super::ACCOUNT`]. It takes one letter from the new computer, puts it in the mailbox, and
//! hands on the answers that the administrator's screen writes. It can read neither the code
//! nor its secret. The letter lies there for as long as the new computer is connected.

use super::letter::{Answer, Knock, LONGEST};
use crate::error::{Context, Error, Result};
use crate::layout::JoinMail;
use crate::sys::{stdin_within, Stdin};
use std::io::Read;
use std::time::{Duration, Instant};

/// Longer than a code works, so that the screen ends it and not the gate.
const AT_MOST: Duration = Duration::from_secs(20 * 60);
const LOOK_MS: i32 = 300;

/// # Errors
/// It is no letter of a new computer, or the mailbox cannot be used.
pub fn run(mail: &JoinMail) -> Result<()> {
    let knock = Knock::parse(&first_letter()?)?;
    crate::sys::set_umask(0o007);
    // The end of the line, or of the computer at the other end, is seen below.
    crate::interrupt::install();
    crate::interrupt::ignore_sigpipe();
    let id = crate::util::uuid_v4()?;
    let letter = Letter(mail.knock(&id));
    // Whole when it is seen: it is written beside its name first.
    let tmp = letter.0.with_extension("tmp");
    std::fs::write(&tmp, knock.text()).and_then(|()| std::fs::rename(&tmp, &letter.0)).ctx("the door is not ready")?;
    let end = Instant::now() + AT_MOST;
    let mut last = String::new();
    while Instant::now() < end && !crate::interrupt::requested() {
        // The new computer says no more; its end of the line closes when it goes.
        if stdin_within(LOOK_MS) != Stdin::Quiet && std::io::stdin().read(&mut [0; 64]).unwrap_or(0) == 0 {
            return Ok(());
        }
        let text = match std::fs::read_to_string(mail.answer(&id)) {
            Ok(text) if text != last => text,
            _ => continue,
        };
        crate::gate::reply(&text)?;
        if Answer::parse(&text)?.is_last() {
            return Ok(());
        }
        last = text;
    }
    Ok(())
}

/// Up to the empty line that ends it.
fn first_letter() -> Result<String> {
    let mut text = Vec::new();
    let mut one = [0u8; 1];
    let mut stdin = std::io::stdin().lock();
    while !text.ends_with(b"\n\n") {
        if text.len() as u64 >= LONGEST || stdin.read(&mut one).ctx("cannot read the new computer's letter")? == 0 {
            crate::bail!("not a letter of a new computer");
        }
        text.push(one[0]);
    }
    String::from_utf8(text).map_err(|_| Error::new("not a letter of a new computer".into()))
}

/// The letter in the mailbox; gone when the gate is.
struct Letter(std::path::PathBuf);

impl Drop for Letter {
    fn drop(&mut self) {
        // ignore: the screen that took the letter in may have removed it
        let _ = std::fs::remove_file(&self.0);
    }
}
