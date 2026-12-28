//! `magvault locations …` and `magvault people …` (PLAN.md D37, D39): the lists pickers
//! offer. On the server: each list in full, and changes sent to serve (admins and
//! producers; serve logs who): a location added or retired, a person added or corrected. On a
//! client: the names, how many, and when this client last synced the list, so a DIT checks
//! it before a shoot.

use super::args::{confirmed, Cli};
use crate::client::{self, Locations, People, Synced};
use crate::error::{Error, Result};
use crate::lists::{self, Location, Person, State};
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
        ("list", []) => print(&location_lines(&list)),
        ("add", [_, ..]) => {
            // Said before anything is sent: the name as the folder will carry it.
            let name = lists::location_name(&words.join(" ")).map_err(Error::new)?;
            super::common::send_all(cfg, &[Request::location_add(&name)?], wait)
        }
        ("retire", [name]) => {
            let Some(l) = lists::find(&list, name).filter(|l| l.in_use()) else {
                bail!("{:?} is not a location in use (see `magvault locations`)", util::esc(name));
            };
            confirmed(yes, &format!("retire {}: it leaves the pickers and is never taken again", l.name))?;
            super::common::send_all(cfg, &[Request::location_retire(&l.name)?], wait)
        }
        ("confirm", [name]) => super::common::send_all(cfg, &[Request::location_confirm(name)?], wait),
        // §14 allowed: the word typed after `locations`.
        ("merge", [name, into]) => {
            confirmed(yes, &format!("{} is {}: its mags say that from now on", util::esc(name), util::esc(into)))?;
            super::common::send_all(cfg, &[Request::location_merge(name, into)?], wait)
        }
        // §14 allowed: as above.
        ("list" | "add" | "retire" | "confirm" | "merge", _) => {
            bail!("locations {sub}: wrong arguments (see `magvault locations --help`)")
        }
        (other, _) => bail!("unknown locations action {other:?} (list, add, retire, confirm, merge)"),
    }
}

/// Server `magvault people …`.
pub(super) fn server_people(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    cli.reject_unknown(&[])?;
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let words = &pos[pos.len().min(1)..];
    let list = lists::people(cfg)?;
    match (sub, words) {
        ("list", []) => print(&people_lines(&list)),
        ("add", [_, ..]) => {
            let name = lists::person_name(&words.join(" ")).map_err(Error::new)?;
            super::common::send_all(cfg, &[Request::person_add(&name)?], wait)
        }
        ("correct", [who, new]) => {
            let Some(p) = lists::find_person(&list, who) else {
                bail!("{:?} is not on the people list (see `magvault people`)", util::esc(who));
            };
            let name = lists::person_name(new).map_err(Error::new)?;
            super::common::send_all(cfg, &[Request::person_rename(&p.id, &name)?], wait)
        }
        ("list" | "add" | "correct", _) => bail!("people {sub}: wrong arguments (see `magvault people --help`)"),
        (other, _) => bail!("unknown people action {other:?} (list, add, correct)"),
    }
}

/// Client `magvault locations`: synced from the server when it answers, else the copy kept.
pub(super) fn client_locations(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    only_list(cli, "locations are added and retired")?;
    let have: Locations = client::locations(cc, client::Transport::new(cc).as_ref())?;
    let names: Vec<&str> = have.in_use().collect();
    print(&client_lines(&have, &names, ("locations", "location", "locations"), crate::time::when))
}

/// Client `magvault people`, as `locations`.
pub(super) fn client_people(cc: &config::ClientConfig, cli: &mut Cli) -> Result<()> {
    only_list(cli, "people are added and corrected")?;
    let have: People = client::people(cc, client::Transport::new(cc).as_ref())?;
    let names: Vec<&str> = have.list.iter().map(|p| p.name.as_str()).collect();
    print(&client_lines(&have, &names, ("people", "person", "people"), crate::time::when))
}

/// A client only lists: the lists change on the server.
fn only_list(cli: &mut Cli, what: &str) -> Result<()> {
    cli.reject_unknown(&[])?;
    match cli.positional.as_slice() {
        [] => Ok(()),
        [l] if l == "list" => Ok(()),
        _ => bail!("{what} on the server (admins and producers)"),
    }
}

fn print(lines: &[String]) -> Result<()> {
    for l in lines {
        println!("{}", util::esc(l));
    }
    Ok(())
}

/// One line per location, in use first, then the retired ones.
fn location_lines(list: &[Location]) -> Vec<String> {
    let mut out = vec![format!("{:<26}{:<16}{:<22}added by", "location", "state", "added")];
    let (in_use, retired): (Vec<&Location>, Vec<&Location>) = list.iter().partition(|l| l.in_use());
    let waiting = list.iter().filter(|l| l.state == State::FromField).count();
    for l in in_use.iter().chain(&retired) {
        out.push(format!("{:<26}{:<16}{:<22}{}", l.name, l.state, l.added_at, l.added_by));
    }
    out.push(match in_use.len() {
        0 => "no locations yet (`magvault locations add <name>`)".to_string(),
        n => format!("{n} in use, {} retired", retired.len()),
    });
    if waiting > 0 {
        let n = util::count(waiting, "place");
        out.push(format!("{n} from the field: `magvault locations confirm <name>`, or `merge <name> <the right one>`"));
    }
    out
}

/// One line per person, with the id `correct` can name.
fn people_lines(list: &[Person]) -> Vec<String> {
    let mut out = vec![format!("{:<50}{:<22}{:<18}id", "name", "added", "added by")];
    out.extend(list.iter().map(|p| format!("{:<50}{:<22}{:<18}{}", p.name, p.added_at, p.added_by, p.id)));
    out.push(match list.len() {
        0 => "nobody on the list yet (`magvault people add <name>`)".to_string(),
        1 => "1 person".into(),
        n => format!("{n} people"),
    });
    out
}

/// The names, then how many and when they were synced (`when` formats a time). `what` is
/// the list's word, then the word for one and for more.
fn client_lines<T>(
    have: &Synced<T>,
    names: &[&str],
    (list, one, more): (&str, &str, &str),
    when: impl Fn(i64) -> String,
) -> Vec<String> {
    let Some(synced) = have.synced else {
        return vec![format!("no {list} yet: connect to the server and run `magvault sync`")];
    };
    let mut out: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let word = if names.len() == 1 { one } else { more };
    out.push(format!("{} {word}, synced {}", names.len(), when(time::system_time_secs(synced))));
    if let Some(e) = &have.refresh_failed {
        out.push(format!("not read from the server just now ({e}): this is the copy kept"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(name: &str, state: State) -> Location {
        Location { name: name.into(), state, added_at: "2026-12-21T09:00:00Z".into(), added_by: "anna".into() }
    }

    #[test]
    fn the_server_lists_retired_names_last_and_counts_both() {
        let lines = location_lines(&[loc("Arusha", State::Retired), loc("Mara", State::InUse)]);
        assert!(lines[1].starts_with("Mara ") && lines[2].starts_with("Arusha "), "{lines:?}");
        assert!(lines[2].contains("retired"));
        assert_eq!(lines.last().unwrap(), "1 in use, 1 retired");
        let waits = location_lines(&[loc("Tsavo", State::FromField)]);
        assert!(waits[2] == "1 in use, 0 retired" && waits[3].starts_with("1 place from the field"), "{waits:?}");
        assert!(location_lines(&[]).last().unwrap().starts_with("no locations yet"));
    }

    #[test]
    fn the_server_lists_people_with_the_id_a_correction_names() {
        let p = Person {
            id: "cce28b9f-0000-4000-8000-000000000001".into(),
            name: "Zoë O'Brien".into(),
            added_at: "2026-12-21T09:00:00Z".into(),
            added_by: "anna".into(),
        };
        let lines = people_lines(std::slice::from_ref(&p));
        assert!(lines[1].starts_with("Zoë O'Brien ") && lines[1].ends_with(&p.id), "{lines:?}");
        assert_eq!(lines.last().unwrap(), "1 person");
        assert!(people_lines(&[]).last().unwrap().starts_with("nobody on the list yet"));
    }

    #[test]
    fn a_client_says_how_many_and_when_it_synced_or_that_it_never_did() {
        let never = Locations::default();
        assert_eq!(
            client_lines(&never, &[], ("locations", "location", "locations"), |_| unreachable!()),
            ["no locations yet: connect to the server and run `magvault sync`"]
        );
        let mut have = Locations {
            list: vec![loc("Mara", State::InUse)],
            synced: Some(std::time::UNIX_EPOCH),
            refresh_failed: None,
        };
        assert_eq!(
            client_lines(&have, &["Mara"], ("locations", "location", "locations"), |s| format!("at {s}")),
            ["Mara", "1 location, synced at 0"]
        );
        // A refresh that failed shows the copy kept, and says so.
        have.refresh_failed = Some("cannot replace locations.cache".into());
        assert_eq!(
            client_lines(&have, &["Mara"], ("locations", "location", "locations"), |s| format!("at {s}"))[2],
            "not read from the server just now (cannot replace locations.cache): this is the copy kept"
        );
    }
}
