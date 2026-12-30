//! TUI state: the screens, panes, popups and what the operator chose, with the `Action`s keys
//! return. Pure: no terminal, no files. The keys are in `keys` (screens) and `popups` (each
//! popup with its drawing); the runtime (`tui::client::run`) performs actions with the same
//! functions as the CLI (`client_ingest::run`, `usb::prepare_master`, `usb::prepare_slave`,
//! `usb::clean`).
//!
//! Keys follow PLAN.md "Shared key convention": Esc back to the dashboard (or closes a
//! popup), q quits only on the dashboard, Left / Right (or Tab / Shift+Tab) panes, Up /
//! Down the item, Enter selects, F1 help for the current screen. Dashboard letters: i
//! Ingest, j Job card, g Logging, s Settings. This computer: ←→ pick, c another server, r read again. Ingest letters: n new
//! project (with its requirements), r read again, p pull, o Prepare, c Clean, l log. Both
//! screens: y send waiting mags now (it happens by itself: `autosync`), d show / hide technical details (paths, UUIDs, devices).
//! While a step a person started runs only x / Ctrl-C (abort) and d work.

use super::data::{DriveRow, Preview, Snapshot};
use super::details::DetailsState;
use crate::cardinfo::{Check, Requirements};
use crate::client::client_ingest::ClientArgs;
use crate::client::staging::DumpStatus;
use crate::client::temps::Known;
use crate::fieldset::{Disk, FieldSet, SetStatus};
use crate::ingest;
use crate::profiles::CameraProfile;
use crate::util::human;
use std::path::PathBuf;

pub use crate::fieldset::Secret;

/// A step that needs sudo, waiting for the password prompt.
#[derive(Debug, Clone)]
pub enum SudoOp {
    PrepareMaster { disk: Disk, label: String },
    PrepareSlave { disk: Disk, label: String },
    Clean { label: String },
}

impl SudoOp {
    pub(in crate::tui::client) fn what(&self) -> String {
        match self {
            SudoOp::PrepareMaster { label, .. } => format!("Prepare the first drive of {label}"),
            SudoOp::PrepareSlave { label, .. } => format!("Prepare the second drive of {label}"),
            SudoOp::Clean { label } => format!("Clean {label}"),
        }
    }
    pub(in crate::tui::client) fn into_action(self, password: Option<Secret>) -> Action {
        match self {
            SudoOp::PrepareMaster { disk, label } => Action::PrepareMaster { disk, label, password },
            SudoOp::PrepareSlave { disk, label } => Action::PrepareSlave { disk, label, password },
            SudoOp::Clean { label } => Action::Clean { label, password },
        }
    }
}

/// A running step (pull, sync, Prepare, Clean): progress and the lines it printed.
#[derive(Debug, Clone, Default)]
pub struct Job {
    pub title: String,
    /// A pull: drawn in the Ingest bar (inputs stay visible, locked), not as a popup.
    pub inline: bool,
    pub stage: String,
    pub done: u64,
    pub total: u64,
    pub lines: Vec<String>,
    pub cancelling: bool,
    /// No key waits for it: a sync nobody asked for (`autosync`), or a pull that sends its
    /// checked copy (`stages`).
    pub quiet: bool,
    /// A pull: its mag goes on to the server now.
    pub to_server: bool,
    /// A pull straight from the card to the server: the card stays in to the end.
    pub direct: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    Ingest,
    /// PLAN.md "Job card (client)": an open project's requirements; a producer key may
    /// change them.
    JobCard,
    /// PLAN.md "Settings module", client (`settings`).
    Settings,
    /// PLAN.md "Logging module" (`logging`).
    Logging,
}

impl Screen {
    /// Its page in the manual.
    pub fn page(self) -> &'static str {
        match self {
            Screen::Dashboard => "manual",
            Screen::Ingest => "cards",
            Screen::JobCard => "field-shoot",
            Screen::Settings => "set-up-a-client",
            Screen::Logging => "logging",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Detected,
    Card,
    Project,
    Details,
    Targets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The project dropdown in Project (not one of the Details rows).
    Project,
    Camera,
    Format,
    Gamma,
    Gamut,
    ShootDate,
    Notes,
    Model,
    /// Where the card was mainly shot: the locations list (D37).
    Location,
    /// The camera operator: the people list, or nobody on it (D39).
    Operator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    ManualPath,
    ShootDate,
    Notes,
    SetLabel,
    Model,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepStep {
    Master,
    /// The master of set `label` exists; pick the slave.
    Slave {
        label: String,
        set_size: u64,
        master_mount: PathBuf,
    },
}

#[derive(Debug, Clone)]
pub struct PrepareState {
    pub step: PrepStep,
    /// Cursor in the drive list.
    pub sel: usize,
    pub label: String,
    /// Operator pressed Enter on a drive: show the confirmation (size, label, warning).
    pub confirm: bool,
    /// Refusal or note for the drive under the cursor.
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Popup {
    Prepare(PrepareState),
    Clean {
        label: String,
        mags: usize,
    },
    Picker {
        field: Field,
        items: Vec<String>,
        sel: usize,
    },
    /// The Location picker: what is typed, and the chosen line.
    Places {
        typed: String,
        sel: usize,
    },
    Input {
        kind: InputKind,
        text: String,
    },
    Message(Vec<String>),
    /// Sudo password for a Prepare / Clean step (shown as dots).
    Password {
        op: SudoOp,
        /// Typed straight into a Secret: hidden from Debug and wiped when dropped, Esc
        /// included, as the server's zmag password is.
        text: Secret,
    },
    /// F1: keys and rules of the screen it was opened on.
    Help(Screen),
    /// l: the whole ingest log.
    /// The About page (from the help: F2).
    About,
    /// The manual (from the help: F3).
    Manual(crate::tui::manual::Manual),
    Log,
    /// `n` / `e`: the temp project screen (name, FPS, resolution, GOP, notes).
    ProjectForm(ProjectForm),
    /// Delete a local temp project: asked first (PLAN.md "Offline temp project").
    DeleteTemp {
        id: String,
        label: String,
    },
    /// Job card change (producer key): rows 0 frame rate, 1 resolution, 2 GOP.
    JobCard {
        project: Known,
        req: Requirements,
        row: usize,
        error: Option<String>,
    },
    /// `q` where nothing is behind Magvault: off, again, or stay.
    Leave,
    /// Logging: the first change serve refused, to send again or drop.
    Refused,
    /// Logging: open a complete mag again?
    Confirm(crate::tui::question::Question),
    /// The card has no clips: pull its files only after a deliberate yes.
    Empty {
        args: Box<ClientArgs>,
    },
    /// The card's clips name more than one camera: pull only after a deliberate yes.
    Mixed {
        args: Box<ClientArgs>,
        models: Vec<String>,
    },
    /// The card is already dumped (or its files match a mag): pull again only after a yes.
    Redump {
        args: Box<ClientArgs>,
        text: String,
    },
}

/// The temp project screen. Rows: 0 name, 1 frame rate, 2 resolution, 3 GOP, 4 notes.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectForm {
    /// None: a new temp project; Some(id): edit that local temp.
    pub edit: Option<String>,
    pub name: String,
    pub req: Requirements,
    /// Whether the frame rate is asked, or comes from a card.
    pub rate: crate::tui::forms::Rate,
    pub notes: String,
    pub row: usize,
    /// Why Enter did not save (shown in the form).
    pub error: Option<String>,
}

pub const FORM_ROWS: usize = 5;

impl ProjectForm {
    /// For the card that is chosen, if one is.
    pub fn new(card: Option<&crate::cardinfo::Summary>) -> ProjectForm {
        let (rate, fps) = crate::tui::forms::Rate::from_card(card);
        ProjectForm {
            rate,
            edit: None,
            name: String::new(),
            req: Requirements { fps, ..Default::default() },
            notes: String::new(),
            row: 0,
            error: None,
        }
    }
    /// Rows 0 and 4 take typed text.
    pub fn text_row(&self) -> bool {
        self.row == 0 || self.row == 4
    }
}

impl Default for ProjectForm {
    fn default() -> Self {
        Self::new(None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetRow {
    Staging,
    Server,
    Set(usize),
    Drive(usize),
}

#[derive(Debug)]
pub enum Action {
    Quit,
    Refresh,
    Probe(PathBuf),
    Pull(Box<ClientArgs>),
    Sync,
    PrepareMaster {
        disk: Disk,
        label: String,
        password: Option<Secret>,
    },
    PrepareSlave {
        disk: Disk,
        label: String,
        password: Option<Secret>,
    },
    Clean {
        label: String,
        password: Option<Secret>,
    },
    /// Ctrl-C while a step runs: stop it (nothing committed / written).
    Cancel,
    /// The operator cancelled a sudo prompt (logged; reported to the server log).
    SudoCancelled(String),
    /// The operator left Prepare (confirmation or picker) with Esc: logged to the daily log.
    PrepareCancelled(String),
    /// Prepare or Clean refused (pending mags, nothing to clean, …): logged as WARN.
    Refused(String),
    /// Save the temp project screen: create (`id` None) or edit a local temp.
    SaveTemp {
        id: Option<String>,
        name: String,
        req: Requirements,
        notes: String,
    },
    /// Delete a local temp (the operator said yes).
    DeleteTemp {
        id: String,
    },
    /// Send a Job card change (producer key) through the gate; serve answers.
    JobCard {
        project: String,
        label: String,
        req: Requirements,
    },
    /// A normal key tried to change the Job card (refused here, nothing sent): logged.
    JobCardRefused {
        label: String,
        why: String,
    },
    /// Logging: read, or keep a change.
    Logging(super::logging::LogAct),
    /// Logging's player.
    Play(crate::tui::logging::player::Press),
    /// The video over the whole window, or beside the screens again.
    Video,
    /// Switch this computer off, or start it again (systemctl's word).
    Power(&'static str),
    /// This computer: read the client's files again.
    SetLoad,
    /// This computer: save these (key, value) changes into the client's files.
    SetSave(Vec<(String, String)>),
}

pub struct App {
    pub snap: Snapshot,
    pub scan_roots: Vec<PathBuf>,
    pub screen: Screen,
    pub popup: Option<Popup>,
    pub refreshing: bool,
    pub reads: super::reads::Reads,
    /// What the screens show is to be read again.
    pub reread: bool,
    pub dash_sel: usize,
    /// The server's own screens are to be opened on this terminal.
    pub over: bool,
    /// Job card: the selected project (index into `projects()`).
    pub jc_sel: usize,
    /// A Job card change is on its way to serve.
    pub jc_sending: bool,
    pub pane: Pane,
    pub card_sel: usize,
    pub source: Option<PathBuf>,
    pub preview: Option<Result<Preview, String>>,
    pub probing: bool,
    pub project_sel: usize,
    pub project: Option<Known>,
    pub details: DetailsState,
    pub detail_sel: usize,
    pub target_sel: usize,
    /// The field set a person picked, when more than one is there (`targets`).
    pub picked_set: Option<String>,
    pub log: Vec<String>,
    /// The Prepare popup while its set label is being edited.
    pub prepare_stash: Option<Popup>,
    /// The step running in the background, if any.
    pub job: Option<Job>,
    /// The step that waits for a quiet sync to stop, and when the last quiet sync ended.
    pub held: Option<Action>,
    pub synced_at: Option<i64>,
    /// d: show paths, UUIDs and device names.
    pub show_tech: bool,
    /// Prepare / Clean need your password (not when running as root).
    pub needs_sudo: bool,
    /// Fixed wall clock for tests (None: the system clock).
    pub clock: Option<i64>,
    /// This computer.
    pub settings: super::settings::Settings,
    /// The Logging screen, and what its thread last said.
    pub logbook: crate::tui::logging::Logbook,
    pub log_news: Option<String>,
    pub refused: super::refused::Refusals,
    /// The one window these screens are in, if they are.
    pub window: Option<crate::window::Kind>,
}

pub const MENU: [(char, &str); 5] =
    [('i', "Ingest"), ('j', "Job card"), ('g', "Logging"), ('s', "This computer"), ('a', "Archive server")];

impl App {
    /// The dashboard's modules. The server's own screens are an administrator's.
    pub fn menu(&self) -> &'static [(char, &'static str)] {
        let admin = self.snap.role == Some(crate::gate::Role::Admin);
        &MENU[..if admin { 5 } else { 4 }]
    }

    pub fn new(snap: Snapshot, scan_roots: Vec<PathBuf>) -> App {
        App {
            snap,
            scan_roots,
            screen: Screen::Dashboard,
            popup: None,
            refreshing: false,
            reads: Default::default(),
            reread: false,
            dash_sel: 0,
            over: false,
            jc_sel: 0,
            jc_sending: false,
            pane: Pane::Detected,
            card_sel: 0,
            source: None,
            preview: None,
            probing: false,
            project_sel: 0,
            project: None,
            details: DetailsState::default(),
            detail_sel: 0,
            target_sel: 0,
            picked_set: None,
            log: Vec::new(),
            prepare_stash: None,
            job: None,
            held: None,
            synced_at: None,
            show_tech: false,
            needs_sudo: true,
            clock: None,
            settings: Default::default(),
            logbook: Default::default(),
            log_news: None,
            refused: Default::default(),
            window: None,
        }
    }

    /// Wall clock for the System time block.
    pub fn now(&self) -> i64 {
        self.clock.unwrap_or_else(crate::time::now_secs)
    }

    // ---- running steps -----------------------------------------------------------------

    pub fn start_job(&mut self, title: &str) {
        self.job = Some(Job { title: title.to_string(), stage: "starting".into(), ..Default::default() });
    }

    /// A pull: progress in the Ingest bar, the details pane locked.
    pub fn start_pull(&mut self, title: &str, via: crate::client::client_ingest::Via) {
        let direct = via == crate::client::client_ingest::Via::Direct;
        let to_server = direct || self.snap.ready();
        let stage = "starting".to_string();
        self.job = Some(Job { title: title.to_string(), stage, inline: true, to_server, direct, ..Job::default() });
        self.log(format!("pull started    {title}"));
        self.log("locked          details and project cannot change until the copy ends".into());
    }

    pub fn job_msg(&mut self, m: crate::out::Msg) {
        match m {
            crate::out::Msg::Line { text, .. } => {
                if text.trim().is_empty() {
                    return;
                }
                if let Some(j) = &mut self.job {
                    j.lines.push(text.clone());
                    if j.lines.len() > 200 {
                        j.lines.remove(0);
                    }
                }
                self.log(text);
            }
            crate::out::Msg::Progress { label, done, total } => {
                if let Some(j) = &mut self.job {
                    j.stage = label;
                    j.done = done;
                    j.total = total;
                }
                self.copy_is_done();
            }
        }
    }

    /// The step ended: one line in the log, a message on failure. Stays on the TUI.
    pub fn job_done(&mut self, r: std::result::Result<String, String>) {
        let title = self.job.take().map(|j| j.title).unwrap_or_default();
        match r {
            Ok(summary) => self.log(format!("done            {title}: {summary}")),
            Err(e) => {
                self.log(format!("failed          {title}: {}", e.lines().next().unwrap_or("")));
                self.popup = Some(Popup::Message(vec![format!("{title} failed:"), e]));
            }
        }
    }

    // ---- data from the runtime ---------------------------------------------------------

    pub fn set_snapshot(&mut self, snap: Snapshot) {
        let was = self.chosen_card(&self.snap);
        if was.is_some() && !self.locked() && was != self.chosen_card(&snap) {
            // Pulled out, or another card in its place: what was read is not of this card.
            (self.source, self.preview, self.probing) = (None, None, false);
        }
        self.snap = snap;
        self.refreshing = false;
        // The chosen project with its current state (a local temp the server now lists is
        // server-owned); a project that is no longer open is unchosen.
        if let Some(p) = &self.project {
            self.project = self.snap.projects.iter().find(|k| k.id == p.id).cloned();
        }
        self.card_sel = self.card_sel.min(self.snap.cards.len());
        self.target_sel = self.target_sel.min(self.targets().len().saturating_sub(1));
        self.dash_sel = self.dash_sel.min(self.menu().len() - 1);
        if let Some(Popup::Prepare(p)) = &mut self.popup {
            p.sel = p.sel.min(prepare_rows(&self.snap, &p.step).len().saturating_sub(1));
        }
        self.update_prepare_note();
    }

    /// The files and the volume of the chosen card, when `snap` has it as a detected card.
    fn chosen_card<'a>(&self, snap: &'a Snapshot) -> Option<(&'a Option<String>, &'a Option<String>)> {
        let c = snap.cards.iter().find(|c| Some(&c.volume.mount) == self.source.as_ref())?;
        Some((&c.identity, &c.fingerprint))
    }

    /// On Ingest with nothing chosen, the one new card that is there is picked and read.
    /// Nothing is copied from it before a person says so.
    pub fn lone_card(&mut self) -> Option<Action> {
        let rests = self.screen == Screen::Ingest && self.source.is_none() && self.popup.is_none();
        if !rests || self.job.as_ref().is_some_and(|j| !j.quiet) {
            return None;
        }
        let new =
            |i: &usize| self.snap.cards[*i].problem.is_none() && self.snap.dump.get(*i) == Some(&DumpStatus::NotDumped);
        let mut found = (0..self.snap.cards.len()).filter(new);
        let (Some(i), None) = (found.next(), found.next()) else { return None };
        self.card_sel = i;
        self.choose_source(self.snap.cards[i].volume.mount.clone())
    }

    pub fn set_preview(&mut self, path: PathBuf, r: Result<Preview, String>) {
        if self.source.as_ref() != Some(&path) {
            return; // an older probe
        }
        self.probing = false;
        match &r {
            Ok(p) => {
                self.details.camera = None;
                self.details.says = p.says.clone();
                self.details.photos = p.summary.only_photos();
                self.details.model_hint = p.model_hint.clone();
                self.details.model = None;
                if let Some(h) = &p.model_hint {
                    self.log(format!("model hint      {h}"));
                }
                match &p.camera {
                    Ok(id) => {
                        self.set_camera(id);
                        self.log(format!("guessed         camera {id}"));
                    }
                    Err(why) => self.log(format!("no camera guess {why}; pick one in Details")),
                }
                if !self.details.shoot_edited {
                    match &p.shoot {
                        Some((d, src)) => {
                            self.details.shoot_date = d.clone();
                            self.details.shoot_src = src.clone();
                        }
                        None => {
                            self.details.shoot_date.clear();
                            self.details.shoot_src = "not guessed".into();
                        }
                    }
                }
                let range = p.summary.shoot_range().map(|r| format!(" · {r}")).unwrap_or_default();
                self.log(format!("probe done      {} · {}{range}", p.summary.media(), human(p.total)));
                if !p.mixed.is_empty() {
                    self.log(format!("mixed cameras   {} (one mag is one camera)", p.mixed.join(", ")));
                }
                for missing in &p.missing {
                    self.log(format!("WARNING         {missing}"));
                }
            }
            Err(e) => self.log(format!("probe failed    {e}")),
        }
        self.preview = Some(r);
    }

    pub fn log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > 50 {
            self.log.remove(0);
        }
    }

    pub fn camera(&self) -> Option<&CameraProfile> {
        let id = self.details.camera.as_ref()?;
        self.snap.cameras.iter().find(|c| &c.id == id)
    }

    // ---- derived -----------------------------------------------------------------------

    /// Projects in the dropdown: open real projects, then temps (server and local).
    pub fn projects(&self) -> Vec<Known> {
        let mut v = self.snap.projects.clone();
        v.sort_by_key(|k| k.kind != crate::projects::Kind::Real);
        v
    }

    /// The chosen card's dump status: a detected card's from the scan, a typed path's from
    /// its preview (`None` until it is read).
    pub fn chosen_dump(&self) -> Option<&DumpStatus> {
        let src = self.source.as_ref()?;
        match self.snap.cards.iter().position(|c| &c.volume.mount == src) {
            Some(i) => self.snap.dump.get(i),
            None => match &self.preview {
                Some(Ok(p)) => p.dump.as_ref(),
                _ => None,
            },
        }
    }

    /// "already dumped" text when the chosen card was dumped here, or its files match a mag.
    pub fn dumped_note(&self) -> Option<String> {
        match self.chosen_dump()? {
            DumpStatus::NotDumped => None,
            d @ (DumpStatus::Safe { .. } | DumpStatus::Dumped) => Some(format!("Already dumped: ingested here ({}).", d.text())),
            DumpStatus::Matches { .. } => Some("Already dumped: the files on this card match a mag ingested here from another volume (an image or copy of this card).".into()),
        }
    }

    /// Requirements of the chosen project (empty: none or no project).
    pub fn requirements(&self) -> Requirements {
        match &self.project {
            Some(k) => self.snap.requirements.get(&k.id).copied().unwrap_or_default(),
            None => Requirements::default(),
        }
    }

    /// What the chosen card holds, once it is read.
    pub fn card(&self) -> Option<&crate::cardinfo::Summary> {
        self.preview.as_ref().and_then(|p| p.as_ref().ok()).map(|p| &p.summary)
    }

    /// The card against the project's requirements (None: no card summary or none set).
    pub fn req_check(&self) -> Option<Check> {
        let req = self.requirements();
        match &self.preview {
            Some(Ok(p)) if !req.is_empty() => Some(req.check(&p.summary)),
            _ => None,
        }
    }

    /// What is still missing before Pull.
    pub fn missing(&self) -> Vec<String> {
        let mut m = Vec::new();
        match (&self.source, &self.preview) {
            (None, _) => m.push("card".to_string()),
            (Some(_), None) => m.push("card probe (running)".to_string()),
            (Some(_), Some(Err(e))) => m.push(format!("a readable card ({e})")),
            _ => {}
        }
        if self.camera().is_none() {
            m.push("camera".into());
        }
        if self.project.is_none() {
            m.push("project".into());
        }
        if self.details.shoot_date.is_empty() {
            m.push("shoot day".into());
        }
        if self.details.location.is_none() {
            m.push("place".into());
        }
        m.extend(self.route().err());
        m
    }

    pub fn pull_args(&self) -> Result<ClientArgs, Vec<String>> {
        let missing = self.missing();
        if !missing.is_empty() {
            return Err(missing);
        }
        let (via, mirror_set) = self.route().map_err(|e| vec![e])?;
        // Every project here has a UUID (a local temp is created at `n`); the client sends a
        // local temp as new so the server creates it from the magcard.
        let (project, project_id, requirements) = (None, self.project.as_ref().map(|k| k.id.clone()), None);
        let d = &self.details;
        Ok(ClientArgs {
            base: ingest::Args {
                source: self.source.clone().expect("checked"),
                project,
                project_id,
                camera: d.camera.clone(),
                format: Some(d.format.clone()),
                gamma: Some(d.gamma.clone()),
                gamut: Some(d.gamut.clone()),
                shoot_date: d.shoot_edited.then(|| d.shoot_date.clone()),
                notes: (!d.notes.is_empty()).then(|| d.notes.clone()),
                model: d.model.clone(),
                yes: true,
                mixed_ok: false,
                force: false,
                allow_empty: false,
                location: d.location.clone(),
                new_place: d.new_place,
                operator: d.operator.clone(),
                requirements,
            },
            via,
            mirror_set,
            set_label: self.set_now().map(|s| s.label.clone()),
            no_sync: false,
            scan_roots: self.scan_roots.clone(),
        })
    }

    /// Mags waiting for the server (staging + field sets).
    pub fn pending_total(&self) -> usize {
        self.snap.staging_pending.len() + self.snap.sets.iter().map(|s| s.pending().len()).sum::<usize>()
    }
}

/// Drives listed in the Prepare popup: every drive that is not part of a valid set (refused
/// ones too, so the operator sees why); in the slave step the master's own disk is left out.
pub fn prepare_rows(snap: &Snapshot, step: &PrepStep) -> Vec<usize> {
    (0..snap.drives.len())
        .filter(|&i| match (&snap.drives[i], step) {
            (DriveRow::Disk(c), PrepStep::Slave { master_mount, .. }) => {
                !matches!(&c.disk, Ok(d) if d.mounts.iter().any(|m| m == master_mount))
            }
            _ => true,
        })
        .collect()
}

pub fn set_state(s: &FieldSet) -> String {
    match &s.status {
        SetStatus::Valid => {
            let p = s.pending().len();
            if s.mags.is_empty() {
                "valid · empty".into()
            } else if p > 0 {
                format!("valid · {p} pending sync")
            } else {
                format!("valid · {} synced", s.mags.len())
            }
        }
        SetStatus::Incomplete(r) | SetStatus::Inconsistent(r) => format!("not usable: {r}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;

    #[test]
    fn one_new_card_is_picked_and_read_at_once_and_nothing_else_is() {
        let path = PathBuf::from("/media/op/A7SIII_128");
        let mut app = App::new(snapshot(), Vec::new());
        assert!(app.lone_card().is_none(), "the dashboard picks nothing");
        app.screen = Screen::Ingest;
        assert!(matches!(app.lone_card(), Some(Action::Probe(p)) if p == path));
        assert!(app.lone_card().is_none(), "once");
        app.set_preview(path.clone(), Ok(preview(&path)));
        // Pulled out: what was read of it goes, and another card is picked.
        let mut other = snapshot();
        other.cards = vec![card("FX6")];
        app.set_snapshot(other);
        assert!(app.source.is_none() && app.preview.is_none());
        assert!(matches!(app.lone_card(), Some(Action::Probe(_))));
        // Two cards, or one that is dumped already: a person picks.
        let mut two = snapshot();
        two.cards = vec![card("FX6"), card("FX9")];
        two.dump = vec![DumpStatus::NotDumped; 2];
        let mut dumped = snapshot();
        dumped.dump = vec![DumpStatus::Safe { server: true }];
        for s in [two, dumped] {
            let mut app = App::new(s, Vec::new());
            app.screen = Screen::Ingest;
            assert!(app.lone_card().is_none());
        }
    }
}
