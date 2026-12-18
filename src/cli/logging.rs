//! `magvault logging …` on the server (PLAN.md "Logging module"; parity gap G7): the mags
//! with their logged counts, a mag's clips with their logging, and the Logging screen's
//! requests to serve: a clip's fields (`log-clip`, then `log-card` so the mag card has
//! them), complete, open again and revert. The screen's checks and questions; serve applies and
//! logs. Any account that may send requests may log.
//!
//! Phase 8 extends this with the screen (D9 fields and clip names, D10 setup): the fields
//! come from `cliplog::FIELD_NAMES`, and `logging picks|species|values` (D10a) are added
//! here.

use super::args::{confirmed, Cli, Yes};
use crate::cliplog::{self, ClipLog};
use crate::error::{Error, Result};
use crate::projects::{Request, RequestAction};
use crate::tui::server::logging::{load, load_clips, ClipRow, MagRow};
use crate::*;
use std::time::Duration;

/// Server `magvault logging …`.
pub(super) fn server_logging(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let wait = cli.wait()?;
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    let args = &pos[pos.len().min(1)..];
    let data = load(cfg);
    if let Some(e) = &data.error {
        bail!("{e}");
    }
    let reqs = match (sub, args) {
        ("list", []) => return print(list_lines(&data.mags)),
        ("show", [m]) => {
            let m = mag(&data.mags, m)?;
            return print(show_lines(m, &load_clips(cfg, &m.mag.id)?));
        }
        ("set", [m, clip, fields @ ..]) if !fields.is_empty() => {
            let m = mag(&data.mags, m)?;
            set_requests(m, &load_clips(cfg, &m.mag.id)?, clip, fields)?
        }
        ("complete", [m]) => {
            let m = mag(&data.mags, m)?;
            complete_requests(m, yes)?
        }
        ("open", [m]) => {
            let m = mag(&data.mags, m)?;
            if !m.mag.complete {
                bail!("the logging of {} is not marked complete", m.mag.folder);
            }
            confirmed(yes, &format!("open the logging of {} again", m.mag.folder))?;
            vec![mag_request(RequestAction::LogReopen, &m.mag.id)?]
        }
        ("revert", [m]) => {
            let m = mag(&data.mags, m)?;
            let what = format!(
                "revert the logging of {} to the last backup of its mag card (every clip gets that card's logging; a second revert undoes it)",
                m.mag.folder
            );
            confirmed(yes, &what)?;
            vec![mag_request(RequestAction::LogRevert, &m.mag.id)?]
        }
        ("list" | "show" | "set" | "complete" | "open" | "revert", _) => {
            bail!("logging {sub}: wrong arguments (see `magvault logging --help`)")
        }
        (other, _) => bail!("unknown logging action {other:?} (list, show, set, complete, open, revert)"),
    };
    send(cfg, &reqs, wait)
}

fn print(lines: Vec<String>) -> Result<()> {
    for l in lines {
        println!("{}", util::esc(&l));
    }
    Ok(())
}

/// Each request in order (serve applies them in the order sent, D2); the first refusal stops.
fn send(cfg: &config::Config, reqs: &[Request], wait: Duration) -> Result<()> {
    for r in reqs {
        let o = projects::run(cfg, r, wait)?;
        println!("{}", util::esc(&o.message));
    }
    Ok(())
}

/// A mag by its folder or UUID.
fn mag<'a>(mags: &'a [MagRow], key: &str) -> Result<&'a MagRow> {
    let key = key.trim_end_matches('/');
    mags.iter()
        .find(|m| m.mag.folder == key || m.mag.id == key)
        .ok_or_else(|| Error::new(format!("no mag {:?} to log (see `magvault logging`)", util::esc(key))))
}

fn mag_request(action: RequestAction, id: &str) -> Result<Request> {
    let mut r = Request::new(action)?;
    r.mag = id.to_string();
    Ok(r)
}

/// The mag list: folder, project, logged / clips, complete.
fn list_lines(mags: &[MagRow]) -> Vec<String> {
    let mut out = vec![format!("{:<46}{:<26}{:<10}complete", "mag", "project", "logged")];
    for m in mags {
        let done = if m.mag.complete { "yes" } else { "" };
        let project = util::esc(&crate::tui::widgets::cut(&m.project, 25));
        out.push(format!("{:<46}{project:<26}{:<10}{done}", m.mag.folder, format!("{}/{}", m.mag.logged, m.mag.clips)));
    }
    if mags.is_empty() {
        out.push("no mags to log yet".into());
    }
    out
}

/// A mag's clips: path, media line, proxy, then each logging field that is set.
fn show_lines(m: &MagRow, clips: &[ClipRow]) -> Vec<String> {
    let mut out = vec![
        format!("mag      {}", m.mag.folder),
        format!("project  {}", util::esc(&m.project)),
        format!(
            "logged   {} of {} clips{}",
            m.mag.logged,
            m.mag.clips,
            if m.mag.complete { " · complete" } else { "" }
        ),
    ];
    for c in clips {
        out.push(String::new());
        out.push(format!("{}  ({} · proxy {})", util::esc(&c.rel), c.info, c.proxy));
        let row = c.saved.to_row(&c.rel);
        let values = [
            &row.description,
            &row.technical_note,
            &row.rating,
            &row.slow_motion,
            &row.shot_type,
            &row.tags,
            &row.camera_operator,
            &row.director_producer,
        ];
        for (name, v) in cliplog::FIELD_NAMES.iter().zip(values) {
            let shown = if *name == "slow_motion" {
                if v == "1" {
                    "yes"
                } else {
                    ""
                }
            } else {
                v.as_str()
            };
            if !shown.is_empty() {
                out.push(format!("  {name:<18}{}", util::esc(shown)));
            }
        }
    }
    out
}

/// `set`: the clip's whole logging with the named fields changed, checked as serve checks
/// it; then the mag card written (the screen does it on leaving the clip).
fn set_requests(m: &MagRow, clips: &[ClipRow], clip: &str, fields: &[String]) -> Result<Vec<Request>> {
    let c = clips
        .iter()
        .find(|c| c.rel == clip || c.id == clip)
        .ok_or_else(|| Error::new(format!("no clip {:?} in {} (see `logging show`)", util::esc(clip), m.mag.folder)))?;
    let mut row = c.saved.to_row(&c.rel);
    for f in fields {
        let (name, value) =
            f.split_once('=').ok_or_else(|| Error::new(format!("{:?}: give <field>=<value>", util::esc(f))))?;
        cliplog::set_field(&mut row, name.trim(), value).map_err(Error::new)?;
    }
    let log = ClipLog::from_row(&row).map_err(Error::new)?;
    let mut r = Request::new(RequestAction::LogClip)?;
    (r.clip, r.log) = (c.id.clone(), log);
    Ok(vec![r, mag_request(RequestAction::LogCard, &m.mag.id)?])
}

/// `complete`: asks when some clips are not logged, as the screen does.
fn complete_requests(m: &MagRow, yes: Yes) -> Result<Vec<Request>> {
    if m.mag.complete {
        bail!("the logging of {} is marked complete already (`logging open` opens it again)", m.mag.folder);
    }
    if m.mag.logged < m.mag.clips {
        let what = format!(
            "mark the logging of {} complete with {} of {} clips logged (the unlogged clips stay as they are)",
            m.mag.folder, m.mag.logged, m.mag.clips
        );
        confirmed(yes, &what)?;
    }
    Ok(vec![mag_request(RequestAction::LogComplete, &m.mag.id)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mag::store::{LogMag, ProxyStatus};

    fn row(logged: i64, complete: bool) -> MagRow {
        MagRow {
            mag: LogMag {
                id: "cce28b9f-0000-4000-8000-0000000000b1".into(),
                folder: "20261201_a".into(),
                project_id: "p".into(),
                logged,
                clips: 2,
                complete,
            },
            project: "Bamba".into(),
        }
    }

    fn clips() -> Vec<ClipRow> {
        vec![ClipRow {
            id: "cce28b9f-0000-4000-8000-0000000000c1".into(),
            rel: "A/C1.MP4".into(),
            proxy: ProxyStatus::Ready,
            info: "1920x1080 · 25 fps · 0:41".into(),
            saved: ClipLog { description: "sunset".into(), ..ClipLog::default() },
        }]
    }

    #[test]
    fn set_sends_the_whole_logging_then_the_card() {
        let m = row(1, false);
        let f = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let r = set_requests(&m, &clips(), "A/C1.MP4", &f(&["rating=4", "tags=crowd; dusk"])).unwrap();
        assert_eq!((r[0].action, r[1].action), (RequestAction::LogClip, RequestAction::LogCard));
        assert_eq!((r[0].log.description.as_str(), r[0].log.rating, r[0].log.tags.len()), ("sunset", Some(4), 2));
        assert!(set_requests(&m, &clips(), "A/C9.MP4", &f(&["rating=4"])).unwrap_err().msg().contains("no clip"));
        assert!(set_requests(&m, &clips(), "A/C1.MP4", &f(&["rating"])).is_err());
        assert!(set_requests(&m, &clips(), "A/C1.MP4", &f(&["rating=7"])).is_err());
    }

    #[test]
    fn complete_asks_when_clips_are_unlogged_and_the_views_read() {
        assert!(complete_requests(&row(1, false), Yes::Missing).unwrap_err().msg().contains("1 of 2 clips logged"));
        assert_eq!(complete_requests(&row(1, false), Yes::Given).unwrap()[0].action, RequestAction::LogComplete);
        assert!(complete_requests(&row(2, false), Yes::Missing).is_ok(), "all logged: no question");
        assert!(complete_requests(&row(2, true), Yes::Given).is_err());
        let l = list_lines(&[row(1, true)]);
        assert!(
            l[1].starts_with("20261201_a") && l[1].contains("Bamba") && l[1].contains("1/2") && l[1].ends_with("yes")
        );
        let s = show_lines(&row(1, false), &clips()).join("\n");
        assert!(
            s.contains("A/C1.MP4  (1920x1080 · 25 fps · 0:41 · proxy ready)")
                && s.contains("  description       sunset"),
            "{s}"
        );
        assert!(mag(&[row(1, false)], "20261201_a/").is_ok() && mag(&[row(1, false)], "x").is_err());
    }
}
