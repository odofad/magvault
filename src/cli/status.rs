//! `magvault status`: what the dashboards show, as text (rulebook §20, parity gaps G1 and
//! G3). On a client: the server (gate reachable, committer up or down), this key's role and
//! the mags that wait for the server. On the server: serve, the project counts and the
//! encoder queue. Read-only.

use crate::client::{ServerStatus, Transport};
use crate::error::Result;
use crate::{client, config, db, encoder, gate, projects};
use std::path::PathBuf;

/// This key's role: the server's fresh answer, the last known one, or none.
enum Role {
    Answered(gate::Role),
    LastKnown(gate::Role),
    Unknown,
}

/// The encoder queue as the server dashboard shows it.
struct Queue {
    paused: bool,
    /// The running job: its mag and progress.
    running: Vec<String>,
}

/// The server's state as the client dashboard shows it.
enum Server {
    NotConfigured,
    Ready(String),
    CommitterDown(String, String),
    Offline(String, String),
}

/// `magvault status` on a client.
pub(super) fn client_status(cc: &config::ClientConfig, scan_roots: &[PathBuf]) -> Result<()> {
    let t = Transport::new(cc);
    let server = match &t {
        None => Server::NotConfigured,
        Some(t) => match t.ping() {
            Ok(ServerStatus::Ready) => Server::Ready(t.describe()),
            Ok(ServerStatus::CommitterDown(why)) => Server::CommitterDown(t.describe(), why),
            Err(e) => Server::Offline(t.describe(), e.msg().lines().next().unwrap_or("").to_string()),
        },
    };
    let online = matches!(server, Server::Ready(_) | Server::CommitterDown(..));
    let role = match (client::role(cc, if online { t.as_ref() } else { None }), online) {
        (Some(p), true) => Role::Answered(p),
        (Some(p), false) => Role::LastKnown(p),
        (None, _) => Role::Unknown,
    };
    let staging = client::staging::pending(&cc.staging).len();
    let sets: Vec<(String, usize)> = crate::client::field_sets(cc, scan_roots)
        .into_iter()
        .map(|s| (s.label.clone(), s.pending().len()))
        .filter(|(_, n)| *n > 0)
        .collect();
    for line in client_lines(&server, &role, staging, &sets) {
        println!("{line}");
    }
    // A fresh client often has none.
    for missing in crate::probe::missing_tools(None) {
        println!("missing  {missing}");
    }
    Ok(())
}

fn client_lines(server: &Server, role: &Role, staging: usize, sets: &[(String, usize)]) -> Vec<String> {
    let server = match server {
        Server::NotConfigured => "no server configured (mags stay local)".to_string(),
        Server::Ready(host) => format!("ready ({host}): uploads are verified and committed"),
        Server::CommitterDown(host, why) => {
            format!("{} ({host}): the server answers but does not commit; {why}", client::COMMITTER_DOWN)
        }
        Server::Offline(host, why) => format!("offline ({host}): mags wait locally; {why}"),
    };
    let key = |role: gate::Role| match role {
        gate::Role::Admin => "administrator: may open the server's screens, and change the Job card",
        gate::Role::Producer => "producer key: may change the Job card",
        gate::Role::Operator => "operator key: the Job card is read-only",
    };
    let role = match role {
        Role::Answered(p) => key(*p).to_string(),
        Role::LastKnown(p) => format!("{} (last known)", key(*p)),
        Role::Unknown => "unknown (the server has not answered yet)".to_string(),
    };
    let total = staging + sets.iter().map(|(_, n)| n).sum::<usize>();
    let mut wait: Vec<String> = Vec::new();
    if staging > 0 {
        wait.push(format!("{staging} in local staging"));
    }
    wait.extend(sets.iter().map(|(label, n)| format!("{n} on field set {label}")));
    let pending = match total {
        0 => "none: every mag is on the server".to_string(),
        n => format!("{mags}, waiting for the server: {}", wait.join(", "), mags = crate::util::count(n, "mag")),
    };
    vec![format!("server   {server}"), format!("role     {role}"), format!("pending  {pending}")]
}

/// `magvault status` on the server.
pub(super) fn server_status(cfg: &config::Config) -> Result<()> {
    let serve = gate::serve_state(&crate::layout::PRODUCER_ANSWERS.at(cfg));
    let db = db::Db::open_readonly(&cfg.paths.db_file())?;
    let list = projects::store::list(&db)?;
    let counts = projects::Counts::of(&list, encoder::queue::count_queued(&db)?);
    let mut jobs = encoder::queue::jobs(&db, 0)?;
    encoder::name_jobs(cfg, &db, &mut jobs)?;
    let running: Vec<String> = jobs
        .into_iter()
        .filter(|j| j.status == encoder::queue::JobStatus::Running)
        .map(|j| format!("{} {}%", j.name, j.progress))
        .collect();
    for line in server_lines(&serve, &counts, &Queue { paused: encoder::paused(&db)?, running }) {
        println!("{line}");
    }
    Ok(())
}

/// `magvault status --check` (PLAN.md D34): the health file's problem lines. Exit 0 when
/// all is well, 1 with problems (serve not running included), 2 when the file cannot be read.
pub(super) fn server_check() -> std::process::ExitCode {
    match crate::health::read(&crate::health::path(), crate::time::now_secs()) {
        crate::health::Check::Ok => {
            println!("ok");
            std::process::ExitCode::SUCCESS
        }
        crate::health::Check::Problems(lines) => {
            for l in lines {
                println!("problem: {}", crate::util::esc(&l));
            }
            std::process::ExitCode::from(1)
        }
        crate::health::Check::Unreadable(why) => {
            println!("health file unreadable: {}", crate::util::esc(&why));
            std::process::ExitCode::from(2)
        }
    }
}

fn server_lines(serve: &gate::ServeState, c: &projects::Counts, q: &Queue) -> Vec<String> {
    let mut l = vec![
        format!("serve     {serve}"),
        format!("projects  {} open · {} from the field · {} closed", c.open_real, c.temps, c.closed),
    ];
    if c.temps > 0 {
        l.push(format!(
            "waiting   {mags} in projects from the field, for a producer to merge or approve them",
            mags = crate::util::count(c.temp_mags, "mag")
        ));
    }
    l.push(format!(
        "encoder   {jobs} queued{}{}",
        if q.paused { " · PAUSED" } else { "" },
        if q.running.is_empty() { String::new() } else { format!(" · running {}", q.running.join(", ")) },
        jobs = crate::util::count(c.queued_jobs, "job")
    ));
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_says_the_server_this_keys_role_and_what_waits() {
        let up = Server::Ready("magvaultclient@archive".into());
        assert_eq!(
            client_lines(&up, &Role::Answered(gate::Role::Producer), 1, &[("FIELD-A".into(), 2)]),
            [
                "server   ready (magvaultclient@archive): uploads are verified and committed",
                "role     producer key: may change the Job card",
                "pending  3 mags, waiting for the server: 1 in local staging, 2 on field set FIELD-A",
            ]
        );
        let down = Server::CommitterDown("magvaultclient@archive".into(), "serve down: not running".into());
        let l = client_lines(&down, &Role::Answered(gate::Role::Operator), 0, &[]);
        assert_eq!(l[0], "server   server up, committer down (magvaultclient@archive): the server answers but does not commit; serve down: not running");
        assert_eq!(
            l[1..],
            ["role     operator key: the Job card is read-only", "pending  none: every mag is on the server"]
        );
        let off = Server::Offline("magvaultclient@archive".into(), "ssh: connection refused".into());
        let l = client_lines(&off, &Role::LastKnown(gate::Role::Producer), 0, &[]);
        assert_eq!(l[0], "server   offline (magvaultclient@archive): mags wait locally; ssh: connection refused");
        assert_eq!(l[1], "role     producer key: may change the Job card (last known)");
        let l = client_lines(&Server::NotConfigured, &Role::Unknown, 0, &[]);
        assert_eq!(
            l[..2],
            ["server   no server configured (mags stay local)", "role     unknown (the server has not answered yet)"]
        );
    }

    #[test]
    fn the_server_says_serve_the_projects_and_the_queue() {
        let c = projects::Counts { open_real: 2, temps: 1, temp_mags: 3, closed: 4, queued_jobs: 5 };
        assert_eq!(
            server_lines(&gate::ServeState::Alive, &c, &Queue { paused: true, running: vec!["20261201_a 40%".into()] }),
            [
                "serve     serve alive",
                "projects  2 open · 1 from the field · 4 closed",
                "waiting   3 mags in projects from the field, for a producer to merge or approve them",
                "encoder   5 jobs queued · PAUSED · running 20261201_a 40%",
            ]
        );
        let quiet = projects::Counts::default();
        assert_eq!(
            server_lines(
                &gate::ServeState::Down("not running".into()),
                &quiet,
                &Queue { paused: false, running: Vec::new() }
            )[1..],
            ["projects  0 open · 0 from the field · 0 closed", "encoder   0 jobs queued",]
        );
    }
}
