//! Every command of the command line, in one table ([`COMMANDS`]): its name, its help text
//! and how it runs, with no config or on a server, a client or both. `dispatch` sends a
//! command through it, the wrong side is refused from it, `magvault help <command>` reads it,
//! and the tests check the top-level help against it.
//!
//! A new command is a row here, its help text in `help.rs` and its line in `help::TOP`; the
//! tests name what is missing.

use super::args::Cli;
use super::help;
use crate::config::{self, ClientConfig, Config};
use crate::error::Result;
use std::process::ExitCode;

/// A command that needs no config directory (it reads its own, or none).
pub(super) type FreeRun = fn(&mut Cli) -> Result<ExitCode>;
/// A command's side on a server config directory.
pub(super) type ServerRun = fn(&Config, &mut Cli) -> Result<ExitCode>;
/// A command's side on a client config directory (`mode: client`).
pub(super) type ClientRun = fn(&ClientConfig, &mut Cli) -> Result<ExitCode>;

/// How a command runs.
pub(super) enum Run {
    Free(FreeRun),
    /// With a config directory: the side for each mode; `None` is refused there.
    Config {
        server: Option<ServerRun>,
        client: Option<ClientRun>,
    },
}

pub(super) struct Command {
    pub name: &'static str,
    /// `magvault <name> --help`.
    pub help: &'static str,
    pub run: Run,
}

impl Command {
    pub fn server(&self) -> Option<ServerRun> {
        match self.run {
            Run::Config { server, .. } => server,
            Run::Free(_) => None,
        }
    }

    pub fn client(&self) -> Option<ClientRun> {
        match self.run {
            Run::Config { client, .. } => client,
            Run::Free(_) => None,
        }
    }

    /// Why the command does not run in a config directory of this mode.
    pub fn wrong_side(&self, mode: config::Mode) -> String {
        let name = self.name;
        match mode {
            config::Mode::Server => {
                format!("`{name}` is a client command; this config directory is a server (no `mode: client`)")
            }
            config::Mode::Client => {
                format!("`{name}` is a server command; this config directory is a client (`mode: client`)")
            }
        }
    }
}

/// The command called `name`.
pub(super) fn find(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// A command that prints and succeeds.
fn done(r: Result<()>) -> Result<ExitCode> {
    r.map(|()| ExitCode::SUCCESS)
}

const fn server(name: &'static str, help: &'static str, run: ServerRun) -> Command {
    Command { name, help, run: Run::Config { server: Some(run), client: None } }
}

const fn client(name: &'static str, help: &'static str, run: ClientRun) -> Command {
    Command { name, help, run: Run::Config { server: None, client: Some(run) } }
}

const fn both(name: &'static str, help: &'static str, s: ServerRun, c: ClientRun) -> Command {
    Command { name, help, run: Run::Config { server: Some(s), client: Some(c) } }
}

const fn free(name: &'static str, help: &'static str, run: FreeRun) -> Command {
    Command { name, help, run: Run::Free(run) }
}

/// Commands that sshd or the root helper runs, and nobody types: `magvault --help` leaves
/// them out.
#[cfg(test)]
const RUN_BY_PROGRAMS: [&str; 3] = ["gate", "authorized-keys", "upgrade"];

/// Every command, in the order of `magvault --help`.
pub(super) const COMMANDS: &[Command] = &[
    free("init", help::INIT, |cli| done(super::init::run(cli))),
    free("window", super::window::HELP, super::window::run),
    free("install", super::install::HELP, |cli| done(super::install::run(cli))),
    both("ingest", help::INGEST, super::server::ingest, super::client::ingest),
    server("upgrade", super::upgrade::HELP, |c, cli| done(super::upgrade::run(c, cli))),
    server("reconcile", help::RECONCILE, super::server::reconcile),
    server("database", super::database::HELP, |c, cli| done(super::database::server_database(c, cli))),
    server("serve", help::SERVE, super::server::serve),
    // On a client the refusal is logged too, with the reason (encoder::NOT_CLIENT).
    both(
        "encoder",
        help::ENCODER,
        |c, cli| done(super::encoder::server_encoder(c, cli)),
        super::client::encoder_refused,
    ),
    free("gate", help::GATE, super::server::gate),
    server("authorized-keys", help::AUTHORIZED_KEYS, super::server::authorized_keys),
    server("project-log", help::PROJECT_LOG, super::server::project_log),
    server("bins", help::BINS, |c, cli| done(super::bins::server_bins(c, cli))),
    both(
        "logging",
        help::LOGGING,
        |c, cli| done(super::logging::server_logging(c, cli)),
        super::outbox::client_logging,
    ),
    server("profiles", help::PROFILES, |c, cli| done(super::profiles::server_profiles(c, cli))),
    server("access", super::access::HELP, |c, cli| done(super::access::server_access(c, cli))),
    server("keys", super::keys::HELP, |c, cli| done(super::keys::server_keys(c, cli))),
    server("zmags", super::zmags::HELP, |c, cli| done(super::zmags::server_zmags(c, cli))),
    server("readers", super::readers::HELP, |c, cli| done(super::readers::server_readers(c, cli))),
    server("damaged", super::damaged::HELP, |c, cli| done(super::damaged::server_damaged(c, cli))),
    server("snapshots", super::snapshots::HELP, |c, cli| done(super::snapshots::server_snapshots(c, cli))),
    free("join", super::join::HELP, |cli| done(super::join::run(cli))),
    client("sync", help::SYNC, super::client::sync),
    client("usb", help::USB, |cc, cli| done(super::usb::command(cc, cli))),
    client("staging", help::STAGING, |cc, cli| done(super::staging::command(cc, cli))),
    client("jobcard", help::JOBCARD, |cc, cli| done(super::projects::client_jobcard(cc, cli))),
    both("ui", help::UI, super::server::ui, super::client::ui),
    both("status", help::STATUS, super::server::status, super::client::status),
    free("about", help::ABOUT, super::print_about),
    free("manual", help::MANUAL, super::print_manual),
    free("cards", help::CARDS, |cli| done(super::cards::run(cli))),
    both(
        "projects",
        help::PROJECTS,
        |c, cli| done(super::projects::server_projects(c, cli)),
        |cc, cli| done(super::projects::client_projects(cc, cli)),
    ),
    both(
        "mags",
        help::MAGS,
        |c, cli| done(super::library::server("mags", c, cli)),
        |cc, cli| done(super::library::client("mags", cc, cli)),
    ),
    both(
        "exports",
        help::EXPORTS,
        |c, cli| done(super::library::server("exports", c, cli)),
        |cc, cli| done(super::library::client("exports", cc, cli)),
    ),
    both(
        "locations",
        help::LOCATIONS,
        |c, cli| done(super::lists::server_locations(c, cli)),
        |cc, cli| done(super::lists::client_locations(cc, cli)),
    ),
    both(
        "people",
        help::PEOPLE,
        |c, cli| done(super::lists::server_people(c, cli)),
        |cc, cli| done(super::lists::client_people(cc, cli)),
    ),
    both(
        "logs",
        help::LOGS,
        |c, cli| done(super::logs::logs(&c.paths.logs, cli)),
        |cc, cli| done(super::logs::logs(&cc.logs, cli)),
    ),
    both(
        "settings",
        help::SETTINGS,
        |c, cli| done(super::settings::server_settings(c, cli)),
        |cc, cli| done(super::settings::client_settings(cc, cli)),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The command lines of `help::TOP`: two spaces, then a name (the sections, not GLOBAL).
    fn top_names() -> Vec<String> {
        let body = help::TOP.split("\nGLOBAL").next().unwrap();
        let sections = body.split_once("COMMANDS").map_or("", |(_, rest)| rest);
        sections
            .lines()
            .filter_map(|l| l.strip_prefix("  "))
            .filter(|l| l.chars().next().is_some_and(|c| c.is_ascii_lowercase()))
            .filter_map(|l| l.split_whitespace().next().map(str::to_string))
            .collect()
    }

    #[test]
    fn the_top_help_lists_every_command_in_the_table_and_no_other() {
        let listed = top_names();
        for c in COMMANDS {
            let typed = !RUN_BY_PROGRAMS.contains(&c.name);
            assert_eq!(listed.iter().any(|n| n == c.name), typed, "{} in `magvault --help`", c.name);
        }
        for n in &listed {
            assert!(find(n).is_some(), "`magvault --help` lists {n}, which is not a command");
        }
        let mut names: Vec<&str> = COMMANDS.iter().map(|c| c.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), COMMANDS.len(), "a command is in the table twice");
    }

    #[test]
    fn every_command_has_its_help_and_runs_somewhere() {
        for c in COMMANDS {
            assert!(c.help.starts_with(&format!("magvault {} — ", c.name)), "{}: help of another command", c.name);
            assert!(c.help.contains("\nEXAMPLE\n"), "{}: no example", c.name);
            assert!(
                matches!(c.run, Run::Free(_)) || c.server().is_some() || c.client().is_some(),
                "{} runs nowhere",
                c.name
            );
        }
    }

    #[test]
    fn a_command_of_the_other_side_is_refused_with_why() {
        let sync = find("sync").unwrap();
        assert!(sync.server().is_none());
        assert_eq!(
            sync.wrong_side(config::Mode::Server),
            "`sync` is a client command; this config directory is a server (no `mode: client`)"
        );
        // Every server-only command, authorized-keys included (the audit found it missing
        // from the client's hand-kept refusal list).
        for name in ["reconcile", "serve", "authorized-keys", "project-log", "bins", "zmags"] {
            let c = find(name).unwrap();
            assert!(c.client().is_none(), "{name}");
            assert!(c.wrong_side(config::Mode::Client).starts_with(&format!("`{name}` is a server command")));
        }
        assert!(find("no-such-command").is_none());
    }
}
