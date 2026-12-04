//! The command line: argument parsing and every command (Phases 0–2). See `magvault --help`.
//! `src/main.rs` calls [`main`]; wave 5 of the compliance rework splits this file by command.

mod args;
mod encoder;
pub mod help;
mod projects;

use crate::error::{Error, Result};
use crate::*;
use std::path::PathBuf;
use std::process::ExitCode;

use args::{base_args, parse_cli, scan_roots, source_or_card, Cli};

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
fn run() -> Result<ExitCode> {
    let mut cli = parse_cli()?;
    if cli.flag(&["--version"]) {
        println!("magvault {}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    let Some(cmd) = cli.command.clone() else {
        // No command: the TUI on a terminal with a client config; otherwise the help.
        let tty =
            std::io::IsTerminal::is_terminal(&std::io::stdin()) && std::io::IsTerminal::is_terminal(&std::io::stdout());
        let client = config::resolve_dir(cli.config.as_deref())
            .ok()
            .and_then(|d| config::read_mode(&d).ok().map(|m| (d, m)))
            .filter(|(_, m)| *m == config::Mode::Client);
        if let (false, true, Some((dir, _))) = (cli.flag(&["--help", "-h"]), tty, client) {
            return client_command("ui", cli, &dir);
        }
        print!("{}", help::TOP);
        return Ok(if cli.flag(&["--help", "-h"]) { ExitCode::SUCCESS } else { ExitCode::from(2) });
    };
    // `magvault help [<command>]` and `magvault <command> --help`.
    let help_for = if cmd == "help" {
        Some(cli.positional.first().cloned())
    } else if cli.flag(&["--help", "-h"]) {
        Some(Some(cmd.clone()))
    } else {
        None
    };
    if let Some(topic) = help_for {
        match topic {
            None => print!("{}", help::TOP),
            Some(t) => match help::command(&t) {
                Some(text) => print!("{text}"),
                None => bail!("unknown command {t:?} (see `magvault --help`)"),
            },
        }
        return Ok(ExitCode::SUCCESS);
    }
    match cmd.as_str() {
        "init" => {
            let root = cli.take("--root").map(PathBuf::from);
            let mode = cli.take("--mode");
            let server = cli.take("--server");
            cli.reject_unknown(&["--write-pointer"])?;
            if !cli.positional.is_empty() {
                bail!("init takes no positional arguments");
            }
            let dir = cli.config.clone().ok_or_else(|| Error::new("init needs --config <dir>".into()))?;
            let done = match mode.as_deref() {
                None | Some("server") => {
                    if server.is_some() {
                        bail!("--server is only for --mode client");
                    }
                    init::run(&PathBuf::from(&dir), root.as_deref(), cli.flag(&["--write-pointer"]))?
                }
                Some("client") => init::run_client(
                    &PathBuf::from(&dir),
                    root.as_deref(),
                    server.as_deref(),
                    cli.flag(&["--write-pointer"]),
                )?,
                Some(other) => bail!("--mode {other:?} must be server or client"),
            };
            for p in &done.created {
                println!("created {}", p.display());
            }
            for n in &done.notes {
                println!("{n}");
            }
            if let Some(p) = done.pointer {
                println!("pointer {} → {dir}", p.display());
            }
            println!("config directory ready: {dir}");
            Ok(ExitCode::SUCCESS)
        }
        "gate" => {
            let spool = cli.take("--spool").ok_or_else(|| Error::new("gate needs --spool".into()))?;
            let results = cli.take("--results").ok_or_else(|| Error::new("gate needs --results".into()))?;
            let client = cli.take("--client").ok_or_else(|| Error::new("gate needs --client".into()))?;
            let rrsync = cli.take("--rrsync").unwrap_or_else(|| "/usr/bin/rrsync".into());
            cli.reject_unknown(&[])?;
            gate::run(&PathBuf::from(spool), &PathBuf::from(results), &client, &PathBuf::from(rrsync))?;
            Ok(ExitCode::SUCCESS)
        }
        "cards" => {
            let roots = scan_roots(&mut cli);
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
                    .map(|c| {
                        staging::card_status(
                            &ledger,
                            c.fingerprint.as_deref(),
                            c.identity.as_deref(),
                            &cc.staging,
                            &sets,
                        )
                    })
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
                        staging::DumpStatus::Matches { folder } => format!(" (mag {folder}, from another volume)"),
                        _ => String::new(),
                    };
                    println!("    dump: {} [{colour}]{note}", d.text());
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        _ => {
            let dir = config::resolve_dir(cli.config.as_deref())?;
            match config::read_mode(&dir)? {
                config::Mode::Server => server_command(&cmd, cli, &dir),
                config::Mode::Client => client_command(&cmd, cli, &dir),
            }
        }
    }
}

fn server_command(cmd: &str, mut cli: Cli, dir: &std::path::Path) -> Result<ExitCode> {
    let cfg = config::load(dir)?;
    let debug = cli.debug || config::debug_setting(&cfg.settings, &cfg.dir.join("magvault.conf"))?;
    log::configure(&cfg.paths.logs, debug);
    warn_unknown_keys(&cfg.paths.logs, &cfg.unknown_keys);
    match cmd {
        "ingest" => {
            let mut a = base_args(&mut cli)?;
            let roots = scan_roots(&mut cli);
            cli.reject_unknown(&["--yes", "-y", "--mixed-ok"])?;
            let cams = profiles::load_cameras(&cfg.paths.cameras).profiles;
            a.source = source_or_card(&cli.positional, &cams, &roots, a.yes)?;
            let out = ingest::run(&cfg, a)?;
            println!("ingested {}", out.folder);
            println!("  folder  {}", out.mag_dir.display());
            println!("  files   {} ({} clips) · {}", out.files, out.clips, util::human(out.bytes));
            if out.proxy_queued {
                println!("  proxy   320p job queued");
            } else if out.clips > 0 {
                println!("  proxy   none (temp project: encoded once a producer assigns it)");
            }
            Ok(ExitCode::SUCCESS)
        }
        "reconcile" => {
            cli.reject_unknown(&["--all", "--verify-hashes"])?;
            let all = cli.flag(&["--all"]);
            if !all && cli.positional.is_empty() {
                bail!("reconcile needs one or more mag folders/UUIDs, or --all");
            }
            let reports = reconcile::run(&cfg, &cli.positional, all, cli.flag(&["--verify-hashes"]))?;
            let mut bad = false;
            for r in &reports {
                let folder = util::esc(&r.folder);
                if r.integrity.is_empty() && r.rewritten.is_empty() && r.notes.is_empty() {
                    println!("ok        {folder}");
                }
                if !r.rewritten.is_empty() {
                    println!("rewritten {folder}  (database wins: {})", r.rewritten.join(", "));
                }
                for n in &r.notes {
                    println!("note      {folder}  {}", util::esc(n));
                }
                for i in &r.integrity {
                    bad = true;
                    println!("INTEGRITY {folder}  {}", util::esc(i));
                }
            }
            if reports.is_empty() {
                println!("no online mags");
            }
            Ok(if bad { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
        "serve" => {
            cli.reject_unknown(&["--once"])?;
            serve::run(&cfg, cli.flag(&["--once"]))?;
            Ok(ExitCode::SUCCESS)
        }
        "projects" => {
            self::projects::server_projects(&cfg, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "encoder" => {
            self::encoder::server_encoder(&cfg, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "project-log" => {
            cli.reject_unknown(&[])?;
            let [key] = cli.positional.as_slice() else { bail!("project-log needs one project name or UUID") };
            let db = db::Db::open_readonly(&cfg.paths.db_file())?;
            let rows = crate::projects::store::by_id_or_name(&db, key)?;
            let [p] = rows.as_slice() else { bail!("{} project(s) match {key:?}; use the UUID", rows.len()) };
            println!("project {}  requires {}", util::esc(&p.name), p.requirements.display());
            let log = crate::projects::store::all_log_lines(&db, &p.id)?;
            if log.is_empty() {
                println!("  (nothing logged)");
            }
            for l in log {
                println!("{}  {:<5}  {}", l.at, l.level, util::esc(&l.message));
            }
            Ok(ExitCode::SUCCESS)
        }
        "ui" => {
            cli.reject_unknown(&[])?;
            if !(std::io::IsTerminal::is_terminal(&std::io::stdin())
                && std::io::IsTerminal::is_terminal(&std::io::stdout()))
            {
                bail!("the TUI needs a terminal; scripts use the commands (see `magvault --help`)");
            }
            tui::server::run(&cfg)?;
            Ok(ExitCode::SUCCESS)
        }
        "sync" | "usb" | "staging" | "jobcard" => {
            bail!("`{cmd}` is a client command; this config directory is a server (no `mode: client`)")
        }
        other => bail!("unknown command {other:?} (see `magvault --help`)"),
    }
}

/// Unknown config keys (E3): one WARN each in the log and one WARNING line each on stderr,
/// at the start of every command.
fn warn_unknown_keys(logs: &std::path::Path, warnings: &[String]) {
    for w in warnings {
        log::Log::new(logs).warn("config", w);
        crate::say!("WARNING: {w}");
    }
}

fn client_command(cmd: &str, cli: Cli, dir: &std::path::Path) -> Result<ExitCode> {
    let cc = config::load_client(dir)?;
    log::configure(&cc.logs, cli.debug || cc.debug);
    warn_unknown_keys(&cc.logs, &cc.unknown_keys);
    client::start_issues(&cc);
    let r = client_command_inner(cmd, cli, &cc);
    client::finish_issues(&cc);
    r
}

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
fn client_command_inner(cmd: &str, mut cli: Cli, cc: &config::ClientConfig) -> Result<ExitCode> {
    let cc = cc.clone();
    match cmd {
        "ingest" => {
            let mut base = base_args(&mut cli)?;
            let roots = scan_roots(&mut cli);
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
            client_ingest::run(&cc, a)?;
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
            let roots = scan_roots(&mut cli);
            let sub = cli.positional.first().cloned().unwrap_or_else(|| "status".into());
            let yes = cli.flag(&["--yes", "-y"]);
            match sub.as_str() {
                "status" => {
                    cli.reject_unknown(&[])?;
                    usb::status(&roots)?;
                }
                "prepare" => {
                    cli.reject_unknown(&[])?;
                    usb::prepare_interactive(&cc, &roots)?;
                }
                "prepare-master" => {
                    let device =
                        cli.take("--device").ok_or_else(|| Error::new("prepare-master needs --device".into()))?;
                    let label = cli.take("--label").ok_or_else(|| Error::new("prepare-master needs --label".into()))?;
                    cli.reject_unknown(&["--yes", "-y"])?;
                    usb::prepare_master_cmd(&cc, &device, &label, yes)?;
                }
                "prepare-slave" => {
                    let device =
                        cli.take("--device").ok_or_else(|| Error::new("prepare-slave needs --device".into()))?;
                    let set = cli.take("--set");
                    cli.reject_unknown(&["--yes", "-y"])?;
                    usb::prepare_slave_cmd(&cc, &device, set.as_deref(), yes, &roots)?;
                }
                "clean" => {
                    let set = cli.take("--set");
                    cli.reject_unknown(&["--yes", "-y"])?;
                    usb::clean(&cc, set.as_deref(), yes, &roots)?;
                }
                other => bail!("unknown usb command {other:?} (status, prepare, prepare-master, prepare-slave, clean)"),
            }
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
            tui::run(&cc, roots)?;
            Ok(ExitCode::SUCCESS)
        }
        "projects" => {
            self::projects::client_projects(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "jobcard" => {
            self::projects::client_jobcard(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "staging" => {
            let roots = scan_roots(&mut cli);
            let yes = cli.flag(&["--yes", "-y"]);
            cli.reject_unknown(&["--yes", "-y"])?;
            match cli.positional.as_slice() {
                [] => staging_list(&cc, &roots),
                [c] if c == "clean" => staging_clean(&cc, &roots, None, yes)?,
                [c, f] if c == "clean" => staging_clean(&cc, &roots, Some(f), yes)?,
                _ => bail!("usage: magvault staging [clean [<mag folder>]] (see `magvault staging --help`)"),
            }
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
                &format!(
                    "{} refused: {} (this config directory is a client)",
                    util::esc(&what),
                    crate::encoder::NOT_CLIENT
                ),
            );
            // The same reason on stderr as in the log (Slice 4 retest: stderr kept the old,
            // shorter wording).
            bail!(
                "`{cmd}` is a server command: {} (this config directory is a client, `mode: client`)",
                crate::encoder::NOT_CLIENT
            )
        }
        "reconcile" | "serve" | "project-log" => {
            bail!("`{cmd}` is a server command; this config directory is a client (`mode: client`)")
        }
        other => bail!("unknown command {other:?} (see `magvault --help`)"),
    }
}

/// `magvault staging`: every staged mag and its state.
fn staging_list(cc: &config::ClientConfig, roots: &[PathBuf]) {
    let sets = fieldset::sets(&fieldset::drives(roots));
    let synced = staging::synced(&cc.staging);
    let all = staging::mags(&cc.staging);
    let (used, free) = staging::usage(&cc.staging);
    println!(
        "local staging {}  ·  {} used / {} free  ·  autoclean {}",
        cc.staging.display(),
        util::human(used),
        util::human(free),
        if cc.staging_autoclean { "on (two backups)" } else { "off" }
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
            Ok(()) => "two backups (server + field set); cleaned by autoclean or `staging clean`".to_string(),
            Err(why) => why,
        };
        println!("  {f}  {state}");
    }
}

/// `magvault staging clean [<folder>]`: the two-backup rule for all; one named mag the server
/// confirmed may go with one backup (asks first). A pending mag is never removed.
fn staging_clean(cc: &config::ClientConfig, roots: &[PathBuf], folder: Option<&String>, yes: bool) -> Result<()> {
    let log = log::Log::new(&cc.logs);
    let sets = fieldset::sets(&fieldset::drives(roots));
    let synced = staging::synced(&cc.staging);
    match folder {
        None => {
            let mut n = 0;
            for f in staging::mags(&cc.staging) {
                let b = staging::Backups {
                    server: synced.contains(&f),
                    field_set: staging::set_holding(&sets, &f).map(|s| s.label.clone()),
                };
                match staging::clean_rule(&b) {
                    Ok(()) => {
                        staging::remove(&cc.staging, &f)?;
                        log.info(
                            "staging",
                            &format!("Mag {f} removed from local staging by the operator: two backups exist"),
                        );
                        println!("removed   {f}  (two backups)");
                        n += 1;
                    }
                    Err(why) => println!("kept      {f}  ({why})"),
                }
            }
            println!("{n} removed");
        }
        Some(f) => {
            if !staging::mags(&cc.staging).contains(f) {
                bail!("{f} is not in local staging");
            }
            if !synced.contains(f) {
                bail!("{f} is not on the server yet: staging is the only copy besides the card; never removed (run `magvault sync`)");
            }
            let b =
                staging::Backups { server: true, field_set: staging::set_holding(&sets, f).map(|s| s.label.clone()) };
            if b.count() < 2 {
                eprintln!("{f} is on the server only: after this the server holds the only Magvault copy.");
                if !yes && !util::confirm("Remove it from local staging?")? {
                    bail!("cancelled; nothing removed");
                }
            }
            staging::remove(&cc.staging, f)?;
            log.info(
                "staging",
                &format!("Mag {f} removed from local staging by the operator ({} backup(s))", b.count()),
            );
            println!("removed   {f}");
        }
    }
    Ok(())
}

pub fn main() -> ExitCode {
    interrupt::default_sigpipe();
    match run() {
        Ok(code) => code,
        Err(e) => {
            // Errors can quote card file names and labels: escape control characters per line.
            let mut lines = e.msg().lines();
            eprintln!("error: {}", util::esc(lines.next().unwrap_or("")));
            for l in lines {
                eprintln!("{}", util::esc(l));
            }
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::args::VALUE_OPTIONS;

    #[test]
    fn every_option_taken_is_a_value_option() {
        // Every file of the command line (the commands live in one file per group).
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/cli");
        let mut taken = 0;
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let src = std::fs::read_to_string(e.path()).unwrap();
            for part in src.split("take(\"").skip(1).chain(src.split("take_all(\"").skip(1)) {
                let name = part.split('"').next().unwrap();
                if name.starts_with("--") {
                    taken += 1;
                    assert!(
                        VALUE_OPTIONS.contains(&name),
                        "{name} is taken with a value but missing from VALUE_OPTIONS"
                    );
                }
            }
        }
        assert!(taken > 20, "the command files were read ({taken} options taken)");
    }
}
