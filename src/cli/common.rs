//! Small helpers every CLI command file uses: the admin check, escaped output, sending
//! requests to serve, finding a mag by folder or UUID.

use crate::config::Config;
use crate::error::Result;
use crate::projects::{self, Request};
use crate::util;
use std::time::Duration;

/// Refuse unless this is the admin (the account serve runs as); `why` says what is the
/// admin's. Returns the account's name, for the log.
pub(super) fn require_admin(cfg: &Config, why: &str) -> Result<String> {
    match projects::own_uid() {
        Some(uid) if projects::running_as_admin(cfg) => Ok(projects::user_name(uid)),
        _ => crate::bail!("{why}"),
    }
}

/// Print lines, each escaped (control characters shown, never sent to the terminal).
pub(super) fn print_lines(lines: Vec<String>) -> Result<()> {
    for l in lines {
        println!("{}", util::esc(&l));
    }
    Ok(())
}

/// Send each request to serve in order (serve applies them in the order sent, D2) and print
/// its answer; the first refusal stops.
pub(super) fn send_all(cfg: &Config, reqs: &[Request], wait: Duration) -> Result<()> {
    for r in reqs {
        let o = projects::run(cfg, r, wait)?;
        println!("{}", util::esc(&o.message));
    }
    Ok(())
}

/// The item named by a mag folder or UUID (a trailing `/` is allowed); `folder_id` gives an
/// item's folder and UUID.
pub(super) fn find_mag<'a, T>(items: &'a [T], key: &str, folder_id: impl Fn(&T) -> (&str, &str)) -> Option<&'a T> {
    let key = key.trim_end_matches('/');
    items.iter().find(|m| {
        let (folder, id) = folder_id(m);
        folder == key || id == key
    })
}
