//! Fixtures for the Library screen's tests (the shared ones, `tui::library::fixtures`, on
//! the server's App), and the tests of the screen as the server TUI draws it.

pub(super) use super::super::tests::{app, ch, key, press, screen};
use super::*;
use crate::tui::library::fixtures;

/// The Library screen: Bamba (open) and Karoo (closed); Bamba's warm and cold mags; the
/// warm mag's three clips.
pub(super) fn library() -> App {
    let mut a = app();
    press(&mut a, &[ch('l')]);
    fixtures::fill(&mut a.lib);
    a
}

/// The export Bamba-Cutaways with the warm mag's second clip and a clip of the cold mag.
pub(super) fn with_export(a: &mut App) {
    fixtures::with_export(&mut a.lib);
}

#[test]
fn the_four_panes_and_the_strip_at_both_sizes() {
    let mut a = library();
    with_export(&mut a);
    for (w, h) in [(120, 36), (150, 42)] {
        let s = screen(&a, w, h);
        for want in [
            "1 Projects",
            "2 Mags",
            "3 Clips",
            "4 Player and export list",
            "▶ Bamba_Cutaways",
            "closed",
            "20250517_0cd8e1",
            "warm",
            "cold",
            " +A001_C002.mov",
            "Export list (exportcard.txt)",
            "name  Bamba-Cutaways",
            "B002_C010.mov",
            "e starts the export.",
            "Export list   warm 1   cold 1   pulling 0",
            "a add to list · e export",
        ] {
            assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
        }
    }
    // A deep camera path keeps its file name at 120x36 (serval retest 5a74744, finding 6).
    a.lib.clips[2].rel = "PRIVATE/AVCHD/BDMV/STREAM/00000.MTS".into();
    let s = screen(&a, 120, 36);
    assert!(s.contains("STREAM/00000.MTS") && s.contains('…'), "{s}");
}

#[test]
fn a_started_export_shows_its_cold_pull_and_the_name_prompt_its_rules() {
    let mut a = library();
    assert!(screen(&a, 120, 36).contains("no export open: a asks for its name"));
    with_export(&mut a);
    fixtures::started(&mut a.lib);
    let s = screen(&a, 120, 36);
    assert!(s.contains("started 2026-12-08T21:00:00Z"), "{s}");
    assert!(s.contains("pull requested: 20250412_55d0aa"), "{s}");
    let mut a = library();
    let x =
        crate::library::ExportName { id: "x".into(), name: "Bamba-Cutaways".into(), project_id: fixtures::P.into() };
    a.lib.exports = vec![x];
    assert!(screen(&a, 120, 36).contains("(1 earlier: its name reopens it)"));
    a.lib.add();
    let s = screen(&a, 120, 36);
    for want in
        ["An export of Bamba_Cutaways", "Its exports (type one's name", "Bamba-Cutaways", "Enter create or reopen"]
    {
        assert!(s.contains(want), "{want}\n{s}");
    }
}
