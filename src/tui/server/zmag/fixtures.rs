//! The Zmag manager on the mockup's sample (docs/mockups/zmag-manager.md): seven online mags
//! of two projects, zmag-01 (primary) and zmag-02 (backup) here, zmag-03 on a remote
//! station, one copy running, two queued, one cold-pull request.

use super::{Sudo, ZAct, Zmags};
use crate::library::store::{OpenPull, PullStatus};
use crate::mag::store::{MagSize, MagStatus};
use crate::tui::server::{Action, App};
use crate::zmag::store::{CopyJob, CopyJobStatus, Placement, PlacementStatus, Station};
use crate::zmag::view::{Place, Tab, ZData};
use crate::zmag::Role;

pub const GB: u64 = 1_000_000_000;
pub const ACME: &str = "cce28b9f-0000-4000-8000-0000000000d1";
pub const BAMBA: &str = "cce28b9f-0000-4000-8000-0000000000d2";

/// `20250520_a3f9c2…`: a mag folder whose UUID starts with `short`.
pub fn folder(date: &str, short: &str) -> String {
    format!("{date}_{short}-0000-4000-8000-000000000000")
}

/// The mag id of a folder (its UUID).
pub fn id(folder: &str) -> String {
    folder[9..].to_string()
}

fn mag(date: &str, short: &str, gb: u64, project: &str) -> MagSize {
    let f = folder(date, short);
    MagSize { id: id(&f), folder: f, project_id: project.into(), status: MagStatus::Online, size: gb * GB }
}

fn placed(m: &MagSize, zmag: &str) -> Placement {
    Placement {
        mag_id: m.id.clone(),
        zmag_id: zmag.into(),
        status: PlacementStatus::Complete,
        copy_number: Some(1),
        copied_at: "2025-09-30T11:42:00Z".into(),
        verified_at: String::new(),
        check_asked: false,
        error: String::new(),
    }
}

fn tab(id: &str, role: Role, place: Place, size_tb: u64, used_gb: u64) -> Tab {
    Tab {
        id: id.into(),
        role: Some(role),
        place,
        health: if id == "zmag-03" { String::new() } else { "ONLINE".into() },
        size: size_tb * 1000 * GB,
        alloc: used_gb * GB,
        last_seen: "2025-11-20T09:00:00Z".into(),
    }
}

fn job(m: &MagSize, zmag: &str, status: CopyJobStatus, done_gb: i64) -> CopyJob {
    CopyJob {
        id: format!("job-{}-{zmag}", m.id),
        mag_id: m.id.clone(),
        folder: m.folder.clone(),
        zmag_id: zmag.into(),
        status,
        bytes_total: m.size as i64,
        bytes_done: done_gb * GB as i64,
        requested_by: "auto-backup".into(),
        created_at: "2026-12-09T10:00:00Z".into(),
        error: String::new(),
    }
}

/// An export's request for `m`, waiting for `zmag`.
pub fn pull(m: &MagSize, zmag: &str) -> OpenPull {
    OpenPull {
        id: "pull-1".into(),
        mag_id: m.id.clone(),
        folder: m.folder.clone(),
        export_id: "export-1".into(),
        export_name: "Bamba_Cutaways".into(),
        by: "magvault".into(),
        reason: String::new(),
        asked_at: "2026-12-20T10:00:00Z".into(),
        zmag_id: zmag.into(),
        held_by: zmag.into(),
        status: PullStatus::DockNeeded,
    }
}

pub fn data() -> ZData {
    let mags = vec![
        mag("20250520", "a3f9c2", 84, ACME),
        mag("20250519", "c41d77", 212, ACME),
        mag("20250518", "7be410", 96, ACME),
        mag("20250517", "0cd8e1", 140, ACME),
        mag("20250412", "55d0aa", 61, BAMBA),
        mag("20250410", "11ab90", 118, BAMBA),
        mag("20250408", "9e0042", 77, BAMBA),
    ];
    let p = |i: usize, z: &str| placed(&mags[i], z);
    let placements = vec![
        p(1, "zmag-01"),
        p(2, "zmag-01"),
        p(2, "zmag-02"),
        p(3, "zmag-01"),
        p(3, "zmag-02"),
        p(4, "zmag-01"),
        p(4, "zmag-03"),
        p(5, "zmag-02"),
        p(6, "zmag-01"),
        p(6, "zmag-02"),
    ];
    let jobs = vec![
        job(&mags[1], "zmag-02", CopyJobStatus::Running, 87),
        job(&mags[5], "zmag-02", CopyJobStatus::Queued, 0),
        job(&mags[4], "zmag-02", CopyJobStatus::Queued, 0),
    ];
    let pulls = vec![pull(&mags[4], "zmag-03")];
    ZData {
        names: names_of(&mags),
        all_mags: mags.clone(),
        bin: Vec::new(),
        waiting: Vec::new(),
        mags_root: "/mnt/magvault/mags".into(),
        mags,
        projects: vec![(ACME.into(), "ACME_Campaign_2025".into()), (BAMBA.into(), "Bamba".into())],
        tabs: vec![
            tab("zmag-01", Role::Primary, Place::Local { mounted: true }, 15, 3500),
            tab("zmag-02", Role::Backup, Place::Local { mounted: true }, 15, 3200),
            tab("zmag-03", Role::Backup, Place::Away { station: Station::Remote("station-2".into()) }, 15, 0),
        ],
        placements,
        may_fail: [("zmag-01".to_string(), 1), ("zmag-02".to_string(), 2)].into(),
        jobs,
        pulls,
        server: None,
        others: vec!["tank".into()],
        failing: Default::default(),
        error: None,
    }
}

/// Display names (PLAN.md D2): the shoot day from the folder, then FX6 and the order.
fn names_of(mags: &[MagSize]) -> std::collections::BTreeMap<String, String> {
    let name = |i: usize, f: &str| format!("{}_{}_{}_Bamba_FX6_Mag{:02}", &f[..4], &f[4..6], &f[6..8], i + 1);
    mags.iter().enumerate().map(|(i, m)| (m.folder.clone(), name(i, &m.folder))).collect()
}

/// The admin on the Zmag manager with the sample read.
pub fn zmag_app() -> App {
    let mut a = crate::tui::server::tests::admin();
    assert_eq!(a.open_zmag(), Some(Action::Zmag(ZAct::Load)));
    a.zmag = Zmags { sudo: Sudo::Asks, ..Zmags::default() };
    a.zmag.set_data(data());
    a
}

#[test]
fn the_sample_has_mags_with_none_one_and_two_copies() {
    let d = data();
    let n: Vec<usize> = d.mags.iter().map(|m| d.copies(&m.id).len()).collect();
    assert_eq!(n, [0, 1, 2, 2, 2, 1, 2]);
    assert_eq!(id(&folder("20250520", "a3f9c2")), "a3f9c2-0000-4000-8000-000000000000");
}
