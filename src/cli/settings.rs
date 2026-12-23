//! `magvault settings …` (PLAN.md "Settings module"; parity gap G10). On the server: the nine
//! `path.conf` roots, each checked, and `set`, which sends one `settings-save` request to
//! serve as Ctrl+S on the Settings screen does (admin only; serve checks again, writes
//! `path.conf` and creates what is missing). On a client: its proxy cache and server host and
//! user, saved to its own `path.conf` and logged, as its Settings screen does.

use super::args::Cli;
use crate::config::roots::{self, RootCheck};
use crate::config::{self, ClientConfig};
use crate::error::Result;
use crate::{log, projects, util};

/// A row as `show` prints it: the key, the value, and its check.
fn row(key: &str, value: &str, check: &RootCheck) -> String {
    let said = match check {
        RootCheck::Exists => "ok".to_string(),
        RootCheck::WillCreate => "created by the save".to_string(),
        RootCheck::NotSet => "not set: requests and answers stay under incoming".to_string(),
        RootCheck::Error(e) => format!("PROBLEM: {e}"),
    };
    let value = if value.is_empty() { "(not set)".to_string() } else { util::esc(value) };
    format!("{key:<16}{value:<48}  {said}")
}

/// `set <key> <value> [<key> <value>]…` as (key, value) pairs.
fn pairs(args: &[String]) -> Result<Vec<(String, String)>> {
    if args.is_empty() || !args.len().is_multiple_of(2) {
        bail!("settings set needs <key> <value> pairs (see `magvault settings`)");
    }
    let out: Vec<(String, String)> = args.chunks(2).map(|p| (p[0].clone(), p[1].trim().to_string())).collect();
    for (i, (k, _)) in out.iter().enumerate() {
        if out[..i].iter().any(|(e, _)| e == k) {
            bail!("settings set: {k} is given twice");
        }
    }
    Ok(out)
}

/// Server `magvault settings [show]` / `settings set <key> <value>…`.
pub(super) fn server_settings(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    cli.reject_unknown(&[])?;
    let pos = cli.positional.clone();
    let now = roots::read(&cfg.dir)?;
    match pos.first().map(String::as_str) {
        None | Some("show") if pos.len() <= 1 => {
            for (k, v) in &now {
                println!("{}", row(k, v, &roots::check(&cfg.dir, k, v)));
            }
            println!("Each running Magvault keeps the roots it started with: restart serve after a change.");
            Ok(())
        }
        Some("set") => {
            // The role first: a producer's check of the roots would only say what it cannot write.
            super::common::require_admin(cfg, projects::NOT_ADMIN_SETTINGS)?;
            let changes = server_changes(&cfg.dir, &now, &pairs(&pos[1..])?)?;
            let o = projects::run(cfg, &projects::Request::settings_save(changes)?, wait)?;
            println!("{}", util::esc(&o.message));
            Ok(())
        }
        Some(other) if other != "show" => bail!("unknown settings action {other:?} (show, set)"),
        _ => bail!("settings show takes no arguments"),
    }
}

/// The changed roots of `asked`, checked as the screen checks them before Ctrl+S.
fn server_changes(
    dir: &std::path::Path,
    now: &[(String, String)],
    asked: &[(String, String)],
) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for (k, v) in asked {
        let Some((_, old)) = now.iter().find(|(r, _)| r == k) else {
            bail!("{k:?} is not a path.conf root ({})", roots::ROOTS.join(", "));
        };
        if let RootCheck::Error(e) = roots::check(dir, k, v) {
            bail!("{k}: {e}; nothing was sent");
        }
        if old.trim() != v {
            out.push((k.clone(), v.clone()));
        }
    }
    if out.is_empty() {
        bail!("nothing changed: each root already has that value");
    }
    Ok(out)
}

/// Client `magvault settings [show]` / `settings set <key> <value>…`.
pub(super) fn client_settings(cc: &ClientConfig, cli: &mut Cli) -> Result<()> {
    cli.reject_unknown(&[])?;
    let pos = cli.positional.clone();
    match pos.first().map(String::as_str) {
        None | Some("show") if pos.len() <= 1 => {
            for l in client_rows(cc) {
                println!("{l}");
            }
            Ok(())
        }
        Some("set") => {
            let changes = pairs(&pos[1..])?;
            let log = log::Log::new(&cc.logs);
            match config::save_settings(cc, &changes) {
                Ok(said) => {
                    log.info("settings", &format!("path.conf saved: {}", said.join("; ")));
                    println!("saved: {}", util::esc(&said.join("; ")));
                    Ok(())
                }
                Err(e) => {
                    log.warn("settings", &format!("path.conf not saved: {}", e.msg()));
                    Err(e)
                }
            }
        }
        Some(other) if other != "show" => bail!("unknown settings action {other:?} (show, set)"),
        _ => bail!("settings show takes no arguments"),
    }
}

/// The client's rows: its proxy cache, then (over SSH) the server host and user.
fn client_rows(cc: &ClientConfig) -> Vec<String> {
    let (cache, ssh) = config::editable(cc);
    let mut out = vec![row(config::PROXY_CACHE, &cache, &roots::check(&cc.dir, config::PROXY_CACHE, &cache))];
    match ssh {
        Some((host, user)) => {
            out.push(row(config::SERVER_HOST, &host, &config::check_host(&host)));
            out.push(row(config::SERVER_USER, &user, &config::check_user(&user)));
        }
        None => out.push("server is on this machine (no host or user to set)".into()),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn set_takes_pairs_once_each() {
        assert_eq!(pairs(&s(&["mags", " /a "])).unwrap(), [("mags".to_string(), "/a".to_string())]);
        assert!(pairs(&s(&[])).is_err() && pairs(&s(&["mags"])).is_err());
        assert!(pairs(&s(&["mags", "/a", "mags", "/b"])).is_err(), "twice");
    }

    #[test]
    fn the_server_sends_only_changed_roots_and_refuses_a_bad_one() {
        let srv = crate::testkit::server("cli-settings");
        let dir = srv.cfg.dir.clone();
        let now = roots::read(&dir).unwrap();
        let (k, v) = now[0].clone();
        assert!(server_changes(&dir, &now, &[(k.clone(), v.trim().into())]).is_err(), "nothing changed");
        let new = srv.root.join("elsewhere").display().to_string();
        assert_eq!(server_changes(&dir, &now, &[(k.clone(), new.clone())]).unwrap(), [(k.clone(), new)]);
        assert!(server_changes(&dir, &now, &[("events".into(), "/x".into())]).is_err(), "not a root");
        assert!(server_changes(&dir, &now, &[(k, String::new())]).is_err(), "a path is required");
        let shown = row("mags", "", &RootCheck::Error("a path is required".into()));
        assert!(shown.contains("(not set)") && shown.ends_with("PROBLEM: a path is required"), "{shown}");
        let _ = std::fs::remove_dir_all(&srv.root);
    }

    #[test]
    fn a_client_shows_its_settings_and_saves_and_logs_a_change() {
        let dir = crate::testkit::scratch("cli-settings-client").join("config");
        std::fs::create_dir_all(&dir).unwrap();
        let conf = "format: magvault-client-path/1\nmode: client\nstaging: ../staging\nlogs: ../logs\ncameras: cameras\nserver_host: courage\n";
        std::fs::write(dir.join("path.conf"), conf).unwrap();
        let cc = config::load_client(&dir).unwrap();
        let rows = client_rows(&cc).join("\n");
        assert!(rows.starts_with("proxy_cache "), "{rows}");
        let mut cli =
            super::super::args::parse_args(s(&["settings", "set", "server_host", "elever"]).into_iter()).unwrap();
        client_settings(&cc, &mut cli).unwrap();
        assert!(crate::testkit::log_text(&cc.logs).contains("INFO   settings  path.conf saved: server_host: "));
        let mut cli =
            super::super::args::parse_args(s(&["settings", "set", "server_host", "bad host"]).into_iter()).unwrap();
        assert!(client_settings(&cc, &mut cli).is_err());
        assert!(crate::testkit::log_text(&cc.logs).contains("WARN   settings  path.conf not saved: server_host: "));
        let _ = std::fs::remove_dir_all(cc.dir.parent().unwrap());
    }
}
