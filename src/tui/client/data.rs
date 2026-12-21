//! What the TUI shows: a snapshot gathered from the same functions the CLI uses (card
//! discovery, field sets, Prepare candidates, server ping, project list, staging). The
//! screens only read it; tests build it by hand.

use crate::cardinfo::{Requirements, Summary};
use crate::client::staging::{self, DumpStatus};
use crate::client::{self, Transport};
use crate::config::ClientConfig;
use crate::discover::{self, Card};
use crate::fieldset::{self, Candidate, FieldSet};
use crate::probe;
use crate::profiles::{self, CameraProfile};
use crate::time::DisplayStyle;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// PLAN.md "Client ↔ server status": ready only when the committer answers.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerState {
    /// Before the first answer: the screen opens before the server is reached.
    Connecting,
    NotConfigured,
    /// Gate up and `magvault serve` alive (host).
    Ready(String),
    /// Gate up, committer down (host, why).
    CommitterDown(String, String),
    /// Gate not reachable (host, why).
    Offline(String, String),
}

impl ServerState {
    /// Short status for the operator.
    pub fn plain(&self) -> &'static str {
        match self {
            ServerState::Ready(_) => "server ready",
            ServerState::CommitterDown(..) => crate::client::COMMITTER_DOWN,
            ServerState::Offline(..) => "server offline",
            ServerState::NotConfigured => "no server configured",
            ServerState::Connecting => "connecting…",
        }
    }
    pub fn host(&self) -> &str {
        match self {
            ServerState::Ready(h) | ServerState::CommitterDown(h, _) | ServerState::Offline(h, _) => h,
            ServerState::NotConfigured | ServerState::Connecting => "",
        }
    }
}

/// A drive that is not part of a valid set.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // a handful of rows
pub enum DriveRow {
    /// A real disk from lsblk: offered for Prepare (`Ok`) or refused with the reason.
    Disk(Candidate),
    /// A `--scan-root` folder without a valid backup file (tests / demos): never prepared.
    Folder(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub server: ServerState,
    pub staging: PathBuf,
    pub staging_pending: Vec<String>,
    /// Staged mags the server confirmed (kept until a second backup exists).
    pub staging_synced: Vec<String>,
    /// Bytes used by staging and free on its filesystem.
    pub staging_usage: (u64, u64),
    /// `staging_autoclean` (PLAN.md "Client staging cache").
    pub autoclean: bool,
    pub cards: Vec<Card>,
    /// Dump status per card (same order as `cards`).
    pub dump: Vec<DumpStatus>,
    pub sets: Vec<FieldSet>,
    pub drives: Vec<DriveRow>,
    /// Open projects (real, temp on the server, local temps), each with its lock state.
    pub projects: Vec<crate::client::temps::Known>,
    /// Requirements of known projects (project id → requirements).
    pub requirements: BTreeMap<String, Requirements>,
    /// Notes of local temp projects (for the edit screen).
    pub temp_notes: BTreeMap<String, String>,
    /// This client's key is a producer key (may change the Job card); None: never known.
    pub producer: Option<bool>,
    pub cameras: Vec<CameraProfile>,
    /// The locations and people this client has (synced copies, D37, D39), with why a list
    /// may be short (never synced, or synced when).
    pub lists: crate::ingest::PickLists,
    /// The newest entries of the newest daily log, newest first.
    pub activity: Vec<LogEntry>,
    /// How dates and times are shown (magvault.conf).
    pub display: DisplayStyle,
}

impl Snapshot {
    pub fn empty(staging: PathBuf) -> Snapshot {
        Snapshot {
            server: ServerState::Connecting,
            staging,
            staging_pending: Vec::new(),
            staging_synced: Vec::new(),
            staging_usage: (0, 0),
            autoclean: true,
            cards: Vec::new(),
            dump: Vec::new(),
            sets: Vec::new(),
            drives: Vec::new(),
            projects: Vec::new(),
            requirements: BTreeMap::new(),
            temp_notes: BTreeMap::new(),
            producer: None,
            cameras: Vec::new(),
            lists: crate::ingest::PickLists::default(),
            activity: Vec::new(),
            display: DisplayStyle::default(),
        }
    }
    /// The server can commit now.
    pub fn ready(&self) -> bool {
        matches!(self.server, ServerState::Ready(_))
    }
}

/// Card preview for the Card and Details panes (the same probe and guesses as `ingest`).
/// No file list (PLAN.md "Time display": Block 2 is a card summary).
#[derive(Debug, Clone)]
pub struct Preview {
    /// Clips, size, clip time range, frame rate, resolution, GOP.
    pub summary: Summary,
    pub total: u64,
    /// Camera profile id, or why there is no guess (same rule as `ingest`).
    pub camera: Result<String, String>,
    /// Shoot day and where it came from, when it can be guessed.
    pub shoot: Option<(String, String)>,
    /// Camera model read next to live media, with its source (operator confirms).
    pub model_hint: Option<String>,
    /// Models named by live media when the card holds more than one camera.
    pub mixed: Vec<String>,
    /// ffprobe was found (frame rate, resolution, GOP and clip times come from it).
    pub ffprobe: bool,
    /// What the card holds (D40): `video`, `photo` or `mixed`.
    pub kind: String,
    /// Whether this card was dumped here, from its files and its volume: a typed path is
    /// checked as a detected card is ([`with_dump`]).
    pub dump: Option<DumpStatus>,
    /// The card's files, as the dump ledger knows them.
    pub fingerprint: String,
}

pub fn gather(cc: &ClientConfig, scan_roots: &[PathBuf]) -> Snapshot {
    let t = Transport::new(cc);
    let server = match &t {
        None => ServerState::NotConfigured,
        Some(t) => match t.ping() {
            Ok(crate::client::ServerStatus::Ready) => ServerState::Ready(t.describe()),
            Ok(crate::client::ServerStatus::CommitterDown(why)) => ServerState::CommitterDown(t.describe(), why),
            Err(e) => ServerState::Offline(t.describe(), e.msg().lines().next().unwrap_or("").to_string()),
        },
    };
    let online = matches!(server, ServerState::Ready(_) | ServerState::CommitterDown(..));
    let t_online = if online { t.as_ref() } else { None };
    let projects = client::projects(cc, t_online);
    let requirements = client::requirements(cc, t_online);
    let lists = pick_lists(cc, t_online);
    let cameras = profiles::load_cameras(&cc.cameras).profiles;
    let cards = discover::find_cards(&discover::volumes(scan_roots), &cameras);
    let all_drives = fieldset::drives(scan_roots);
    let sets = fieldset::sets(&all_drives);
    let ledger = staging::dumps(cc);
    let dump = cards
        .iter()
        .map(|c| staging::card_status(&ledger, c.fingerprint.as_deref(), c.identity.as_deref(), &cc.staging, &sets))
        .collect();
    let drives = if scan_roots.is_empty() {
        fieldset::candidates()
            .unwrap_or_default()
            .into_iter()
            .filter(|c| !matches!(&c.disk, Ok(d) if d.backup.is_some()))
            .map(DriveRow::Disk)
            .collect()
    } else {
        folder_drives(&all_drives, scan_roots, &cards, &cameras)
    };
    Snapshot {
        server,
        staging: cc.staging.clone(),
        staging_pending: staging::pending(&cc.staging),
        staging_synced: staging::synced(&cc.staging).into_iter().collect(),
        staging_usage: staging::usage(&cc.staging),
        autoclean: cc.staging_autoclean,
        cards,
        dump,
        sets,
        drives,
        projects,
        requirements,
        temp_notes: crate::client::temps::load(cc).into_iter().map(|t| (t.id, t.notes)).collect(),
        producer: client::producer_role(cc, t_online),
        cameras,
        lists,
        activity: recent_log(&cc.logs, 12),
        display: cc.display,
    }
}

/// One entry of a daily log: its line, and the indented context lines written under it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogEntry {
    pub line: String,
    pub context: Vec<String>,
}

/// A daily log file's name: `YYYY-MM-DD.log` (what `log::Log` writes). Any other `*.log` in
/// the folder is not Magvault's (Wave 2 item H: such a file was shown as "Recent activity").
pub fn is_daily_log(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 14
        && name.ends_with(".log")
        && b[..10].iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

/// A log entry line: `2026-11-26T23:33:41Z  INFO   module    message`.
fn is_entry(line: &str) -> bool {
    let b = line.as_bytes();
    let stamp = b.len() > 22
        && b[..20].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        })
        && &line[20..22] == "  ";
    stamp && line[22..].split(' ').next().is_some_and(|l| matches!(l, "DEBUG" | "INFO" | "WARN" | "ERROR"))
}

/// The entries of a daily log's text, oldest first. Indented lines are the context of the
/// entry above; a line that is neither is not shown.
pub fn log_entries(text: &str) -> Vec<LogEntry> {
    let mut out: Vec<LogEntry> = Vec::new();
    for l in text.lines() {
        if is_entry(l) {
            out.push(LogEntry { line: l.to_string(), context: Vec::new() });
        } else if let (Some(c), Some(e)) = (l.strip_prefix("  "), out.last_mut()) {
            e.context.push(c.to_string());
        }
    }
    out
}

/// The newest `n` entries of the newest daily log, newest first.
pub fn recent_log(logs: &Path, n: usize) -> Vec<LogEntry> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(logs)
        .map(|rd| rd.flatten().filter(|e| is_daily_log(&e.file_name().to_string_lossy())).map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let Some(last) = files.last() else { return Vec::new() };
    let text = std::fs::read_to_string(last).unwrap_or_default();
    log_entries(&text).into_iter().rev().take(n).collect()
}

/// Under scan roots (tests): the folders that may become a field set. Not a set already,
/// not a camera layout, not a volume offered as a card, and only one this client can write:
/// a card image mounted read-only (the FX6 PMHOME image, licence files only, no layout) is
/// never offered for preparing.
fn folder_drives(
    all: &[fieldset::Drive],
    roots: &[PathBuf],
    cards: &[discover::Card],
    cameras: &[CameraProfile],
) -> Vec<DriveRow> {
    all.iter()
        .filter(|d| !matches!(d.backup, Ok(Some(_))) && roots.iter().any(|r| d.mount.starts_with(r)))
        .filter(|d| discover::layout_of(&d.mount, cameras).is_none())
        .filter(|d| !cards.iter().any(|c| c.volume.mount == d.mount))
        .filter(|d| crate::sys::writable(&d.mount))
        .map(|d| DriveRow::Folder(d.mount.clone()))
        .collect()
}

/// The locations and people the pickers offer. A list that cannot be read is offered
/// empty, with why: ingest then refuses and says so.
fn pick_lists(cc: &ClientConfig, t_online: Option<&Transport>) -> crate::ingest::PickLists {
    crate::client::pick_lists(cc, t_online)
        .unwrap_or_else(|e| crate::ingest::PickLists { why_short: e.into_msg(), ..Default::default() })
}

/// The preview with the card's dump status, as `ingest` checks it before a pull (the
/// fingerprint of its files and its volume's identity against this client's ledger).
pub fn with_dump(mut p: Preview, path: &Path, cc: &ClientConfig, roots: &[PathBuf]) -> Preview {
    let ledger = staging::dumps(cc);
    let sets = fieldset::sets(&fieldset::drives(roots));
    let identity = discover::identity_of_path(path, roots);
    p.dump = Some(staging::card_status(&ledger, Some(&p.fingerprint), Some(&identity), &cc.staging, &sets));
    p
}

/// Probe a card for the preview (same probe and guesses as `ingest`, nothing printed).
pub fn preview(path: &Path, cameras: &[CameraProfile]) -> Result<Preview, String> {
    let ffprobe = probe::ffprobe_available();
    let p = probe::probe(path, ffprobe).map_err(|e| e.into_msg())?;
    if p.files.is_empty() {
        return Err(format!("{} contains no files", path.display()));
    }
    let hints = crate::camera_meta::read(&p);
    let mixed = if hints.len() > 1 { hints.iter().map(|h| h.model.clone()).collect() } else { Vec::new() };
    let camera = discover::guess_camera(&p, cameras, &hints).map(|c| c.id.clone());
    let model_hint = crate::camera_meta::describe(&hints);
    let shoot = probe::guess_shoot_day(&p).map(|(d, src)| (d, src.to_string()));
    Ok(Preview {
        summary: crate::cardinfo::summarize(&p),
        total: p.total_bytes,
        camera,
        shoot,
        model_hint,
        mixed,
        ffprobe,
        kind: crate::ingest::card_facts(&p).kind,
        dump: None,
        fingerprint: crate::probe::card_fingerprint(&p.files),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::app::App;
    use crate::tui::client::tests::{screen, snapshot};

    #[test]
    fn a_volume_offered_as_a_card_is_not_offered_as_a_drive() {
        let root = crate::testkit::scratch("folder-drives");
        std::fs::create_dir_all(root.join("SPARE")).unwrap();
        std::fs::create_dir_all(root.join("FX6-PMHOME")).unwrap();
        let drive = |n: &str| fieldset::Drive { mount: root.join(n), backup: Ok(None) };
        let card = discover::Card {
            volume: discover::Volume { mount: root.join("FX6-PMHOME"), device: String::new(), fstype: String::new() },
            layout: String::new(),
            camera: None,
            model_hint: None,
            files: 3,
            bytes: 0,
            problem: None,
            fingerprint: None,
            identity: None,
        };
        // READONLY stands for a card image mounted read-only: this client cannot write it.
        let all = [drive("FX6-PMHOME"), drive("SPARE"), drive("READONLY")];
        let rows = folder_drives(&all, std::slice::from_ref(&root), &[card], &[]);
        let mounts: Vec<String> = rows
            .iter()
            .map(|r| match r {
                DriveRow::Folder(p) => p.display().to_string(),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(mounts, [root.join("SPARE").display().to_string()]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_first_frame_says_connecting_not_no_server() {
        let app = App::new(Snapshot::empty(PathBuf::from("/tmp/staging")), Vec::new());
        let s = screen(&app, 120, 36, "connecting");
        assert!(s.contains("○ connecting…") && !s.contains("no server configured"), "{s}");
    }

    #[test]
    fn recent_activity_reads_daily_logs_only_and_keeps_context_with_its_entry() {
        // Wave 2 item H: a non-Magvault *.log in the logs folder sorted after the
        // dated logs and was shown raw (df output, "…img: OK"); context lines showed on their own.
        let dir = std::env::temp_dir().join(format!("magvault-h-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("2026-12-02.log"), "2026-12-02T09:00:00Z  INFO   ingest    older day\n").unwrap();
        std::fs::write(
            dir.join("2026-12-03.log"),
            "2026-12-03T10:00:00Z  INFO   ingest    Mag A ingested\n\
             Filesystem 1K-blocks Used Available\n\
             2026-12-03T10:05:00Z  ERROR  ingest    Ingest of /media/op/CARD failed; nothing committed\n  \
             rsync: connection unexpectedly closed\n\
             2026-12-03T10:06:00Z  WARN   usb       prepare cancelled\n",
        )
        .unwrap();
        std::fs::write(dir.join("check.log"), "Sony-PXW-FS7.img: OK\n/dev/sda1 100G 50G 50G 50% /\n").unwrap();
        let entries = recent_log(&dir, 12);
        let lines: Vec<&str> = entries.iter().map(|e| e.line.as_str()).collect();
        assert_eq!(
            lines,
            vec![
                "2026-12-03T10:06:00Z  WARN   usb       prepare cancelled",
                "2026-12-03T10:05:00Z  ERROR  ingest    Ingest of /media/op/CARD failed; nothing committed",
                "2026-12-03T10:00:00Z  INFO   ingest    Mag A ingested",
            ],
            "the dated log only, entries only (the stray line is dropped)"
        );
        assert_eq!(entries[1].context, vec!["rsync: connection unexpectedly closed".to_string()]);
        assert!(is_daily_log("2026-12-03.log") && !is_daily_log("check.log"));
        assert!(!is_daily_log("2026-12-03.log.1") && !is_daily_log("2026-1-03.log"));
        // On screen: the context line sits right under its entry, indented, never on its own.
        let mut s = snapshot();
        s.activity = entries;
        let app = App::new(s, Vec::new());
        let sc = screen(&app, 150, 42, "activity-context");
        let rows: Vec<&str> = sc.lines().collect();
        let at = rows.iter().position(|r| r.contains("10:05  ✖ Ingest of CARD failed; nothing committed")).expect(&sc);
        assert!(rows[at + 1].contains("          rsync: connection unexpectedly closed"), "{sc}");
        for raw in ["Sony-PXW-FS7.img: OK", "Filesystem 1K-blocks", "older day"] {
            assert!(!sc.contains(raw), "{raw} shown\n{sc}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
