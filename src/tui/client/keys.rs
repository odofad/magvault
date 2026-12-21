//! The client TUI's keys on its screens (dashboard, Ingest, Job card) and while a step
//! runs: they change the state and may return an `Action` (the conventions are in
//! `app`'s module doc). The keys of a popup are with the popup.

use super::app::*;
use super::data::ServerState;
use crate::client::temps::Lock;
use crate::fieldset::SetStatus;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;

const PANES: [Pane; 5] = [Pane::Detected, Pane::Card, Pane::Project, Pane::Details, Pane::Targets];

/// Where a pane is in `PANES` (Left / Right and Tab move through them in this order).
fn pane_index(p: Pane) -> usize {
    match p {
        Pane::Detected => 0,
        Pane::Card => 1,
        Pane::Project => 2,
        Pane::Details => 3,
        Pane::Targets => 4,
    }
}

impl App {
    pub fn on_key(&mut self, k: KeyEvent) -> Option<Action> {
        let ctrl_c = k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c');
        if let Some(j) = &mut self.job {
            // A step is running: x / Ctrl-C abort it, d toggles details, nothing else.
            if (ctrl_c || k.code == KeyCode::Char('x')) && !j.cancelling {
                j.cancelling = true;
                return Some(Action::Cancel);
            }
            if k.code == KeyCode::Char('d') {
                self.show_tech = !self.show_tech;
            }
            return None;
        }
        if k.code == KeyCode::F(1)
            && !matches!(
                self.popup,
                Some(Popup::Password { .. }) | Some(Popup::Input { .. }) | Some(Popup::ProjectForm(_))
            )
        {
            self.popup = Some(Popup::Help(self.screen));
            return None;
        }
        if let Some(Popup::Password { .. }) = &self.popup {
            return self.password_key(k, ctrl_c);
        }
        if ctrl_c {
            return Some(Action::Quit);
        }
        if self.popup.is_some() {
            return self.popup_key(k);
        }
        if matches!(self.screen, Screen::Dashboard | Screen::Ingest) {
            match k.code {
                KeyCode::Char('d') => {
                    self.show_tech = !self.show_tech;
                    return None;
                }
                KeyCode::Char('y') => return self.sync_key(),
                _ => {}
            }
        }
        match self.screen {
            Screen::Dashboard => self.dashboard_key(k),
            Screen::Stub(_) => {
                if k.code == KeyCode::Esc || k.code == KeyCode::Char('q') {
                    self.screen = Screen::Dashboard;
                }
                None
            }
            Screen::Ingest => self.ingest_key(k),
            Screen::JobCard => self.jobcard_key(k),
            Screen::Library => self.library_key(k),
            Screen::Settings => self.settings_key(k),
        }
    }

    pub(super) fn jobcard_key(&mut self, k: KeyEvent) -> Option<Action> {
        let list = self.projects();
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            KeyCode::Up => {
                self.jc_sel = self.jc_sel.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                self.jc_sel = (self.jc_sel + 1).min(list.len().saturating_sub(1));
                None
            }
            KeyCode::Char('r') => {
                self.refreshing = true;
                Some(Action::Refresh)
            }
            KeyCode::Char('e') => {
                let p = list.get(self.jc_sel).cloned()?;
                let online = matches!(self.snap.server, ServerState::Ready(_) | ServerState::CommitterDown(..));
                let why = if self.jc_sending {
                    Some("A Job card change is on its way to the server; wait for the answer.".to_string())
                } else if p.local() {
                    Some(format!(
                        "{} is a local temp project (not on the server yet): change it in Ingest (3 Project, e).",
                        p.label()
                    ))
                } else if self.snap.producer != Some(true) {
                    Some("Only a producer key can change the Job card. This key is read-only for it.".to_string())
                } else if !online {
                    Some("The server is not reachable; the Job card can only be changed online.".to_string())
                } else {
                    None
                };
                let not_producer = !self.jc_sending && !p.local() && self.snap.producer != Some(true);
                match why {
                    Some(w) => {
                        self.popup = Some(Popup::Message(vec![w]));
                        if not_producer {
                            return Some(Action::JobCardRefused {
                                label: p.label(),
                                why: "this key is not a producer key; the Job card is read-only for it".into(),
                            });
                        }
                    }
                    None => {
                        let req = self.snap.requirements.get(&p.id).copied().unwrap_or_default();
                        self.popup = Some(Popup::JobCard { project: p, req, row: 0, error: None });
                    }
                }
                None
            }
            _ => None,
        }
    }

    pub(super) fn sync_key(&mut self) -> Option<Action> {
        let pending = self.snap.staging_pending.len() + self.snap.sets.iter().map(|s| s.pending().len()).sum::<usize>();
        if self.snap.server == ServerState::NotConfigured {
            self.popup = Some(Popup::Message(vec!["No server is configured; mags stay pending here.".into()]));
            None
        } else if pending == 0 {
            self.popup = Some(Popup::Message(vec!["Nothing to sync: no mag is waiting for the server.".into()]));
            None
        } else {
            Some(Action::Sync)
        }
    }

    pub(super) fn open_module(&mut self, c: char) -> Option<Action> {
        match c {
            'i' => {
                self.screen = Screen::Ingest;
                self.pane = Pane::Detected;
                Some(Action::Refresh)
            }
            'j' => {
                self.screen = Screen::JobCard;
                self.jc_sel = self.jc_sel.min(self.projects().len().saturating_sub(1));
                Some(Action::Refresh)
            }
            'g' => {
                self.screen = Screen::Stub(Stub::Logging);
                None
            }
            'l' => self.open_library(),
            'h' => {
                self.screen = Screen::Stub(Stub::ServerDashboard);
                None
            }
            's' => self.open_settings(),
            _ => None,
        }
    }

    pub(super) fn dashboard_key(&mut self, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Char('r') => {
                self.refreshing = true;
                Some(Action::Refresh)
            }
            KeyCode::Up => {
                self.dash_sel = self.dash_sel.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                self.dash_sel = (self.dash_sel + 1).min(MENU.len() - 1);
                None
            }
            KeyCode::Enter => self.open_module(MENU[self.dash_sel].0),
            KeyCode::Char(c) => self.open_module(c),
            _ => None,
        }
    }

    pub(super) fn ingest_key(&mut self, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            KeyCode::Tab | KeyCode::Right => {
                self.pane = PANES[(pane_index(self.pane) + 1) % PANES.len()];
                None
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.pane = PANES[(pane_index(self.pane) + PANES.len() - 1) % PANES.len()];
                None
            }
            KeyCode::Char('l') => {
                self.popup = Some(Popup::Log);
                None
            }
            KeyCode::Up => {
                self.move_cursor(-1);
                None
            }
            KeyCode::Down => {
                self.move_cursor(1);
                None
            }
            KeyCode::Enter => self.enter(),
            KeyCode::Char(' ') if self.pane == Pane::Targets => self.enter(),
            KeyCode::Char('r') => {
                self.refreshing = true;
                self.log("rescan".into());
                Some(Action::Refresh)
            }
            KeyCode::Char('n') => {
                self.popup = Some(Popup::ProjectForm(ProjectForm::new()));
                None
            }
            KeyCode::Char('e') if self.pane == Pane::Project => {
                self.edit_project(self.project.clone());
                None
            }
            KeyCode::Delete if self.pane == Pane::Project => {
                self.delete_project(self.project.clone());
                None
            }
            KeyCode::Char('p') => match self.pull_args() {
                Ok(a) => match self.dumped_note() {
                    Some(text) => {
                        self.popup = Some(Popup::Redump { args: Box::new(a), text });
                        None
                    }
                    None => self.pull_or_ask_mixed(a),
                },
                Err(missing) => {
                    self.popup =
                        Some(Popup::Message(vec!["Pull needs:".to_string(), format!("  {}", missing.join(", "))]));
                    None
                }
            },
            KeyCode::Char('o') => self.open_prepare(),
            KeyCode::Char('c') => self.open_clean(),
            _ => None,
        }
    }

    pub(super) fn move_cursor(&mut self, d: i32) {
        let step = |v: &mut usize, len: usize| {
            if len == 0 {
                *v = 0;
            } else if d < 0 {
                *v = v.saturating_sub(1);
            } else {
                *v = (*v + 1).min(len - 1);
            }
        };
        match self.pane {
            Pane::Detected => step(&mut self.card_sel, self.snap.cards.len() + 1),
            Pane::Card => {}
            Pane::Project => {
                let n = self.projects().len();
                step(&mut self.project_sel, n)
            }
            Pane::Details => step(&mut self.detail_sel, FIELDS.len()),
            Pane::Targets => {
                let n = self.targets().len();
                step(&mut self.target_sel, n)
            }
        }
    }

    pub(super) fn enter(&mut self) -> Option<Action> {
        match self.pane {
            Pane::Detected => self.enter_card(),
            Pane::Card => None,
            Pane::Project => self.open_project_picker(),
            Pane::Details => self.enter_detail(),
            Pane::Targets => self.toggle_target(),
        }
    }

    /// Enter on a detected card: choose it as the source (or type a path on the last row).
    fn enter_card(&mut self) -> Option<Action> {
        if self.card_sel >= self.snap.cards.len() {
            self.popup = Some(Popup::Input { kind: InputKind::ManualPath, text: String::new() });
            return None;
        }
        let c = self.snap.cards[self.card_sel].clone();
        if let Some(p) = &c.problem {
            self.popup = Some(Popup::Message(vec![format!("That card cannot be ingested: {p}")]));
            return None;
        }
        self.choose_source(c.volume.mount)
    }

    /// Enter on the project: the dropdown of open real projects, temps (T), then "new temp project…".
    fn open_project_picker(&mut self) -> Option<Action> {
        // The project dropdown: open real projects, temps (T), then "new temp project…".
        let mut items: Vec<String> = self
            .projects()
            .iter()
            .map(|p| {
                let r = self.snap.requirements.get(&p.id).copied().unwrap_or_default();
                let mut s = p.label();
                if !r.is_empty() {
                    s.push_str(&format!("  · requires {}", r.display()));
                }
                match p.lock {
                    Lock::Free => s.push_str("  · local (e edit, Del delete)"),
                    Lock::Pending(_) => s.push_str("  · local, locked"),
                    _ => {}
                }
                s
            })
            .collect();
        items.push("+ new temp project…".into());
        let sel = self.project_sel.min(items.len() - 1);
        self.popup = Some(Popup::Picker { field: Field::Project, items, sel });
        None
    }

    /// The locations in use, or `None` with a message saying why there are none here.
    fn location_items(&mut self) -> Option<Vec<String>> {
        let lists = &self.snap.lists;
        let names: Vec<String> = lists.locations.iter().filter(|l| l.in_use()).map(|l| l.name.clone()).collect();
        if !names.is_empty() {
            return Some(names);
        }
        let why = if lists.why_short.is_empty() { String::new() } else { format!(" ({})", lists.why_short) };
        self.popup = Some(Popup::Message(vec![
            format!("No locations on this client's list{why}."),
            "A producer or the admin adds them on the server; then connect and sync.".into(),
        ]));
        None
    }

    /// Enter on a detail: a picker of the camera profile's values, or the text to type.
    fn enter_detail(&mut self) -> Option<Action> {
        let field = FIELDS[self.detail_sel];
        let items: Vec<String> = match field {
            Field::Camera => self.snap.cameras.iter().map(|c| c.id.clone()).collect(),
            Field::Format => self.camera().map(|c| c.file_formats.clone()).unwrap_or_default(),
            Field::Gamma => self.camera().map(|c| c.gamma.clone()).unwrap_or_default(),
            Field::Gamut => self.camera().map(|c| c.gamut.clone()).unwrap_or_default(),
            Field::Project => Vec::new(),
            Field::ShootDate => {
                let text = if self.details.shoot_date.is_empty() {
                    String::new()
                } else {
                    self.snap.display.iso_date(&self.details.shoot_date)
                };
                self.popup = Some(Popup::Input { kind: InputKind::ShootDate, text });
                return None;
            }
            Field::Notes => {
                self.popup = Some(Popup::Input { kind: InputKind::Notes, text: self.details.notes.clone() });
                return None;
            }
            Field::Model => {
                let text = self.details.model.clone().unwrap_or_default();
                self.popup = Some(Popup::Input { kind: InputKind::Model, text });
                return None;
            }
            Field::Location => self.location_items()?,
            Field::Operator => {
                let people = self.snap.lists.people.iter().map(|p| p.name.clone());
                people.chain([crate::ingest::NOT_ON_LIST.to_string()]).collect()
            }
        };
        if items.is_empty() {
            self.popup = Some(Popup::Message(vec![if field == Field::Camera {
                "No camera profiles. Missing profile? Admin only.".into()
            } else {
                "Pick the camera first.".into()
            }]));
            return None;
        }
        let current = match field {
            Field::Camera => self.details.camera.clone().unwrap_or_default(),
            Field::Format => self.details.format.clone(),
            Field::Gamma => self.details.gamma.clone(),
            _ => self.details.gamut.clone(),
        };
        let sel = items.iter().position(|i| *i == current).unwrap_or(0);
        self.popup = Some(Popup::Picker { field, items, sel });
        None
    }

    /// Enter on a target: switch it on or off (a set only when it is valid).
    fn toggle_target(&mut self) -> Option<Action> {
        match self.targets().get(self.target_sel).cloned() {
            Some(TargetRow::Staging) => self.use_staging = !self.use_staging,
            Some(TargetRow::Server) => {
                if self.snap.server == ServerState::NotConfigured {
                    self.popup = Some(Popup::Message(vec!["No server is configured in path.conf.".into()]));
                } else {
                    self.use_server = !self.use_server;
                }
            }
            Some(TargetRow::Set(i)) => {
                let s = &self.snap.sets[i];
                if s.status != SetStatus::Valid {
                    self.popup =
                        Some(Popup::Message(vec![format!("{} cannot be a target: {}", s.label, set_state(s))]));
                } else if self.use_set.as_deref() == Some(&s.label) {
                    self.use_set = None;
                } else {
                    self.use_set = Some(s.label.clone());
                }
            }
            Some(TargetRow::Drive(_)) => {
                self.popup = Some(Popup::Message(vec![
                    "Only a valid field set (master + slave) can be a target.".into(),
                    "o opens Prepare for a drive that is not valid.".into(),
                ]))
            }
            None => {}
        }
        None
    }
    pub(super) fn choose_source(&mut self, path: PathBuf) -> Option<Action> {
        self.source = Some(path.clone());
        self.preview = None;
        self.probing = true;
        self.log(format!("card selected   {}", path.display()));
        Some(Action::Probe(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::client_ingest::Via;
    use crate::tui::client::tests::*;

    #[test]
    fn dashboard_then_ingest_and_back() {
        let mut app = App::new(snapshot(), Vec::new());
        let s = screen(&app, 150, 42, "dashboard");
        for want in [
            "MAGVAULT  ·  Dashboard",
            "1 Modules",
            "[i] Ingest",
            "[h] Server dashboard",
            "[s] Settings",
            "2 Server",
            "● server ready",
            "3 Local media",
            "4 Recent activity",
            "Next",
            "1 card(s) detected. Press i to ingest.",
            "q quit",
            "F1 help",
        ] {
            assert!(s.contains(want), "dashboard misses {want:?}\n{s}");
        }
        let acts = press(&mut app, &[ch('i')]);
        assert!(matches!(acts.as_slice(), [Action::Refresh]));
        assert_eq!(app.screen, Screen::Ingest);
        let s = screen(&app, 150, 42, "ingest-empty");
        for want in [
            "1 Detected",
            "2 Card",
            "System time",
            "3 Project",
            "4 Details",
            "5 Targets",
            "[ p  PULL ]",
            "Sony A7S III",
            "A7SIII_128",
            "Next: Pick a card",
            "←→ pane",
            "F1 help",
            "Esc dashboard",
        ] {
            assert!(s.contains(want), "ingest misses {want:?}\n{s}");
        }
        // q does not quit outside the dashboard; Esc returns; q quits there.
        assert!(press(&mut app, &[ch('q')]).is_empty());
        assert_eq!(app.screen, Screen::Ingest);
        press(&mut app, &[key(KeyCode::Esc)]);
        assert_eq!(app.screen, Screen::Dashboard);
        assert!(matches!(press(&mut app, &[ch('q')]).as_slice(), [Action::Quit]));
        // Enter on the menu opens the selected module; stubs return with Esc.
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Enter)]);
        assert!(screen(&app, 120, 36, "stub-logging").contains("Logging comes in Phase 3"));
        press(&mut app, &[key(KeyCode::Esc)]);
        assert_eq!(app.screen, Screen::Dashboard);
    }

    #[test]
    fn one_card_selected_then_pull_uses_the_cli_arguments() {
        let mut app = in_ingest_with_card();
        let s = screen(&app, 150, 42, "ingest-card");
        assert!(s.contains("· selected"), "{s}");
        for want in [
            "Shoot date   30/04/2011  11:30 – 15:43",
            "Clips        2",
            "Total size   50.0 MB",
            "Frame rate   25 fps",
            "Resolution   4K",
            "GOP          long-GOP",
            "Dump status  ● not dumped",
        ] {
            assert!(crate::tui::testing::row_has(&s, want), "card summary misses {want:?}\n{s}");
        }
        assert!(!s.contains("C0001.MP4"), "no file list\n{s}");
        assert!(!s.contains("/media/op/"), "mount paths only with d\n{s}");
        assert!(s.contains("Shoot day  30/04/2011  guessed"), "{s}");
        assert!(s.contains("✗ project"), "{s}");
        // Without a project, p explains what is missing and starts nothing.
        assert!(press(&mut app, &[ch('p')]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m.join(" ").contains("project")));
        press(&mut app, &[key(KeyCode::Esc)]);
        // Project pane (→ →): Enter opens the dropdown, Enter picks the open project.
        press(&mut app, &[key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Enter)]);
        assert!(
            matches!(&app.popup, Some(Popup::Picker { items, .. }) if items[0] == "CardTestFix" && items[1] == "+ new temp project…"),
            "{:?}",
            app.popup
        );
        press(&mut app, &[key(KeyCode::Enter)]);
        assert!(app.missing().is_empty(), "{:?}", app.missing());
        let s = screen(&app, 120, 36, "ingest-ready");
        assert!(s.contains("Ready: press p to pull.") && s.contains("✓ project  ✓ shoot day  ✓ target"), "{s}");
        let acts = press(&mut app, &[ch('p')]);
        let [Action::Pull(a)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(a.base.source, PathBuf::from("/media/op/A7SIII_128"));
        assert_eq!(a.base.project_id.as_deref(), Some("cce28b9f-0000-4000-8000-000000000001"));
        assert_eq!(a.base.camera.as_deref(), Some("sony-a7siii"));
        assert_eq!(a.base.format.as_deref(), Some("XAVC S"));
        assert_eq!(a.base.shoot_date, None, "a guessed shoot day is guessed again by ingest");
        assert!(a.base.yes);
        assert_eq!((a.via, a.mirror_set, a.no_sync), (Via::Staging, false, false));
    }

    #[test]
    fn arrows_move_panes_and_f1_helps_on_every_screen() {
        let mut app = App::new(snapshot(), Vec::new());
        press(&mut app, &[key(KeyCode::F(1))]);
        let s = screen(&app, 150, 42, "help-dashboard");
        assert!(s.contains("Help · Dashboard") && s.contains("h Server dashboard") && s.contains("←→ / Tab"), "{s}");
        press(&mut app, &[key(KeyCode::Esc)]);
        assert!(app.popup.is_none());
        // h: the server dashboard (its own key); s: Settings.
        press(&mut app, &[ch('h')]);
        assert_eq!(app.screen, Screen::Stub(Stub::ServerDashboard));
        press(&mut app, &[key(KeyCode::Esc), ch('s')]);
        assert_eq!(app.screen, Screen::Settings);
        press(&mut app, &[key(KeyCode::Esc), ch('i')]);
        assert_eq!(app.pane, Pane::Detected);
        press(&mut app, &[key(KeyCode::Right)]);
        assert_eq!(app.pane, Pane::Card);
        press(&mut app, &[key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Right)]);
        assert_eq!(app.pane, Pane::Targets);
        press(&mut app, &[key(KeyCode::Right)]);
        assert_eq!(app.pane, Pane::Detected, "wraps");
        press(&mut app, &[key(KeyCode::Left)]);
        assert_eq!(app.pane, Pane::Targets);
        press(&mut app, &[key(KeyCode::F(1))]);
        let s = screen(&app, 150, 42, "help-ingest");
        assert!(
            s.contains("Help · Ingest") && s.contains("red not dumped") && s.contains("While pulling: x aborts"),
            "{s}"
        );
    }

    #[test]
    fn inline_pull_locks_inputs_and_x_aborts() {
        use crate::out::Msg;
        let mut app = in_ingest_with_card();
        app.start_pull("Pull A7SIII_128");
        app.job_msg(Msg::Progress { label: "copying".into(), done: 18_200_000, total: 42_700_000 });
        let s = screen(&app, 150, 42, "pull-inline");
        for want in [
            "Ingesting",
            "x ABORT",
            "18.2 MB / 42.7 MB  (43%)",
            "✓ hash",
            "● copy",
            "○ verify",
            "Inputs locked until verified",
            "x abort ingest",
            "2 Card",
        ] {
            assert!(s.contains(want), "misses {want:?}\n{s}");
        }
        assert!(press(&mut app, &[ch('p'), key(KeyCode::Esc), key(KeyCode::Right)]).is_empty());
        assert_eq!(app.pane, Pane::Detected, "inputs locked");
        assert!(matches!(press(&mut app, &[ch('x')]).as_slice(), [Action::Cancel]));
        assert!(screen(&app, 120, 36, "pull-aborting").contains("aborting…"));
    }
}
