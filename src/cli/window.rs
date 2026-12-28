//! `magvault window`: Magvault and the player in one window (`crate::window`). The icon of
//! the package `magvault-desktop` runs it, and a computer that starts straight into Magvault.

use super::args::Cli;
use crate::error::Result;
use crate::window;
use std::process::ExitCode;

pub(super) const HELP: &str = "\
magvault window — Magvault and the player in one window

What the Magvault icon opens: the screens on the left, the player on the right. Nothing in
it is arranged by hand; it closes when Magvault is left, and closing it ends both safely.

It needs the package magvault-desktop, and a desktop.

EXAMPLE
  magvault window
";

pub(super) fn run(cli: &mut Cli) -> Result<ExitCode> {
    // The window's own two steps; nobody types them.
    let (layout, screens) = (cli.flag(&["--layout"]), cli.flag(&["--screens"]));
    cli.reject_unknown(&["--layout", "--screens"])?;
    if !cli.positional.is_empty() {
        bail!("window takes no arguments");
    }
    match (layout, screens) {
        (true, _) => window::layout().map(|()| ExitCode::SUCCESS),
        (_, true) => window::screens(),
        _ => window::open(),
    }
}
