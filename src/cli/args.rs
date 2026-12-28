//! Arguments: the parser (flags, options with a value, positionals) and the arguments that
//! several commands share (ingest's details, the card to ingest, scan roots).

use crate::error::{Error, Result};
use crate::{cardinfo, discover, ingest, out, profiles, util};
use std::path::PathBuf;

pub(super) struct Cli {
    pub(super) config: Option<String>,
    pub(super) command: Option<String>,
    pub(super) positional: Vec<String>,
    opts: Vec<(String, Option<String>)>,
    /// --verbose / --debug: DEBUG lines for this run (PLAN.md "Debug logging").
    pub(super) debug: bool,
}

/// Options without a value. Every flag a command reads (`cli.flag(&[…])`) must be listed
/// here (a unit test checks it), so `--follow=x` is refused, not taken as an unknown option.
pub(super) const FLAGS: &[&str] = &[
    "--people",
    "--producer",
    "--admin",
    "--shared",
    "--yes",
    "-y",
    "--all",
    "--all-320p",
    "--verify-hashes",
    "--write-pointer",
    "--server-layout",
    "--layout",
    "--screens",
    "--help",
    "-h",
    "--version",
    "--once",
    "--mirror-set",
    "--no-sync",
    "--mixed-ok",
    "--new-place",
    "--allow-empty",
    "--force",
    "--details",
    "--check",
    "--context",
    "--follow",
    "-f",
    "--stop",
];

/// Options that take a value (`--name value` or `--name=value`). Every option `cli.take`s in
/// this file must be listed here (a unit test checks it). Anything that is neither here nor
/// in FLAGS is unknown: it never swallows the next argument, and the command reports it.
pub(super) const VALUE_OPTIONS: &[&str] = &[
    "--computer",
    crate::bridge::errand::OPTION,
    "--config",
    "--camera",
    "--client",
    "--device",
    "--folders",
    "--from",
    "--format",
    "--gamma",
    "--gamut",
    "--into",
    "--join",
    "--kbps",
    "--label",
    "--layout",
    "--leave-out",
    "--level",
    "--lines",
    "--location",
    "--mailbox",
    "--min",
    "--mode",
    "--pulls",
    "--model",
    "--module",
    "--name",
    "--notes",
    "--operator",
    "--older-than",
    "--out",
    "--profile",
    "--file",
    "--project",
    "--project-id",
    "--read",
    "--reader",
    "--require-fps",
    "--require-gop",
    "--require-resolution",
    "--results",
    "--root",
    "--role",
    "--rrsync",
    "--scan-root",
    "--server",
    "--set",
    "--shoot-date",
    "--source",
    "--spool",
    "--type",
    "--via",
    "--wait",
];

pub(super) fn parse_cli() -> Result<Cli> {
    parse_args(super::shell::arguments(std::env::args().skip(1).collect())?.into_iter())
}

pub(super) fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Cli> {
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
            } else if name != crate::bridge::errand::OPTION {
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

/// Whether `--yes` was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Yes {
    Missing,
    Given,
}

/// A destructive action needs `--yes`, or a yes on the terminal (the screen asks for a typed
/// `yes` or name).
pub(super) fn confirmed(yes: Yes, what: &str) -> Result<()> {
    use std::io::IsTerminal;
    if yes == Yes::Given {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        bail!("{what}: add --yes to go ahead; nothing was done");
    }
    if !out::confirm(&format!("{what}. Go ahead?"))? {
        bail!("not confirmed; nothing was done");
    }
    Ok(())
}

impl Cli {
    /// `--yes` / `-y`.
    pub(super) fn yes(&self) -> Yes {
        if self.flag(&["--yes", "-y"]) {
            Yes::Given
        } else {
            Yes::Missing
        }
    }
    pub(super) fn flag(&self, names: &[&str]) -> bool {
        self.opts.iter().any(|(n, _)| names.contains(&n.as_str()))
    }
    pub(super) fn take_all(&mut self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        while let Some(v) = self.take(name) {
            out.push(v);
        }
        out
    }
    /// `--wait <seconds>`: how long to wait for serve's answer to a request (default 30).
    pub(super) fn wait(&mut self) -> Result<std::time::Duration> {
        let secs = match self.take("--wait") {
            Some(w) => {
                w.parse::<u64>().map_err(|_| Error::new(format!("--wait {:?}: whole seconds", util::esc(&w))))?
            }
            None => 30,
        };
        Ok(std::time::Duration::from_secs(secs))
    }
    pub(super) fn take(&mut self, name: &str) -> Option<String> {
        let i = self.opts.iter().position(|(n, v)| n == name && v.is_some())?;
        self.opts.remove(i).1
    }
    pub(super) fn reject_unknown(&self, allowed: &[&str]) -> Result<()> {
        for (n, _) in &self.opts {
            if !allowed.contains(&n.as_str()) {
                let c = self.command.as_deref().unwrap_or("");
                bail!("unknown option {n} for `{c}` (see `magvault {c} --help`)");
            }
        }
        Ok(())
    }
}

pub(super) fn base_args(cli: &mut Cli) -> Result<ingest::Args> {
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
        allow_empty: cli.flag(&["--allow-empty"]),
        force: cli.flag(&["--force"]),
        location: cli.take("--location"),
        new_place: false,
        operator: cli.take("--operator"),
        requirements,
        source: PathBuf::new(),
    })
}

/// Source from the command line, or one of the detected cards (operator picks).
pub(super) fn source_or_card(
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

pub(super) fn scan_roots(cli: &mut Cli) -> Vec<PathBuf> {
    discover::scan_roots(&cli.take_all("--scan-root").into_iter().map(PathBuf::from).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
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
}
