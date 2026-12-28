//! The server's Export bins browser (PLAN.md "Export bins browser";
//! docs/mockups/export-bins.md): the exports found under `bins/`, the selected one's card
//! and its folder on disk. No key here changes an export: Enter opens its project in
//! the Library, where mags are exported; `v` asks serve for a full check of its files (the admin's, D38).
//!
//! Files: this one (the state, its keys and the read), `view`.

use super::{Action, App, Screen};
use crate::config::Config;
use crate::db::Db;
use crate::library::bins::{self, Bin, BinStatus, DiskLine};
use crate::projects::Request;
use crate::tui::input::cycle_in;
use crate::tui::library::{Library, Pane as LibPane, Selected};
use crate::tui::nav;
use crate::tui::question::Question;
use crate::tui::widgets::Note;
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
    /// Why Enter cannot open its project in the Library.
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
    let what = format!(
        "read {exports} from {}",
        cfg.paths.bins.display(),
        exports = crate::util::count(b.list.len(), "export")
    );
    let line = match &b.error {
        Some(e) => format!("export bins not read: {e}"),
        None => format!("export bins refreshed: {what}"),
    };
    let logged = crate::log::Log::new(&cfg.paths.logs).try_write(crate::log::Level::Info, "bins", &line, &[]);
    let mut status = match &b.error {
        Some(e) => format!("not refreshed: {e}"),
        None => format!("refreshed · {exports}", exports = crate::util::count(b.list.len(), "export")),
    };
    if let Err(e) = logged {
        status.push_str(&format!(" (not logged: {e})"));
    }
    app.status = Some(if b.error.is_none() { Note::good(status) } else { Note::warn(status) });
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
            KeyCode::Tab | KeyCode::BackTab => {
                b.pane = cycle_in(&PANES, b.pane, if k.code == KeyCode::Tab { 1 } else { -1 });
                None
            }
            c if nav::moves(c) => {
                let i = nav::step(c, b.sel, b.list.len());
                b.note = None;
                (i != b.sel).then(|| {
                    b.sel = i;
                    Action::BinsLoad
                })
            }
            KeyCode::Enter => self.edit_in_library(),
            KeyCode::Char('r') => Some(Action::BinsRefresh),
            KeyCode::Char('v') => self.ask_full_check(),
            _ => None,
        }
    }

    /// `v`: ask before serve reads every file of the export (PLAN.md D38).
    fn ask_full_check(&mut self) -> Option<Action> {
        if self.producer {
            self.bins.note = Some("only an administrator can have an export checked".into());
            return None;
        }
        if self.busy() {
            return None;
        }
        let b = self.bins.selected()?;
        let copied = b.mags.iter().filter(|m| matches!(m.status, BinStatus::Done | BinStatus::Changed)).count();
        let Some(id) = b.export_id.as_ref().filter(|_| copied > 0 && !b.building) else {
            self.bins.note = Some(format!("{} has no copied mag to check", b.name));
            return None;
        };
        let text = vec![
            format!(
                "Read every file of {} ({mags}) and check its hash?",
                b.name,
                mags = crate::util::count(copied, "mag")
            ),
            "It can take long; copies go first. The result shows here and in the log.".into(),
        ];
        let reqs = vec![Request::export_check(id).ok()?];
        self.popup = Some(super::Popup::Confirm(Question { text, yes: "check it", reqs }));
        None
    }

    /// Enter: the Library on this export's project.
    fn edit_in_library(&mut self) -> Option<Action> {
        let b = self.bins.selected()?;
        let (Some(_), Some(card)) = (b.export_id.as_ref(), b.card.as_ref()) else {
            self.bins.note = Some(match &b.card {
                None => format!("{} has no readable export card: nothing to edit", b.name),
                Some(_) => format!("{} is not in the database: the Library cannot open it", b.name),
            });
            return None;
        };
        let project = card.project_uuid.clone();
        self.screen = Screen::Library;
        self.lib = Library {
            pane: Some(LibPane::Mags),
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
    use crate::library::bins::BinMag;
    use crate::library::card::{CardMag, ExportCard};

    pub const P: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    pub const X: &str = "cce28b9f-0000-4000-8000-0000000000c1";

    fn mag(folder: &str, name: &str, status: BinStatus) -> BinMag {
        BinMag { folder: folder.into(), name: name.into(), status, error: String::new() }
    }

    fn bin(name: &str, project: &str, created: &str, mags: Vec<BinMag>) -> Bin {
        let card = ExportCard {
            name: name.into(),
            project_uuid: P.into(),
            project_name: project.into(),
            created: created.into(),
            created_by: "odofad".into(),
            updated: "2026-11-22T16:15:00".into(),
            notes: "rough cut cutaways".into(),
            mags: mags.iter().map(|m| CardMag { folder: m.folder.clone(), state: m.status.as_str().into() }).collect(),
        };
        Bin {
            name: name.into(),
            dir: format!("/srv/bins/{name}").into(),
            card: Some(card),
            problem: None,
            building: false,
            to_check: 0,
            export_id: Some(X.into()),
            mags,
        }
    }

    /// The browser on the mockup's sample: Bamba-Cutaways (cold) and a done export, and a
    /// folder without a card.
    pub fn browser() -> App {
        use BinStatus::*;
        let mut a = app();
        assert!(matches!(press(&mut a, &[ch('e')]).as_slice(), [Action::BinsLoad]));
        let (m1, m2, m3) = ("20261118_abc123", "20261120_f4e219", "20261121_9c0d11");
        a.bins.list = vec![
            bin(
                "Bamba-Cutaways",
                "Bamba_Cutaways",
                "2026-11-22T14:30:00",
                vec![
                    mag(m1, "2025_11_18_Bamba_Cutaways_FX6_Mag01", Done),
                    mag(m2, "2025_11_20_Bamba_Cutaways_FX6_Mag02", Cold),
                    mag(m3, "2025_11_21_Bamba_Cutaways_FX6_Mag03", Copying),
                ],
            ),
            bin("ACME-Teaser-v2", "ACME_Campaign_2025", "2026-11-18T09:00:00", vec![mag(m1, m1, Done)]),
            Bin {
                name: "Loose".into(),
                dir: "/srv/bins/Loose".into(),
                card: None,
                problem: Some("no exportcard.txt in this folder".into()),
                building: false,
                to_check: 0,
                export_id: None,
                mags: Vec::new(),
            },
        ];
        let line = |depth, name: &str, note: &str| DiskLine { depth, name: name.into(), note: note.into() };
        a.bins.disk = vec![
            line(0, "bins/Bamba-Cutaways/", ""),
            line(1, "exportcard.txt", ""),
            line(1, "exportcard.txt.backup", ""),
            line(1, "20261118_abc123/", ""),
            line(2, "A001_C001.mov", ""),
            line(1, "20261120_f4e219/", "no files yet"),
            line(1, "20261121_9c0d11/", "copying"),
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
        press(&mut a, &[key(KeyCode::Tab)]);
        assert_eq!(a.bins.pane, Pane::Card);
        press(&mut a, &[key(KeyCode::Tab)]);
        assert_eq!(a.bins.pane, Pane::Disk);
        press(&mut a, &[key(KeyCode::BackTab), key(KeyCode::BackTab)]);
        assert_eq!(a.bins.pane, Pane::Exports);
        assert!(matches!(press(&mut a, &[ch('r')]).as_slice(), [Action::BinsRefresh]));
        a.status = Some(Note::good("refreshed · 3 exports".into()));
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
        assert_eq!(a.status, Some(Note::good("refreshed · 1 export".to_string())));
        let log = crate::testkit::log_text(&s.cfg.paths.logs);
        assert!(
            crate::tui::testing::row_has(&log, "INFO   bins      export bins refreshed: read 1 export from "),
            "{log}"
        );
        // An account that may not write the log: refreshed all the same, and it says so.
        let mut cfg = s.cfg.clone();
        cfg.paths.logs = s.root.join("not-a-folder");
        std::fs::write(&cfg.paths.logs, b"x").unwrap();
        refresh(&cfg, &mut a);
        let n = a.status.clone().unwrap();
        let (ok, line) = (n.ok(), n.text);
        assert!(ok && line.starts_with("refreshed · 1 export (not logged: "), "{line}");
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn enter_opens_the_project_in_the_library_and_a_folder_without_a_card_cannot() {
        {
            let mut a = browser();
            assert!(matches!(press(&mut a, &[key(KeyCode::Enter)]).as_slice(), [Action::LibLoad]));
            assert_eq!(a.screen, Screen::Library);
            assert_eq!(a.lib.pane(), LibPane::Mags);
            assert_eq!(a.lib.keep().project, P, "the export's project is selected");
            assert!(a.lib.select.is_none() && a.lib.keep().project.is_empty(), "once");
        }
        let mut a = browser();
        a.bins.sel = 2;
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert_eq!(a.screen, Screen::Bins);
        assert!(a.bins.note.as_deref().unwrap().contains("no readable export card"));
        a.bins.sel = 0;
        a.bins.list[0].export_id = None;
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(a.bins.note.as_deref().unwrap().contains("not in the database"));
    }

    #[test]
    fn v_asks_before_a_full_check_and_is_the_admins() {
        use crate::tui::server::Popup;
        let mut a = browser();
        a.producer = true;
        assert!(press(&mut a, &[ch('v')]).is_empty() && a.popup.is_none());
        assert!(a.bins.note.as_deref().unwrap().contains("only an administrator"));
        a.producer = false;
        press(&mut a, &[ch('v')]);
        assert!(matches!(&a.popup, Some(Popup::Confirm(q)) if q.text[0].contains("Bamba-Cutaways (1 mag)")));
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::Submit(r)] if r[0] == Request { id: r[0].id.clone(), ..Request::export_check(X).unwrap() })
        );
        let mut a = browser();
        a.producer = false;
        a.bins.sel = 2;
        assert!(press(&mut a, &[ch('v')]).is_empty() && a.popup.is_none());
        assert!(a.bins.note.as_deref().unwrap().contains("no copied mag to check"));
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
        let s = crate::testkit::server("tui-bins-jump");
        let other = "cce28b9f-0000-4000-8000-0000000000a0";
        crate::testkit::project(&s.db, other, "Aardvark", crate::projects::Kind::Real, Some(25));
        crate::testkit::project(&s.db, P, "Bamba", crate::projects::Kind::Real, Some(25));
        let mag = "cce28b9f-0000-4000-8000-0000000000b1";
        crate::testkit::mag(&s.db, mag, P, &[("A/C1.MP4", b"one")]);
        for r in [Request::export_create(X, P, "Cuts").unwrap(), Request::export_add(X, mag).unwrap()] {
            crate::library::apply::apply_for_test(&s.cfg, &s.db, &r, "op", "2026-11-22T14:30:00Z").unwrap();
        }
        crate::library::export::show_for_test(&s.cfg, "Cuts").unwrap();
        let mut a = app();
        press(&mut a, &[ch('e')]);
        load(&s.cfg, &mut a.bins);
        assert!(matches!(press(&mut a, &[key(KeyCode::Enter)]).as_slice(), [Action::LibLoad]));
        crate::tui::server::library::load(&s.cfg, &mut a.lib);
        let l = &a.lib;
        assert_eq!(l.project().map(|p| p.name.as_str()), Some("Bamba"), "not the first project, {:?}", l.error);
        assert_eq!((l.mags.len(), l.exports.len()), (1, 1), "its mag, and the export by name");
        assert_eq!(l.pane(), LibPane::Mags);
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
