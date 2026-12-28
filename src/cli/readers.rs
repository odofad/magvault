//! `magvault readers` (PLAN.md D36): the programs on this server with read access. The list
//! needs no root; add, remove and setup are the root helper's, with your password every
//! time, as the Access screen runs them. Admin only.

use super::args::{confirmed, Cli};
use super::zmags_root::password;
use crate::error::{Error, Result};
use crate::readers::{self, Access, READER_USER};
use crate::zmag::helper::{Give, May, Op};
use crate::{config, util};

/// `magvault readers --help`.
pub(super) const HELP: &str = "\
magvault readers — programs on this server that may read the archive (admin)

A reader is an account of its own, for a program such as SpeciesNet or the Library. It may
read and copy the mags, the proxies, the exports and the catalogue (a copy of what the
database holds). It can change nothing, and never sees the database, the uploads, the logs
or the config. event_folder/readers/share.txt tells it where everything is.

USAGE
  magvault readers [list]
  magvault readers add <account> [--people]
  magvault readers remove <account> [--yes]
  magvault readers setup
  magvault readers pulls <account> yes|no
                              may this program ask for a cold mag to be brought back
                              (docs/sop/read-access.md); no until you say yes
  magvault readers add magvaultreader [--people]
                              for programs on other machines: `magvault keys --help`

  --people   also the catalogue with the names of people (event_folder/library/). add
             without it takes that away again

add makes the groups magvault-readers and magvault-library the first time, and lets them
read what is there: this can take a while on a large archive. setup does what is missing of
that, also for the programs on other machines. The account must exist; one that writes
anything of Magvault's is refused. Each action asks your password and is logged.
magvaultreader is the account all reader keys log in as; add makes it when it is not there.
A program sees the change at its next start.

EXAMPLE
  magvault readers add speciesnet
  magvault readers
";

/// `magvault readers …` on the server.
pub(super) fn server_readers(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let people = cli.flag(&["--people"]);
    let yes = cli.yes();
    cli.reject_unknown(&["--people", "--yes", "-y"])?;
    let by = super::common::require_admin(cfg, "read access is the admin's to give (the account serve runs as)")?;
    let pos = cli.positional.clone();
    let words: Vec<&str> = pos.iter().map(String::as_str).collect();
    if people && words.first() != Some(&"add") {
        bail!("--people is for `readers add`");
    }
    let op = match words.as_slice() {
        [] | ["list"] => {
            for l in lines(&readers::access(cfg)) {
                println!("{}", util::esc(&l));
            }
            return Ok(());
        }
        ["add", account] => {
            readers::access(cfg).give(name(account)?, if people { Give::WithPeople } else { Give::General })
        }
        ["remove", account] => {
            let op = readers::access(cfg).remove(name(account)?);
            refuse(&op)?;
            let keys = readers::also_ends(&readers::access(cfg), account).map(|t| format!("; {t}")).unwrap_or_default();
            confirmed(yes, &format!("{account} loses its read access{keys}"))?;
            op
        }
        ["pulls", account, word @ ("yes" | "no")] => {
            readers::access(cfg).pulls(name(account)?, if *word == "yes" { May::Yes } else { May::No })
        }
        ["setup"] => {
            let a = readers::access(cfg);
            readers::cure(&a).unwrap_or(Op::ReadersSetup(a.folders))
        }
        _ => bail!("readers: wrong arguments (see `magvault readers --help`)"),
    };
    refuse(&op)?;
    let ran = crate::zmag::helper::run_logged(cfg, &op, &by, password(&op)?).map_err(|f| Error::new(f.msg))?;
    println!("{}", util::esc(&ran.said));
    if let Some(why) = ran.unlogged {
        eprintln!("WARNING: not logged: {}", util::esc(&why));
    }
    Ok(())
}

/// Before the password is asked: nothing the helper would refuse anyway.
fn refuse(op: &Op) -> Result<()> {
    match readers::refused(op) {
        Some(why) => bail!("{}; nothing was run", util::esc(&why)),
        None => Ok(()),
    }
}

fn name(account: &str) -> Result<String> {
    if !readers::valid_account(account) {
        bail!("{:?} is not an account name", util::esc(account));
    }
    Ok(account.to_string())
}

/// The list as text.
/// What sets right what is wrong, as `list` and `magvault keys` say it.
pub(super) const MEND: &str = "`magvault readers setup` mends it";

fn lines(a: &Access) -> Vec<String> {
    let mut out: Vec<String> = a
        .readers
        .iter()
        .map(|r| {
            let what = if r.people { readers::WITH_PEOPLE } else { readers::GENERAL };
            let who = if r.account == READER_USER { " (all reader keys)" } else { "" };
            let pulls = if r.pulls { readers::PULLS } else { "" };
            format!("{:<24}{what}{pulls}{who}", r.account)
        })
        .collect();
    if out.is_empty() {
        out.push("no program has read access (magvault readers add <account>)".into());
    }
    out.extend(readers::problems(a, MEND).into_iter().map(|p| format!("WARNING: {p}")));
    match &a.share {
        Some(s) => out.push(format!("where everything is, for a reader: {}", s.display())),
        None => out.push("no catalogue: path.conf has no event_folder".into()),
    }
    if let (Some(s), true) = (&a.share_people, a.readers.iter().any(|r| r.people)) {
        out.push(format!("the same, with the names of people: {}", s.display()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::readers::Reader;

    #[test]
    fn the_list_says_who_reads_what_and_what_is_missing() {
        let r = |a: &str, people| Reader { account: a.into(), people, pulls: !people };
        let a = Access {
            readers: vec![r("mvlibrary", true), r("speciesnet", false)],
            missing: vec!["proxies"],
            open: vec!["db"],
            share: Some("/ef/readers/share.txt".into()),
            share_people: Some("/ef/library/share.txt".into()),
            ..Access::default()
        };
        let t = lines(&a);
        assert_eq!(t[0], "mvlibrary               archive, and the catalogue with the names of people");
        assert_eq!(t[1], "speciesnet              archive and catalogue · may ask for cold mags");
        assert_eq!(t[2], "WARNING: readers cannot read all of proxies; `magvault readers setup` mends it");
        assert_eq!(t[3], "WARNING: readers may still enter db; `magvault readers setup` mends it");
        assert!(t[4].ends_with("/ef/readers/share.txt") && t[5].ends_with("people: /ef/library/share.txt"));
        let general = Access { readers: vec![r("speciesnet", false)], ..a };
        assert!(lines(&general).iter().all(|l| !l.contains("/ef/library/")), "nobody reads the names");
        assert!(lines(&Access::default())[0].starts_with("no program has read access"));
        assert!(name("a;b").is_err());
    }
}
