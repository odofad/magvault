//! A zmag that is docked is taken in by itself (issue 52 point 3): the package's udev rule
//! starts `magvault-docked.service` when a drive of a zmag is plugged in, and that runs
//! `zmag-docked`. The drives of one zmag come one after the other, so it waits until all of
//! them are here: a zmag is never opened by itself with a drive missing. That one is a
//! person's to open (`zmag-import`, `i` in the Zmag manager).

use super::setup_rules::ACCOUNT;
use super::zmag::{closed_zmags, import, Which, WHOLE};
use super::zmag_rules::{MOUNT_BASE, STEP};
use super::{readers, run};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

/// How often it looks, and how many times: two minutes in all.
const EVERY: Duration = Duration::from_secs(5);
const LOOKS: u32 = 24;

/// Is it time to open what is here? Every closed zmag is whole, or it was waited for long enough.
fn is_time(states: &[&str], look: u32) -> bool {
    states.iter().all(|s| *s == WHOLE) || look + 1 >= LOOKS
}

pub(super) fn take_in() {
    for look in 0..LOOKS {
        // Also the first time: the drives of a zmag seldom come in the same second.
        std::thread::sleep(EVERY);
        let closed = closed_zmags();
        if closed.is_empty() {
            println!("no closed zmag on the drives here");
            return;
        }
        if !is_time(&closed.iter().map(|z| z.2.as_str()).collect::<Vec<_>>(), look) {
            continue;
        }
        for (name, _, state) in closed.iter().filter(|z| z.2 != WHOLE) {
            println!("{name}: not opened by itself ({state}): a drive of it is not here");
        }
        if closed.iter().any(|z| z.2 == WHOLE) {
            import(Which::Whole);
        }
        return;
    }
}

/// The numbers on a zmag that another server filled may be somebody else's here: what was
/// that server's archive account's becomes this one's.
pub(super) fn hand_over(zmag: &str) {
    let top = Path::new(MOUNT_BASE).join(zmag);
    let Ok(was) = std::fs::symlink_metadata(top.join("mags")) else { return };
    let Some(ours) = readers::ask("id", &["-u", ACCOUNT]).and_then(|n| n.trim().parse::<u32>().ok()) else { return };
    // Root's own folder is no archive's: nothing to go by.
    if was.uid() == ours || was.uid() == 0 {
        return;
    }
    // Only what was that account's, and never through a link.
    let from = format!("--from={}", was.uid());
    run("chown", &["-R", "-h", &from, &format!("{ACCOUNT}:"), &top.to_string_lossy()]);
    println!("{STEP}{zmag}: its files are this server's now (they had the number {})", was.uid());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zmag_is_waited_for_until_its_last_drive_is_here_or_two_minutes_are_over() {
        assert!(is_time(&["ONLINE"], 0));
        assert!(!is_time(&["DEGRADED"], 0) && !is_time(&["ONLINE", "UNAVAIL"], LOOKS - 2));
        assert!(is_time(&["DEGRADED"], LOOKS - 1));
    }
}
