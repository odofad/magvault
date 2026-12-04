//! `magvault cards`: the camera cards mounted now, and on a client each card's dump status
//! (PLAN.md "Card dump status").

use super::args::{scan_roots, Cli};
use crate::client::staging;
use crate::error::Result;
use crate::*;

/// `magvault cards [--scan-root <dir>]`.
pub(super) fn run(cli: &mut Cli) -> Result<()> {
    let roots = scan_roots(cli);
    cli.reject_unknown(&[])?;
    let mut client_cfg = None;
    let cams = match config::resolve_dir(cli.config.as_deref()) {
        Ok(dir) => match config::read_mode(&dir)? {
            config::Mode::Server => profiles::load_cameras(&config::load(&dir)?.paths.cameras).profiles,
            config::Mode::Client => {
                let cc = config::load_client(&dir)?;
                let cams = profiles::load_cameras(&cc.cameras).profiles;
                client_cfg = Some(cc);
                cams
            }
        },
        Err(_) => Vec::new(),
    };
    let cards = discover::find_cards(&discover::volumes(&roots), &cams);
    if cards.is_empty() {
        println!("no camera card detected");
    }
    // Client: the dump status of each card (PLAN.md "Card dump status").
    let dump = client_cfg.as_ref().map(|cc| {
        let ledger = staging::dumps(cc);
        let sets = fieldset::sets(&fieldset::drives(&roots));
        cards
            .iter()
            .map(|c| staging::card_status(&ledger, c.fingerprint.as_deref(), c.identity.as_deref(), &cc.staging, &sets))
            .collect::<Vec<_>>()
    });
    for (i, c) in cards.iter().enumerate() {
        println!("{:>2}  {}", i + 1, c.line());
        if let Some(d) = dump.as_ref().and_then(|v| v.get(i)) {
            let colour = match d {
                staging::DumpStatus::NotDumped => "red",
                staging::DumpStatus::Safe { .. } => "green",
                _ => "yellow",
            };
            let note = match d {
                staging::DumpStatus::Matches { folder } => {
                    format!(" (mag {folder}, from another volume)")
                }
                _ => String::new(),
            };
            println!("    dump: {} [{colour}]{note}", d.text());
        }
    }
    Ok(())
}
