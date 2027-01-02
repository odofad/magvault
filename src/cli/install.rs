//! `magvault install`: the setup of a new server from the command line. The same steps as
//! the setup screen (`tui/setup`), with the same typed words and one password.

use super::args::Cli;
use crate::error::{Error, Result};
use crate::fieldset::Secret;
use crate::setup::moved;
use crate::setup::plan::{number, Before, Choice, Plan};
use crate::setup::steps::{self, State, Step, Way};
use crate::setup::{is_older, is_server, is_unled, look, who_runs, Found, Runs};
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
    let to_settle = is_older() || is_unled();
    if let (Ok(dir), false) = (crate::config::resolve_dir(cli.config.as_deref()), to_settle) {
        bail!("Magvault is set up on this computer already ({})", dir.display());
    }
    super::need_terminal()?;
    let (way, plan) = match look()? {
        Found::Other(why) => bail!("{why}; nothing was changed"),
        Found::InTheWay(lines) => bail!("{}\nMagvault does not write over anything, move it or delete it; nothing was changed", lines.join("\n")),
        Found::Archive(lines) => {
            bail!("{}\nIt is an archive of Magvault, and stays as it is; nothing was changed", lines.join("\n"))
        }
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
            println!("This server's Magvault was made by an older version; it is brought up to date.");
            println!("The settings move to the place a new server keeps them. No mag moves.");
            println!("{}", steps::REMOTE_LOGIN);
            (Way::Older, Plan { before: Before::now(), admin: administrator()?, ..Plan::default() })
        }
        Found::Unled => {
            println!("This server has no administrator yet, so nobody can let people in.");
            (Way::Unled, Plan { admin: administrator()?, ..Plan::default() })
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

/// Who will run the server, when it is not the person who sits here; a question when there are
/// several.
fn administrator() -> Result<Option<String>> {
    let user = crate::projects::person();
    let all = match who_runs(&user)? {
        Runs::You => {
            println!("You will be this server's administrator: {user}.");
            return Ok(None);
        }
        Runs::Somebody(who) => return Ok(Some(who)),
        Runs::OneOf(all) => all,
    };
    match all.as_slice() {
        [] => bail!("open Magvault from your own login, so that you become its administrator; nothing was changed"),
        [one] => {
            println!("The administrator will be {one}, who administers this computer.");
            Ok(Some(one.clone()))
        }
        _ => {
            let who = typed(&format!("Who runs this server ({})? ", all.join(", ")))?;
            if !all.contains(&who) {
                bail!("{who:?} is none of them; nothing was changed");
            }
            Ok(Some(who))
        }
    }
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
    let plan = Plan { moved: Some(found.id), before: Before::Unknown, ..Plan::default() };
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
    let mut shut = false;
    let mut told = |step, state| {
        shut |= matches!(state, State::NotYet(_));
        tell(step, state);
    };
    let done = steps::run(way, way.steps()[0], plan, password, &mut told, &crate::interrupt::requested);
    done.map_err(|s| Error::new(format!("{}\nRun `magvault install` again to go on from there.", s.why.msg())))?;
    let says =
        if shut { "Magvault runs. No other computer can be let in yet: see above." } else { "Magvault is ready." };
    println!("\n{says} `magvault` opens it.");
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
