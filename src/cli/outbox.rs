//! `magvault logging …` on a client (PLAN.md D41, D60): what the server's command does, on the
//! client's copy of the catalogue, its changes through the outbox; and the outbox itself.

use super::args::{confirmed, Cli, Yes};
use super::common::print_lines as print;
use super::logging::{run, Side};
use crate::client::outbox::{Entry, Outbox, Sender, State};
use crate::client::{logging, Transport};
use crate::config::ClientConfig;
use crate::error::{Error, Result};
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// Client `magvault logging …`. Exit 1 when serve refused a change.
pub(super) fn client_logging(cc: &ClientConfig, cli: &mut Cli) -> Result<ExitCode> {
    let wait = cli.wait()?;
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    let outbox = Outbox::of(cc);
    let words: Vec<&str> = cli.positional.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["fetch"] => {
            logging::fetch(cc, &server(cc)?)?;
            println!("the server's catalogue is here");
        }
        ["send"] => return send(cc, &server(cc)?, wait),
        ["outbox"] => {
            let mags = logging::load(cc).mags;
            print(lines(&outbox.entries()?, &|e| logging::said(cc, &mags, e)))?;
        }
        ["outbox", "again", n] => {
            let e = entry(&outbox, n)?;
            if !matches!(e.state, State::Refused(_)) {
                bail!("change {n} was not refused");
            }
            outbox.again(&e)?;
            return deliver(cc, wait);
        }
        ["outbox", "drop", n] => {
            let e = entry(&outbox, n)?;
            drop_one(&outbox, &e, yes)?;
        }
        ["proxies"] => print(super::logproxies::lines(cc)?)?,
        ["proxies", mag] => return super::logproxies::fetch(cc, mag),
        ["proxies", ..] => bail!("logging proxies: name one mag (see `magvault logging --help`)"),
        ["outbox", ..] => bail!("logging outbox: wrong arguments (see `magvault logging --help`)"),
        _ => {
            if logging::none_yet(cc) {
                logging::fetch(cc, &server(cc)?)?;
            }
            if let Some((mag, reqs)) = run(&Side::Client(cc), &cli.positional, yes)? {
                reqs.iter().try_for_each(|r| outbox.add(&mag, r))?;
                return deliver(cc, wait);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(super) fn server(cc: &ClientConfig) -> Result<Transport> {
    Transport::new(cc).ok_or_else(|| Error::new("no server configured".to_string()))
}

/// Send, unless the server cannot be reached: the change is kept then, and that is no failure.
fn deliver(cc: &ClientConfig, wait: Duration) -> Result<ExitCode> {
    let sent = server(cc).and_then(|t| send(cc, &t, wait));
    sent.or_else(|e| {
        println!("kept on this client, not sent yet: {}", crate::util::esc(e.msg()));
        Ok(ExitCode::SUCCESS)
    })
}

/// Send what waits, and wait for serve's answers at most `wait`.
fn send(cc: &ClientConfig, t: &Transport, wait: Duration) -> Result<ExitCode> {
    let (outbox, mut sender, start) = (Outbox::of(cc), Sender::default(), Instant::now());
    let (mut done, mut refused) = (0, 0);
    let left = loop {
        let turn = sender.turn(t, &outbox)?;
        done += turn.done;
        refused += turn.refused.len();
        for why in &turn.refused {
            println!("refused: {}", crate::util::esc(why));
        }
        if turn.waiting == 0 || start.elapsed() >= wait {
            break turn.waiting;
        }
        crate::interrupt::check()?;
        std::thread::sleep(Duration::from_millis(500));
    };
    println!("{done} applied, {refused} refused, {left} not answered yet");
    if refused > 0 {
        println!("what was refused is kept: see `magvault logging outbox`");
    }
    Ok(if refused > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

fn entry(outbox: &Outbox, n: &str) -> Result<Entry> {
    let found = outbox.entries()?.into_iter().find(|e| n.parse() == Ok(e.seq));
    found.ok_or_else(|| Error::new(format!("no change {n:?} in the outbox (see `magvault logging outbox`)")))
}

fn drop_one(outbox: &Outbox, e: &Entry, yes: Yes) -> Result<()> {
    if matches!(e.state, State::Done(_)) {
        bail!("change {} is on the server already", e.seq);
    }
    confirmed(yes, &format!("drop change {} ({} on {}); it is lost", e.seq, e.request.action, e.folder))?;
    outbox.drop_entry(e.seq)
}

/// A line for each change that waits or was refused.
fn lines(entries: &[Entry], said: &dyn Fn(&Entry) -> String) -> Vec<String> {
    let line = |e: &Entry| {
        let state = match &e.state {
            State::Waiting => "waiting".to_string(),
            State::Refused(why) => format!("refused: {why}"),
            State::Done(_) => return None,
        };
        Some(format!("{:<6}{}  {state}", e.seq, said(e)))
    };
    let out: Vec<String> = entries.iter().filter_map(line).collect();
    if out.is_empty() {
        return vec!["nothing waits and nothing was refused".into()];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliplog::{ClipType, Value};
    use crate::projects::Request;

    #[test]
    fn the_outbox_lists_what_waits_and_what_was_refused_with_the_reason() {
        let id = "cce28b9f-0000-4000-8000-0000000000d2";
        let e = |seq, state| Entry {
            seq,
            mag: id.into(),
            folder: "20261201_a".into(),
            state,
            request: Request::log_items(vec![id.into()], vec![Value::Type(Some(ClipType::BRoll))]).unwrap(),
        };
        let said = |e: &Entry| logging::words("2026_12_01_A", &[3], e);
        assert_eq!(lines(&[e(1, State::Done(5))], &said), ["nothing waits and nothing was refused"]);
        assert_eq!(
            lines(&[e(2, State::Waiting), e(3, State::Refused("no clip".into()))], &said),
            ["2     2026_12_01_A  clip 3: type  waiting", "3     2026_12_01_A  clip 3: type  refused: no clip"]
        );
    }
}
