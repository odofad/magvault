//! The command line (see `magvault --help`). `src/main.rs` calls [`run`]; `dispatch` finds
//! the command in `commands::COMMANDS` and runs it: with no config, or with the server or
//! client config directory (`server`, `client`), which refuse a command of the other side.
//! `args` is the parser, `help` holds the help texts, and the rest is one file per command
//! group (`projects`, `encoder`, `staging`, `usb`, `bins`, `logs`, `settings`, `zmags`,
//! `keys`, `logging` (`logimports`; `outbox` and `logproxies` on a client), `library` for `mags` and `exports`, `profiles`, `init`, `cards`).

mod access;
mod args;
mod bins;
mod cards;
mod client;
mod commands;
mod common;
mod damaged;
mod database;
mod encoder;
pub mod help;
mod init;
mod install;
mod join;
mod keys;
mod library;
mod lists;
mod logging;
mod logimports;
mod logproxies;
mod logs;
mod outbox;
mod profiles;
mod projects;
mod readers;
mod server;
mod settings;
mod shell;
mod snapshots;
mod staging;
mod start;
mod status;
mod ui;
mod upgrade;
mod usb;
mod window;
mod zmags;
mod zmags_root;

use crate::error::Result;
use crate::{about, config, interrupt, log, util};
use std::process::ExitCode;

use args::parse_cli;

/// Parse the arguments and run the command.
fn dispatch() -> Result<ExitCode> {
    let mut cli = parse_cli()?;
    if cli.flag(&["--version"]) {
        println!("magvault {}", about::version());
        return Ok(ExitCode::SUCCESS);
    }
    let Some(cmd) = cli.command.clone() else {
        return start::no_command(cli);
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
    let Some(c) = commands::find(&cmd) else { bail!("unknown command {cmd:?} (see `magvault --help`)") };
    match c.run {
        commands::Run::Free(run) => run(&mut cli),
        commands::Run::Config { .. } => {
            if crate::bridge::needed() {
                return start::through_the_bridge(None);
            }
            let dir = config::resolve_dir(cli.config.as_deref())?;
            match config::read_mode(&dir)? {
                config::Mode::Server => self::server::server_command(c, cli, &dir),
                config::Mode::Client => self::client::client_command(c, cli, &dir),
            }
        }
    }
}

/// The TUIs need a terminal; a script uses the commands.
fn need_terminal() -> Result<()> {
    use std::io::IsTerminal;
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        bail!("the TUI needs a terminal; scripts use the commands (see `magvault --help`)");
    }
    Ok(())
}

/// `magvault about`: needs no config.
fn print_about(cli: &mut args::Cli) -> Result<ExitCode> {
    cli.reject_unknown(&[])?;
    for l in about::full() {
        println!("{l}");
    }
    Ok(ExitCode::SUCCESS)
}

/// `magvault manual [<page>]`: needs no config.
fn print_manual(cli: &mut args::Cli) -> Result<ExitCode> {
    cli.reject_unknown(&[])?;
    match cli.positional.as_slice() {
        [] => crate::manual::PAGES.iter().for_each(|p| println!("{:<16}  {}", p.name, p.title())),
        [name] => match crate::manual::find(name) {
            Some(page) => print!("{}", page.text),
            None => bail!("the manual has no page {name:?}; `magvault manual` lists them"),
        },
        _ => bail!("use `magvault manual [<page>]`"),
    }
    Ok(ExitCode::SUCCESS)
}

/// Unknown config keys (E3): one WARNING line each on stderr at the start of every
/// command, and one WARN each in a day's log.
fn warn_unknown_keys(logs: &std::path::Path, warnings: &[String]) {
    for w in warnings {
        log::Log::new(logs).warn_daily("config", w);
        crate::say!("WARNING: {w}");
    }
}

/// The `magvault` binary: an error is printed here (`error: …`) with exit code 1.
pub fn run() -> ExitCode {
    interrupt::default_sigpipe();
    match dispatch() {
        Ok(code) => code,
        Err(e) => {
            print_error(&e);
            // Not set up (no database): 78, EX_CONFIG. serve's unit names it in
            // RestartPreventExitStatus=, so one clear error is the last word.
            ExitCode::from(if e.kind() == crate::error::ErrorKind::NotSetUp { 78 } else { 1 })
        }
    }
}

/// An error as the operator reads it: `error: …` on stderr.
fn print_error(e: &crate::error::Error) {
    // Errors can quote card file names and labels: escape control characters per line.
    let mut lines = e.msg().lines();
    crate::out::stderr(&format!("error: {}\n", util::esc(lines.next().unwrap_or(""))));
    for l in lines {
        crate::out::stderr(&format!("{}\n", util::esc(l)));
    }
}

#[cfg(test)]
mod tests {
    use super::args::{FLAGS, VALUE_OPTIONS};

    /// The text of every file of the command line (the commands live in one file per group).
    fn cli_sources() -> Vec<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/cli");
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect()
    }

    #[test]
    fn every_flag_read_is_a_flag() {
        let mut read = 0;
        for src in cli_sources() {
            for part in src.split("flag(&[").skip(1) {
                let list = part.split(']').next().unwrap();
                for name in list.split(',').map(|n| n.trim().trim_matches('"')).filter(|n| n.starts_with('-')) {
                    read += 1;
                    assert!(FLAGS.contains(&name), "{name} is read as a flag but missing from FLAGS");
                }
            }
        }
        assert!(read > 15, "the command files were read ({read} flags read)");
        let e = super::args::parse_args(["logs", "--follow=x"].iter().map(|s| s.to_string())).err().unwrap();
        assert_eq!(e.msg(), "--follow does not take a value");
    }

    #[test]
    fn every_option_taken_is_a_value_option() {
        let mut taken = 0;
        for src in cli_sources() {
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
