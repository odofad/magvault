//! `magvault logging …` on a client (PLAN.md D41, D60): what the server's command does, on the
//! client's copy of the catalogue, its changes through the outbox; and the outbox itself.

use super::args::{confirmed, Cli, Yes};
use super::common::print_lines as print;
use super::logging::{run, Side};
use crate::client::outbox::{Entry, Outbox, Sender, State};
use crate::client::{logging, Transport};
use crate::cliplog::view::MagRow;
use crate::config::ClientConfig;
use crate::error::{Error, Result};
use crate::projects::RequestAction;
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
            print(lines(&outbox.entries()?, &|e| about(cc, &mags, e)))?;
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

/// The mag a change is about, by the name people see, and the numbers of its clips.
fn about(cc: &ClientConfig, mags: &[MagRow], e: &Entry) -> (String, Vec<i64>) {
    let Some(m) = mags.iter().find(|m| m.mag.id == e.mag) else { return (e.folder.clone(), Vec::new()) };
    let items = e.request.logging().map(|b| b.items.as_slice()).unwrap_or_default();
    // A copy that cannot be read costs the numbers, not the list.
    let Ok(open) = logging::load_clips(cc, &m.mag) else { return (m.name.clone(), Vec::new()) };
    let numbers = open.clips.iter().filter(|c| items.contains(&c.id)).map(|c| c.number).collect();
    (m.name.clone(), numbers)
}

/// What a change does, in words.
fn what(e: &Entry, clips: &[i64]) -> String {
    let body = e.request.logging().ok();
    let fields: Vec<&str> = body.iter().flat_map(|b| &b.values).map(|v| v.field().as_str()).collect();
    let what = match e.request.action {
        RequestAction::LogItems => fields.join(", "),
        RequestAction::NoteAdd => format!("note {:?}", body.map(|b| b.text.as_str()).unwrap_or_default()),
        RequestAction::ProxyFault => "report that its proxy does not play".into(),
        RequestAction::LogMag => "camera operator".into(),
        RequestAction::LogCard => "write the mag card".into(),
        RequestAction::LogComplete => "mark complete".into(),
        RequestAction::LogReopen => "open again".into(),
        RequestAction::LogRelease => "let the mag go".into(),
        other => other.to_string(),
    };
    let numbers: Vec<String> = clips.iter().map(i64::to_string).collect();
    match numbers.as_slice() {
        [] => what,
        n => format!("clip {}: {what}", n.join(", ")),
    }
}

/// A line for each change that waits or was refused.
fn lines(entries: &[Entry], about: &dyn Fn(&Entry) -> (String, Vec<i64>)) -> Vec<String> {
    let line = |e: &Entry| {
        let state = match &e.state {
            State::Waiting => "waiting".to_string(),
            State::Refused(why) => format!("refused: {why}"),
            State::Done(_) => return None,
        };
        let (mag, clips) = about(e);
        Some(format!("{:<6}{mag}  {}  {state}", e.seq, what(e, &clips)))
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
        let about = |_: &Entry| ("2026_12_01_A".to_string(), vec![3]);
        assert_eq!(lines(&[e(1, State::Done(5))], &about), ["nothing waits and nothing was refused"]);
        assert_eq!(
            lines(&[e(2, State::Waiting), e(3, State::Refused("no clip".into()))], &about),
            ["2     2026_12_01_A  clip 3: type  waiting", "3     2026_12_01_A  clip 3: type  refused: no clip"]
        );
    }
}
