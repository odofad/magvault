//! `magvault init`: a server or client config directory, its data roots and starter profiles.

use super::args::Cli;
use crate::error::{Error, Result};
use crate::init;
use std::path::PathBuf;

/// `magvault init --config <dir> [--root <dir>] [--mode server|client] [--server <host>]`.
pub(super) fn run(cli: &mut Cli) -> Result<()> {
    let root = cli.take("--root").map(PathBuf::from);
    let mode = cli.take("--mode");
    let server = cli.take("--server");
    cli.reject_unknown(&["--write-pointer", "--server-layout"])?;
    if !cli.positional.is_empty() {
        bail!("init takes no positional arguments");
    }
    let dir = cli.config.clone().ok_or_else(|| Error::new("init needs --config <dir>".into()))?;
    let done = match mode.as_deref() {
        None | Some("server") => {
            if server.is_some() {
                bail!("--server is only for --mode client");
            }
            let folders = match cli.flag(&["--server-layout"]) {
                true => init::Folders::ServerLayout,
                false => init::Folders::BelowRoot,
            };
            init::run(&PathBuf::from(&dir), root.as_deref(), folders, cli.flag(&["--write-pointer"]))?
        }
        Some("client") => {
            init::run_client(&PathBuf::from(&dir), root.as_deref(), server.as_deref(), cli.flag(&["--write-pointer"]))?
        }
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
    Ok(())
}
