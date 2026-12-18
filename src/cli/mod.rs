//! The command line (see `magvault --help`). `src/main.rs` calls [`run`]; `dispatch` sends
//! each command to its group: `args` (the parser), `init`, `cards`, `server` (a server config
//! directory, and the gate), `client` (a client config directory), and one file per command
//! group (`projects`, `encoder`, `staging`, `usb`, `bins`, `logs`, `settings`, `zmags`, `keys`, `logging`, `library` for `mags` and `exports`, `profiles`); `help` holds the help texts.

mod args;
mod bins;
mod cards;
mod client;
mod encoder;
pub mod help;
mod init;
mod keys;
mod library;
mod logging;
mod logs;
mod profiles;
mod projects;
mod server;
mod settings;
mod staging;
mod status;
mod ui;
mod usb;
mod zmags;
mod zmags_root;

use crate::error::Result;
use crate::*;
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
        // No command: the TUI on a terminal with a client config; otherwise the help.
        let tty =
            std::io::IsTerminal::is_terminal(&std::io::stdin()) && std::io::IsTerminal::is_terminal(&std::io::stdout());
        let client = config::resolve_dir(cli.config.as_deref())
            .ok()
            .and_then(|d| config::read_mode(&d).ok().map(|m| (d, m)))
            .filter(|(_, m)| *m == config::Mode::Client);
        if let (false, true, Some((dir, _))) = (cli.flag(&["--help", "-h"]), tty, client) {
            return self::client::client_command("ui", cli, &dir);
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
            self::init::run(&mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "gate" => self::server::gate(&mut cli),
        "cards" => {
            self::cards::run(&mut cli)?;
            Ok(ExitCode::SUCCESS)
        }
        "about" => print_about(&mut cli),
        _ => {
            let dir = config::resolve_dir(cli.config.as_deref())?;
            match config::read_mode(&dir)? {
                config::Mode::Server => self::server::server_command(&cmd, cli, &dir),
                config::Mode::Client => self::client::client_command(&cmd, cli, &dir),
            }
        }
    }
}

/// `magvault about`: needs no config.
fn print_about(cli: &mut args::Cli) -> Result<ExitCode> {
    cli.reject_unknown(&[])?;
    for l in about::full() {
        println!("{l}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Unknown config keys (E3): one WARN each in the log and one WARNING line each on stderr,
/// at the start of every command.
fn warn_unknown_keys(logs: &std::path::Path, warnings: &[String]) {
    for w in warnings {
        log::Log::new(logs).warn("config", w);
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
            ExitCode::from(1)
        }
    }
}

/// An error as the operator reads it: `error: …` on stderr.
fn print_error(e: &crate::error::Error) {
    // Errors can quote card file names and labels: escape control characters per line.
    let mut lines = e.msg().lines();
    eprintln!("error: {}", util::esc(lines.next().unwrap_or("")));
    for l in lines {
        eprintln!("{}", util::esc(l));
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
