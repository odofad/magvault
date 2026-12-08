//! Fixtures for the Library screen's tests: the screen on two projects, the first with a
//! warm and a cold mag; and an export view of two of its clips.

pub(super) use super::super::tests::{app, ch, key, press, screen};
use super::*;
use crate::library::store::{CopyStatus, PullStatus};
use crate::projects::store::Kind;

pub(super) const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
pub(super) const WARM: &str = "cce28b9f-0000-4000-8000-0000000000b1";
pub(super) const COLD: &str = "cce28b9f-0000-4000-8000-0000000000b2";
pub(super) const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

pub(super) fn clip_id(n: u8) -> String {
    format!("cce28b9f-0000-4000-8000-0000000000d{n}")
}

fn project(id: &str, name: &str, open: bool) -> Project {
    Project {
        id: id.into(),
        name: name.into(),
        kind: Kind::Real,
        open,
        requirements: Default::default(),
        notes: String::new(),
        created_at: String::new(),
        approved_at: String::new(),
        approved_by: String::new(),
        mags: 2,
    }
}

/// The Library screen: Bamba (open) and Karoo (closed); Bamba's warm and cold mags; the
/// warm mag's three clips.
pub(super) fn library() -> App {
    let mut a = app();
    press(&mut a, &[ch('l')]);
    let l = &mut a.lib;
    l.projects =
        vec![project(P, "Bamba_Cutaways", true), project("cce28b9f-0000-4000-8000-0000000000a2", "Karoo", false)];
    l.mags = vec![
        MagState { id: WARM.into(), folder: "20250517_0cd8e1".into(), status: MagStatus::Online },
        MagState { id: COLD.into(), folder: "20250412_55d0aa".into(), status: MagStatus::Cold },
    ];
    l.clips = (1..=3).map(|n| ClipRow { id: clip_id(n), rel: format!("A001_C00{n}.mov") }).collect();
    a
}

fn export_clip(clip: String, mag: &str, folder: &str, status: MagStatus, name: &str) -> ExportClip {
    ExportClip {
        clip_id: clip,
        mag_id: mag.into(),
        mag_folder: folder.into(),
        mag_status: status,
        rel: name.into(),
        original_filename: name.into(),
        in_point: String::new(),
        out_point: String::new(),
        copy_status: CopyStatus::Pending,
    }
}

/// The export Bamba-Cutaways with the warm mag's second clip and a clip of the cold mag.
pub(super) fn with_export(a: &mut App) {
    a.lib.export_id = X.into();
    a.lib.export = Some(ExportView {
        id: X.into(),
        name: "Bamba-Cutaways".into(),
        project_id: P.into(),
        started: String::new(),
        clips: vec![
            export_clip(clip_id(2), WARM, "20250517_0cd8e1", MagStatus::Online, "A001_C002.mov"),
            export_clip(clip_id(9), COLD, "20250412_55d0aa", MagStatus::Cold, "B002_C010.mov"),
        ],
        pulls: Vec::new(),
    });
}

/// The export started: its cold mag's pull requested.
pub(super) fn started(a: &mut App) {
    let e = a.lib.export.as_mut().unwrap();
    e.started = "2026-12-08T21:00:00Z".into();
    e.pulls = vec![ColdPull { id: "p".into(), mag_id: COLD.into(), export_id: X.into(), status: PullStatus::Pending }];
}
