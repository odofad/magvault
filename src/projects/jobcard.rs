//! Job cards from client producer keys (PLAN.md "Producer key", "Job card (client)"): which
//! keys are producer keys, the list the gate reads, serve's pass over the Job card requests,
//! and the gate's side (queue one, wait for serve's answer).

use super::request::{parse_outcome, Outcome, Request};
use crate::cardinfo::Requirements;
use crate::config::Config;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::log::Log;
use crate::textfile::parse_config;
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

/// Gate keys marked as producer keys (PLAN.md "Producer key"): the server setting
/// `producer_keys: <label>, <label>` in magvault.conf, read fresh each time (no restart).
/// The Key module does not keep this flag (yet); the audit of 2026-12-19 (C16) asks for one
/// typed reading of magvault.conf.
pub fn producer_keys(cfg: &Config) -> Vec<String> {
    let text = std::fs::read_to_string(cfg.dir.join("magvault.conf")).unwrap_or_default();
    parse_config(&text)
        .into_iter()
        .filter(|(k, _)| k == "producer_keys")
        .flat_map(|(_, v)| crate::textfile::split_list(&v))
        .filter(|l| crate::gate::valid_client(l))
        .collect()
}

/// The version line (rulebook §17) of `producers.txt`, its first line. Readers also accept
/// the file without it (written before Wave 6).
pub const PRODUCERS_FORMAT: &str = "magvault-producers/1";

/// The labels in `producers.txt`, one per line. A list in another format version has none.
pub fn parse_producers(text: &str) -> Vec<String> {
    let Ok(text) = crate::textfile::versioned(text, PRODUCERS_FORMAT) else { return Vec::new() };
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// The producer key labels for the gate (`role`, `jobcard`): `<results>/producers.txt`.
pub fn export_producers(cfg: &Config, results: &Path) -> Result<()> {
    let text: String = std::iter::once(crate::textfile::version_line(PRODUCERS_FORMAT))
        .chain(producer_keys(cfg).iter().map(|l| format!("{l}\n")))
        .collect();
    crate::textfile::publish(results, crate::layout::List::Producers.file_name(), &text)
}

/// serve: the Job card requests clients sent through the gate (PLAN.md "Producer key",
/// "Job card"), each client key's in order (the one spool pass, `spool.rs`). Only
/// `requirements`, only from a producer key; logged with the key's label. The answer goes
/// to `<results>/<label>/jobcard-<id>.result`, where the gate waits for it.
pub fn apply_jobcards(cfg: &Config, db: &Db, log: &Log, spool: &Path, results: &Path) -> usize {
    use super::spool::{apply_clients, Held, Queue};
    apply_clients(cfg, db, log, (spool, results), Queue::JobCard, &mut Held::default())
}

/// Gate side: queue a Job card request for this client and wait for serve's answer.
pub fn gate_jobcard(
    spool_mine: &Path,
    results: &Path,
    client: &str,
    project: &str,
    req: Requirements,
    timeout: Duration,
) -> Result<Outcome> {
    let r = Request::requirements(project, req)?;
    gate_request(spool_mine, results, client, r, crate::layout::JOBCARD, timeout)
}

/// Gate side: queue a client's request in its folder `sub` (`jobcard`, `library`), with the
/// folder's next sequence number (D2), and wait for serve's answer
/// (`<results>/<client>/<sub>-<id>.result`).
///
/// # Errors
/// The request cannot be written, or serve does not answer in time (it stays queued).
pub fn gate_request(
    spool_mine: &Path,
    results: &Path,
    client: &str,
    mut r: Request,
    sub: &str,
    timeout: Duration,
) -> Result<Outcome> {
    let dir = spool_mine.join(sub);
    std::fs::create_dir_all(&dir).map_err(|e| Error::new(format!("cannot create {}: {e}", dir.display())))?;
    r.seq = Some(super::request::next_seq(&dir)?);
    let tmp = dir.join(format!("{}.tmp", r.id));
    std::fs::write(&tmp, r.render()).map_err(|e| Error::new(format!("cannot write the request: {e}")))?;
    std::fs::rename(&tmp, dir.join(format!("{}.req", r.id)))
        .map_err(|e| Error::new(format!("cannot queue the request: {e}")))?;
    let out = results.join(client).join(format!("{sub}-{}.result", r.id));
    let end = std::time::Instant::now() + timeout;
    loop {
        if let Ok(t) = std::fs::read_to_string(&out) {
            return Ok(parse_outcome(&t));
        }
        if std::time::Instant::now() > end {
            crate::bail!("no answer from serve within {} s; the request stays queued", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn producer_keys_are_the_valid_labels_of_every_producer_keys_line_read_fresh() {
        let s = crate::testkit::server("jobcard-keys");
        assert!(producer_keys(&s.cfg).is_empty(), "none by default");
        let conf = s.cfg.dir.join("magvault.conf");
        let text = std::fs::read_to_string(&conf).unwrap();
        std::fs::write(&conf, format!("{text}producer_keys: dit-a,  dit-b ,Not Valid\nproducer_keys: dit-c\n"))
            .unwrap();
        assert_eq!(producer_keys(&s.cfg), ["dit-a", "dit-b", "dit-c"], "no restart needed");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn producers_list_roundtrip_with_and_without_a_version_line() {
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
