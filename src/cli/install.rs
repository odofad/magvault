//! `magvault install`: the setup of a new server from the command line. The same steps as
//! the setup screen (`tui/setup`), with the same typed words and one password.

use super::args::Cli;
use crate::error::{Error, Result};
use crate::fieldset::Secret;
use crate::setup::moved;
use crate::setup::plan::{number, Choice, Plan};
use crate::setup::steps::{self, State, Step, Way};
use crate::setup::{is_older, is_server, look, Found};
use crate::util::{esc, human};
use std::io::{BufRead, Write};

pub(super) const HELP: &str = "\
magvault install — make this computer a Magvault server

What `magvault` alone does on a screen when the server is not set up yet. It shows the empty
drives it would use, asks you to type `erase <n> drives` and your password, then joins the
drives into one pool and makes the folders, the settings, the database, the snapshots and
the service. A drive that holds something is never used. A setup that stopped half way goes
on where it stopped, and erases nothing again.

When the drives of another Magvault server were moved here, it shows what they hold and
makes this computer its new home: no mag is changed.

It needs the package magvault-server, and a terminal.

EXAMPLE
  magvault install
";

pub(super) fn run(cli: &mut Cli) -> Result<()> {
    cli.reject_unknown(&[])?;
    if !cli.positional.is_empty() {
        bail!("install takes no arguments");
    }
    if !is_server() {
        bail!("this computer is not a Magvault server: install the package magvault-server first");
    }
    if let (Ok(dir), false) = (crate::config::resolve_dir(cli.config.as_deref()), is_older()) {
        bail!("Magvault is set up on this computer already ({})", dir.display());
    }
    super::need_terminal()?;
    let (way, plan) = match look()? {
        Found::Other(why) => bail!("{why}; nothing was changed"),
        Found::TooFew(d) => bail!(
            "Magvault needs at least two empty drives of one size, and found {}; a drive that holds something is never used",
            number(d.len())
        ),
        Found::Begun => {
            println!("The setup of this server was begun; it goes on, and no drive is erased.");
            (Way::New, Plan::default())
        }
        Found::Moved(pools, _) => return take_over(&pools),
        Found::Older => {
            println!("This server's Magvault was made by an older version; it is brought up to date where it is.");
            (Way::Older, Plan::default())
        }
        Found::Drives(d) => (Way::New, Plan::of(d)),
    };
    if plan.ready() && !agreed(&plan)? {
        bail!("not agreed; nothing was changed");
    }
    let password = password()?;
    go(way, &plan, password.as_ref())
}

fn password() -> Result<Option<Secret>> {
    if crate::fieldset::is_root() {
        return Ok(None);
    }
    eprint!("Your password: ");
    let typed = super::zmags_root::read_hidden();
    eprintln!();
    typed.map(Some)
}

/// A Magvault on drives that were moved here: what it is, and a typed yes.
fn take_over(pools: &[String]) -> Result<()> {
    println!("The drives here hold a Magvault that ran elsewhere: the pool {}.", pools.join(" and "));
    println!("Looking what is in it changes nothing on the drives.");
    let password = password()?;
    let found = moved::look(password.clone())?;
    println!();
    found.facts().iter().for_each(|(name, says)| println!("  {name:<14}{says}"));
    if let Some(why) = found.refusal() {
        bail!("{why}");
    }
    println!("\nThis server becomes its new home. No mag is changed, moved or copied.");
    println!("{} must not use these drives again while they are here.", found.record.host);
    if typed("To go on, type  yes  : ")? != "yes" {
        bail!("not agreed; nothing was changed. For a new Magvault on other drives, open `magvault` and press n");
    }
    let plan = Plan { moved: Some(found.id), ..Plan::default() };
    go(Way::Moved, &plan, password.as_ref())
}

fn typed(question: &str) -> Result<String> {
    print!("{question}");
    std::io::stdout().flush()?;
    let mut typed = String::new();
    std::io::stdin().lock().read_line(&mut typed)?;
    Ok(typed.trim().to_string())
}

fn go(way: Way, plan: &Plan, password: Option<&Secret>) -> Result<()> {
    crate::interrupt::install();
    let done = steps::run(way, way.steps()[0], plan, password, &mut tell, &crate::interrupt::requested);
    done.map_err(|s| Error::new(format!("{}\nRun `magvault install` again to go on from there.", s.why.msg())))?;
    println!("\nMagvault is ready. `magvault` opens it.");
    Ok(())
}

/// The drives, and the typed yes.
fn agreed(plan: &Plan) -> Result<bool> {
    println!("Magvault will use these drives:\n");
    plan.drives.iter().for_each(|c| println!("{}", row(c)));
    println!("\nRoom for your footage: about {}. Safety: {}.", human(plan.room()), plan.safety());
    println!("The {} marked drives will be erased. This cannot be undone.", number(plan.count()));
    Ok(typed(&format!("To go on, type  {}  : ", plan.words()))? == plan.words())
}

fn tell(step: Step, state: State) {
    match state {
        State::Done(d) if d.is_empty() => println!("done    {}", step.says()),
        State::Done(d) => println!("done    {:<54}{d}", step.says()),
        State::NotYet(why) => println!("not yet {}: {why}", step.says()),
        State::Failed(_) => println!("failed  {}", step.says()),
        State::Waiting | State::Running => {}
    }
}

fn row(c: &Choice) -> String {
    let (d, mark) = (&c.drive, if c.taken { "[x]" } else { "[ ]" });
    let why = c.why.unwrap_or_default();
    format!("  {mark} {:<8} {:<28} {:>9}  {:<20} {why}", d.name, esc(&d.model), human(d.size), esc(&d.serial))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_says_whether_it_is_taken_and_why_not() {
        let plan = Plan::of(crate::setup::samples::drives());
        let rows: Vec<String> = plan.drives.iter().map(row).collect();
        assert!(rows[0].starts_with("  [x] sdb") && rows[0].contains("ZL2A1B7K"), "{}", rows[0]);
        assert!(rows[2].starts_with("  [ ]") && rows[2].ends_with("left out: another size"), "{}", rows[2]);
    }
}
