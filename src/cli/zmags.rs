//! `magvault zmags …` on the server (PLAN.md "Zmag manager"; parity gap G13): what the Zmag
//! manager shows (each zmag with its copies, the online mags with theirs, the copies and
//! pulls under way, the recycle bin) and its requests to serve (copy, evict, back online,
//! clear, forget, auto-backup), each checked first as the screen checks it. The root actions
//! (import, eject, scrub, …) are in `zmags_root`. Admin only: serve refuses another account.

use super::args::Cli;
use crate::error::{Error, Result};
use crate::mag::store::MagSize;
use crate::projects::{Request, RequestAction};
use crate::tui::server::zmag::data::{self, Place, Tab, ZData};
use crate::zmag::store::{CopyJobStatus, PlacementStatus};
use crate::*;

/// Server `magvault zmags …`.
pub(super) fn server_zmags(cfg: &config::Config, cli: &mut Cli) -> Result<()> {
    let pos = cli.positional.clone();
    let sub = pos.first().map(String::as_str).unwrap_or("list");
    if super::zmags_root::is_root_action(sub) {
        return super::zmags_root::run(cfg, cli, &pos);
    }
    let args = &pos[pos.len().min(1)..];
    let project = cli.take("--project");
    if project.is_some() && sub != "mags" {
        bail!("--project is for `zmags mags`");
    }
    let wait = cli.wait()?;
    let yes = if cli.flag(&["--yes", "-y"]) { Yes::Given } else { Yes::Missing };
    cli.reject_unknown(&["--yes", "-y"])?;
    let d = data::load(cfg);
    if let Some(e) = &d.error {
        eprintln!("WARNING: {}", util::esc(e));
    }
    let lines = match (sub, args) {
        ("list", []) => list_lines(&d),
        ("mags", []) => mag_lines(&d, project.as_deref()),
        ("show", [z]) => show_lines(&d, tab(&d, z)?),
        ("bin", []) => bin_lines(&d),
        _ => return send(cfg, &requests(&d, sub, args, yes)?, wait),
    };
    print(lines)
}

/// The requests of a changing action, each checked first.
fn requests(d: &ZData, sub: &str, args: &[String], yes: Yes) -> Result<Vec<Request>> {
    let each = |action, ms: &[String]| -> Result<Vec<Request>> {
        ms.iter().map(|m| mag_request(action, &bin_mag(d, m)?.id)).collect()
    };
    Ok(match (sub, args) {
        ("copy", [m, z]) => vec![copy_request(d, m, z)?],
        ("evict", [m]) => vec![evict_request(d, m)?],
        ("unevict", ms) if !ms.is_empty() => each(RequestAction::MagUnevict, ms)?,
        ("purge", ms) if !ms.is_empty() => {
            let reqs = each(RequestAction::MagPurge, ms)?;
            confirmed(yes, "purge deletes the mags' folders from the server (their zmag copies stay)")?;
            reqs
        }
        ("forget", [z]) => {
            let r = forget_request(d, z)?;
            confirmed(yes, "forget means its copies no longer count")?;
            vec![r]
        }
        ("auto", [w]) if w == "on" || w == "off" => {
            let mut r = Request::new(RequestAction::ZmagAuto)?;
            r.name = w.clone();
            vec![r]
        }
        ("list" | "mags" | "show" | "bin" | "copy" | "evict" | "unevict" | "purge" | "forget" | "auto", _) => {
            bail!("zmags {sub}: wrong arguments (see `magvault zmags --help`)")
        }
        (other, _) => bail!("unknown zmags action {other:?} (see `magvault zmags --help`)"),
    })
}

/// Send each request to serve and say its answer.
fn send(cfg: &config::Config, reqs: &[Request], wait: std::time::Duration) -> Result<()> {
    for r in reqs {
        let o = projects::run(cfg, r, wait)?;
        println!("{}", util::esc(&o.message));
    }
    if reqs.iter().any(|r| r.action == RequestAction::MagPurge) {
        println!("The files wait in the mags folder: `magvault zmags clear` deletes them (sudo).");
    }
    Ok(())
}

fn print(lines: Vec<String>) -> Result<()> {
    for l in lines {
        println!("{l}");
    }
    Ok(())
}

/// Whether `--yes` was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Yes {
    Missing,
    Given,
}

/// A destructive action needs `--yes`, or a yes on the terminal (the screen asks for a typed
/// `yes` or name).
pub(super) fn confirmed(yes: Yes, what: &str) -> Result<()> {
    use std::io::IsTerminal;
    if yes == Yes::Given {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        bail!("{what}: add --yes to go ahead; nothing was done");
    }
    if !crate::out::confirm(&format!("{what}. Go ahead?"))? {
        bail!("not confirmed; nothing was done");
    }
    Ok(())
}

/// A zmag by its name.
fn tab<'a>(d: &'a ZData, name: &str) -> Result<&'a Tab> {
    d.tabs
        .iter()
        .find(|t| t.id == name)
        .ok_or_else(|| Error::new(format!("no zmag {:?} (see `magvault zmags`)", util::esc(name))))
}

/// A mag by its folder or UUID, among every mag the server knows.
fn mag<'a>(d: &'a ZData, key: &str) -> Result<&'a MagSize> {
    let key = key.trim_end_matches('/');
    d.all_mags
        .iter()
        .find(|m| m.folder == key || m.id == key)
        .ok_or_else(|| Error::new(format!("no mag {:?} (a mag folder or UUID)", util::esc(key))))
}

/// A mag in the recycle bin (cold, its folder still on the server).
fn bin_mag<'a>(d: &'a ZData, key: &str) -> Result<&'a MagSize> {
    let m = mag(d, key)?;
    if !d.bin.iter().any(|b| b.id == m.id) {
        bail!("{} is not in the recycle bin (see `magvault zmags bin`)", m.folder);
    }
    Ok(m)
}

fn mag_request(action: RequestAction, id: &str) -> Result<Request> {
    let mut r = Request::new(action)?;
    r.mag = id.to_string();
    Ok(r)
}

/// `c`: a copy of an online mag to a zmag plugged in and mounted here, not there yet.
fn copy_request(d: &ZData, key: &str, zmag: &str) -> Result<Request> {
    let m = mag(d, key)?;
    let t = tab(d, zmag)?;
    if !d.mags.iter().any(|x| x.id == m.id) {
        bail!("{} is not online on the server", m.folder);
    }
    if t.remote() {
        bail!("{} is a remote station's zmag: status only here", t.id);
    }
    if !t.usable() {
        bail!("{} is not plugged in and mounted here", t.id);
    }
    if d.copies(&m.id).contains(&t.id.as_str()) {
        bail!("{} is already on {}", m.folder, t.id);
    }
    let mut r = mag_request(RequestAction::ZmagCopy, &m.id)?;
    r.name = t.id.clone();
    Ok(r)
}

/// `e`: evict an online mag that has verified copies on two different zmags.
fn evict_request(d: &ZData, key: &str) -> Result<Request> {
    let m = mag(d, key)?;
    let copies = d.copies(&m.id);
    if copies.len() < 2 {
        bail!("{} has {} zmag copy(ies); evicting needs two", m.folder, copies.len());
    }
    mag_request(RequestAction::MagEvict, &m.id)
}

/// `x` on a zmag known here but not plugged in.
fn forget_request(d: &ZData, zmag: &str) -> Result<Request> {
    let t = tab(d, zmag)?;
    if !t.unplugged() {
        bail!("only a zmag that is not plugged in can be forgotten ({} is {})", t.id, place(t));
    }
    let mut r = Request::new(RequestAction::ZmagForget)?;
    r.name = t.id.clone();
    Ok(r)
}

/// Where a zmag is, in words.
fn place(t: &Tab) -> String {
    match &t.place {
        Place::Local { mounted: true } => "here, mounted".into(),
        Place::Local { mounted: false } => "here, not mounted".into(),
        Place::Away { .. } if t.forgotten() => "forgotten".into(),
        Place::Away { .. } if t.unplugged() => format!("not plugged in (last seen {})", t.last_seen),
        Place::Away { station } => format!("at station {station}"),
    }
}

/// Complete copies on a zmag.
fn copies_on(d: &ZData, zmag: &str) -> usize {
    d.placements.iter().filter(|p| p.zmag_id == zmag && p.status == PlacementStatus::Complete).count()
}

/// The main view as text: each zmag, then auto-backup, copies, pulls and the bin.
fn list_lines(d: &ZData) -> Vec<String> {
    let mut out =
        vec![format!("{:<10}{:<9}{:<34}{:<10}{:<22}copies", "zmag", "role", "where", "health", "used / size")];
    for t in &d.tabs {
        let role = t.role.map(|r| r.as_str()).unwrap_or("?");
        let size = match (t.place == Place::Local { mounted: true }, t.size) {
            (true, s) => format!("{} / {}", util::human(t.alloc), util::human(s)),
            (false, 0) => String::new(),
            (false, s) => util::human(s),
        };
        out.push(format!("{:<10}{role:<9}{:<34}{:<10}{size:<22}{}", t.id, place(t), t.health, copies_on(d, &t.id)));
    }
    if d.tabs.is_empty() {
        out.push("no zmags yet (`magvault zmags drives`, then `zmags new`)".into());
    }
    out.push(String::new());
    out.push(format!("auto-backup  {}", d.auto.word()));
    out.extend(job_lines(d));
    let pulls: Vec<String> =
        d.pulls.iter().map(|p| format!("{} for {} ({})", p.folder, p.export_name, p.status)).collect();
    out.push(format!("pulls        {}", if pulls.is_empty() { "none open".into() } else { pulls.join("; ") }));
    out.push(format!(
        "bin          {} hot & cold mag(s); {} cleared mag(s) wait to be deleted",
        d.bin.len(),
        d.waiting.len()
    ));
    out
}

/// The copies running and queued, then the last one finished.
fn job_lines(d: &ZData) -> Vec<String> {
    let open: Vec<String> = d
        .jobs
        .iter()
        .filter(|j| matches!(j.status, CopyJobStatus::Queued | CopyJobStatus::Running))
        .map(|j| {
            let pct = (j.bytes_done * 100).checked_div(j.bytes_total).unwrap_or(0);
            format!("{} → {} {} {pct}%", j.folder, j.zmag_id, j.status)
        })
        .collect();
    let mut out =
        vec![format!("copies       {}", if open.is_empty() { "none under way".into() } else { open.join("; ") })];
    if let Some(j) = d.jobs.iter().find(|j| !matches!(j.status, CopyJobStatus::Queued | CopyJobStatus::Running)) {
        let why = if j.error.is_empty() { String::new() } else { format!(": {}", util::esc(&j.error)) };
        out.push(format!("last copy    {} → {} {}{why}", j.folder, j.zmag_id, j.status));
    }
    out
}

/// The online mags (of one project) with the zmags that hold a complete copy.
fn mag_lines(d: &ZData, project: Option<&str>) -> Vec<String> {
    let pid = project.map(|p| d.projects.iter().find(|(id, name)| id == p || name == p).map(|(id, _)| id.as_str()));
    if let Some(None) = pid {
        return vec![format!("no online mags in a project {:?}", util::esc(project.unwrap_or("")))];
    }
    let mut out = vec![format!("{:<46}{:<20}{:<10}copies", "mag", "project", "size")];
    for m in d.mags.iter().filter(|m| pid.flatten().is_none_or(|p| m.project_id == p)) {
        let name = d.projects.iter().find(|(id, _)| *id == m.project_id).map(|(_, n)| n.as_str()).unwrap_or("");
        let copies = d.copies(&m.id);
        let copies = if copies.is_empty() { "none".to_string() } else { copies.join(" ") };
        out.push(format!(
            "{:<46}{:<20}{:<10}{copies}",
            m.folder,
            util::esc(&crate::tui::widgets::cut(name, 19)),
            util::human(m.size)
        ));
    }
    if out.len() == 1 {
        out.push("no online mags".into());
    }
    out
}

/// One zmag and the mags on it, with each copy's state.
fn show_lines(d: &ZData, t: &Tab) -> Vec<String> {
    let mut out = vec![
        format!("zmag     {}", t.id),
        format!("role     {}", t.role.map(|r| r.as_str()).unwrap_or("?")),
        format!("where    {}", place(t)),
    ];
    if !t.health.is_empty() {
        out.push(format!("health   {}", t.health));
    }
    out.push(String::new());
    let on = d.contents(&t.id);
    out.push(format!("mags ({})", on.len()));
    for (p, folder, size) in on {
        let state = d.state_word(&p.mag_id);
        let note = if p.error.is_empty() { String::new() } else { format!("  {}", util::esc(&p.error)) };
        out.push(format!("  {folder:<46}{:<10}{:<10}{state}{note}", util::human(size), p.status));
    }
    out
}

/// The recycle bin, and the cleared mags whose files wait for the helper.
fn bin_lines(d: &ZData) -> Vec<String> {
    let mut out = vec!["recycle bin (hot & cold: cold, the folder still on the server)".to_string()];
    out.extend(
        d.bin.iter().map(|m| format!("  {:<46}{:<10}{}", m.folder, util::human(m.size), d.copies(&m.id).join(" "))),
    );
    if d.bin.is_empty() {
        out.push("  empty".into());
    }
    out.push(format!("cleared, waiting to be deleted in {}", d.mags_root));
    out.extend(d.waiting_sizes().iter().map(|(f, s)| format!("  {f:<46}{}", util::human(*s))));
    if d.waiting.is_empty() {
        out.push("  none".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mag::store::MagStatus;
    use crate::zmag::store::Placement;

    const A: &str = "cce28b9f-0000-4000-8000-0000000000b1";
    const B: &str = "cce28b9f-0000-4000-8000-0000000000b2";

    fn tab(id: &str, place: Place) -> Tab {
        Tab {
            id: id.into(),
            role: Some(crate::zmag::Role::Primary),
            place,
            health: String::new(),
            size: 0,
            alloc: 0,
            last_seen: "2026-12-01".into(),
        }
    }

    fn fixture() -> ZData {
        let m = |id: &str, folder: &str, status| MagSize {
            id: id.into(),
            folder: folder.into(),
            project_id: "p".into(),
            status,
            size: 1000,
        };
        let on = |mag: &str, zmag: &str| Placement {
            mag_id: mag.into(),
            zmag_id: zmag.into(),
            status: PlacementStatus::Complete,
            copy_number: Some(1),
            copied_at: String::new(),
            error: String::new(),
        };
        let online = m(A, "20261201_a", MagStatus::Online);
        let cold = m(B, "20261202_b", MagStatus::Cold);
        ZData {
            mags: vec![online.clone()],
            all_mags: vec![online, cold.clone()],
            bin: vec![cold],
            projects: vec![("p".into(), "Bamba".into())],
            tabs: vec![
                tab("zmag-01", Place::Local { mounted: true }),
                tab("zmag-02", Place::Away { station: crate::zmag::store::LOCAL.into() }),
                tab("zmag-03", Place::Local { mounted: true }),
            ],
            placements: vec![on(A, "zmag-01"), on(B, "zmag-01"), on(B, "zmag-02")],
            ..ZData::default()
        }
    }

    #[test]
    fn requests_are_checked_as_the_screen_checks_them() {
        let d = fixture();
        let r = copy_request(&d, "20261201_a", "zmag-03").unwrap();
        assert_eq!((r.action, r.mag.as_str(), r.name.as_str()), (RequestAction::ZmagCopy, A, "zmag-03"));
        assert!(copy_request(&d, A, "zmag-01").unwrap_err().msg().contains("already on zmag-01"));
        assert!(copy_request(&d, A, "zmag-02").unwrap_err().msg().contains("not plugged in and mounted"));
        assert!(copy_request(&d, "20261202_b", "zmag-03").unwrap_err().msg().contains("not online"));
        assert!(evict_request(&d, A).unwrap_err().msg().contains("1 zmag copy(ies); evicting needs two"));
        assert!(bin_mag(&d, A).is_err() && bin_mag(&d, "20261202_b/").is_ok());
        assert_eq!(forget_request(&d, "zmag-02").unwrap().name, "zmag-02");
        assert!(forget_request(&d, "zmag-01").unwrap_err().msg().contains("is here, mounted"));
        assert!(confirmed(Yes::Missing, "x").is_err() && confirmed(Yes::Given, "x").is_ok());
    }

    #[test]
    fn the_views_as_text() {
        let d = fixture();
        let l = list_lines(&d);
        assert!(l[1].starts_with("zmag-01   primary  here, mounted") && l[1].ends_with("2"), "{l:?}");
        assert!(l[2].contains("not plugged in (last seen 2026-12-01)") && l[2].ends_with("1"), "{l:?}");
        assert!(l.contains(&"bin          1 hot & cold mag(s); 0 cleared mag(s) wait to be deleted".to_string()));
        let m = mag_lines(&d, Some("Bamba"));
        assert!(m[1].starts_with("20261201_a") && m[1].contains("Bamba") && m[1].ends_with("zmag-01"), "{m:?}");
        assert_eq!(mag_lines(&d, Some("Nope")).len(), 1);
        let s = show_lines(&d, &d.tabs[0]).join("\n");
        assert!(s.contains("mags (2)") && s.contains("20261202_b") && s.contains("hot & cold"), "{s}");
        assert!(bin_lines(&d).join("\n").contains("20261202_b"));
    }
}
