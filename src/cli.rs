//! The command line: argument parsing and every command (Phases 0–2). See `magvault --help`.
//! `src/main.rs` calls [`main`]; wave 5 of the compliance rework splits this file by command.

use crate::error::{Error, Result};
use crate::*;
use std::path::PathBuf;
use std::process::ExitCode;

struct Cli {
    config: Option<String>,
    command: Option<String>,
    positional: Vec<String>,
    opts: Vec<(String, Option<String>)>,
    /// --verbose / --debug: DEBUG lines for this run (PLAN.md "Debug logging").
    debug: bool,
}

const FLAGS: &[&str] = &[
    "--yes",
    "-y",
    "--all",
    "--verify-hashes",
    "--write-pointer",
    "--help",
    "-h",
    "--version",
    "--once",
    "--mirror-set",
    "--no-sync",
    "--mixed-ok",
    "--force",
];

/// Options that take a value (`--name value` or `--name=value`). Every option `cli.take`s in
/// this file must be listed here (a unit test checks it). Anything that is neither here nor
/// in FLAGS is unknown: it never swallows the next argument, and the command reports it.
const VALUE_OPTIONS: &[&str] = &[
    "--config",
    "--camera",
    "--client",
    "--device",
    "--format",
    "--gamma",
    "--gamut",
    "--into",
    "--label",
    "--mode",
    "--model",
    "--name",
    "--notes",
    "--profile",
    "--file",
    "--project",
    "--project-id",
    "--require-fps",
    "--require-gop",
    "--require-resolution",
    "--results",
    "--root",
    "--rrsync",
    "--scan-root",
    "--server",
    "--set",
    "--shoot-date",
    "--spool",
    "--via",
    "--wait",
];

fn parse_cli() -> Result<Cli> {
    parse_args(std::env::args().skip(1))
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Cli> {
    let mut cli = Cli { config: None, command: None, positional: Vec::new(), opts: Vec::new(), debug: false };
    while let Some(a) = args.next() {
        if a == "--" {
            cli.positional.extend(args.by_ref());
            break;
        }
        if a.starts_with('-') && a.len() > 1 {
            let (name, inline) = match a.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (a.clone(), None),
            };
            if (name == "--verbose" || name == "--debug") && inline.is_none() {
                cli.debug = true;
                continue;
            }
            if FLAGS.contains(&name.as_str()) {
                if inline.is_some() {
                    bail!("{name} does not take a value");
                }
                cli.opts.push((name, None));
                continue;
            }
            if !VALUE_OPTIONS.contains(&name.as_str()) {
                // Unknown: kept so the command names it ("unknown option … for `cmd`").
                cli.opts.push((name, inline));
                continue;
            }
            let value = match inline {
                Some(v) => v,
                None => args.next().ok_or_else(|| Error::new(format!("{name} needs a value")))?,
            };
            if name == "--config" {
                cli.config = Some(value);
            } else {
                cli.opts.push((name, Some(value)));
            }
        } else if cli.command.is_none() {
            cli.command = Some(a);
        } else {
            cli.positional.push(a);
        }
    }
    Ok(cli)
}

impl Cli {
    fn flag(&self, names: &[&str]) -> bool {
        self.opts.iter().any(|(n, _)| names.contains(&n.as_str()))
    }
    fn take_all(&mut self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        while let Some(v) = self.take(name) {
            out.push(v);
        }
        out
    }
    fn take(&mut self, name: &str) -> Option<String> {
        let i = self.opts.iter().position(|(n, v)| n == name && v.is_some())?;
        self.opts.remove(i).1
    }
    fn reject_unknown(&self, allowed: &[&str]) -> Result<()> {
        for (n, _) in &self.opts {
            if !allowed.contains(&n.as_str()) {
                let c = self.command.as_deref().unwrap_or("");
                bail!("unknown option {n} for `{c}` (see `magvault {c} --help`)");
            }
        }
        Ok(())
    }
}

fn base_args(cli: &mut Cli) -> Result<ingest::Args> {
    let (fps, res, gop) = (cli.take("--require-fps"), cli.take("--require-resolution"), cli.take("--require-gop"));
    let requirements = if fps.is_some() || res.is_some() || gop.is_some() {
        Some(cardinfo::Requirements::from_flags(fps.as_deref(), res.as_deref(), gop.as_deref()).map_err(Error::new)?)
    } else {
        None
    };
    Ok(ingest::Args {
        project: cli.take("--project"),
        project_id: cli.take("--project-id"),
        camera: cli.take("--camera"),
        format: cli.take("--format"),
        gamma: cli.take("--gamma"),
        gamut: cli.take("--gamut"),
        shoot_date: cli.take("--shoot-date"),
        notes: cli.take("--notes"),
        model: cli.take("--model"),
        yes: cli.flag(&["--yes", "-y"]),
        mixed_ok: cli.flag(&["--mixed-ok"]),
        force: cli.flag(&["--force"]),
        requirements,
        source: PathBuf::new(),
    })
}

/// Source from the command line, or one of the detected cards (operator picks).
fn source_or_card(
    positional: &[String],
    cams: &[profiles::CameraProfile],
    scan_roots: &[PathBuf],
    yes: bool,
) -> Result<PathBuf> {
    match positional {
        [one] => return Ok(PathBuf::from(one)),
        [] => {}
        _ => bail!("ingest takes exactly one source directory"),
    }
    let cards = discover::find_cards(&discover::volumes(scan_roots), cams);
    let searched = if scan_roots.is_empty() {
        "under /media, /run/media or /mnt".to_string()
    } else {
        format!("in {}", scan_roots.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", "))
    };
    if cards.is_empty() {
        bail!("no camera card detected {searched}; pass the path: magvault ingest /path/to/card --project <name>");
    }
    eprintln!("detected cards:");
    for (i, c) in cards.iter().enumerate() {
        eprintln!("  {:>2}  {}", i + 1, c.line());
    }
    let tty = std::io::IsTerminal::is_terminal(&std::io::stdin());
    if cards.len() == 1 {
        let c = &cards[0];
        if let Some(p) = &c.problem {
            bail!("the detected card cannot be ingested: {p}");
        }
        if yes {
            eprintln!("--yes: one card detected, using {}", c.volume.mount.display());
            return Ok(c.volume.mount.clone());
        }
    } else if yes || !tty {
        bail!(
            "{} cards detected and {}; pass the path of the card: magvault ingest /path/to/card --project <name>{}",
            cards.len(),
            if yes { "--yes picks a card only when exactly one is found" } else { "there is no terminal to pick one" },
            if tty { " (or run without --yes and pick one)" } else { "" }
        );
    }
    if !tty {
        bail!("no terminal to confirm the card; re-run with --yes (one card detected) or pass the path");
    }
    eprint!("pick a card [number; Enter cancels]: ");
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::stdin().lock(), &mut line)?;
    let n: usize = line.trim().parse().map_err(|_| Error::new("cancelled; nothing was written".into()))?;
    let c = cards.get(n.wrapping_sub(1)).ok_or_else(|| Error::new("no such card".into()))?;
    if let Some(p) = &c.problem {
        bail!("that card cannot be ingested: {p}");
    }
    Ok(c.volume.mount.clone())
}

fn scan_roots(cli: &mut Cli) -> Vec<PathBuf> {
    discover::scan_roots(&cli.take_all("--scan-root").into_iter().map(PathBuf::from).collect::<Vec<_>>())
}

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

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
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
            server_projects(&cfg, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "encoder" => {
            server_encoder(&cfg, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "project-log" => {
            cli.reject_unknown(&[])?;
            let [key] = cli.positional.as_slice() else { bail!("project-log needs one project name or UUID") };
            let db = db::Db::open_readonly(&cfg.paths.db_file())?;
            let rows = db.query(
                "SELECT id, name, requirements FROM projects WHERE id = ?1 OR name = ?1",
                &[key.as_str().into()],
            )?;
            let [p] = rows.as_slice() else { bail!("{} project(s) match {key:?}; use the UUID", rows.len()) };
            println!(
                "project {}  requires {}",
                util::esc(&p[1].s()),
                cardinfo::Requirements::parse(&p[2].s()).display()
            );
            let log = db.query(
                "SELECT at, level, message FROM project_log WHERE project_id = ?1 ORDER BY id",
                &[p[0].s().into()],
            )?;
            if log.is_empty() {
                println!("  (nothing logged)");
            }
            for l in log {
                println!("{}  {:<5}  {}", l[0].s(), l[1].s(), util::esc(&l[2].s()));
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
            client_projects(&cc, &mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "jobcard" => {
            client_jobcard(&cc, &mut cli)?;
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
                &format!("{} refused: {} (this config directory is a client)", util::esc(&what), encoder::NOT_CLIENT),
            );
            // The same reason on stderr as in the log (Slice 4 retest: stderr kept the old,
            // shorter wording).
            bail!(
                "`{cmd}` is a server command: {} (this config directory is a client, `mode: client`)",
                encoder::NOT_CLIENT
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

/// Client `magvault projects [new|edit|delete]` (PLAN.md "Offline temp project"): list the
/// projects this client knows, or create / edit / delete one of its own temp projects.
fn client_projects(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    let t = client::Transport::new(cc);
    let online = t.as_ref();
    let known = client::projects(cc, online);
    let reqs = client::requirements(cc, online);
    let pick = |key: &str| -> Result<temps::Known> {
        let m: Vec<&temps::Known> = known.iter().filter(|k| k.id == key || k.name == key).collect();
        match m.as_slice() {
            [one] => Ok((*one).clone()),
            [] => bail!("no project {key:?} known to this client (see `magvault projects`)"),
            _ => bail!("{} projects are named {key:?}; use the UUID", m.len()),
        }
    };
    let flags = |cli: &mut Cli, base: cardinfo::Requirements| -> Result<cardinfo::Requirements> {
        let (f, r, g) = (cli.take("--require-fps"), cli.take("--require-resolution"), cli.take("--require-gop"));
        let given = cardinfo::Requirements::from_flags(f.as_deref(), r.as_deref(), g.as_deref()).map_err(Error::new)?;
        Ok(cardinfo::Requirements {
            fps: given.fps.or(base.fps),
            res: given.res.or(base.res),
            gop: given.gop.or(base.gop),
        })
    };
    let sub = cli.positional.first().cloned();
    match (sub.as_deref(), cli.positional.len()) {
        (None, _) => {
            cli.reject_unknown(&[])?;
            for k in &known {
                let r = reqs.get(&k.id).copied().unwrap_or_default();
                let note = match &k.lock {
                    temps::Lock::Free => "  · local temp, not on the server yet (e edit, delete)".to_string(),
                    temps::Lock::Pending(n) => format!("  · local temp, {n} mag(s) not on the server yet (locked)"),
                    _ => String::new(),
                };
                println!("{}  {}  requires {}{note}", k.id, util::esc(&k.label()), r.display());
            }
        }
        (Some("new"), 2) => {
            let req = flags(cli, Default::default())?;
            let notes = cli.take("--notes").unwrap_or_default();
            cli.reject_unknown(&[])?;
            let tp = temps::create(cc, &known, &cli.positional[1], req, &notes)?;
            log::Log::new(&cc.logs).info("project", &format!("temp project {} created (requires {})", tp.name, tp.req.display()));
            println!("{}  {} (T)  requires {}  · local temp, not on the server yet", tp.id, util::esc(&tp.name), tp.req.display());
        }
        (Some("edit"), 2) => {
            let k = pick(&cli.positional[1])?;
            let cur = temps::get(cc, &k.id);
            if cur.is_none() || !k.lock.editable() {
                bail!("{} cannot be changed here: {}", k.label(), k.lock.why().unwrap_or_default());
            }
            let cur = cur.expect("checked");
            let req = flags(cli, cur.req)?;
            let name = cli.take("--name").unwrap_or(cur.name.clone());
            let notes = cli.take("--notes").unwrap_or(cur.notes.clone());
            cli.reject_unknown(&[])?;
            let tp = temps::edit(cc, &known, &k.id, &name, req, &notes)?;
            log::Log::new(&cc.logs).info("project", &format!("temp project {} edited: name {}, requires {}", cur.name, tp.name, tp.req.display()));
            println!("{}  {} (T)  requires {}", tp.id, util::esc(&tp.name), tp.req.display());
        }
        (Some("delete"), 2) => {
            let yes = cli.flag(&["--yes", "-y"]);
            cli.reject_unknown(&["--yes", "-y"])?;
            let k = pick(&cli.positional[1])?;
            if let Some(why) = k.lock.why() {
                bail!("{} cannot be deleted here: {why}", k.label());
            }
            if !yes && !util::confirm(&format!("Delete temp project {}?", k.label()))? {
                bail!("cancelled; nothing deleted");
            }
            let tp = temps::delete(cc, &known, &k.id)?;
            log::Log::new(&cc.logs).info("project", &format!("temp project {} deleted", tp.name));
            println!("deleted {} (T)", util::esc(&tp.name));
        }
        _ => bail!("usage: magvault projects [new <name> --require-fps <n> | edit <name|uuid> | delete <name|uuid>] (see `magvault projects --help`)"),
    }
    Ok(())
}

/// Server `magvault projects …` (PLAN.md "Project manager — Phase 2"): list projects from the
/// database (read-only, so `magvault-producer` can run it), or send a Project manager request
/// that `serve` applies (the one write path) and print its answer.
fn server_projects(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let all = cli.flag(&["--all"]);
    let wait = match cli.take("--wait") {
        Some(w) => w.parse::<u64>().map_err(|_| Error::new(format!("--wait {w:?}: whole seconds")))?,
        None => 30,
    };
    let reqs = |cli: &mut Cli, base: cardinfo::Requirements| -> Result<Option<cardinfo::Requirements>> {
        let (f, r, g) = (cli.take("--require-fps"), cli.take("--require-resolution"), cli.take("--require-gop"));
        if f.is_none() && r.is_none() && g.is_none() {
            return Ok(None);
        }
        let given = cardinfo::Requirements::from_flags(f.as_deref(), r.as_deref(), g.as_deref()).map_err(Error::new)?;
        Ok(Some(cardinfo::Requirements {
            fps: given.fps.or(base.fps),
            res: given.res.or(base.res),
            gop: given.gop.or(base.gop),
        }))
    };
    let db = || db::Db::open_readonly(&cfg.paths.db_file());
    let sub = cli.positional.first().cloned();
    let mut req = match sub.as_deref() {
        None => {
            cli.reject_unknown(&["--all"])?;
            let db = db()?;
            for p in projects::list(&db)?.into_iter().filter(|p| all || p.open) {
                let warns = db
                    .query_one(
                        "SELECT COUNT(*) FROM project_log WHERE project_id = ?1 AND level = 'WARN'",
                        &[p.id.as_str().into()],
                    )?
                    .and_then(|r| r[0].int())
                    .unwrap_or(0);
                let log = if warns > 0 { format!("  · {warns} warning(s) in the project log") } else { String::new() };
                let closed = if p.open { "" } else { "  · closed" };
                println!("{}  {}  requires {}{closed}{log}", p.id, util::esc(&p.label()), p.requirements.display());
            }
            return Ok(());
        }
        Some(a) if projects::ACTIONS.contains(&a) => projects::Request::new(a)?,
        Some(other) => {
            bail!("unknown projects action {other:?} (create, merge, approve, rename, requirements, close, reopen)")
        }
    };
    let pos = cli.positional.clone();
    let arg = |i: usize, what: &str| -> Result<String> {
        pos.get(i).cloned().ok_or_else(|| Error::new(format!("projects {} needs {what}", pos[0])))
    };
    if pos.len() > 2 {
        bail!("projects {}: too many arguments (quote names with spaces)", pos[0]);
    }
    match req.action.as_str() {
        "create" => {
            req.name = arg(1, "a name")?;
            req.requirements = reqs(cli, Default::default())?;
            req.notes = cli.take("--notes").unwrap_or_default();
        }
        "merge" => {
            let db = db()?;
            req.project = projects::find(&db, &arg(1, "the temp project")?)?.id;
            let into =
                cli.take("--into").ok_or_else(|| Error::new("projects merge needs --into <real project>".into()))?;
            req.target = projects::find(&db, &into)?.id;
        }
        "approve" => {
            req.project = projects::find(&db()?, &arg(1, "the temp project")?)?.id;
            req.name = cli.take("--name").unwrap_or_default();
        }
        "rename" => {
            req.project = projects::find(&db()?, &arg(1, "the project")?)?.id;
            req.name =
                cli.take("--name").ok_or_else(|| Error::new("projects rename needs --name <new name>".into()))?;
        }
        "requirements" => {
            let p = projects::find(&db()?, &arg(1, "the project")?)?;
            req.project = p.id;
            req.requirements = Some(reqs(cli, p.requirements)?.ok_or_else(|| {
                Error::new("projects requirements needs --require-fps, --require-resolution or --require-gop".into())
            })?);
        }
        _ => req.project = projects::find(&db()?, &arg(1, "the project")?)?.id, // close, reopen
    }
    cli.reject_unknown(&[])?;
    let o = projects::run(cfg, &req, std::time::Duration::from_secs(wait))?;
    println!("{}", util::esc(&o.message));
    if req.action == "create" {
        println!("  project {}", o.project);
    }
    Ok(())
}

/// The requirement lines of a Job card.
fn jobcard_lines(r: &cardinfo::Requirements) -> Vec<String> {
    if r.is_empty() {
        return vec!["no requirements set (the producer has not set the Job card)".into()];
    }
    let v = |o: Option<String>| o.unwrap_or_else(|| "any".into());
    vec![
        format!("frame rate  {}", v(r.fps.map(|f| format!("{f} fps")))),
        format!("resolution  {}", v(r.res.map(|x| x.as_str().to_string()))),
        format!("GOP         {}", v(r.gop.map(|g| g.as_str().to_string()))),
    ]
}

/// Client `magvault jobcard [<project>] [--require-…]` (PLAN.md "Job card (client)"): show
/// the requirements of open projects; a producer key may change them on an open project
/// (the gate checks the key, serve applies and logs it with the key's label).
fn client_jobcard(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    let (f, r, g) = (cli.take("--require-fps"), cli.take("--require-resolution"), cli.take("--require-gop"));
    cli.reject_unknown(&[])?;
    let t = client::Transport::new(cc);
    let known = client::projects(cc, t.as_ref());
    let reqs = client::requirements(cc, t.as_ref());
    let role = client::producer_role(cc, t.as_ref());
    let role_line = match role {
        Some(true) => "this key: producer (may change the Job card of an open project)",
        Some(false) => "this key: operator (the Job card is read-only)",
        None => "this key: not known yet (the server has not been reached)",
    };
    let set = f.is_some() || r.is_some() || g.is_some();
    match cli.positional.as_slice() {
        [] if !set => {
            println!("{role_line}");
            for k in &known {
                let req = reqs.get(&k.id).copied().unwrap_or_default();
                println!("{}  {}", util::esc(&k.label()), jobcard_lines(&req).join(" · "));
            }
            Ok(())
        }
        [key] => {
            let m: Vec<&temps::Known> = known.iter().filter(|k| &k.id == key || &k.name == key).collect();
            let k = match m.as_slice() {
                [one] => *one,
                [] => bail!("no open project {key:?} known to this client (see `magvault jobcard`)"),
                _ => bail!("{} projects are named {key:?}; use the UUID", m.len()),
            };
            let cur = reqs.get(&k.id).copied().unwrap_or_default();
            if !set {
                println!("Job card  {}", util::esc(&k.label()));
                for l in jobcard_lines(&cur) {
                    println!("  {l}");
                }
                println!("{role_line}");
                return Ok(());
            }
            if k.local() {
                bail!(
                    "{} is a local temp project (not on the server yet); change it with `magvault projects edit`",
                    k.label()
                );
            }
            let given =
                cardinfo::Requirements::from_flags(f.as_deref(), r.as_deref(), g.as_deref()).map_err(Error::new)?;
            let new = cardinfo::Requirements {
                fps: given.fps.or(cur.fps),
                res: given.res.or(cur.res),
                gop: given.gop.or(cur.gop),
            };
            if new.fps.is_none() {
                bail!("a frame rate is required (--require-fps 24, 25, 30, 50 or 60)");
            }
            let t = t.ok_or_else(|| Error::new("no server configured (server_host in path.conf)".into()))?;
            let log = log::Log::new(&cc.logs);
            let msg = match t.jobcard(&k.id, &new) {
                Ok(m) => m,
                Err(e) => {
                    log.warn("project", &crate::tui::jobcard_log_line(&k.label(), Err(e.msg())));
                    return Err(e);
                }
            };
            log.info("project", &crate::tui::jobcard_log_line(&k.label(), Ok(&msg)));
            println!("{}", util::esc(&msg));
            Ok(())
        }
        _ => bail!(
            "usage: magvault jobcard [<project>] [--require-fps <n>] [--require-resolution <r>] [--require-gop <g>]"
        ),
    }
}

/// One job line for `magvault encoder` (and its status).
fn job_line(j: &encoder::queue::Job) -> String {
    use encoder::queue::JobStatus;
    let what = match j.status {
        JobStatus::Running => format!(
            "running {:>3}%  {}/{} clip(s){}",
            j.progress,
            j.clips_done,
            j.clips_total,
            if j.cancel_requested { "  · cancelling" } else { "" }
        ),
        JobStatus::Queued => format!("waiting  prio {:+}  {} clip(s)", j.priority, j.clips_total),
        JobStatus::Failed => format!("FAILED   {}", j.error),
        st => format!("{st:<8} {}/{} clip(s)  {}", j.clips_done, j.clips_total, j.finished_at),
    };
    format!("{}  {:<6} {}  {}  {}  {what}", encoder::short(&j.id), j.kind, j.folder, util::esc(&j.project), j.profile)
}

/// Server `magvault encoder …` (PLAN.md "Encoder module"): the queue (read-only database), or
/// an admin request that serve applies (pause / resume, retry, cancel, re-queue, priority,
/// a new ad-hoc job to custom_encode/).
fn server_encoder(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = match cli.take("--wait") {
        Some(w) => w.parse::<u64>().map_err(|_| Error::new(format!("--wait {w:?}: whole seconds")))?,
        None => 30,
    };
    let db = || db::Db::open_readonly(&cfg.paths.db_file());
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("status");
    let mut req = match sub {
        "status" => {
            cli.reject_unknown(&[])?;
            let db = db()?;
            let paused = encoder::paused(&db);
            // What the running serve uses (not the caller's reading of the config).
            let live = encoder::live(cfg, &db);
            if live.from_serve {
                println!("encoder  {}", live.backend);
            } else {
                println!("encoder  serve is not running; from magvault.conf: {}", live.backend);
            }
            if let Some(now) = &live.config_changed {
                println!("         magvault.conf changed since serve started ({now}); restart serve to use it");
            }
            if live.ffmpeg_missing {
                println!("WARNING  {}", encoder::FFMPEG_MISSING);
            }
            println!("queue    {}", if paused { "PAUSED (p resumes)" } else { "running" });
            for j in encoder::queue::jobs(&db, 10)? {
                println!("{}", job_line(&j));
            }
            return Ok(());
        }
        "pause" | "resume" => projects::Request::new(&format!("encoder-{sub}"))?,
        "retry" | "cancel" | "requeue" | "priority" | "new" => projects::Request::new(&format!("job-{sub}"))?,
        other => {
            bail!("unknown encoder action {other:?} (status, pause, resume, retry, cancel, requeue, priority, new)")
        }
    };
    let arg = |i: usize, what: &str| -> Result<String> {
        pos.get(i).cloned().ok_or_else(|| Error::new(format!("encoder {sub} needs {what}")))
    };
    match sub {
        "retry" | "cancel" | "requeue" => req.job = encoder::queue::find_job(&db()?, &arg(1, "a job")?)?,
        "priority" => {
            req.job = encoder::queue::find_job(&db()?, &arg(1, "a job")?)?;
            let p = arg(2, "a priority (-9 to 9)")?;
            req.priority = Some(
                p.parse::<i64>().map_err(|_| Error::new(format!("priority {p:?} must be a number from -9 to 9")))?,
            );
        }
        "new" => {
            req.mag = arg(1, "a mag (folder or UUID)")?;
            req.profile = cli.take("--profile").ok_or_else(|| Error::new("encoder new needs --profile <id>".into()))?;
            req.files = cli.take_all("--file");
        }
        _ => {}
    }
    if pos.len()
        > match sub {
            "priority" => 3,
            "pause" | "resume" => 1,
            _ => 2,
        }
    {
        bail!("encoder {sub}: too many arguments");
    }
    cli.reject_unknown(&[])?;
    let o = projects::run(cfg, &req, std::time::Duration::from_secs(wait))?;
    println!("{}", util::esc(&o.message));
    Ok(())
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    fn parse(a: &[&str]) -> Result<Cli> {
        parse_args(a.iter().map(|s| s.to_string()))
    }

    #[test]
    fn unknown_options_are_named_as_unknown() {
        // At the end of the command (was "--bogus needs a value").
        let cli = parse(&["ingest", "/card", "--bogus"]).unwrap();
        let e = cli.reject_unknown(&["--yes"]).unwrap_err().into_msg();
        assert!(e.contains("unknown option --bogus for `ingest`"), "{e}");
        // In the middle: it does not swallow the next argument.
        let cli = parse(&["ingest", "--bogus", "/card", "--project", "X"]).unwrap();
        assert_eq!(cli.positional, vec!["/card".to_string()]);
        assert!(cli.reject_unknown(&[]).unwrap_err().msg().contains("unknown option --bogus"));
        // A known option still needs its value.
        assert!(parse(&["ingest", "/card", "--project"]).err().unwrap().msg().contains("--project needs a value"));
        assert!(parse(&["ingest", "--yes=1"]).err().unwrap().msg().contains("does not take a value"));
    }

    #[test]
    fn every_option_taken_is_a_value_option() {
        let src = include_str!("main.rs");
        for part in src.split("take(\"").skip(1).chain(src.split("take_all(\"").skip(1)) {
            let name = part.split('"').next().unwrap();
            if name.starts_with("--") {
                assert!(VALUE_OPTIONS.contains(&name), "{name} is taken with a value but missing from VALUE_OPTIONS");
            }
        }
    }
}
