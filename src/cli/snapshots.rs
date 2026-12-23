//! `magvault snapshots` (PLAN.md D36): the daily snapshots of mags and proxies, what they
//! hold and what freeing them gives back. The list needs no root; setup and clear are the
//! root helper's, with the sudo password every time, as Dashboard → Snapshots runs them.
//! Admin only.

use super::args::{confirmed, Cli};
use super::zmags_root::password;
use crate::error::{Error, Result};
use crate::snapshots::{self, View, DAYS};
use crate::zmag::helper::Op;
use crate::{config, time, util};

/// `magvault snapshots --help`.
pub(super) const HELP: &str = "\
magvault snapshots — the daily snapshots of mags and proxies, and their space (admin)

A ZFS snapshot of each is taken every night by a systemd timer, and the 7 newest are kept,
so a mistake by anyone can be undone. Mags do not change, so the snapshots hold little; but
the space of a mag cleared from the server comes back only when the last snapshot that has
it goes. clear gives it back sooner. Magvault never does that by itself.

USAGE
  magvault snapshots [list]
  magvault snapshots setup
  magvault snapshots clear --older-than <days> | --all [--yes]

list shows what they hold and what each choice would free (a dry run). setup writes
/etc/magvault/snapshots.conf, takes the first snapshots and starts the timer; run again, it
puts all that right (and takes one only when last night's is missing). clear destroys only
the timer's own snapshots (magvault-auto-…) of those two datasets: never the database's,
never one made by hand, never a held one. Both ask the sudo password and are logged.

EXAMPLE
  magvault snapshots
  magvault snapshots clear --older-than 3
";

/// `magvault snapshots …` on the server.
pub(super) fn server_snapshots(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let all = cli.flag(&["--all"]);
    let days = cli.take("--older-than");
    let yes = cli.yes();
    cli.reject_unknown(&["--all", "--older-than", "--yes", "-y"])?;
    let by = super::common::require_admin(cfg, "snapshots are the admin's (the account serve runs as)")?;
    let pos = cli.positional.clone();
    let words: Vec<&str> = pos.iter().map(String::as_str).collect();
    if (all || days.is_some()) && words != ["clear"] {
        bail!("--older-than and --all are for `snapshots clear`");
    }
    let now = time::now_secs();
    let op = match words.as_slice() {
        [] | ["list"] => {
            for l in lines(&snapshots::read(cfg), now) {
                println!("{}", util::esc(&l));
            }
            return Ok(());
        }
        ["setup"] => snapshots::setup(cfg),
        ["clear"] => {
            let days = match (all, days) {
                (true, None) => None,
                (false, Some(d)) => Some(older_than(&d)?),
                _ => bail!("say which: --older-than <days>, or --all"),
            };
            let view = snapshots::read(cfg);
            if let Some(why) = &view.none {
                bail!("{}; nothing was run", util::esc(why));
            }
            let c = view.choice(days, now);
            if c.names.is_empty() {
                println!("{}: there is no daily snapshot to destroy", c.what);
                return Ok(());
            }
            confirmed(yes, &format!("the daily snapshots, {}, are destroyed: {}", c.what, c.says()))?;
            c.op()
        }
        _ => bail!("snapshots: wrong arguments (see `magvault snapshots --help`)"),
    };
    run(cfg, &op, &by)
}

fn run(cfg: &config::Config, op: &Op, by: &str) -> Result<()> {
    let ran = crate::zmag::helper::run_logged(cfg, op, by, password(op)?).map_err(|f| Error::new(f.msg))?;
    println!("{}", util::esc(&ran.said));
    if let Some(why) = ran.unlogged {
        eprintln!("WARNING: not logged: {}", util::esc(&why));
    }
    Ok(())
}

/// A number of whole days.
fn older_than(days: &str) -> Result<i64> {
    match days.parse::<u16>() {
        Ok(n) if n > 0 => Ok(i64::from(n)),
        _ => bail!("--older-than takes a number of days, 1 or more"),
    }
}

/// The list as text.
fn lines(v: &View, now: i64) -> Vec<String> {
    if let Some(why) = &v.none {
        return vec![why.clone()];
    }
    let mut out = vec![v.summary(now)];
    for k in &v.kept {
        let others = if k.others == 0 { String::new() } else { format!(", {} of others", k.others) };
        out.push(format!("{} ({}): {} held, {} daily{others}", k.root, k.dataset, util::human(k.held), k.daily.len()));
        for s in &k.daily {
            let name = s.name.split_once('@').map_or(s.name.as_str(), |(_, n)| n);
            out.push(format!("  {name}  {:>9}{}", util::human(s.used), if s.held() { "  held" } else { "" }));
        }
    }
    out.push("clear would free:".into());
    out.extend(DAYS.map(|d| v.choice(d, now)).iter().map(|c| format!("  {:<20}{}", c.what, c.says())));
    out.extend(v.problems(now).into_iter().map(|p| format!("WARNING: {p}")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_shows_each_dataset_and_a_choice_has_to_be_made() {
        let now = 1_798_000_000;
        let t = lines(&snapshots::samples::view(now, 72), now);
        assert!(t[0].starts_with("410.0 GB held"));
        assert_eq!(t[1], "mags (tank/mags): 400.0 GB held, 7 daily, 1 of others");
        assert!(t[2].starts_with("  magvault-auto-20261223-024000") && t[8].ends_with("held"), "{t:?}");
        assert!(t.last().unwrap().starts_with("WARNING: the newest is from 3 days ago"));
        let off = View { none: Some("not ZFS".into()), ..View::default() };
        assert_eq!(lines(&off, now), ["not ZFS"]);
        assert_eq!(older_than("3").unwrap(), 3);
        for bad in ["0", "-1", "x", ""] {
            assert!(older_than(bad).is_err(), "{bad}");
        }
    }
}
