//! The commands of a server config directory: ingest, reconcile, serve, the Project manager,
//! the encoder queue, a project's log and the TUI.

use super::args::{base_args, scan_roots, source_or_card, Cli};
use super::warn_unknown_keys;
use crate::error::{Error, ErrorKind, Result};
use crate::*;
use std::path::PathBuf;
use std::process::ExitCode;

pub(super) fn server_command(cmd: &str, mut cli: Cli, dir: &std::path::Path) -> Result<ExitCode> {
    let cfg = config::load(dir)?;
    let debug = cli.debug || config::debug_setting(cfg.settings.debug.as_deref(), &cfg.dir.join("magvault.conf"))?;
    log::configure(&cfg.paths.logs, debug);
    warn_unknown_keys(&cfg.paths.logs, &cfg.unknown_keys);
    match cmd {
        "ingest" => server_ingest(&cfg, &mut cli),
        "status" if cli.flag(&["--check"]) => {
            cli.reject_unknown(&["--check"])?;
            Ok(super::status::server_check())
        }
        "status" => {
            cli.reject_unknown(&[])?;
            super::status::server_status(&cfg)?;
            Ok(ExitCode::SUCCESS)
        }
        "reconcile" => reconcile_cmd(&cfg, &mut cli),
        "authorized-keys" => {
            // sshd's AuthorizedKeysCommand: only key lines on stdout.
            cli.reject_unknown(&[])?;
            let [user] = cli.positional.as_slice() else { bail!("authorized-keys needs the user name (sshd: %u)") };
            let exe =
                std::env::current_exe().map_err(|e| Error::new(format!("cannot find the magvault binary: {e}")))?;
            print!("{}", keys::authorized_lines(&cfg, &exe, user)?);
            Ok(ExitCode::SUCCESS)
        }
        "serve" => {
            cli.reject_unknown(&["--once"])?;
            serve::run(&cfg, cli.flag(&["--once"]))?;
            Ok(ExitCode::SUCCESS)
        }
        "projects" => super::projects::server_projects(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "encoder" => super::encoder::server_encoder(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "bins" => super::bins::server_bins(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "logging" => super::logging::server_logging(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "mags" | "exports" => super::library::server(cmd, &cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "profiles" => super::profiles::server_profiles(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "keys" => super::keys::server_keys(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "zmags" => super::zmags::server_zmags(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "settings" => super::settings::server_settings(&cfg, &mut cli).map(|()| ExitCode::SUCCESS),
        "logs" => super::logs::logs(&cfg.paths.logs, &mut cli).map(|()| ExitCode::SUCCESS),
        "project-log" => project_log(&cfg, &mut cli),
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

/// `magvault reconcile`: each mag's card against the database; exit 1 on an integrity
/// problem.
fn reconcile_cmd(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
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
fn project_log(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    cli.reject_unknown(&[])?;
    let [key] = cli.positional.as_slice() else { bail!("project-log needs one project name or UUID") };
    let db = db::Db::open_readonly(&cfg.paths.db_file())?;
    let rows = projects::store::by_id_or_name(&db, key)?;
    let [p] = rows.as_slice() else { bail!("{} project(s) match {key:?}; use the UUID", rows.len()) };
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
fn server_ingest(cfg: &config::Config, cli: &mut Cli) -> Result<ExitCode> {
    let mut a = base_args(cli)?;
    let roots = scan_roots(cli);
    cli.reject_unknown(&["--yes", "-y", "--mixed-ok"])?;
    let cams = profiles::load_cameras(&cfg.paths.cameras).profiles;
    a.source = source_or_card(&cli.positional, &cams, &roots, a.yes)?;
    let out = ingest::run(cfg, a, &super::ui::Terminal)?;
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

/// `magvault gate`: the forced command of a client's SSH key (PLAN.md "Gate"). A refused
/// command is said as any error, with the exit status `gate::REFUSED_EXIT`.
pub(super) fn gate(cli: &mut Cli) -> Result<ExitCode> {
    let spool = cli.take("--spool").ok_or_else(|| Error::new("gate needs --spool".into()))?;
    let results = cli.take("--results").ok_or_else(|| Error::new("gate needs --results".into()))?;
    let client = cli.take("--client").ok_or_else(|| Error::new("gate needs --client".into()))?;
    let rrsync = cli.take("--rrsync").unwrap_or_else(|| "/usr/bin/rrsync".into());
    cli.reject_unknown(&[])?;
    let config = cli.config.clone();
    match gate::run(&PathBuf::from(spool), &PathBuf::from(results), &client, &PathBuf::from(rrsync), config.as_deref())
    {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(e) if e.kind() == ErrorKind::Refused => {
            super::print_error(&e);
            Ok(ExitCode::from(gate::REFUSED_EXIT))
        }
        Err(e) => Err(e),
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
        for cmd in ["sync", "usb", "staging", "jobcard", "no-such-command"] {
            assert!(server_command(cmd, cli(&[cmd]), &dir).is_err(), "{cmd}");
        }
        crate::testkit::project(&s.db, "cce28b9f-0000-4000-8000-000000000001", "Night", ingest::Kind::Real, Some(25));
        assert!(server_command("project-log", cli(&["project-log", "Night"]), &dir).is_ok());
        assert!(server_command("project-log", cli(&["project-log", "Day"]), &dir).is_err(), "no such project");
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
