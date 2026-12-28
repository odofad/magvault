//! The bridge (PLAN.md D68): on a server set up by its package, an administrator opens
//! Magvault as the archive's own account, with their own password, through the one sudo rule
//! that the package installs. It runs Magvault and nothing else, so it gives no shell. It
//! stays now that everybody has an account of their own (D72): an administrator can do it all
//! through the root helper, so a second group with rights on every folder protects nothing.

pub mod errand;

use crate::error::Result;
use crate::fieldset::{self, Secret};
use crate::log::Log;
use crate::projects;
use crate::shared::setup_rules::{ACCOUNT, ADMINS, PROGRAM};
use std::process::ExitCode;

/// Does this account come in as the archive's?
pub fn needed() -> bool {
    crate::setup::is_server() && goes_over(&own_name(), |who| crate::readers::in_group(who, ADMINS))
}

/// root too: the archive's files are the account's, and stay so.
fn goes_over(who: &str, admin: impl Fn(&str) -> bool) -> bool {
    who != ACCOUNT && (who == "root" || admin(who))
}

fn own_name() -> String {
    projects::own_uid().map(projects::user_name).unwrap_or_default()
}

/// Is this password theirs? sudo remembers a yes until [`cross`] ends.
///
/// # Errors
/// sudo refused it, or the account.
pub fn vouch(password: &Secret) -> Result<()> {
    fieldset::vouch(password)
}

/// Run Magvault with these arguments as the archive's account, on this terminal, to its end.
///
/// # Errors
/// sudo cannot be started.
pub fn cross(args: &[String]) -> Result<ExitCode> {
    // This program only waits: a closed window or Ctrl+C is the inner one's to answer.
    crate::interrupt::install();
    let behind = errand::wait()?;
    let ended = fieldset::as_account(ACCOUNT, PROGRAM).args([errand::OPTION, &behind]).args(args).status();
    fieldset::forget();
    let code = ended?.code().and_then(|c| u8::try_from(c).ok());
    Ok(code.map_or(ExitCode::FAILURE, ExitCode::from))
}

/// The person who came over the bridge, if one did.
fn over() -> Option<String> {
    let who = projects::person();
    (own_name() == ACCOUNT && who != ACCOUNT).then_some(who)
}

/// The log names who opened the screens.
pub fn opened(log: &Log) {
    if let Some(who) = over() {
        log.info("system", &format!("Magvault opened by {who}"));
    }
}

pub fn closed(log: &Log) {
    if let Some(who) = over() {
        log.info("system", &format!("Magvault closed by {who}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_admins_and_root_go_over_and_the_account_is_there_already() {
        let admin = |who: &str| who == "anna";
        assert!(goes_over("anna", admin) && goes_over("root", admin));
        assert!(!goes_over("bob", admin) && !goes_over(ACCOUNT, |_| true));
    }

    #[test]
    fn sudos_rule_names_the_group_the_account_and_the_program_and_no_shell() {
        let rule = include_str!("../share/package/server/magvault-helper");
        assert!(rule.lines().any(|l| l == format!("%{ADMINS} ALL=({ACCOUNT}) {PROGRAM}")), "{rule}");
        assert!(!rule.contains("NOPASSWD") && !rule.contains("ALL=(ALL"), "{rule}");
    }
}
