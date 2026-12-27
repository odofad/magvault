//! `magvault database` (PLAN.md D15, D62): the copies of the database, and the restore of a
//! lost or damaged one. Admin only; the restore works without a database.

use super::args::{confirmed, Cli};
use crate::error::Result;
use crate::{config, db, log, restore, time, util};
use std::path::Path;

/// `magvault database --help`.
pub(super) const HELP: &str = "\
magvault database — the copies of the database, and bringing back a lost one (admin)

serve copies the database once a day and keeps two weeks of copies in backups/ beside it;
the newest three are on every mounted zmag too. Before an update changes the database's
form, it is copied first.

USAGE
  magvault database [list]
  magvault database restore [--from <file>] [--yes]

restore is for a database that is lost or damaged. Stop serve first. It takes the newest
copy that is whole (or the one named with --from), then reads every mag card on the server
and on the mounted zmags, so what was ingested, logged or moved after the copy is there
too. With no copy at all it is made from the mag cards alone; what no card has is then
lost: project requirements, export lists, closed projects and the \"logging complete\" marks.
The database that was there is set aside, not deleted. No mag is changed.

EXAMPLE
  sudo systemctl stop magvault-serve
  magvault database restore
  sudo systemctl start magvault-serve
";

/// `magvault database …` on the server.
pub(super) fn server_database(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let from = cli.take("--from");
    let yes = cli.yes();
    cli.reject_unknown(&["--from", "--yes", "-y"])?;
    super::common::require_admin(cfg, "the database is the admin's (the account serve runs as)")?;
    let pos = cli.positional.clone();
    match (pos.iter().map(String::as_str).collect::<Vec<_>>().as_slice(), &from) {
        ([] | ["list"], None) => {
            list(cfg);
            Ok(())
        }
        (["restore"], _) => {
            confirmed(yes, "the database is replaced by its newest copy and the mag cards; the old one is set aside")?;
            let done = restore::run(cfg, from.as_deref().map(Path::new), &log::Log::new(&cfg.paths.logs))?;
            report(&done).iter().for_each(|l| println!("{}", util::esc(l)));
            Ok(())
        }
        _ => bail!("use `magvault database [list]` or `magvault database restore [--from <file>]`"),
    }
}

fn list(cfg: &config::Config) {
    let mut problems = Vec::new();
    let zmags = restore::mounted(&mut problems);
    let copies = restore::copies(cfg, &zmags, &mut problems);
    let file = cfg.paths.db_file();
    println!("database  {}{}", util::esc(&file.display().to_string()), if file.exists() { "" } else { "  (missing)" });
    for c in &copies {
        let why = match c.why {
            db::backups::Why::Daily => "daily".to_string(),
            db::backups::Why::Upgrade(v) => format!("before the upgrade from schema {v}"),
        };
        println!("copy      {}  {}  {why}", taken(c), util::esc(&c.path.display().to_string()));
    }
    if copies.is_empty() {
        println!("no copies yet: serve makes one when it starts, then one a day");
    }
    problems.iter().for_each(|p| println!("note      {}", util::esc(p)));
}

fn taken(c: &db::backups::Copy) -> String {
    c.taken.map(time::iso_utc).unwrap_or_default()
}

fn report(r: &restore::Restored) -> Vec<String> {
    let mut out = vec![match &r.from {
        Some(c) if c.taken.is_some() => format!("restored from the copy of {} ({})", taken(c), c.path.display()),
        Some(c) => format!(
            "restored from {}: its name does not say when it was made, so what the mag cards say was put over it",
            c.path.display()
        ),
        None => "restored from the mag cards alone: there was no good copy".to_string(),
    }];
    out.push(format!("  {} mags added and {} updated from their cards", r.adopted.len(), r.updated.len()));
    out.extend(r.aside.as_ref().map(|p| format!("  the old database is now {}", p.display())));
    out.extend(r.problems.iter().map(|p| format!("  note: {p}")));
    out.push("  next: start serve, then `magvault reconcile --all` compares every mag with its card".into());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_says_where_it_came_from_and_what_to_do_next() {
        let mut r = restore::Restored { adopted: vec!["a".into()], ..Default::default() };
        let text = report(&r).join("\n");
        assert!(text.starts_with("restored from the mag cards alone"), "{text}");
        assert!(text.contains("1 mags added and 0 updated") && text.contains("reconcile --all"), "{text}");
        r.problems.push("x has no usable mag card".into());
        assert!(report(&r).join("\n").contains("note: x has no usable mag card"));
    }
}
