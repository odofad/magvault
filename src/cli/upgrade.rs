//! `magvault upgrade <step>`: the steps of an older server's update that the archive's
//! account does (`crate::upgrade`). The root helper runs them; nobody types them.

use super::args::Cli;
use crate::config::Config;
use crate::error::Result;
use crate::shared::zmag_rules::STEP;
use crate::{upgrade, util};

pub(super) const HELP: &str = "\
magvault upgrade — one step of an older server's update (not run by hand)

Open Magvault on the server: when it was made by an older version, it says so and runs
these steps by itself, one after the other, as the account that owns the archive.

USAGE
  magvault upgrade look       can this server be updated, and which folders have snapshots
  magvault upgrade database   copy the database, and try the update on another copy
  magvault upgrade settings   the settings this version needs otherwise
  magvault upgrade events <dir>  a folder for messages, for a server without one
  magvault upgrade lists <dir>…  can each of these folders say who may read it
  magvault upgrade move <dir> the settings to the folder a new server keeps them in
  magvault upgrade letting-in what still keeps a computer from being let in
  magvault upgrade proxies    have old proxies made again

EXAMPLE
  magvault upgrade look
";

pub(super) fn run(cfg: &Config, cli: &mut Cli) -> Result<()> {
    cli.reject_unknown(&[])?;
    super::common::require_admin(cfg, "only the account that owns the archive updates it")?;
    let done = match cli.positional.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["look"] => upgrade::look(cfg)?,
        ["database"] => upgrade::try_database(cfg)?,
        ["settings"] => upgrade::settings(cfg)?,
        ["events", at] => upgrade::events(cfg, at)?,
        ["lists", folders @ ..] => upgrade::lists::all(&folders.iter().map(std::path::Path::new).collect::<Vec<_>>())?,
        ["letting-in"] => upgrade::letting_in(cfg)?,
        ["move", to] => upgrade::home::move_to(cfg, std::path::Path::new(to))?,
        ["proxies"] => upgrade::proxies(cfg)?,
        _ => bail!(
            "use `magvault upgrade look`, `database`, `settings`, `events <dir>`, `lists <dir>…`, `move <dir>`, `letting-in` or `proxies`"
        ),
    };
    done.steps.iter().for_each(|s| println!("{STEP}{}", util::esc(s)));
    println!("{}", done.said);
    Ok(())
}
