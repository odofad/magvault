//! `magvault zmags …` on the server (PLAN.md "Zmag manager"; parity gap G13): what the Zmag
//! manager shows (each zmag with its copies, the online mags with theirs, the copies and
//! pulls under way, the recycle bin) and its requests to serve (copy, evict, back online,
//! clear, forget), each checked first as the screen checks it; and the Project
//! manager's `z`, a project sent to a zmag (`zmags project`, PLAN.md D6). The root actions
//! (import, eject, scrub, …) are in `zmags_root`. Admin only: serve refuses another account.

use super::args::{confirmed, Cli, Yes};
use crate::error::{Error, Result};
use crate::mag::store::MagSize;
use crate::projects::{Request, RequestAction};
use crate::zmag::store::{CopyJobStatus, CopyStep, PlacementStatus};
use crate::zmag::view::{self as data, Place, Tab, ZData};
use crate::{config, util};

/// `magvault zmags --help`.
pub(super) const HELP: &str = "\
magvault zmags — the Zmag manager (server, admin)

Each change is a request that serve checks again, applies and logs; it is for the admin
(the account serve runs as). A mag is named by its display name, folder or UUID, a zmag
by its name.

USAGE
  magvault zmags [list]               each zmag: role, where, health, used / size, copies;
                                      the copies under way, open pulls, the bin
  magvault zmags mags [--project <p>] online mags with the zmags that hold a copy
  magvault zmags show <zmag>          the mags on a zmag, each copy's state
  magvault zmags copy <mag> <zmag>    copy a mag to a zmag plugged in here, then check it
  magvault zmags check <zmag> [<mag>...]
                                      read the copies on a zmag again (all, or these mags) and
                                      compare every file with its stored SHA-256; a wrong one
                                      no longer counts: copy the mag there again
  magvault zmags check <zmag> --stop  the checks still to come are dropped
  magvault zmags project <project> [<zmag>]
                                      a project on each zmag mounted here (how many of its
                                      mags are there); with a zmag, copy the missing ones
                                      there once the whole set fits (cold mags skipped)
  magvault zmags evict <mag>          to cold: needs copies on two different zmags; the folder
                                      stays (warm & cold) in the recycle bin until cleared
  magvault zmags bin                  the recycle bin, and cleared mags waiting to be deleted
  magvault zmags unevict <mag>...     back online from the recycle bin
  magvault zmags purge <mag>...       clear from the recycle bin (the zmag copies stay)
  magvault zmags forget <zmag>        a zmag that is gone for good: its copies stop counting
  magvault zmags pulls                mags asked back from a zmag: by whom, and the zmag to
                                      dock (serve then copies it back)
  magvault zmags back <mag>...        bring cold mags back to the server, once one of their
                                      zmags is docked (the Library's `u`; not only the admin)
  magvault zmags cancel <mag>         cancel what is asked for this mag
  --wait <seconds>      how long to wait for serve's answer (default 30)

ROOT ACTIONS (magvault-helper through sudo; the password is asked every time, on the
terminal, or read as one line on stdin; logged under zmag)
  magvault zmags import               import the zmags on the attached drives
  magvault zmags eject <zmag>         zpool export (not while a copy or pull uses it)
  magvault zmags clear                delete the cleared mags' files waiting in mags/
  magvault zmags drives               raw, unused drives (no root), and those left out
  magvault zmags new <disk>... --role primary|backup [--layout <l>] [--yes]
                                      a new zmag-NN of 2 to 12 drives, erasing them; the
                                      layout must fit the count (default first): 2 mirror;
                                      3 raidz1|mirror; 4-6 raidz1|raidz2; 7-12 raidz2|raidz3
  magvault zmags status <zmag>        pool state, layout, errors, scan, drives (no root)
  magvault zmags scrub <zmag>         start a scrub
  magvault zmags replace <zmag> <old disk> <new disk> [--yes]
                                      resilver onto a raw drive, erasing it
  magvault zmags smart <disk>         read SMART
  magvault zmags selftest <disk>      start a short SMART self-test
  magvault zmags snapshots <zmag>     its snapshots (no root; made outside Magvault)
  magvault zmags hold|release <snapshot>
  magvault zmags destroy <snapshot> [--yes]
Without --yes, purge, forget, new, replace and destroy ask on the terminal.

EXAMPLE
  magvault zmags copy 2026_12_03_Bamba_FX6_Mag04 zmag-02
";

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
    let yes = cli.yes();
    let stop = cli.flag(&["--stop"]);
    if stop && sub != "check" {
        bail!("--stop is for `zmags check`");
    }
    cli.reject_unknown(&["--yes", "-y", "--stop"])?;
    let d = data::load(cfg);
    if let Some(e) = &d.error {
        eprintln!("WARNING: {}", util::esc(e));
    }
    if sub == "project" {
        return send_project(cfg, &d, args, wait);
    }
    let lines = match (sub, args) {
        ("list", []) => list_lines(&d),
        ("mags", []) => mag_lines(&d, project.as_deref()),
        ("show", [z]) => show_lines(&d, tab(&d, z)?),
        ("bin", []) => bin_lines(&d),
        ("pulls", []) => pull_lines(&d),
        ("check", [z]) if stop => return send(cfg, &[check_stop_request(&d, z)?], wait),
        ("check", [_, ..]) if stop => bail!("--stop drops every check of the zmag: name no mag"),
        _ => return send(cfg, &requests(&d, sub, args, yes)?, wait),
    };
    print(lines)
}

/// The requests of a changing action, each checked first.
fn requests(d: &ZData, sub: &str, args: &[String], yes: Yes) -> Result<Vec<Request>> {
    let each = |action, ms: &[String]| -> Result<Vec<Request>> {
        ms.iter().map(|m| Request::on_mag(action, &bin_mag(d, m)?.id)).collect()
    };
    Ok(match (sub, args) {
        ("copy", [m, z]) => vec![copy_request(d, m, z)?],
        ("check", [z, ms @ ..]) => vec![check_request(d, z, ms)?],
        ("evict", [m]) => vec![evict_request(d, m)?],
        ("unevict", ms) if !ms.is_empty() => each(RequestAction::MagUnevict, ms)?,
        ("purge", ms) if !ms.is_empty() => {
            let reqs = each(RequestAction::MagPurge, ms)?;
            confirmed(yes, "purge deletes the mags' folders from the server (their zmag copies stay)")?;
            reqs
        }
        ("back", ms) if !ms.is_empty() => {
            ms.iter().map(|m| Request::mag_pull(&mag(d, m)?.id, "")).collect::<Result<_>>()?
        }
        ("cancel", [m]) => cancel_requests(d, m)?,
        ("forget", [z]) => {
            let r = forget_request(d, z)?;
            confirmed(yes, "forget means its copies no longer count")?;
            vec![r]
        }
        (
            "list" | "mags" | "show" | "bin" | "pulls" | "cancel" | "check" | "copy" | "evict" | "unevict" | "purge"
            | "forget" | "back",
            _,
        ) => {
            bail!("zmags {sub}: wrong arguments (see `magvault zmags --help`)")
        }
        (other, _) => bail!("unknown zmags action {other:?} (see `magvault zmags --help`)"),
    })
}

/// `zmags project <project>`: the zmags mounted here, with how many of the project's mags are
/// on each; `zmags project <project> <zmag>`: copy the missing ones there, after the
/// free-space check of the whole set (the Project manager's `z`; cold mags are skipped).
fn send_project(cfg: &config::Config, d: &ZData, args: &[String], wait: std::time::Duration) -> Result<()> {
    let db = crate::db::Db::open_readonly(&cfg.paths.db_file())?;
    let key = args.first().ok_or_else(|| Error::new("zmags project: name the project".into()))?;
    let p = crate::projects::store::find(&db, key)?;
    let ids: Vec<String> = crate::mag::store::project_mags(&db, &p.id)?.into_iter().map(|m| m.id).collect();
    let rows = data::on_zmags(d, &ids);
    match args {
        [_] => print(project_lines(&p.label(), ids.len(), &rows)),
        [_, z] => {
            let row = rows
                .iter()
                .find(|r| &r.zmag == z)
                .ok_or_else(|| Error::new(format!("{} is not a zmag mounted here", util::esc(z))))?;
            send(cfg, &project_requests(&p.label(), row)?, wait)
        }
        _ => bail!("zmags project: wrong arguments (see `magvault zmags --help`)"),
    }
}

/// Each mounted zmag for a project, as the Project manager's popup shows it.
fn project_lines(label: &str, total: usize, rows: &[data::OnZmag]) -> Vec<String> {
    let mut out = vec![format!("{label}: {mags}", mags = crate::util::count(total, "mag"))];
    if rows.is_empty() {
        out.push("no zmag is mounted here".into());
    }
    for r in rows {
        let cold = if r.cold > 0 { format!(" · {} cold, skipped", r.cold) } else { String::new() };
        out.push(format!(
            "{:<10}{:>9} free  {} of {total} here · {} to send ({}){cold}",
            r.zmag,
            util::human(r.free),
            r.here,
            r.missing.len(),
            util::human(r.needs())
        ));
    }
    out
}

/// The copies of a project's missing mags to one zmag, once the whole set fits.
fn project_requests(label: &str, r: &data::OnZmag) -> Result<Vec<Request>> {
    if r.missing.is_empty() {
        bail!("nothing to send: {label}'s mags on the server are on {} or on their way", r.zmag);
    }
    if !r.fits() {
        bail!(
            "{mags} of {label}: {} in all; {} has {} free: nothing was queued",
            util::human(r.needs()),
            r.zmag,
            util::human(r.free),
            mags = crate::util::count(r.missing.len(), "missing mag")
        );
    }
    r.missing.iter().map(|(m, _)| Request::zmag_copy(m, &r.zmag)).collect()
}

/// Send each request to serve and say its answer.
fn send(cfg: &config::Config, reqs: &[Request], wait: std::time::Duration) -> Result<()> {
    super::common::send_all(cfg, reqs, wait)?;
    if reqs.iter().any(|r| r.action == RequestAction::MagPurge) {
        println!("The files wait in the mags folder: `magvault zmags clear` deletes them (sudo).");
    }
    Ok(())
}

pub(super) use super::common::print_lines as print;

/// A zmag by its name.
fn tab<'a>(d: &'a ZData, name: &str) -> Result<&'a Tab> {
    d.tabs
        .iter()
        .find(|t| t.id == name)
        .ok_or_else(|| Error::new(format!("no zmag {:?} (see `magvault zmags`)", util::esc(name))))
}

/// A mag by its folder, UUID or display name (PLAN.md D3), among every mag the server knows.
fn mag<'a>(d: &'a ZData, key: &str) -> Result<&'a MagSize> {
    super::common::find_mag(&d.all_mags, key, |m| (&m.folder, &m.id))
        .or_else(|| d.all_mags.iter().find(|m| d.name(&m.folder) == key))
        .ok_or_else(|| Error::new(format!("no mag {:?} (a mag name, folder or UUID)", util::esc(key))))
}

/// A mag in the recycle bin (cold, its folder still on the server).
fn bin_mag<'a>(d: &'a ZData, key: &str) -> Result<&'a MagSize> {
    let m = mag(d, key)?;
    if !d.bin.iter().any(|b| b.id == m.id) {
        bail!("{} is not in the recycle bin (see `magvault zmags bin`)", d.name(&m.folder));
    }
    Ok(m)
}

/// `c`: a copy of an online mag to a zmag plugged in and mounted here, not there yet.
fn copy_request(d: &ZData, key: &str, zmag: &str) -> Result<Request> {
    let m = mag(d, key)?;
    let t = tab(d, zmag)?;
    if !d.mags.iter().any(|x| x.id == m.id) {
        bail!("{} is not online on the server", d.name(&m.folder));
    }
    if t.remote() {
        bail!("{} is a remote station's zmag: status only here", t.id);
    }
    if !t.usable() {
        bail!("{} is not plugged in and mounted here", t.id);
    }
    if d.copies(&m.id).contains(&t.id.as_str()) {
        bail!("{} is already on {}", d.name(&m.folder), t.id);
    }
    Request::zmag_copy(&m.id, &t.id)
}

/// `V` and `v`: every complete copy on a zmag checked again, or those of these mags.
fn check_request(d: &ZData, zmag: &str, keys: &[String]) -> Result<Request> {
    let t = tab(d, zmag)?;
    let mut ids = Vec::new();
    for k in keys {
        let m = mag(d, k)?;
        if !d.copies(&m.id).contains(&t.id.as_str()) {
            bail!("{} has no complete copy on {}", d.name(&m.folder), t.id);
        }
        ids.push(m.id.clone());
    }
    if copies_on(d, &t.id) == 0 {
        bail!("no complete copy on {}: nothing to check", t.id);
    }
    Request::zmag_check(&t.id, &ids)
}

/// `V` while checks wait: they are dropped.
fn check_stop_request(d: &ZData, zmag: &str) -> Result<Request> {
    let t = tab(d, zmag)?;
    if d.checks_of(&t.id) == 0 {
        bail!("no check of {} is asked for", t.id);
    }
    Request::zmag_check_stop(&t.id)
}

/// `e`: evict an online mag that has verified copies on two different zmags.
fn evict_request(d: &ZData, key: &str) -> Result<Request> {
    let m = mag(d, key)?;
    let copies = d.copies(&m.id);
    if copies.len() < 2 {
        bail!("{} has {}; evicting needs two", d.name(&m.folder), crate::util::count(copies.len(), "zmag copy"));
    }
    Request::on_mag(RequestAction::MagEvict, &m.id)
}

/// `x` in the Zmag manager's cold pulls: every request for this mag.
fn cancel_requests(d: &ZData, key: &str) -> Result<Vec<Request>> {
    let m = mag(d, key)?;
    let of: Vec<&str> = d.pulls.iter().filter(|p| p.mag_id == m.id).map(|p| p.id.as_str()).collect();
    if of.is_empty() {
        bail!("{} is not asked for (see `magvault zmags pulls`)", d.name(&m.folder));
    }
    of.into_iter().map(Request::pull_cancel).collect()
}

/// The mags asked back, the oldest first.
fn pull_lines(d: &ZData) -> Vec<String> {
    if d.pulls.is_empty() {
        return vec!["no mag is asked for".into()];
    }
    let wide = |f: &dyn Fn(&crate::library::store::OpenPull) -> String| {
        d.pulls.iter().map(|p| f(p).chars().count()).max().unwrap_or(0)
    };
    let (mags, waits) = (wide(&|p| d.name(&p.folder).to_string()), wide(&|p| p.waits_for()));
    let line = |p: &crate::library::store::OpenPull| {
        let why = if p.reason.is_empty() { String::new() } else { format!(" · {}", util::esc(&p.reason)) };
        let day = p.asked_at.get(..10).unwrap_or_default();
        format!("{:<mags$}  {:<waits$}  {}  since {day}{why}", d.name(&p.folder), p.waits_for(), p.asked())
    };
    d.pulls.iter().map(line).collect()
}

/// `x` on a zmag known here but not plugged in.
fn forget_request(d: &ZData, zmag: &str) -> Result<Request> {
    let t = tab(d, zmag)?;
    if !t.unplugged() {
        bail!("only a zmag that is not plugged in can be forgotten ({} is {})", t.id, place(t));
    }
    Request::zmag_forget(&t.id)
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

/// The main view as text: each zmag, then copies, pulls and the bin.
fn list_lines(d: &ZData) -> Vec<String> {
    let wide = d.tabs.iter().map(|t| place(t).chars().count()).max().unwrap_or(0).max(15) + 2;
    let mut out =
        vec![format!("{:<10}{:<9}{:<wide$}{:<10}{:<22}copies", "zmag", "role", "where", "health", "used / size")];
    for t in &d.tabs {
        let role = t.role.map(|r| r.as_str()).unwrap_or("?");
        let size = match (t.place == Place::Local { mounted: true }, t.size) {
            (true, s) => format!("{} / {}", util::human(t.alloc), util::human(s)),
            (false, 0) => String::new(),
            (false, s) => util::human(s),
        };
        out.push(format!("{:<10}{role:<9}{:<wide$}{:<10}{size:<22}{}", t.id, place(t), t.health, copies_on(d, &t.id)));
    }
    if d.tabs.is_empty() {
        out.push("no zmags yet (`magvault zmags drives`, then `zmags new`)".into());
    }
    out.push(String::new());
    out.extend(job_lines(d));
    let checks: Vec<String> = d
        .tabs
        .iter()
        .filter(|t| d.checks_of(&t.id) > 0)
        .map(|t| {
            let waits = if t.usable() { "" } else { " (waits until it is mounted)" };
            format!("{}: {} to go{waits}", t.id, d.checks_of(&t.id))
        })
        .collect();
    out.push(format!("checks       {}", if checks.is_empty() { "none asked for".into() } else { checks.join("; ") }));
    let pulls: Vec<String> =
        d.pulls.iter().map(|p| format!("{} {}: {}", d.name(&p.folder), p.asked(), p.waits_for())).collect();
    out.push(format!("pulls        {}", if pulls.is_empty() { "none open".into() } else { pulls.join("; ") }));
    out.push(format!(
        "bin          {}; to be deleted: {mags}",
        crate::util::count(d.bin.len(), "warm & cold mag"),
        mags = crate::util::count(d.waiting.len(), "cleared mag")
    ));
    out
}

/// The copy running, how many wait, then the last one finished.
fn job_lines(d: &ZData) -> Vec<String> {
    let waiting = d.jobs.iter().filter(|j| j.status == CopyJobStatus::Queued).count();
    let mut open: Vec<String> = d
        .jobs
        .iter()
        .filter(|j| j.status == CopyJobStatus::Running)
        .map(|j| {
            let doing = match j.step() {
                CopyStep::Copying(_) => j.status.as_str(),
                CopyStep::Checking(_) => "checking",
            };
            format!("{} → {} {doing} {}%", d.name(&j.folder), j.zmag_id, j.step().percent(j.bytes_total))
        })
        .collect();
    if waiting > 0 {
        open.push(format!("{waiting} waiting"));
    }
    let mut out =
        vec![format!("copies       {}", if open.is_empty() { "none under way".into() } else { open.join("; ") })];
    if let Some(j) = d.jobs.iter().find(|j| !matches!(j.status, CopyJobStatus::Queued | CopyJobStatus::Running)) {
        let why = if j.error.is_empty() { String::new() } else { format!(": {}", util::esc(&j.error)) };
        out.push(format!("last copy    {} → {} {}{why}", d.name(&j.folder), j.zmag_id, j.status));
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
            d.name(&m.folder),
            util::esc(&util::cut(name, 19)),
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
        let checked = match (p.check_asked, p.status, p.verified_at.get(..10)) {
            (true, ..) => "  check waits".to_string(),
            (_, PlacementStatus::Complete, Some(day)) => format!("  checked {day}"),
            _ => String::new(),
        };
        out.push(format!("  {:<46}{:<10}{:<10}{state}{checked}{note}", d.name(&folder), util::human(size), p.status));
    }
    out
}

/// The recycle bin, and the cleared mags whose files wait for the helper.
fn bin_lines(d: &ZData) -> Vec<String> {
    let mut out = vec!["recycle bin (warm & cold: cold, the folder still on the server)".to_string()];
    out.extend(
        d.bin
            .iter()
            .map(|m| format!("  {:<46}{:<10}{}", d.name(&m.folder), util::human(m.size), d.copies(&m.id).join(" "))),
    );
    if d.bin.is_empty() {
        out.push("  empty".into());
    }
    out.push(format!("cleared, waiting to be deleted in {}", d.mags_root));
    out.extend(d.waiting_sizes().iter().map(|(f, s)| format!("  {:<46}{}", d.name(f), util::human(*s))));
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
            verified_at: String::new(),
            check_asked: false,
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
                tab("zmag-02", Place::Away { station: crate::zmag::store::Station::Local }),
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
        assert_eq!(
            (r.action, r.zmag().unwrap().mag.as_str(), r.zmag().unwrap().zmag.as_str()),
            (RequestAction::ZmagCopy, A, "zmag-03")
        );
        assert!(copy_request(&d, A, "zmag-01").unwrap_err().msg().contains("already on zmag-01"));
        assert!(copy_request(&d, A, "zmag-02").unwrap_err().msg().contains("not plugged in and mounted"));
        assert!(copy_request(&d, "20261202_b", "zmag-03").unwrap_err().msg().contains("not online"));
        assert!(evict_request(&d, A).unwrap_err().msg().contains("1 zmag copy; evicting needs two"));
        assert!(bin_mag(&d, A).is_err() && bin_mag(&d, "20261202_b/").is_ok());
        assert_eq!(forget_request(&d, "zmag-02").unwrap().zmag().unwrap().zmag, "zmag-02");
        assert!(forget_request(&d, "zmag-01").unwrap_err().msg().contains("is here, mounted"));
        assert!(confirmed(Yes::Missing, "x").is_err() && confirmed(Yes::Given, "x").is_ok());
    }

    #[test]
    fn the_running_copy_is_named_and_those_waiting_are_counted() {
        let mut d = fixture();
        assert_eq!(job_lines(&d), ["copies       none under way"]);
        let job = |status, done| crate::zmag::store::CopyJob {
            id: "j".into(),
            mag_id: A.into(),
            folder: "20261201_a".into(),
            zmag_id: "zmag-01".into(),
            status,
            bytes_total: 1000,
            bytes_done: done,
            requested_by: "auto-backup".into(),
            created_at: String::new(),
            error: String::new(),
        };
        d.jobs = vec![job(CopyJobStatus::Queued, 0), job(CopyJobStatus::Queued, 0)];
        assert_eq!(job_lines(&d), ["copies       2 waiting"]);
        d.jobs.push(job(CopyJobStatus::Running, 410));
        let line = job_lines(&d).remove(0);
        assert!(line.ends_with("→ zmag-01 running 41%; 2 waiting"), "{line}");
    }

    #[test]
    fn a_zmag_is_checked_whole_or_by_mag_and_the_views_say_so() {
        let mut d = fixture();
        let all = check_request(&d, "zmag-01", &[]).unwrap();
        assert_eq!((all.action, all.zmag().unwrap().mag.as_str()), (RequestAction::ZmagCheck, ""));
        let two = check_request(&d, "zmag-01", &["20261201_a".into(), B.into()]).unwrap();
        assert_eq!((two.zmag().unwrap().mag.as_str(), two.zmag().unwrap().also.len()), (A, 1));
        assert!(check_request(&d, "zmag-02", &[A.into()]).unwrap_err().msg().contains("no complete copy on zmag-02"));
        assert!(check_request(&d, "zmag-03", &[]).unwrap_err().msg().contains("nothing to check"));
        assert!(check_stop_request(&d, "zmag-01").is_err(), "none asked for");
        assert!(list_lines(&d).contains(&"checks       none asked for".to_string()));
        d.placements[0].check_asked = true;
        d.placements[1].verified_at = "2026-12-24T10:00:00Z".into();
        d.placements[2].check_asked = true;
        let said = "checks       zmag-01: 1 to go; zmag-02: 1 to go (waits until it is mounted)";
        assert!(list_lines(&d).contains(&said.to_string()), "{:?}", list_lines(&d));
        let s = show_lines(&d, &d.tabs[0]).join("\n");
        assert!(s.contains("complete    check waits") && s.contains("warm & cold  checked 2026-12-24"), "{s}");
        assert_eq!(check_stop_request(&d, "zmag-01").unwrap().action, RequestAction::ZmagCheckStop);
        assert_eq!(d.in_use("zmag-01"), None, "a check does not hold a zmag");
        assert_eq!(d.in_use("zmag-03"), None);
    }

    #[test]
    fn a_mag_asked_back_is_listed_and_every_request_for_it_is_cancelled() {
        let pull = |id: &str, by: &str, export: &str| crate::library::store::OpenPull {
            id: id.into(),
            mag_id: B.into(),
            folder: "20261202_b".into(),
            export_id: export.into(),
            export_name: export.into(),
            by: by.into(),
            reason: "run 7".into(),
            asked_at: "2026-12-24T10:00:00Z".into(),
            zmag_id: "zmag-02".into(),
            held_by: "zmag-01 or zmag-02".into(),
            status: crate::library::store::PullStatus::DockNeeded,
        };
        let mut d = fixture();
        assert_eq!(pull_lines(&d), ["no mag is asked for"]);
        assert!(cancel_requests(&d, B).unwrap_err().msg().contains("is not asked for"));
        d.pulls = vec![pull(A, "program speciesnet", ""), pull(B, "magvault", "Cuts")];
        let l = pull_lines(&d);
        assert!(l[0].starts_with("20261202_b") && l[0].contains("dock zmag-01 or zmag-02"), "{l:?}");
        assert!(l[0].ends_with("asked by program speciesnet  since 2026-12-24 · run 7"), "{l:?}");
        assert!(l[1].contains("for the export Cuts"), "{l:?}");
        let r = cancel_requests(&d, "20261202_b").unwrap();
        assert_eq!(r.iter().map(|r| r.zmag().unwrap().pull.as_str()).collect::<Vec<_>>(), [A, B]);
    }

    #[test]
    fn the_views_as_text() {
        let d = fixture();
        let l = list_lines(&d);
        assert!(l[1].starts_with("zmag-01   primary  here, mounted") && l[1].ends_with("2"), "{l:?}");
        assert!(l[2].contains("not plugged in (last seen 2026-12-01)") && l[2].ends_with("1"), "{l:?}");
        assert!(l.contains(&"bin          1 warm & cold mag; to be deleted: 0 cleared mags".to_string()));
        let m = mag_lines(&d, Some("Bamba"));
        assert!(m[1].starts_with("20261201_a") && m[1].contains("Bamba") && m[1].ends_with("zmag-01"), "{m:?}");
        assert_eq!(mag_lines(&d, Some("Nope")).len(), 1);
        let s = show_lines(&d, &d.tabs[0]).join("\n");
        assert!(s.contains("mags (2)") && s.contains("20261202_b") && s.contains("warm & cold"), "{s}");
        assert!(bin_lines(&d).join("\n").contains("20261202_b"));
    }

    #[test]
    fn a_project_is_listed_on_each_mounted_zmag_and_sent_once_it_fits() {
        let ids: Vec<String> = ["m1", "m2", "m3", "m4"].map(String::from).to_vec();
        let rows = data::on_zmags(&data::fixture::project_zmags(), &ids);
        let l = project_lines("ACME", 4, &rows);
        assert_eq!(l[0], "ACME: 4 mags");
        assert!(
            l[1].starts_with("zmag-01")
                && l[1].contains("0 of 4 here · 3 to send")
                && l[1].ends_with("1 cold, skipped")
        );
        assert!(l[2].starts_with("zmag-02") && l[2].contains("1 of 4 here · 1 to send"), "{l:?}");
        assert!(project_lines("ACME", 4, &[])[1] == "no zmag is mounted here");
        let e = project_requests("ACME", &rows[0]).unwrap_err().into_msg();
        assert!(e.ends_with("nothing was queued"), "{e}");
        let r = project_requests("ACME", &rows[1]).unwrap();
        assert_eq!((r.len(), r[0].action, r[0].zmag().unwrap().mag.as_str()), (1, RequestAction::ZmagCopy, "m2"));
        let none = data::OnZmag { missing: Vec::new(), ..rows[1].clone() };
        assert!(project_requests("ACME", &none).unwrap_err().into_msg().starts_with("nothing to send"));
    }
}
