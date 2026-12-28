//! Job cards from client producer keys (PLAN.md "Producer key", "Job card (client)"): which
//! keys are producer keys, the list the gate reads, serve's pass over the Job card requests,
//! and the gate's side (queue one, wait for serve's answer).

use super::request::{parse_outcome, Outcome, Request};
use crate::cardinfo::Requirements;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::layout::ClientRequests;
use crate::log::Log;
use std::path::Path;
use std::time::Duration;

/// The client log line for a Job card change, the same from the CLI and the TUI:
/// `Job card of <project>: <serve's message>` or `Job card of <project> not changed: <why>`.
/// A log line is a contract (rulebook §9), so it lives here, not in either front end.
pub fn log_line(label: &str, r: std::result::Result<&str, &str>) -> String {
    match r {
        Ok(m) => format!("Job card of {label}: {m}"),
        Err(e) => format!("Job card of {label} not changed: {e}"),
    }
}

/// The labels of the producers' computers (PLAN.md "Producer key"), read fresh each time: the
/// keys whose person is a producer on this server (D72), and among the keys of before those
/// that `producer_keys: <label>, <label>` in magvault.conf names.
///
/// # Errors
/// magvault.conf, the keys or the groups are there but cannot be read: not "no producer keys",
/// which would turn every producer into an operator without a word.
pub fn producer_keys(cfg: &Config) -> Result<Vec<String>> {
    let named = crate::config::read_settings(&cfg.dir)?.producer_keys;
    let keys: Vec<_> = crate::keys::read(&cfg.dir)?.into_iter().filter_map(|k| Some((k.label, k.account?))).collect();
    if keys.is_empty() {
        return Ok(named);
    }
    Ok(producers_labels(named, keys, &crate::access::producers()?))
}

/// `named` in the settings, and `keys` as label and account: of these the account decides,
/// whatever the settings say of such a label.
fn producers_labels(named: Vec<String>, keys: Vec<(String, String)>, producers: &[String]) -> Vec<String> {
    let mut labels: Vec<String> = named.into_iter().filter(|l| keys.iter().all(|(label, _)| label != l)).collect();
    labels.extend(keys.into_iter().filter(|(_, who)| producers.contains(who)).map(|(label, _)| label));
    labels
}

/// The producer key labels for the gate (`role`, `jobcard`): `<results>/producers.txt`.
pub fn export_producers(cfg: &Config, results: &Path) -> Result<()> {
    let text = crate::published::render_producers(&producer_keys(cfg)?);
    crate::textfile::publish(results, crate::layout::List::Producers.file_name(), &text)
}

/// serve: the Job card requests clients sent through the gate (PLAN.md "Producer key",
/// "Job card"), each client key's in order (the one spool pass, `spool.rs`). Only
/// `requirements`, only from a producer key; logged with the key's label. The answer goes
/// to the key's folder in `results`, where the gate waits for it.
pub fn apply_jobcards(cfg: &Config, db: &Db, log: &Log, requests: &ClientRequests, results: &Path) -> usize {
    use super::spool::{apply_clients, Held};
    apply_clients(cfg, db, log, (requests, results), &mut Held::default())
}

/// Gate side: queue a Job card request for this client and wait for serve's answer.
pub fn gate_jobcard(
    requests: &ClientRequests,
    results: &Path,
    client: &str,
    project: &str,
    req: Requirements,
    timeout: Duration,
) -> Result<Outcome> {
    gate_request(requests, results, client, Request::requirements(project, req)?, timeout)
}

/// Gate side: queue a client's request in its own folder, with the folder's next sequence
/// number (D2), and wait for serve's answer.
///
/// # Errors
/// The request cannot be written, or serve does not answer in time (it stays queued).
fn gate_request(
    requests: &ClientRequests,
    results: &Path,
    client: &str,
    mut r: Request,
    timeout: Duration,
) -> Result<Outcome> {
    let end = std::time::Instant::now() + timeout;
    let dir = requests.folder(client);
    match requests {
        // Only serve may make it (`inbox/` is closed to the gate): within a pass of the
        // key's first connection.
        ClientRequests::Inbox(_) => {
            while !dir.is_dir() {
                if std::time::Instant::now() > end {
                    crate::bail!("the server has no inbox for the key {client} yet; nothing was sent");
                }
                std::thread::sleep(POLL);
            }
        }
        ClientRequests::Spool(_) => {
            std::fs::create_dir_all(&dir).map_err(|e| Error::new(format!("cannot create {}: {e}", dir.display())))?
        }
    }
    r.seq = Some(super::request::next_request_seq(&dir)?);
    queue_and_wait(&dir, &results.join(client).join(requests.answer_name(&r.id)), &r, end)
}

/// Gate side: write `r` into `dir` and wait for serve's answer, the file `out`.
///
/// # Errors
/// The request cannot be written, or serve does not answer by `end` (it stays queued).
pub fn queue_and_wait(dir: &Path, out: &Path, r: &Request, end: std::time::Instant) -> Result<Outcome> {
    let tmp = dir.join(format!("{}.tmp", r.id));
    std::fs::write(&tmp, r.render()).map_err(|e| Error::new(format!("cannot write the request: {e}")))?;
    std::fs::rename(&tmp, dir.join(format!("{}.req", r.id)))
        .map_err(|e| Error::new(format!("cannot queue the request: {e}")))?;
    loop {
        if let Ok(t) = std::fs::read_to_string(out) {
            return Ok(parse_outcome(&t));
        }
        if std::time::Instant::now() > end {
            crate::bail!("no answer from serve in time; the request stays queued");
        }
        std::thread::sleep(POLL);
    }
}

/// How often the gate looks for serve's answer.
const POLL: Duration = Duration::from_millis(200);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn producer_keys_are_the_labels_of_every_producer_keys_line_read_fresh_and_checked() {
        let s = crate::testkit::server("jobcard-keys");
        assert!(producer_keys(&s.cfg).unwrap().is_empty(), "none by default");
        let conf = s.cfg.dir.join("magvault.conf");
        let text = std::fs::read_to_string(&conf).unwrap();
        std::fs::write(&conf, format!("{text}producer_keys: dit-a,  dit-b\nproducer_keys: dit-c\n")).unwrap();
        assert_eq!(producer_keys(&s.cfg).unwrap(), ["dit-a", "dit-b", "dit-c"], "no restart needed");
        // D50: a label that is not one is an error naming the line, not dropped without a word.
        std::fs::write(&conf, format!("{text}producer_keys: dit-a, Not Valid\n")).unwrap();
        let e = producer_keys(&s.cfg).unwrap_err();
        assert!(e.msg().contains("producer_keys must list client key labels"), "{}", e.msg());
        // There but unreadable (a folder in its place: the tests may run as root): an error,
        // never "no producer keys".
        std::fs::remove_file(&conf).unwrap();
        std::fs::create_dir(&conf).unwrap();
        assert!(producer_keys(&s.cfg).unwrap_err().msg().contains("cannot read"));
    }

    #[test]
    fn a_persons_computer_is_a_producers_by_their_account_and_not_by_the_settings() {
        let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let keys = [("ws", "mg_thabo"), ("cart", "mg_sipho")].map(|(l, a)| (l.to_string(), a.to_string())).to_vec();
        let labels = producers_labels(own(&["dit-a", "cart"]), keys, &own(&["mg_thabo"]));
        assert_eq!(labels, ["dit-a", "ws"], "the settings name a key of before, and one whose person is none");
    }

    #[test]
    fn producers_list_roundtrip_with_and_without_a_version_line() {
        use crate::published::{parse_producers, PRODUCERS_FORMAT};
        let s = crate::testkit::server("jobcard-producers");
        let conf = s.cfg.dir.join("magvault.conf");
        let text = std::fs::read_to_string(&conf).unwrap();
        std::fs::write(&conf, format!("{text}producer_keys: dit-a, dit-b\n")).unwrap();
        let results = s.root.join("results");
        std::fs::create_dir_all(&results).unwrap();
        export_producers(&s.cfg, &results).unwrap();
        let with = std::fs::read_to_string(results.join(crate::layout::List::Producers.file_name())).unwrap();
        let now = with.strip_prefix(&crate::textfile::version_line(PRODUCERS_FORMAT)).unwrap().to_string();
        assert_eq!(parse_producers(&now), ["dit-a", "dit-b"]);
        assert_eq!(parse_producers(&with), parse_producers(&now));
        assert!(parse_producers(&format!("format: magvault-producers/2\n{now}")).is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
