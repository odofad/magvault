//! The commands of a client config directory (`mode: client`): ingest, sync, the TUI, and the
//! command groups in their own files (projects, jobcard, staging, usb).

use super::args::{base_args, scan_roots, source_or_card, Cli};
use super::commands::Command;
use super::warn_unknown_keys;
use crate::client::client_ingest;
use crate::client::sync;
use crate::error::{Error, Result};
use crate::{client, config, encoder, log, profiles, tui, util};
use std::process::ExitCode;

/// A command run with a client config directory: the config, the log, the issues sent to the
/// server, then the command's client side ([`super::commands::COMMANDS`]); a server-only
/// command is refused.
pub(super) fn client_command(c: &Command, mut cli: Cli, dir: &std::path::Path) -> Result<ExitCode> {
    let mut cc = config::load_client(dir)?;
    log::configure(&cc.logs, cli.debug || cc.debug);
    warn_unknown_keys(&cc.logs, &cc.unknown_keys);
    cc.issues = Some(client::Issues::start(&cc.dir));
    let r = match c.client() {
        Some(run) => run(&cc, &mut cli),
        None => Err(Error::new(c.wrong_side(config::Mode::Client))),
    };
    client::finish_issues(&cc);
    r
}

/// `magvault status` on a client.
pub(super) fn status(cc: &config::ClientConfig, cli: &mut Cli) -> Result<ExitCode> {
    let roots = scan_roots(cli);
    cli.reject_unknown(&[])?;
    super::status::client_status(cc, &roots)?;
    Ok(ExitCode::SUCCESS)
}

/// `magvault sync [--set <label>]`: exit 1 when a mag failed or waits for both drives.
pub(super) fn sync(cc: &config::ClientConfig, cli: &mut Cli) -> Result<ExitCode> {
    let roots = scan_roots(cli);
    let set = cli.take("--set");
    cli.reject_unknown(&[])?;
    let rep = sync::run(cc, &roots, set.as_deref())?;
    println!(
        "{} synced, {} failed{}",
        rep.synced,
        rep.failed,
        if rep.waiting.is_empty() {
            String::new()
        } else {
            format!(", waiting for both drives: {}", rep.waiting.join(", "))
        }
    );
    Ok(if rep.failed > 0 || !rep.waiting.is_empty() { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

/// `magvault ui` on a client (also `magvault` alone on a terminal).
pub(super) fn ui(cc: &config::ClientConfig, cli: &mut Cli) -> Result<ExitCode> {
    let roots = scan_roots(cli);
    cli.reject_unknown(&[])?;
    super::need_terminal()?;
    tui::client::run(cc, roots)?;
    Ok(ExitCode::SUCCESS)
}

/// `magvault encoder …` on a client: refused, and the refusal logged (the Slice 4 hardware
/// test found it was not), with the same reason on stderr as in the log.
pub(super) fn encoder_refused(cc: &config::ClientConfig, cli: &mut Cli) -> Result<ExitCode> {
    let what =
        std::iter::once("encoder".to_string()).chain(cli.positional.iter().cloned()).collect::<Vec<_>>().join(" ");
    log::Log::new(&cc.logs).warn(
        "encoder",
        &format!("{} refused: {} (this config directory is a client)", util::esc(&what), encoder::NOT_CLIENT),
    );
    bail!("`encoder` is a server command: {} (this config directory is a client, `mode: client`)", encoder::NOT_CLIENT)
}

/// `magvault ingest` on a client: to staging, a field set or the server, then sent on.
pub(super) fn ingest(cc: &config::ClientConfig, cli: &mut Cli) -> Result<ExitCode> {
    let mut base = base_args(cli)?;
    base.new_place = cli.flag(&["--new-place"]);
    let roots = scan_roots(cli);
    let via = client_ingest::Via::parse(&cli.take("--via").unwrap_or_else(|| "staging".into()))?;
    let set_label = cli.take("--set");
    cli.reject_unknown(&[
        "--yes",
        "-y",
        "--mirror-set",
        "--no-sync",
        "--mixed-ok",
        "--allow-empty",
        "--force",
        "--new-place",
    ])?;
    let cams = profiles::load_cameras(&cc.cameras).profiles;
    base.source = source_or_card(&cli.positional, &cams, &roots, base.yes)?;
    let a = client_ingest::ClientArgs {
        base,
        via,
        mirror_set: cli.flag(&["--mirror-set"]),
        set_label,
        no_sync: cli.flag(&["--no-sync"]),
        scan_roots: roots,
    };
    // Not `println!`, which stops the program where the terminal was closed.
    for line in client_ingest::run(cc, a, &super::ui::Terminal)?.lines() {
        crate::out!("{line}");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_encoder_command_on_a_client_is_refused_and_logged_on_the_client() {
        // Slice 4 hardware test: the refusal was not logged on the client; Wave 2 item G: the
        // same reason on stderr as in the log.
        let cc = config::ClientConfig::for_tests(&crate::testkit::scratch("cli-client-encoder"));
        let mut cli = super::super::args::parse_args(["encoder", "pause"].iter().map(|s| s.to_string())).unwrap();
        let run = super::super::commands::find("encoder").and_then(|c| c.client()).unwrap();
        assert!(run(&cc, &mut cli).is_err());
        let text = crate::testkit::log_text(&cc.logs);
        let warnings: Vec<&str> = text.lines().filter(|l| l.contains("  WARN   encoder ")).collect();
        assert_eq!(warnings.len(), 1, "{text}");
        assert!(warnings[0].contains("encoder pause refused: "), "{}", warnings[0]);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn server_commands_are_refused_on_a_client() {
        let cc = config::ClientConfig::for_tests(&crate::testkit::scratch("cli-client-server"));
        for cmd in ["reconcile", "serve", "project-log", "bins", "zmags", "keys", "profiles", "authorized-keys"] {
            let c = super::super::commands::find(cmd).unwrap();
            assert!(c.client().is_none(), "{cmd}");
            assert!(c.wrong_side(config::Mode::Client).contains("is a server command"), "{cmd}");
        }
        assert_eq!(crate::testkit::log_text(&cc.logs), "", "only the encoder refusal is logged");
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
