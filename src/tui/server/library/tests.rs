//! Fixtures for the Library screen's tests (the shared ones, `tui::library::fixtures`, on
//! the server's App), and the tests of the screen as the server TUI draws it.

pub(super) use super::super::tests::{admin, app, ch, key, press, screen};
use super::*;
use crate::tui::library::fixtures;

/// The Library screen: Bamba (open) and Karoo (closed); Bamba's warm and cold mags; the
/// warm mag's three clips.
pub(super) fn library() -> App {
    let mut a = admin();
    press(&mut a, &[ch('l')]);
    fixtures::fill(&mut a.lib);
    a
}

#[test]
fn the_four_panes_and_the_strip_at_both_sizes() {
    let mut a = library();
    a.lib.names.insert(fixtures::WARM.into(), "2025_05_17_Bamba_Cutaways_FX6_Mag01".into());
    for (w, h) in [(120, 36), (150, 42)] {
        let s = screen(&a, w, h);
        for want in [
            "Projects",
            "Mags",
            "Clips",
            "Details",
            "▶ Bamba Cutaways",
            "Closed",
            "17 May 2025 FX6 Mag 01",
            "25, 50 fps · 2/3 logged",
            "20250412_55d0aa",
            "25 fps · 0/9 logged",
            "warm",
            "cold",
            "A001_C002.mov",
            "Bamba Cutaways: 2 mags   warm 1   cold 1   coming back 0",
            "e export",
        ] {
            assert!(
                crate::tui::testing::row_has(&s.replace(" · ", " "), &want.replace(" · ", " ")),
                "{w}x{h}: {want}\n{s}"
            );
        }
    }
    // A deep camera path keeps its file name at 120x36.
    a.lib.clips[2].rel = "PRIVATE/AVCHD/BDMV/STREAM/00000.MTS".into();
    a.lib.csel = 2;
    let s = screen(&a, 120, 36);
    assert!(s.contains("STREAM/00000.MTS") && s.contains('…'), "{s}");
}

#[test]
fn the_search_lists_the_mags_found_with_their_project_and_matching_clips() {
    let mut a = library();
    press(&mut a, &[ch('/'), ch('l'), ch('i'), ch('o'), ch('n')]);
    let s = screen(&a, 120, 36);
    assert!(s.contains("Search") && s.contains("lion") && s.contains("Enter search   Esc close"), "{s}");
    assert_eq!(press(&mut a, &[key(ratatui::crossterm::event::KeyCode::Enter)]), [Action::LibLoad]);
    a.lib.search.as_mut().unwrap().hits = vec![crate::library::search::Hit {
        mag_id: fixtures::WARM.into(),
        folder: "20250517_0cd8e1".into(),
        status: crate::mag::store::MagStatus::Online,
        name: "2025_05_17_Bamba_Cutaways_FX6_Mag01".into(),
        project_id: fixtures::P.into(),
        matched: 2,
        held: crate::cliplog::Held::of(3, 0),
    }];
    for (w, h) in [(120, 36), (150, 42)] {
        let s = screen(&a, w, h);
        for want in ["1 mag found", "17 May 2025 FX6 Mag 01", "Bamba Cutaways · 2/3 clips", "Enter open"] {
            assert!(s.contains(want) || s.contains("17 May 2025 · FX6 · Mag 01"), "{w}x{h}: {want}\n{s}");
        }
    }
    assert_eq!(press(&mut a, &[key(ratatui::crossterm::event::KeyCode::Enter)]), [Action::LibLoad]);
    assert!(a.lib.search.is_none());
}

#[test]
fn the_project_popup_lists_the_targets_and_its_filter() {
    let mut a = library();
    a.lib.projects.push(crate::library::rows::LibProject {
        id: "lions".into(),
        name: "Lions_At_Home".into(),
        kind: crate::projects::Kind::Real,
        status: crate::projects::store::ProjectStatus::Open,
    });
    press(&mut a, &[ch('c')]);
    for (w, h) in [(120, 36), (150, 42)] {
        let s = screen(&a, w, h);
        for want in ["Copy 20250517_0cd8e1 to:", "▶ Lions At Home", "Open projects. One from the field", "Enter ask"]
        {
            assert!(s.contains(want), "{w}x{h}: {want}\n{s}");
        }
        assert!(!s.contains("▶ Karoo"), "closed: not offered");
    }
    press(&mut a, &[ch('z'), ch('z')]);
    assert!(screen(&a, 120, 36).contains("no open project matches"));
}

fn on_export(name: &str, error: &str) -> crate::library::store::OnExport {
    use crate::library::store::{ExportState, OnExport};
    let state = if error.is_empty() { ExportState::Done } else { ExportState::Failed };
    OnExport { name: name.into(), state, error: error.into(), since: Default::default() }
}

#[test]
fn the_details_show_the_mag_and_the_name_prompt_its_rules() {
    let s = crate::testkit::server("lib-tui-details");
    crate::testkit::project(&s.db, fixtures::P, "Bamba", crate::projects::Kind::Real, Some(25));
    crate::testkit::mag(&s.db, fixtures::WARM, fixtures::P, &[("A/C1.MP4", b"one")]);
    let mut a = library();
    a.lib.detail = crate::library::source::Database::open(&s.cfg).unwrap().detail(fixtures::WARM).unwrap();
    a.lib.detail.as_mut().unwrap().exports = vec![on_export("Bamba-Sel", "")];
    let sc = screen(&a, 120, 36);
    assert!(sc.contains("project   Bamba (Mag 01)"), "{sc}");
    let mut b = library();
    b.lib.detail = a.lib.detail.clone();
    b.lib.detail.as_mut().unwrap().exports = vec![on_export("Full", "the bins are full: add it again to finish it")];
    b.lib.missing.insert(fixtures::WARM.into());
    for (w, h) in [(120, 36), (150, 42)] {
        let sc = screen(&b, w, h);
        for want in ["failed", "the bins are full:", "warm 0   cold 1   coming back 0   ! missing 1"] {
            assert!(sc.contains(want), "{w}x{h} {want}\n{sc}");
        }
    }
    // What people did in the bins since (D38).
    use crate::library::store::Since;
    let on = &mut b.lib.detail.as_mut().unwrap().exports;
    *on = vec![on_export("Gone", ""), on_export("Cuts", "")];
    on[0].since = Since::Removed;
    (on[1].since, on[1].error) = (Since::Changed, "A/C1.MP4 is missing".into());
    for (w, h) in [(120, 36), (150, 42)] {
        let sc = screen(&b, w, h);
        for want in ["removed", "changed", "A/C1.MP4 is missing"] {
            assert!(sc.contains(want), "{w}x{h} {want}\n{sc}");
        }
    }
    // The screen reads again by itself, unless a popup of it is open.
    assert!(a.lib.rereads());
    a.lib.search_open();
    assert!(!a.lib.rereads(), "the words are being typed");
    a.lib.search = None;
    a.lib.export_mag();
    assert!(!a.lib.rereads(), "the name is being typed");
    a.lib.naming = None;
    a.show_tech = true;
    for (w, h) in [(120, 36), (150, 42)] {
        let sc = screen(&a, w, h);
        assert!(sc.contains("mag id") && sc.contains(&fixtures::WARM[..24]), "{w}x{h}\n{sc}");
        assert!(sc.contains(&fixtures::WARM[24..]), "the id's end is shown, not cut: {w}x{h}\n{sc}");
    }
    a.show_tech = false;
    a.lib.detail.as_mut().unwrap().projects.push(("Unassigned".into(), 4));
    let sc = screen(&a, 120, 36);
    assert!(
        sc.contains("projects  Bamba (Mag 01)") && sc.contains("          Unsorted (Mag 04)"),
        "one row each\n{sc}"
    );
    a.lib.detail.as_mut().unwrap().projects.pop();
    let sc = screen(&a, 120, 36);
    for want in [
        "state     warm",
        "camera    sony-pxw-fs5",
        "shoot day 1 Dec 2026",
        "3 B in 1 files",
        "Bamba-Sel",
        "done",
        "mag folder",
    ] {
        assert!(sc.contains(want), "{want}\n{sc}");
    }
    let x = |name: &str, removed| crate::library::ExportName {
        id: name.into(),
        name: name.into(),
        project_id: fixtures::P.into(),
        removed,
    };
    a.lib.exports = vec![x("Bamba-Cutaways", false), x("Old", true)];
    a.lib.export_project();
    let sc = screen(&a, 120, 36);
    for want in [
        "Export every mag of Bamba Cutaways (2)",
        "This project's exports (a name of one adds",
        "Bamba-Cutaways, Old (removed)",
        "Enter export",
    ] {
        assert!(sc.contains(want), "{want}\n{sc}");
    }
    let _ = std::fs::remove_dir_all(&s.root);
}

#[test]
fn a_mag_on_its_way_back_says_so_in_its_row_and_its_details_name_its_copies() {
    use crate::library::source::MagDetail;
    use crate::library::store::{OpenPull, PullStatus};
    use crate::zmag::Role;
    let mut a = library();
    press(&mut a, &[key(ratatui::crossterm::event::KeyCode::Tab)]);
    a.lib.msel = 1;
    a.lib.names.insert(fixtures::COLD.into(), "2026_11_27_Bamba_Cutaways_FX6_Mag02".into());
    let mag = crate::mag::store::Mag {
        id: fixtures::COLD.into(),
        status: crate::mag::store::MagStatus::Cold,
        shoot_date: "2026-11-27".into(),
        facts: crate::mag::store::MagFacts { location: "Serengeti".into(), ..Default::default() },
        camera_profile_id: Some("sony-fx6".into()),
        mixed_cameras: false,
        folder: String::new(),
        project_id: String::new(),
        file_format: String::new(),
        gamma: String::new(),
        gamut: String::new(),
        source_label: String::new(),
        ingested_by: "made@up".into(),
        came: crate::access::came::Came { person: "Sipho Ncube".into(), computer: "sipho-laptop".into() },
        ingested_at: String::new(),
        updated_at: String::new(),
        notes: String::new(),
    };
    a.lib.detail = Some(MagDetail {
        mag,
        files: 11,
        bytes: 118_000_000_000,
        exports: Vec::new(),
        projects: vec![("Bamba_Cutaways".into(), 2)],
        copies: vec![
            ("zmag-03".into(), Role::Primary, "2026-12-14T08:00:00Z".into()),
            ("zmag-07".into(), Role::Backup, "2026-12-02T08:00:00Z".into()),
        ],
        not_back: "a file did not match".into(),
    });
    for (w, h) in [(120, 36), (150, 42)] {
        let s = screen(&a, w, h);
        assert!(s.contains("zmag-03") && s.contains("not brought back:"), "{w}x{h}\n{s}");
        assert!(s.contains("taken in by Sipho Ncube") && !s.contains("made@up"), "{w}x{h}\n{s}");
    }
    let pull = OpenPull {
        id: fixtures::X.into(),
        mag_id: fixtures::COLD.into(),
        folder: "20250412_55d0aa".into(),
        export_id: String::new(),
        export_name: String::new(),
        by: "anna".into(),
        reason: String::new(),
        asked_at: "2026-12-24T10:00:00Z".into(),
        zmag_id: "zmag-03".into(),
        held_by: "zmag-03 or zmag-07".into(),
        status: PullStatus::DockNeeded,
    };
    a.lib.pulls.insert(fixtures::COLD.into(), pull);
    for (w, h) in [(120, 36), (150, 42)] {
        let s = screen(&a, w, h);
        assert!(
            s.contains("○ dock zmag-03 or zmag-07  ") || s.contains("○ coming back · dock zmag-03 or zmag-07"),
            "{s}"
        );
        assert!(s.contains("○ coming back · dock zmag-03") && !s.contains("not brought back"), "{w}x{h}\n{s}");
        assert!(s.contains("x cancel the request"), "{w}x{h}\n{s}");
    }
    press(&mut a, &[ch('x')]);
    assert!(screen(&a, 120, 36).contains("It was asked by anna."), "{}", screen(&a, 120, 36));
}
