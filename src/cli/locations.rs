//! `magvault locations …` (PLAN.md D37): the shoot locations a mag's folder name is picked
//! from. On the server: the list with each name's state, and `add` / `retire` sent to serve
//! (admins and producers; serve logs who). On a client: the names in use, how many, and when
//! this client last synced the list, so a DIT checks it before a shoot.

use super::args::{confirmed, Cli};
use crate::client::{self, Locations};
use crate::error::Result;
use crate::lists::{self, Location};
use crate::projects::Request;
use crate::{config, time, util};

/// Server `magvault locations …`.
pub(super) fn server_locations(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let words = &pos[pos.len().min(1)..];
    let list = lists::locations(cfg)?;
    match (sub, words) {
        ("list", []) => print(&server_lines(&list)),
        ("add", [_, ..]) => {
            // Said before anything is sent: the name as the folder will carry it.
            let name = lists::location_name(&words.join(" ")).map_err(crate::error::Error::new)?;
            super::common::send_all(cfg, &[Request::location_add(&name)?], wait)
        }
        ("retire", [name]) => {
            let Some(l) = lists::find(&list, name).filter(|l| l.in_use()) else {
                bail!("{:?} is not a location in use (see `magvault locations`)", util::esc(name));
            };
            confirmed(yes, &format!("retire {}: it leaves the pickers and is never taken again", l.name))?;
            super::common::send_all(cfg, &[Request::location_retire(&l.name)?], wait)
        }
        ("list" | "add" | "retire", _) => bail!("locations {sub}: wrong arguments (see `magvault locations --help`)"),
        (other, _) => bail!("unknown locations action {other:?} (list, add, retire)"),
    }
}

/// Client `magvault locations`: synced from the server when it answers, else the copy kept.
pub(super) fn client_locations(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    cli.reject_unknown(&[])?;
    if !cli.positional.is_empty() {
        bail!("locations are added and retired on the server (admins and producers)");
    }
    let t = client::Transport::new(cc);
    let have = client::locations(cc, t.as_ref())?;
    print(&client_lines(&have, |secs| stamp(time::local(secs))))
}

fn print(lines: &[String]) -> Result<()> {
    for l in lines {
        println!("{}", util::esc(l));
    }
    Ok(())
}

/// One line per location, in use first, then the retired ones.
fn server_lines(list: &[Location]) -> Vec<String> {
    let mut out = vec![format!("{:<26}{:<10}{:<22}added by", "location", "state", "added")];
    let (in_use, retired): (Vec<&Location>, Vec<&Location>) = list.iter().partition(|l| l.in_use());
    for l in in_use.iter().chain(&retired) {
        out.push(format!("{:<26}{:<10}{:<22}{}", l.name, l.state.as_str(), l.added_at, l.added_by));
    }
    out.push(match in_use.len() {
        0 => "no locations yet (`magvault locations add <name>`)".to_string(),
        n => format!("{n} in use, {} retired", retired.len()),
    });
    out
}

/// The names in use, then how many and when they were synced (`when` formats a time).
fn client_lines(have: &Locations, when: impl Fn(i64) -> String) -> Vec<String> {
    let Some(synced) = have.synced else {
        return vec!["no locations yet: connect to the server and run `magvault sync`".into()];
    };
    let mut out: Vec<String> = have.in_use().map(str::to_string).collect();
    out.push(format!("{} location(s), synced {}", out.len(), when(time::system_time_secs(synced))));
    out
}

fn stamp((y, mo, d, h, mi, _): (i64, u32, u32, u32, u32, u32)) -> String {
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lists::State;

    fn loc(name: &str, state: State) -> Location {
        Location { name: name.into(), state, added_at: "2026-12-21T09:00:00Z".into(), added_by: "anna".into() }
    }

    #[test]
    fn the_server_lists_retired_names_last_and_counts_both() {
        let lines = server_lines(&[loc("Arusha", State::Retired), loc("Mara", State::InUse)]);
        assert!(lines[1].starts_with("Mara ") && lines[2].starts_with("Arusha "), "{lines:?}");
        assert!(lines[2].contains("retired"));
        assert_eq!(lines.last().unwrap(), "1 in use, 1 retired");
        assert!(server_lines(&[]).last().unwrap().starts_with("no locations yet"));
    }

    #[test]
    fn a_client_says_how_many_and_when_it_synced_or_that_it_never_did() {
        let never = Locations::default();
        assert_eq!(
            client_lines(&never, |_| unreachable!()),
            ["no locations yet: connect to the server and run `magvault sync`"]
        );
        let have = Locations {
            list: vec![loc("Mara", State::InUse), loc("Arusha", State::Retired)],
            synced: Some(std::time::UNIX_EPOCH),
        };
        assert_eq!(client_lines(&have, |s| format!("at {s}")), ["Mara", "1 location(s), synced at 0"]);
        assert_eq!(stamp((2026, 12, 1, 9, 5, 7)), "2026-12-01 09:05");
    }
}
