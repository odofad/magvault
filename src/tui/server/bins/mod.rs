//! The server's Export bins browser (PLAN.md "Export bins browser";
//! docs/mockups/export-bins.md): the exports found under `bins/`, the selected one's card
//! and its folder on disk. Read-only: no key here writes or sends anything. `e` / `l` open
//! the export in the Library, where it is edited.
//!
//! Files: this one (the state, its keys and the read), `view`.

use super::{Action, App, Popup, Screen};
use crate::config::Config;
use crate::db::Db;
use crate::library::bins::{self, Bin, DiskLine};
use crate::tui::library::{Library, Pane as LibPane, Selected};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

pub mod view;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Exports,
    Card,
    Disk,
}

const PANES: [Pane; 3] = [Pane::Exports, Pane::Card, Pane::Disk];

#[derive(Debug, Clone, Default)]
pub struct Bins {
    pub list: Vec<Bin>,
    pub sel: usize,
    pub pane: Pane,
    /// The selected export's folder as it is.
    pub disk: Vec<DiskLine>,
    /// Why `e` / `l` cannot open it in the Library.
    pub note: Option<String>,
    pub error: Option<String>,
}

impl Bins {
    pub fn selected(&self) -> Option<&Bin> {
        self.list.get(self.sel)
    }
}

/// Walk `bins/` again (the database read-only), keeping the selection on the same export.
pub fn load(cfg: &Config, b: &mut Bins) {
    let keep = b.selected().map(|x| x.name.clone());
    let read = Db::open_readonly(&cfg.paths.db_file()).and_then(|db| bins::scan(cfg, &db));
    match read {
        Ok(list) => {
            b.error = None;
            b.list = list;
        }
        Err(e) => b.error = Some(e.into_msg()),
    }
    b.sel =
        keep.and_then(|n| b.list.iter().position(|x| x.name == n)).unwrap_or(b.sel).min(b.list.len().saturating_sub(1));
    b.disk = b.selected().map(bins::on_disk).unwrap_or_default();
}

/// `r`: read `bins/` again, say so in the status line and write an INFO line (`bins`) to
/// the server log when this account may (the producer's may not: then the status says the
/// line was not written, and nothing is printed over the screen).
pub fn refresh(cfg: &Config, app: &mut App) {
    load(cfg, &mut app.bins);
    let b = &app.bins;
    let what = format!("read {} export(s) from {}", b.list.len(), cfg.paths.bins.display());
    let line = match &b.error {
        Some(e) => format!("export bins not read: {e}"),
        None => format!("export bins refreshed: {what}"),
    };
    let logged = crate::log::Log::new(&cfg.paths.logs).try_write(crate::log::Level::Info, "bins", &line, &[]);
    let mut status = match &b.error {
        Some(e) => format!("not refreshed: {e}"),
        None => format!("refreshed · {} export(s)", b.list.len()),
    };
    if let Err(e) = logged {
        status.push_str(&format!(" (not logged: {e})"));
    }
    app.status = Some((b.error.is_none(), status));
}

impl App {
    /// The browser from the dashboard (`e`): read from `bins/`.
    pub fn open_bins(&mut self) -> Action {
        self.screen = Screen::Bins;
        self.bins = Bins::default();
        Action::BinsLoad
    }

    /// A key on the Export bins screen (no popup open).
    pub fn bins_key(&mut self, k: KeyEvent) -> Option<Action> {
        let b = &mut self.bins;
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                self.status = None;
                Some(Action::Refresh)
            }
            KeyCode::F(1) => {
                self.popup = Some(Popup::Help);
                None
            }
            KeyCode::Char('d') => {
                self.show_tech = !self.show_tech;
                None
            }
            KeyCode::Tab => {
                b.pane = PANES[(PANES.iter().position(|&p| p == b.pane).unwrap_or(0) + 1) % PANES.len()];
                None
            }
            KeyCode::BackTab => {
                b.pane = PANES[(PANES.iter().position(|&p| p == b.pane).unwrap_or(0) + PANES.len() - 1) % PANES.len()];
                None
            }
            KeyCode::Up | KeyCode::Down => {
                let d: i32 = if k.code == KeyCode::Up { -1 } else { 1 };
                let i = (b.sel as i32 + d).clamp(0, b.list.len().saturating_sub(1) as i32) as usize;
                b.note = None;
                (i != b.sel).then(|| {
                    b.sel = i;
                    Action::BinsLoad
                })
            }
            KeyCode::Enter => {
                b.pane = Pane::Card;
                None
            }
            KeyCode::Char('r') => Some(Action::BinsRefresh),
            KeyCode::Char('e' | 'l') => self.edit_in_library(),
            _ => None,
        }
    }

    /// `e` / `l`: the Library on this export's project, its export list open.
    fn edit_in_library(&mut self) -> Option<Action> {
        let b = self.bins.selected()?;
        let (Some(id), Some(card)) = (b.export_id.clone(), b.card.as_ref()) else {
            self.bins.note = Some(match &b.card {
                None => format!("{} has no readable export card: nothing to edit", b.name),
                Some(_) => format!("{} is not in the database: the Library cannot open it", b.name),
            });
            return None;
        };
        let project = card.project_uuid.clone();
        self.screen = Screen::Library;
        self.lib = Library {
            export_id: id,
            pane: Some(LibPane::Export),
            select: Some(Selected { project, ..Selected::default() }),
            ..Library::default()
        };
        Some(Action::LibLoad)
    }
}

#[cfg(test)]
pub(super) mod fixtures {
    //! The browser on the mockup's sample, for this module's tests and the drawing's.
    use super::super::tests::{app, ch, press};
    use super::*;
    use crate::library::bins::{BinClip, BinStatus};
    use crate::library::card::{CardClip, ExportCard};

    pub const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    pub const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    fn clip(folder: &str, name: &str, status: BinStatus, points: (&str, &str)) -> BinClip {
        BinClip {
            mag_folder: folder.into(),
            original_filename: name.into(),
            in_point: points.0.into(),
            out_point: points.1.into(),
            status,
        }
    }

    fn bin(name: &str, project: &str, created: &str, clips: Vec<BinClip>) -> Bin {
        let card = ExportCard {
            name: name.into(),
            project_uuid: P.into(),
            project_name: project.into(),
            created: created.into(),
            created_by: "odofad".into(),
            updated: "2026-11-22T16:15:00".into(),
            notes: "rough cut cutaways".into(),
            clips: clips
                .iter()
                .map(|c| CardClip {
                    mag_folder: c.mag_folder.clone(),
                    original_filename: c.original_filename.clone(),
                    source_path: String::new(),
                    in_point: c.in_point.clone(),
                    out_point: c.out_point.clone(),
                })
                .collect(),
            ..ExportCard::default()
        };
        Bin {
            name: name.into(),
            dir: format!("/srv/bins/{name}").into(),
            card: Some(card),
            problem: None,
            export_id: Some(X.into()),
            clips,
        }
    }

    /// The browser on the mockup's sample: Bamba-Cutaways (cold) and a done export, and a
    /// folder without a card.
    pub fn browser() -> App {
        use BinStatus::*;
        let mut a = app();
        assert!(matches!(press(&mut a, &[ch('e')]).as_slice(), [Action::BinsLoad]));
        let (m1, m2) = ("20261118_abc123", "20261120_f4e219");
        a.bins.list = vec![
            bin(
                "Bamba-Cutaways",
                "Bamba_Cutaways",
                "2026-11-22T14:30:00",
                vec![
                    clip(m1, "A001_C001.mov", Done, ("", "")),
                    clip(m1, "A001_C002.mov", Done, ("00:01:12", "00:01:45")),
                    clip(m1, "A001_C003.mov", Copying, ("", "")),
                    clip(m2, "B002_C004.mov", Warm, ("", "")),
                    clip(m2, "B002_C005.mov", Cold, ("00:00:20", "00:00:48")),
                    clip(m2, "B002_C006.mov", Cold, ("", "")),
                ],
            ),
            bin(
                "ACME-Teaser-v2",
                "ACME_Campaign_2025",
                "2026-11-18T09:00:00",
                vec![clip(m1, "A001_C001.mov", Done, ("", ""))],
            ),
            Bin {
                name: "Loose".into(),
                dir: "/srv/bins/Loose".into(),
                card: None,
                problem: Some("no exportcard.txt in this folder".into()),
                export_id: None,
                clips: Vec::new(),
            },
        ];
        let line = |depth, name: &str, note: &str| DiskLine { depth, name: name.into(), note: note.into() };
        a.bins.disk = vec![
            line(0, "bins/Bamba-Cutaways/", ""),
            line(1, "exportcard.txt", ""),
            line(1, "exportcard.txt.backup", ""),
            line(1, "20261118_abc123/", ""),
            line(2, "A001_C001.mov", ""),
            line(2, "A001_C003.mov", "copying"),
            line(1, "20261120_f4e219/", "no files yet"),
        ];
        a
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press};
    use super::fixtures::*;
    use super::*;

    #[test]
    fn the_dashboard_opens_the_browser_and_its_keys_move_and_read_again() {
        let mut a = browser();
        assert_eq!(a.screen, Screen::Bins);
        assert!(matches!(press(&mut a, &[key(KeyCode::Down)]).as_slice(), [Action::BinsLoad]));
        assert_eq!(a.bins.sel, 1);
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]);
        assert_eq!(a.bins.sel, 2, "the list ends");
        press(&mut a, &[key(KeyCode::Enter)]);
        assert_eq!(a.bins.pane, Pane::Card, "Enter opens the export");
        press(&mut a, &[key(KeyCode::Tab)]);
        assert_eq!(a.bins.pane, Pane::Disk);
        press(&mut a, &[key(KeyCode::BackTab), key(KeyCode::BackTab)]);
        assert_eq!(a.bins.pane, Pane::Exports);
        assert!(matches!(press(&mut a, &[ch('r')]).as_slice(), [Action::BinsRefresh]));
        a.status = Some((true, "refreshed · 3 export(s)".into()));
        assert!(matches!(press(&mut a, &[key(KeyCode::Esc)]).as_slice(), [Action::Refresh]));
        assert_eq!(a.screen, Screen::Dashboard);
        assert!(a.status.is_none(), "the refresh line stays with the browser");
    }

    #[test]
    fn r_reads_again_says_refreshed_and_logs_it() {
        let s = crate::testkit::server("tui-bins-refresh");
        std::fs::create_dir_all(s.cfg.paths.bins.join("Cuts")).unwrap();
        let mut a = app();
        press(&mut a, &[ch('e')]);
        refresh(&s.cfg, &mut a);
        assert_eq!(a.bins.list.len(), 1);
        assert_eq!(a.status, Some((true, "refreshed · 1 export(s)".to_string())));
        let log = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(log.contains("INFO   bins      export bins refreshed: read 1 export(s) from "), "{log}");
        // An account that may not write the log: refreshed all the same, and it says so.
        let mut cfg = s.cfg.clone();
        cfg.paths.logs = s.root.join("not-a-folder");
        std::fs::write(&cfg.paths.logs, b"x").unwrap();
        refresh(&cfg, &mut a);
        let (ok, line) = a.status.clone().unwrap();
        assert!(ok && line.starts_with("refreshed · 1 export(s) (not logged: "), "{line}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn e_and_l_open_the_export_in_the_library_and_a_folder_without_a_card_cannot() {
        for k in ['e', 'l'] {
            let mut a = browser();
            assert!(matches!(press(&mut a, &[ch(k)]).as_slice(), [Action::LibLoad]));
            assert_eq!(a.screen, Screen::Library);
            assert_eq!((a.lib.export_id.as_str(), a.lib.pane()), (X, LibPane::Export));
            assert_eq!(a.lib.keep().project, P, "the export's project is selected");
            assert!(a.lib.select.is_none() && a.lib.keep().project.is_empty(), "once");
        }
        let mut a = browser();
        a.bins.sel = 2;
        assert!(press(&mut a, &[ch('e')]).is_empty());
        assert_eq!(a.screen, Screen::Bins);
        assert!(a.bins.note.as_deref().unwrap().contains("no readable export card"));
        a.bins.sel = 0;
        a.bins.list[0].export_id = None;
        assert!(press(&mut a, &[ch('l')]).is_empty());
        assert!(a.bins.note.as_deref().unwrap().contains("not in the database"));
    }

    #[test]
    fn load_reads_the_bins_and_keeps_the_selection() {
        let s = crate::testkit::server("tui-bins-load");
        for n in ["A-first", "B-second"] {
            std::fs::create_dir_all(s.cfg.paths.bins.join(n)).unwrap();
        }
        let mut b = Bins::default();
        load(&s.cfg, &mut b);
        assert_eq!(b.list.len(), 2, "{:?}", b.error);
        b.sel = 1;
        std::fs::create_dir_all(s.cfg.paths.bins.join("0-new")).unwrap();
        load(&s.cfg, &mut b);
        assert_eq!((b.sel, b.selected().unwrap().name.as_str()), (2, "B-second"));
        assert_eq!(b.disk[0].name, "bins/B-second/");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn the_jump_opens_the_export_and_its_project_in_the_library() {
        use crate::projects::{Request, RequestAction};
        let s = crate::testkit::server("tui-bins-jump");
        let other = "cce28b9f-0000-4000-8000-0000000000a0";
        crate::testkit::project(&s.db, other, "Aardvark", crate::ingest::Kind::Real, Some(25));
        crate::testkit::project(&s.db, P, "Bamba", crate::ingest::Kind::Real, Some(25));
        let mag = "cce28b9f-0000-4000-8000-0000000000b1";
        crate::testkit::mag(&s.db, mag, P, &[("A/C1.MP4", b"one")]);
        for (action, fill) in [
            (
                RequestAction::ExportCreate,
                &(|r: &mut Request| (r.name, r.project) = ("Cuts".into(), P.into())) as &dyn Fn(&mut Request),
            ),
            (RequestAction::ExportAdd, &|r: &mut Request| r.clip = crate::testkit::clip_id(mag, 0)),
        ] {
            let mut r = Request::new(action).unwrap();
            r.export = X.into();
            fill(&mut r);
            crate::library::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "2026-11-22T14:30:00Z").unwrap();
        }
        let mut a = app();
        press(&mut a, &[ch('e')]);
        load(&s.cfg, &mut a.bins);
        assert!(matches!(press(&mut a, &[ch('l')]).as_slice(), [Action::LibLoad]));
        crate::tui::server::library::load(&s.cfg, &mut a.lib);
        let l = &a.lib;
        assert_eq!(l.project().map(|p| p.name.as_str()), Some("Bamba"), "not the first project, {:?}", l.error);
        assert_eq!(l.export.as_ref().map(|e| (e.name.as_str(), e.clips.len())), Some(("Cuts", 1)));
        assert_eq!(l.pane(), LibPane::Export);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
