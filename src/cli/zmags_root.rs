//! `magvault zmags …` root actions (PLAN.md "Zmag manager", "Sudo helper"; parity gap G13):
//! import, eject, clear, scrub, new (create), replace, SMART, self-test, hold, release and destroy,
//! each one `magvault-helper zmag-…` call through `sudo -k` with the password asked every
//! time, checked first and logged as the Zmag manager does (`zmag::helper::run_logged`).
//! The reads that need no root: pool status, raw drives, snapshots. Admin only, as the screen.

use super::args::{confirmed, Cli};
use crate::error::{Error, Result};
use crate::fieldset::Secret;
use crate::projects::Request;
use crate::zmag::helper::Op;
use crate::zmag::view::{self as data, Place, Tab, ZData};
use crate::zmag::{Role, ZLayout};
use crate::{config, time, util};
// One printer for both files: every line escaped, as zpool's free text needs (rulebook
// §17; the copy here had lost it, maintainability audit 2026-12-19, D16).
use super::zmags::print;

/// The actions handled here.
const ACTIONS: &[&str] = &[
    "import",
    "eject",
    "clear",
    "scrub",
    "status",
    "drives",
    "new",
    "replace",
    "smart",
    "selftest",
    "snapshots",
    "hold",
    "release",
    "destroy",
];

pub(super) fn is_root_action(sub: &str) -> bool {
    ACTIONS.contains(&sub)
}

/// `magvault zmags <root action> …`.
pub(super) fn run(cfg: &config::Config, cli: &mut Cli, pos: &[String]) -> Result<()> {
    let role = cli.take("--role");
    let layout = cli.take("--layout");
    let wait = cli.wait()?;
    let yes = cli.yes();
    cli.reject_unknown(&["--yes", "-y"])?;
    let by = super::common::require_admin(cfg, "the Zmag manager is the admin's (the account serve runs as)")?;
    let (sub, args) = (pos[0].as_str(), &pos[1..]);
    if (role.is_some() || layout.is_some()) && sub != "new" {
        bail!("--role and --layout are for `zmags new`");
    }
    let d = data::load(cfg);
    if let Some(e) = &d.error {
        eprintln!("WARNING: {}", util::esc(e));
    }
    let op = match (sub, args) {
        ("status", [z]) => return print(status_lines(local(&d, z)?)?),
        ("drives", []) => return print(drive_lines(&d)?),
        ("snapshots", [z]) => return print(snapshot_lines(local(&d, z)?)?),
        ("new", disks) if !disks.is_empty() => create_op(&d, role.as_deref(), layout.as_deref(), disks)?,
        _ => op(&d, sub, args)?,
    };
    if matches!(op, Op::Create { .. } | Op::Replace { .. } | Op::Destroy(_)) {
        let warn = match &op {
            Op::Create { disks, .. } => format!("{}: everything on {} is erased", op.what(), disks.join(" ")),
            Op::Replace { new, .. } => format!("{}: everything on {new} is erased", op.what()),
            _ => format!("{}: it cannot be undone", op.what()),
        };
        confirmed(yes, &warn)?;
    }
    if let Op::Export(z) = &op {
        // As the screen does it: a check does not hold a zmag, it is stopped.
        if d.checks_of(z) > 0 {
            super::common::send_all(cfg, &[Request::zmag_check_stop(z)?], wait)?;
        }
    }
    let ran = crate::zmag::helper::run_logged(cfg, &op, &by, password(&op)?).map_err(|f| {
        let mut said: Vec<String> =
            f.lines.iter().map(|l| util::esc(l)).filter(|l| !f.msg.contains(l.as_str())).collect();
        said.push(f.msg);
        Error::new(said.join("\n"))
    })?;
    println!("{}", util::esc(&ran.said));
    if let Op::Smart(_) = op {
        print(smart_lines(&crate::zmag::smart::parse(&ran.out)))?;
    }
    if let Some(why) = ran.unlogged {
        eprintln!("WARNING: not logged: {}", util::esc(&why));
    }
    Ok(())
}

/// A zmag plugged in here (pool actions and reads need it).
fn local<'a>(d: &'a ZData, name: &str) -> Result<&'a Tab> {
    let t = d
        .tabs
        .iter()
        .find(|t| t.id == name)
        .ok_or_else(|| Error::new(format!("no zmag {:?} (see `magvault zmags`)", util::esc(name))))?;
    if !matches!(t.place, Place::Local { .. }) {
        bail!("{} is not plugged in here", t.id);
    }
    Ok(t)
}

/// The helper call of the other actions, checked first as the screen checks them.
fn op(d: &ZData, sub: &str, args: &[String]) -> Result<Op> {
    Ok(match (sub, args) {
        ("import", []) => Op::Import,
        ("eject", [z]) => {
            let t = local(d, z)?;
            if let Some(why) = d.in_use(&t.id) {
                bail!("{why}");
            }
            Op::Export(t.id.clone())
        }
        ("clear", []) if d.waiting.is_empty() => bail!("nothing waits to be deleted"),
        ("clear", []) => Op::Clear(d.mags_root.clone()),
        ("scrub", [z]) => Op::Scrub(local(d, z)?.id.clone()),
        ("replace", [z, old, new]) => {
            let t = local(d, z)?;
            Op::Replace { pool: t.id.clone(), old: disk(old)?, new: disk(new)? }
        }
        ("smart", [x]) => Op::Smart(disk(x)?),
        ("selftest", [x]) => Op::SelfTest(disk(x)?),
        ("hold", [s]) => Op::Hold(snapshot(d, s)?),
        ("release", [s]) => Op::Release(snapshot(d, s)?),
        ("destroy", [s]) => Op::Destroy(snapshot(d, s)?),
        _ => bail!("zmags {sub}: wrong arguments (see `magvault zmags --help`)"),
    })
}

/// A whole-disk name the helper accepts (`sdi`, `dm-3`, …).
fn disk(name: &str) -> Result<String> {
    let name = name.strip_prefix("/dev/").unwrap_or(name);
    if !crate::shared::zmag_rules::valid_disk_name(name) {
        bail!("{:?} is not a whole-disk name (sdX, nvmeNnN, dm-N)", util::esc(name));
    }
    Ok(name.to_string())
}

/// A snapshot of a zmag plugged in here (`zmag-01@daily-…`, or of a mag's dataset).
fn snapshot(d: &ZData, snap: &str) -> Result<String> {
    use crate::shared::zmag_rules::{snapshot_pool, valid_snapshot};
    if !valid_snapshot(snap) {
        bail!("{:?} is not a zmag snapshot name (see `magvault zmags snapshots <zmag>`)", util::esc(snap));
    }
    local(d, snapshot_pool(snap))?;
    Ok(snap.to_string())
}

/// `new <disk>…`: raw drives here, not failing, a role and a layout allowed for their
/// number (the default first), named the next free `zmag-NN`.
fn create_op(d: &ZData, role: Option<&str>, layout: Option<&str>, disks: &[String]) -> Result<Op> {
    let role: Role = role.ok_or_else(|| Error::new("zmags new needs --role primary|backup".into()))?.parse()?;
    let mut found = crate::zmag::drives::list()?;
    crate::zmag::drives::mark_failing(&mut found.raw, &d.failing);
    let disks: Vec<String> = disks.iter().map(|x| disk(x)).collect::<Result<_>>()?;
    for x in &disks {
        match found.raw.iter().find(|r| r.name == *x) {
            None => bail!("{x} is not a raw, unused drive here (see `magvault zmags drives`)"),
            Some(r) if r.failing => bail!("{x} ({}) is SMART failing; it is not used", r.serial),
            Some(_) => {}
        }
        if disks.iter().filter(|y| *y == x).count() > 1 {
            bail!("{x} is given twice");
        }
    }
    let offered = crate::zmag::layouts_for(disks.len());
    let layout = match layout {
        Some(w) => {
            ZLayout::parse(w).ok_or_else(|| Error::new(format!("--layout {w:?}: mirror, raidz1, raidz2 or raidz3")))?
        }
        None => *offered.first().ok_or_else(|| {
            Error::new(format!(
                "a zmag is {} to {} drives ({} given)",
                crate::zmag::MIN_DRIVES,
                crate::zmag::MAX_DRIVES,
                disks.len()
            ))
        })?,
    };
    if !crate::zmag::layout_allowed(layout, disks.len()) {
        let ok: Vec<&str> = offered.iter().map(|l| l.word()).collect();
        bail!("{} drives take {} (not {})", disks.len(), ok.join(" or "), layout.word());
    }
    let name = crate::zmag::next_name(d.tabs.iter().map(|t| t.id.as_str()).chain(d.others.iter().map(String::as_str)));
    Ok(Op::Create { name, role, layout, disks })
}

/// Your password, asked on the terminal without echo (or one line on stdin, for a
/// script); none when already root. Never kept: it goes to `sudo -S` for this one call.
pub(super) fn password(op: &Op) -> Result<Option<Secret>> {
    use std::io::{IsTerminal, Write};
    if !crate::bridge::errand::needs_password() {
        return Ok(None);
    }
    if !std::io::stdin().is_terminal() {
        let pw = stdin_secret()?;
        if pw.0.is_empty() {
            bail!("{} needs your password: on the terminal, or one line on stdin; nothing was run", op.what());
        }
        return Ok(Some(pw));
    }
    eprint!("{} needs your password: ", op.what());
    std::io::stderr().flush().ok();
    let typed = read_hidden();
    eprintln!();
    typed.map(Some)
}

/// The next line of stdin, read into a Secret so that the line itself is wiped too.
pub(super) fn stdin_secret() -> Result<Secret> {
    let mut line = Secret(String::new());
    std::io::BufRead::read_line(&mut std::io::stdin().lock(), &mut line.0)?;
    Ok(Secret(line.0.trim_end_matches(['\n', '\r']).to_string()))
}

/// A line typed with no echo; Esc or Ctrl+C cancels.
pub(super) fn read_hidden() -> Result<Secret> {
    use ratatui::crossterm::event::{read, Event, KeyCode, KeyEventKind, KeyModifiers};
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    enable_raw_mode().map_err(|e| Error::new(format!("cannot read the password: {e}")))?;
    let mut s = Secret(String::new());
    let done = loop {
        match read() {
            Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Enter => break Ok(()),
                KeyCode::Esc => break Err("cancelled; nothing was run"),
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    break Err("cancelled; nothing was run")
                }
                KeyCode::Backspace => {
                    s.0.pop();
                }
                KeyCode::Char(c) => s.0.push(c),
                _ => {}
            },
            Ok(_) => {}
            Err(_) => break Err("cannot read the password"),
        }
    };
    // ignore: the terminal is left as it was found where it can be; nothing else to do
    let _ = disable_raw_mode();
    done.map(|()| s).map_err(|why| Error::new(why.to_string()))
}

/// The health screen as text: the pool's state, layout, errors and scan, each drive with
/// its serial and WWN (a kernel name can change at the next boot).
fn status_lines(t: &Tab) -> Result<Vec<String>> {
    let s = crate::zmag::zfs::status(&t.id)?;
    // Without lsblk the drives are still listed, by name only.
    let ids = crate::zmag::drives::list().map(|f| f.ids).unwrap_or_default();
    Ok(status_text(&t.id, &s, &ids))
}

fn status_text(
    zmag: &str,
    s: &crate::zmag::zfs::Status,
    ids: &std::collections::BTreeMap<String, crate::zmag::drives::DriveId>,
) -> Vec<String> {
    let scan = if s.scan.is_empty() { "none yet" } else { s.scan.as_str() };
    let mut out = vec![
        format!("zmag     {zmag}"),
        format!("state    {}", s.state),
        format!("layout   {}", s.layout),
        format!("errors   {}", s.errors),
        format!("scan     {scan}"),
        String::new(),
        format!("{:<16}{:<10}{:>6}{:>7}{:>7}  serial · wwn", "drive", "state", "read", "write", "cksum"),
    ];
    out.extend(s.drives.iter().map(|d| {
        let id = ids.get(&d.name).map(|i| i.label()).unwrap_or_default();
        format!("{:<16}{:<10}{:>6}{:>7}{:>7}  {}", d.name, d.state, d.read, d.write, d.cksum, util::esc(&id))
            .trim_end()
            .to_string()
    }));
    out
}

/// The raw drives a new zmag can be made of, and those left out.
fn drive_lines(d: &ZData) -> Result<Vec<String>> {
    let mut found = crate::zmag::drives::list()?;
    crate::zmag::drives::mark_failing(&mut found.raw, &d.failing);
    let mut out = vec![format!("{:<10}{:<12}{:<26}{:<22}note", "drive", "size", "model", "serial")];
    for r in &found.raw {
        let note = if r.failing { "SMART FAILING: not used".to_string() } else { r.note() };
        out.push(format!(
            "{:<10}{:<12}{:<26}{:<22}{note}",
            r.name,
            util::human(r.size),
            util::esc(&r.model),
            util::esc(&r.serial)
        ));
    }
    if found.raw.is_empty() {
        out.push("no raw, unused drives".into());
    }
    for l in &found.left_out {
        out.push(format!("left out  {}: {}", util::esc(&l.drive), util::esc(&l.why)));
    }
    Ok(out)
}

/// A zmag's snapshots: name, created, used, held.
fn snapshot_lines(t: &Tab) -> Result<Vec<String>> {
    let snaps = crate::zmag::zfs::snapshots(&t.id)?;
    let mut out = vec![format!("{:<60}{:<22}{:<12}held", "snapshot", "created", "used")];
    out.extend(snaps.iter().map(|s| {
        let when = time::iso_utc(s.created);
        format!("{:<60}{when:<22}{:<12}{}", s.name, util::human(s.used), if s.held() { "yes" } else { "" })
    }));
    if snaps.is_empty() {
        out.push(format!("no snapshots on {} (they are made outside Magvault)", t.id));
    }
    Ok(out)
}

/// The SMART panel as text.
fn smart_lines(s: &crate::zmag::smart::Smart) -> Vec<String> {
    [
        ("model", &s.model),
        ("health", &s.health),
        ("temperature", &s.temperature),
        ("power on", &s.power_on_hours),
        ("reallocated", &s.reallocated),
        ("pending sect", &s.pending),
        ("self-test", &s.last_self_test),
    ]
    .iter()
    .map(|(k, v)| format!("  {k:<13}{}", util::esc(v)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_names_each_drive_by_its_serial_and_says_when_no_scrub_ran() {
        let s = crate::zmag::zfs::parse_status(
            "  pool: zmag-02\n state: ONLINE\nconfig:\n\n\tNAME        STATE     READ WRITE CKSUM\n\tzmag-02     ONLINE       0     0     0\n\t  mirror-0  ONLINE       0     0     0\n\t    sdb     ONLINE       0     0     0\n\t    sdc     ONLINE       0     0     0\n\nerrors: No known data errors\n",
        );
        let id = crate::zmag::drives::DriveId { serial: "ZA1B2C3D".into(), wwn: "0x5000c500a1b2c3d4".into() };
        let ids = [("sdb".to_string(), id)].into_iter().collect();
        let t = status_text("zmag-02", &s, &ids);
        assert!(t.contains(&"scan     none yet".to_string()), "{t:#?}");
        assert!(t.iter().any(|l| l.starts_with("sdb") && l.ends_with("  ZA1B2C3D · 0x5000c500a1b2c3d4")), "{t:#?}");
        assert!(t.iter().any(|l| l.starts_with("sdc") && l.ends_with('0')), "no id known: the name alone\n{t:#?}");
    }

    fn d() -> ZData {
        let t = |id: &str, place| Tab {
            id: id.into(),
            role: Some(Role::Primary),
            place,
            health: String::new(),
            size: 0,
            alloc: 0,
            last_seen: String::new(),
        };
        ZData {
            tabs: vec![
                t("zmag-01", Place::Local { mounted: true }),
                t("zmag-02", Place::Away { station: crate::zmag::store::Station::Local }),
            ],
            mags_root: "/srv/mags".into(),
            ..ZData::default()
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn each_action_is_checked_before_the_helper_is_called() {
        let d = d();
        assert_eq!(op(&d, "import", &[]).unwrap(), Op::Import);
        assert_eq!(op(&d, "eject", &s(&["zmag-01"])).unwrap(), Op::Export("zmag-01".into()));
        assert!(op(&d, "eject", &s(&["zmag-02"])).unwrap_err().msg().contains("not plugged in here"));
        assert!(op(&d, "clear", &[]).unwrap_err().msg().contains("nothing waits"));
        let r = op(&d, "replace", &s(&["zmag-01", "sdg", "/dev/sdm"])).unwrap();
        assert_eq!(r, Op::Replace { pool: "zmag-01".into(), old: "sdg".into(), new: "sdm".into() });
        assert!(op(&d, "smart", &s(&["sda1"])).is_err(), "a partition, not a disk");
        assert_eq!(
            op(&d, "hold", &s(&["zmag-01@daily-2026-12-01"])).unwrap(),
            Op::Hold("zmag-01@daily-2026-12-01".into())
        );
        assert!(op(&d, "destroy", &s(&["zmag-02@x"])).is_err(), "not plugged in");
        assert!(op(&d, "scrub", &[]).is_err());
        assert!(is_root_action("new") && !is_root_action("copy"));
    }

    #[test]
    fn the_smart_panel_as_text() {
        let smart = crate::zmag::smart::Smart { model: "HGST".into(), health: "PASSED".into(), ..Default::default() };
        let l = smart_lines(&smart);
        assert_eq!((l[0].as_str(), l[1].as_str()), ("  model        HGST", "  health       PASSED"));
    }
}
