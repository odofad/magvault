//! `magvault join <server>` on a new client: the Welcome screen's work ([`crate::join::ask`])
//! for a computer that is set up from a terminal.

use super::args::Cli;
use crate::config::{self, Mode};
use crate::error::Result;
use crate::join::{ask, code::Code, keep};
use crate::util;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

pub(super) const HELP: &str = "\
magvault join — connect this computer to a Magvault server

Ask the server's administrator for a code. It works once, for 15 minutes. Type it here, tell
the administrator the three words that this screen then shows, and wait until they let this
computer in. It makes a key of its own, which never leaves it.

Magvault on a new computer opens with the same two questions; this is for a computer without
a screen of its own. It makes what this computer needs by itself. Joining again moves this computer to the other server or person.

USAGE
  magvault join <server>            the code is asked, or read from stdin

EXAMPLE
  magvault join server.example.co.lan
";

pub(super) fn run(cli: &mut Cli) -> Result<()> {
    cli.reject_unknown(&[])?;
    let [host] = cli.positional.as_slice() else { bail!("join needs the server's name (see `magvault join --help`)") };
    let host = config::typed_host(host)?;
    let dir = settings(cli.config.as_deref())?;
    if config::read_mode(&dir)? != Mode::Client {
        bail!("this is a server; a client joins it, not the other way round");
    }
    let code = Code::parse(&typed()?)?;
    let mut tell = |step| match step {
        ask::Step::Looking => println!("Looking for {host} …"),
        ask::Step::Waiting(words) => {
            println!("The server is found. Tell its administrator these three words, and wait:");
            println!("  {words}");
        }
    };
    let joined = ask::join(host, &code, &mut tell, &|| false)?;
    keep::keep(&dir, host, &joined)?;
    println!("Let in as {}; this computer is called {} there.", util::esc(&joined.account), util::esc(&joined.label));
    Ok(())
}

/// This computer's settings, made where there are none yet (issue 88).
fn settings(named: Option<&str>) -> Result<PathBuf> {
    let there = |dir: &Path| dir.join("path.conf").exists();
    match config::resolve_dir(named) {
        Ok(dir) if there(&dir) => Ok(dir),
        _ if crate::setup::is_server() => bail!("this is a server; a client joins it, not the other way round"),
        // A folder that was named for them.
        Ok(dir) => {
            let root = dir.parent().map(Path::to_path_buf);
            crate::init::run_client(&dir, root.as_deref(), None, false)?;
            Ok(dir)
        }
        Err(_) => crate::init::new_client(),
    }
}

fn typed() -> Result<String> {
    if std::io::stdin().is_terminal() {
        eprint!("Code  ");
        std::io::stderr().flush().ok();
    }
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(line)
}
