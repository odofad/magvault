//! The commands of a server config directory: ingest, reconcile, serve, the Project manager,
//! the encoder queue, a project's log and the TUI.

use super::args::{base_args, scan_roots, source_or_card, Cli};
use super::commands::Command;
use super::warn_unknown_keys;
use crate::error::{Error, ErrorKind, Result};
use crate::{config, db, gate, ingest, keys, log, profiles, projects, reconcile, serve, tui, util};
use std::path::PathBuf;
use std::process::ExitCode;

/// A command run with a server config directory: the config, the log and its warnings, then
/// the command's server side ([`super::commands::COMMANDS`]); a client-only command is refused.
pub(super) fn server_command(c: &Command, mut cli: Cli, dir: &std::path::Path) -> Result<ExitCode> {
    let cfg = config::load(dir)?;
    let debug = cli.debug || cfg.settings.debug;
    log::configure(&cfg.paths.logs, debug);
    warn_unknown_keys(&cfg.paths.logs, &cfg.unknown_keys);
    match c.server() {
        Some(run) => run(&cfg, &mut cli),
        None => Err(Error::new(c.wrong_side(config::Mode::Server))),
    }
}

/// `magvault status` on the server; `--check` reads the health file.
pub(super) fn status(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    if cli.flag(&["--check"]) {
        cli.reject_unknown(&["--check"])?;
        return Ok(super::status::server_check());
    }
    cli.reject_unknown(&[])?;
    super::status::server_status(cfg)?;
    Ok(ExitCode::SUCCESS)
}

/// `magvault authorized-keys <user>`: sshd's AuthorizedKeysCommand; only key lines on stdout.
pub(super) fn authorized_keys(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    cli.reject_unknown(&[])?;
    let [user] = cli.positional.as_slice() else { bail!("authorized-keys needs the user name (sshd: %u)") };
    let exe = std::env::current_exe().map_err(|e| Error::new(format!("cannot find the magvault binary: {e}")))?;
    if user == keys::reader::READER_USER && !crate::readers::reader_keys_let_in() {
        // Its access was taken away: sshd gets no key at all, not one that ends at the shell.
        eprintln!("{user} has no read access; no reader key is given");
        return Ok(ExitCode::SUCCESS);
    }
    print!("{}", keys::authorized_lines(cfg, &exe, user)?);
    Ok(ExitCode::SUCCESS)
}

/// `magvault serve [--once]`.
pub(super) fn serve(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    cli.reject_unknown(&["--once"])?;
    serve::run(cfg, cli.flag(&["--once"]))?;
    Ok(ExitCode::SUCCESS)
}

/// `magvault ui` on the server: the TUI, on a terminal only.
pub(super) fn ui(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    cli.reject_unknown(&[])?;
    super::need_terminal()?;
    let log = log::Log::new(&cfg.paths.logs);
    crate::bridge::opened(&log);
    let ended = tui::server::run(cfg);
    crate::bridge::closed(&log);
    ended?;
    Ok(ExitCode::SUCCESS)
}

/// `magvault reconcile`: each mag's card against the database; exit 1 on an integrity
/// problem.
pub(super) fn reconcile(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    cli.reject_unknown(&["--all", "--verify-hashes"])?;
    let all = cli.flag(&["--all"]);
    if !all && cli.positional.is_empty() {
        bail!("reconcile needs one or more mag folders/UUIDs, or --all");
    }
    let reports = reconcile::run(cfg, &cli.positional, all, cli.flag(&["--verify-hashes"]))?;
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

/// `magvault project-log <project>`: what was logged to a project.
pub(super) fn project_log(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    cli.reject_unknown(&[])?;
    let [key] = cli.positional.as_slice() else { bail!("project-log needs one project name or UUID") };
    let db = db::Db::open_readonly(&cfg.paths.db_file())?;
    let rows = projects::store::by_id_or_name(&db, key)?;
    let [p] = rows.as_slice() else {
        bail!("{projects} match {key:?}; use the UUID", projects = crate::util::count(rows.len(), "project"))
    };
    println!("project {}  requires {}", util::esc(&p.name), p.requirements.display());
    let log = projects::store::all_log_lines(&db, &p.id)?;
    if log.is_empty() {
        println!("  (nothing logged)");
    }
    for l in log {
        println!("{}  {:<5}  {}", l.at, l.level, util::esc(&l.message));
    }
    Ok(ExitCode::SUCCESS)
}

/// `magvault ingest` on the server: the verified copy, then what it made.
pub(super) fn ingest(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    let mut a = base_args(cli)?;
    let roots = scan_roots(cli);
    cli.reject_unknown(&["--yes", "-y", "--mixed-ok", "--allow-empty"])?;
    let cams = profiles::load_cameras(&cfg.paths.cameras).profiles;
    a.source = source_or_card(&cli.positional, &cams, &roots, a.yes)?;
    let out = ingest::run(cfg, a, &super::ui::Terminal)?;
    crate::out!("ingested {}", out.folder);
    crate::out!("  folder  {}", out.mag_dir.display());
    crate::out!("  files   {} ({}) · {}", out.files, out.media, util::human(out.bytes));
    if out.proxy_queued {
        crate::out!("  proxy   320p job queued");
    }
    Ok(ExitCode::SUCCESS)
}

/// `magvault gate`: the forced command of a client's SSH key (PLAN.md "Gate"). A refused
/// command is said as any error, with the exit status `gate::REFUSED_EXIT`.
pub(super) fn gate(cli: &mut Cli) -> Result<ExitCode> {
    if let Some(label) = cli.take("--reader") {
        return reader_gate(cli, label);
    }
    if let Some(folder) = cli.take("--join") {
        cli.reject_unknown(&[])?;
        crate::join::gate::run(&crate::layout::JoinMail { root: folder.into() })?;
        return Ok(ExitCode::SUCCESS);
    }
    let spool = cli.take("--spool").ok_or_else(|| Error::new("gate needs --spool".into()))?;
    let results = cli.take("--results").ok_or_else(|| Error::new("gate needs --results".into()))?;
    let client = cli.take("--client").ok_or_else(|| Error::new("gate needs --client".into()))?;
    let rrsync = cli.take("--rrsync").unwrap_or_else(|| "/usr/bin/rrsync".into());
    cli.reject_unknown(&[])?;
    let config = cli.config.clone();
    match gate::run(&PathBuf::from(spool), &PathBuf::from(results), &client, &PathBuf::from(rrsync), config.as_deref())
    {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(e) => gate_error(e),
    }
}

/// A refusal has its own exit status.
fn gate_error(e: Error) -> Result<ExitCode> {
    if e.kind() != ErrorKind::Refused {
        return Err(e);
    }
    super::print_error(&e);
    Ok(ExitCode::from(gate::REFUSED_EXIT))
}

/// `magvault gate --reader <label> …`: a reader key's forced command (D36).
fn reader_gate(cli: &mut Cli, label: String) -> Result<ExitCode> {
    let mailbox = cli.take("--mailbox").ok_or_else(|| Error::new("gate --reader needs --mailbox".into()))?;
    let read = cli.take("--read").ok_or_else(|| Error::new("gate --reader needs --read".into()))?;
    let kbps = match cli.take("--kbps") {
        Some(n) => Some(n.parse().map_err(|_| Error::new(format!("--kbps {n:?} is not a number")))?),
        None => None,
    };
    let rrsync = cli.take("--rrsync").unwrap_or_else(|| "/usr/bin/rrsync".into()).into();
    let pulls = cli.take("--pulls").is_some_and(|v| v == "yes");
    cli.reject_unknown(&[])?;
    let read = keys::reader_gate::parse_read(&read)?;
    let g = keys::reader_gate::ReaderGate { label, mailbox: mailbox.into(), read, kbps, pulls, rrsync };
    match keys::reader_gate::run(&g) {
        Ok(end) => {
            end.hint.iter().for_each(|h| eprintln!("{h}"));
            Ok(ExitCode::from(end.code))
        }
        Err(e) => gate_error(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cli(words: &[&str]) -> Cli {
        super::super::args::parse_args(words.iter().map(|s| s.to_string())).unwrap()
    }

    #[test]
    fn client_commands_are_refused_on_a_server_and_a_projects_log_is_read() {
        let s = crate::testkit::server("cli-server");
        let dir = s.root.join("config");
        let run = |words: &[&str]| server_command(super::super::commands::find(words[0]).unwrap(), cli(words), &dir);
        for cmd in ["sync", "usb", "staging", "jobcard"] {
            let e = run(&[cmd]).unwrap_err();
            assert!(e.msg().contains("is a client command"), "{cmd}: {}", e.msg());
        }
        crate::testkit::project(
            &s.db,
            "cce28b9f-0000-4000-8000-000000000001",
            "Night",
            crate::projects::Kind::Real,
            Some(25),
        );
        assert!(run(&["project-log", "Night"]).is_ok());
        assert!(run(&["project-log", "Day"]).is_err(), "no such project");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
