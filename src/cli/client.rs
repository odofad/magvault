//! The commands of a client config directory (`mode: client`): ingest, sync, the TUI, and the
//! command groups in their own files (projects, jobcard, staging, usb).

use super::args::{base_args, scan_roots, source_or_card, Cli};
use super::warn_unknown_keys;
use crate::client::client_ingest;
use crate::client::sync;
use crate::error::Result;
use crate::*;
use std::process::ExitCode;

pub(super) fn client_command(cmd: &str, cli: Cli, dir: &std::path::Path) -> Result<ExitCode> {
    let mut cc = config::load_client(dir)?;
    log::configure(&cc.logs, cli.debug || cc.debug);
    warn_unknown_keys(&cc.logs, &cc.unknown_keys);
    cc.issues = Some(client::Issues::start(&cc.dir));
    let r = client_command_inner(cmd, cli, &cc);
    client::finish_issues(&cc);
    r
}

fn client_command_inner(cmd: &str, mut cli: Cli, cc: &config::ClientConfig) -> Result<ExitCode> {
    let cc = cc.clone();
    match cmd {
        "ingest" => client_ingest_cmd(&cc, &mut cli),
        "status" => {
            let roots = scan_roots(&mut cli);
            cli.reject_unknown(&[])?;
            super::status::client_status(&cc, &roots)?;
            Ok(ExitCode::SUCCESS)
        }
        "sync" => {
            let roots = scan_roots(&mut cli);
            let set = cli.take("--set");
            cli.reject_unknown(&[])?;
            let rep = sync::run(&cc, &roots, set.as_deref())?;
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
        "usb" => {
            super::usb::command(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "ui" => {
            let roots = scan_roots(&mut cli);
            cli.reject_unknown(&[])?;
            if !(std::io::IsTerminal::is_terminal(&std::io::stdin())
                && std::io::IsTerminal::is_terminal(&std::io::stdout()))
            {
                bail!("the TUI needs a terminal; scripts use the commands (see `magvault --help`)");
            }
            tui::client::run(&cc, roots)?;
            Ok(ExitCode::SUCCESS)
        }
        "projects" => {
            super::projects::client_projects(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "jobcard" => {
            super::projects::client_jobcard(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "staging" => {
            super::staging::command(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "encoder" => {
            // Hardware test 2026-12-03: this refusal was not logged on the client.
            let what = std::iter::once("encoder".to_string())
                .chain(cli.positional.iter().cloned())
                .collect::<Vec<_>>()
                .join(" ");
            log::Log::new(&cc.logs).warn(
                "encoder",
                &format!("{} refused: {} (this config directory is a client)", util::esc(&what), encoder::NOT_CLIENT),
            );
            // The same reason on stderr as in the log (Slice 4 retest: stderr kept the old,
            // shorter wording).
            bail!(
                "`{cmd}` is a server command: {} (this config directory is a client, `mode: client`)",
                encoder::NOT_CLIENT
            )
        }
        "mags" | "exports" => {
            super::library::client(cmd, &cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "settings" => {
            super::settings::client_settings(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "logs" => {
            super::logs::logs(&cc.logs, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "reconcile" | "serve" | "project-log" | "bins" | "zmags" | "keys" | "logging" | "profiles" => {
            bail!("`{cmd}` is a server command; this config directory is a client (`mode: client`)")
        }
        other => bail!("unknown command {other:?} (see `magvault --help`)"),
    }
}

/// `magvault ingest` on a client: to staging, a field set or the server, then sent on.
fn client_ingest_cmd(cc: &config::ClientConfig, cli: &mut Cli) -> Result<ExitCode> {
    let mut base = base_args(cli)?;
    let roots = scan_roots(cli);
    let via = client_ingest::Via::parse(&cli.take("--via").unwrap_or_else(|| "staging".into()))?;
    let set_label = cli.take("--set");
    cli.reject_unknown(&["--yes", "-y", "--mirror-set", "--no-sync", "--mixed-ok", "--force"])?;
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
    for line in client_ingest::run(cc, a, &super::ui::Terminal)?.lines() {
        println!("{line}");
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
        let cli = super::super::args::parse_args(["encoder", "pause"].iter().map(|s| s.to_string())).unwrap();
        assert!(client_command_inner("encoder", cli, &cc).is_err());
        let text = crate::testkit::log_text(&cc.logs);
        let warnings: Vec<&str> = text.lines().filter(|l| l.contains("  WARN   encoder ")).collect();
        assert_eq!(warnings.len(), 1, "{text}");
        assert!(warnings[0].contains("encoder pause refused: "), "{}", warnings[0]);
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn server_commands_are_refused_on_a_client() {
        let cc = config::ClientConfig::for_tests(&crate::testkit::scratch("cli-client-server"));
        for cmd in
            ["reconcile", "serve", "project-log", "bins", "zmags", "keys", "logging", "profiles", "no-such-command"]
        {
            let cli = super::super::args::parse_args([cmd].iter().map(|s| s.to_string())).unwrap();
            assert!(client_command_inner(cmd, cli, &cc).is_err(), "{cmd}");
        }
        assert_eq!(crate::testkit::log_text(&cc.logs), "", "only the encoder refusal is logged");
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
