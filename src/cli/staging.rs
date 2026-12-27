//! `magvault staging [clean [<mag folder>]]` on a client (PLAN.md "Client staging cache").

use super::args::{scan_roots, Cli};
use crate::client::staging;
use crate::error::Result;
use crate::{config, fieldset, log, util};
use std::path::PathBuf;

/// `magvault staging [clean [<mag folder>]]`.
pub(super) fn command(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    let roots = scan_roots(cli);
    let yes = cli.flag(&["--yes", "-y"]);
    cli.reject_unknown(&["--yes", "-y"])?;
    match cli.positional.as_slice() {
        [] => staging_list(cc, &roots),
        [c] if c == "clean" => staging_clean(cc, &roots, None, yes)?,
        [c, f] if c == "clean" => staging_clean(cc, &roots, Some(f), yes)?,
        _ => bail!("usage: magvault staging [clean [<mag folder>]] (see `magvault staging --help`)"),
    }
    Ok(())
}

/// `magvault staging`: every staged mag and its state.
fn staging_list(cc: &config::ClientConfig, roots: &[PathBuf]) {
    let sets = fieldset::sets(&fieldset::drives(roots));
    let synced = staging::synced(&cc.staging);
    let on_server = staging::server_mags(crate::client::Transport::new(cc).as_ref());
    let all = staging::mags(&cc.staging);
    let (used, free) = staging::usage(&cc.staging);
    println!(
        "local staging {}  ·  {} used / {} free  ·  cleaned once two backups exist",
        cc.staging.display(),
        util::human(used),
        util::human(free)
    );
    if all.is_empty() {
        println!("  empty");
    }
    for f in all {
        let b = staging::Backups {
            server: synced.contains(&f),
            field_set: staging::set_holding(&sets, &f).map(|s| s.label.clone()),
        };
        let state = match staging::clean_rule(&b) {
            _ if staging::gone_from_server(&f, &synced, on_server.as_ref()) => staging::GONE_FROM_SERVER.to_string(),
            Ok(()) => "two backups (server + field set); cleaned by the next sync or `staging clean`".to_string(),
            Err(why) => why,
        };
        println!("  {f}  {state}");
    }
}

/// `staging clean` with no folder: every staged mag with two backups goes.
fn clean_all(
    cc: &config::ClientConfig,
    log: &log::Log,
    sets: &[fieldset::FieldSet],
    synced: &std::collections::BTreeSet<String>,
    gone: &dyn Fn(&str) -> bool,
) -> Result<()> {
    let mut n = 0;
    for f in staging::mags(&cc.staging) {
        if gone(&f) {
            println!("kept      {f}  ({})", staging::GONE_FROM_SERVER);
            continue;
        }
        let b = staging::Backups {
            server: synced.contains(&f),
            field_set: staging::set_holding(sets, &f).map(|s| s.label.clone()),
        };
        match staging::clean_rule(&b) {
            Ok(()) => {
                staging::remove(&cc.staging, &f)?;
                log.info("staging", &format!("Mag {f} removed from local staging by the operator: two backups exist"));
                println!("removed   {f}  (two backups)");
                n += 1;
            }
            Err(why) => println!("kept      {f}  ({why})"),
        }
    }
    println!("{n} removed");
    Ok(())
}

/// `magvault staging clean [<folder>]`: the two-backup rule for all; one named mag the server
/// confirmed may go with one backup (asks first). A pending mag is never removed.
fn staging_clean(cc: &config::ClientConfig, roots: &[PathBuf], folder: Option<&String>, yes: bool) -> Result<()> {
    let log = log::Log::new(&cc.logs);
    let sets = fieldset::sets(&fieldset::drives(roots));
    let synced = staging::synced(&cc.staging);
    // What the server has now, when it answers: a mag cleared there is not a backup.
    let on_server = staging::server_mags(crate::client::Transport::new(cc).as_ref());
    let gone = |f: &str| staging::gone_from_server(f, &synced, on_server.as_ref());
    match folder {
        None => clean_all(cc, &log, &sets, &synced, &gone)?,
        Some(f) => {
            if !staging::mags(&cc.staging).contains(f) {
                bail!("{f} is not in local staging");
            }
            if !synced.contains(f) {
                bail!("{f} is not on the server yet: staging is the only copy besides the card; never removed (run `magvault sync`)");
            }
            if gone(f) {
                bail!("{f} is {}", staging::GONE_FROM_SERVER);
            }
            let b =
                staging::Backups { server: true, field_set: staging::set_holding(&sets, f).map(|s| s.label.clone()) };
            if b.count() < 2 {
                eprintln!("{f} is on the server only: after this the server holds the only Magvault copy.");
                if !yes && !crate::out::confirm("Remove it from local staging?")? {
                    bail!("cancelled; nothing removed");
                }
            }
            staging::remove(&cc.staging, f)?;
            log.info(
                "staging",
                &format!(
                    "Mag {f} removed from local staging by the operator ({backups})",
                    backups = crate::util::count(b.count(), "backup")
                ),
            );
            println!("removed   {f}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const F1: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const F2: &str = "20261126_aaaaaaaa-bbbb-4ccc-8ddd-ffffffffffff";

    #[test]
    fn staging_clean_never_removes_a_pending_mag_and_removes_a_named_one_the_server_has() {
        let cc = config::ClientConfig::for_tests(&crate::testkit::scratch("cli-staging"));
        for f in [F1, F2] {
            std::fs::create_dir_all(cc.staging.join(f)).unwrap();
        }
        crate::client::staging::mark_synced(&cc.staging, F1).unwrap();
        staging_clean(&cc, &[], None, true).unwrap();
        assert_eq!(crate::client::staging::mags(&cc.staging), [F1, F2], "one backup each at most: both kept");
        assert!(staging_clean(&cc, &[], Some(&F2.to_string()), true).is_err(), "pending: staging is the only copy");
        staging_clean(&cc, &[], Some(&F1.to_string()), true).unwrap();
        assert_eq!(crate::client::staging::mags(&cc.staging), [F2]);
        assert!(staging_clean(&cc, &[], Some(&F1.to_string()), true).is_err(), "no longer in staging");
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
