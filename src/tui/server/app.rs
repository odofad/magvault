//! The server TUI's state: the screen, what it shows, the popups and forms, the request
//! waiting for serve's answer, and the actions a key asks of the terminal loop.

use crate::cardinfo::Requirements;
use crate::projects::store::{LogLine, Project};
use crate::projects::Counts;
use crate::projects::{Outcome, Request, Status};
use crate::tui::question::Question;
use crate::tui::widgets::Note;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    Projects,
    /// PLAN.md "Encoder module" (admin only).
    Encoder,
    /// PLAN.md "Logging module".
    Logging,
    /// PLAN.md "Library module".
    Library,
    /// PLAN.md "Export bins browser" (read-only).
    Bins,
    /// PLAN.md "Settings module" (admin only).
    Settings,
    /// PLAN.md "Logs module" (read-only).
    Logs,
    /// The programs' keys, on the Access screen (admin only).
    Access,
    /// PLAN.md "Zmag manager" (admin only).
    Zmag,
    /// PLAN.md "Profile Editor module" (admin only).
    Profiles,
    /// A damaged mag and its copies (PLAN.md D66).
    Damaged,
}

impl Screen {
    /// Its page in the manual.
    pub fn page(self) -> &'static str {
        match self {
            Screen::Dashboard => "server-health",
            Screen::Projects => "producer",
            Screen::Logging => "logging",
            Screen::Library | Screen::Bins | Screen::Damaged => "library",
            Screen::Access => "accounts",
            Screen::Zmag => "zmags",
            Screen::Logs => "troubleshooting",
            Screen::Encoder | Screen::Settings | Screen::Profiles => "manual",
        }
    }

    /// `d` shows or hides the details (UUIDs, paths) here. The Zmag manager uses `d` for
    /// its own actions; the Profile editor has no details; in Logging `d` is the description
    /// (PLAN.md D60).
    pub fn has_details(self) -> bool {
        !matches!(self, Screen::Zmag | Screen::Profiles | Screen::Logging | Screen::Damaged)
    }
}

/// A mag in the Project manager's right pane (PLAN.md D6), read only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectMagRow {
    pub id: String,
    /// Its display name in that project (D2).
    pub name: String,
    /// `25 fps`, `25/50 fps`, or empty for a mag without clips.
    pub fps: String,
    pub logged: i64,
    pub clips: i64,
    /// Not on the server's disk: `cold`, `pulling`; empty when online.
    pub state: String,
}

/// What a refresh reads.
#[derive(Debug, Clone, Default)]
pub struct Data {
    /// Encoder queue: running, waiting, failed, last done.
    pub jobs: Vec<crate::encoder::queue::Job>,
    pub paused: bool,
    /// "GPU · default-320p-gpu · /dev/dri/renderD128", or CPU and why.
    pub backend: String,
    /// The profiles the 320p proxies are made with, as the Encoder shows them.
    pub defaults: Vec<String>,
    pub projects: Vec<Project>,
    /// Each project's mags (id → rows, by number), for the details pane.
    pub project_mags: std::collections::BTreeMap<String, Vec<ProjectMagRow>>,
    /// Last lines of each project's log (id → lines), for the details pane.
    pub logs: std::collections::BTreeMap<String, Vec<LogLine>>,
    /// How many log lines each project has in all (the pane shows the latest few).
    pub log_totals: std::collections::BTreeMap<String, usize>,
    pub counts: Counts,
    /// `None` before the first read.
    pub serve: Option<crate::gate::ServeState>,
    /// The health file (PLAN.md D34) as a reader sees it; `None` before the first read.
    pub health: Option<crate::health::Check>,
    /// What everything is kept on, and what is still to do on a new server.
    pub storage: crate::storage::View,
    /// The daily snapshots of mags and proxies (PLAN.md D36).
    pub snapshots: crate::snapshots::View,
    /// The mags asked back from a zmag, each as one line, the oldest first.
    pub pulls: Vec<String>,
    /// The mags with damaged files, and their copies.
    pub damaged: crate::zmag::mend::shown::View,
    pub error: Option<String>,
    /// The lists pickers offer (D37, D39), as serve last wrote them.
    pub locations: Vec<crate::lists::Location>,
    pub people: Vec<crate::lists::Person>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormMode {
    Create,
    /// Edit an open project's name and requirements (rename and / or requirements).
    Edit,
    /// Approve a temp as a real project (name may change).
    Approve,
}

/// Rows: 0 name, 1 frame rate, 2 resolution, 3 GOP, 4 notes (create only).
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub mode: FormMode,
    pub project: Option<Project>,
    pub name: String,
    pub req: Requirements,
    pub notes: String,
    pub row: usize,
    pub error: Option<String>,
}

impl Form {
    /// A new project may leave its frame rate to the first card with video.
    pub(super) fn rate(&self) -> crate::tui::forms::Rate {
        crate::tui::forms::Rate::of(&self.project.as_ref().map(|p| p.requirements).unwrap_or_default())
    }

    pub(super) fn rows(&self) -> usize {
        match self.mode {
            FormMode::Create => 5,
            FormMode::Edit => 4,
            FormMode::Approve => 1,
        }
    }
    pub(super) fn text_row(&self) -> bool {
        self.row == 0 || self.row == 4
    }

    /// Something was typed or changed since the form opened.
    pub(super) fn changed(&self) -> bool {
        match &self.project {
            None => {
                !self.name.trim().is_empty() || !self.notes.trim().is_empty() || self.req != Requirements::default()
            }
            Some(p) => self.name != p.name || self.req != p.requirements || !self.notes.trim().is_empty(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Popup {
    Form(Form),
    /// Merge: pick the open real project the temp goes into.
    Merge {
        temp: Project,
        into: Vec<Project>,
        sel: usize,
    },
    /// Enter sends the request(s).
    Confirm(Question),
    /// Library `u`: what bringing a cold mag back needs; Enter asks for it.
    Back(super::library::Back),
    Message(Vec<String>),
    /// A message with its own title.
    Notice(String, Vec<String>),
    /// A notice of an action that did not run: its reason (the last line) in amber.
    Failed(String, Vec<String>),
    Help,
    /// The About page (from the help: F2).
    About,
    /// The manual (from the help: F3).
    Manual(crate::tui::manual::Manual),
    /// Esc on a changed project form: Enter drops the changes, Esc goes back to it.
    Discard(Form),
    /// The locations and people lists (`l` in the Project manager, Ctrl+L in Settings).
    Lists(super::lists::Lists),
    /// Access: a program on this server that reads (PLAN.md D36).
    Readers(super::readers::Readers),
    /// Dashboard `o`: the server started again, with the password being typed.
    Start(crate::tui::password::Pw),
    /// Dashboard `f`: the daily snapshots and freeing their space (PLAN.md D36).
    Snapshots(super::snapshots::Snapshots),
    /// Project manager, Enter: all of a project's log.
    ProjectLog(super::project_manager::log::ProjectLog),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Quit,
    Refresh,
    /// Send these requests to serve (in order) and wait for the answers.
    Submit(Vec<Request>),
    /// Project manager: read all of this project's log (its id).
    ProjectLog(String),
    /// Library: read the lists and the export again.
    LibLoad,
    /// Library: what bringing these mags (ids, and their name) back needs, then the question.
    LibNeeds(Vec<String>, String),
    /// Export bins: walk `bins/` again.
    BinsLoad,
    /// Export bins `r`: read again, say so and log it.
    BinsRefresh,
    /// Settings: read `path.conf` again.
    SetLoad,
    /// Logs: read the day files again (when they changed).
    LogsLoad,
    /// The work of the programs' keys (read, generate, list drives, write the private key).
    Keys(super::clientkeys::KeyAct),
    Access(super::access::AccessAct),
    /// The Zmag manager's work (read the pools and the database, run the root helper).
    Zmag(super::zmag::ZAct),
    /// A program on this server that reads: look at its account, run the root helper.
    Readers(super::readers::ReadAct),
    /// Start the server again, with the password (none as root).
    Start(Option<crate::tui::password::Pw>),
    /// Snapshots: read them, run the root helper.
    Snapshots(super::snapshots::SnapAct),
    /// The Profile editor's work (read, create, save, delete).
    Profiles(super::profiles::ProfAct),
    /// Logging: read the mag list (and the selected mag's clips).
    LogLoad,
    /// Logging: send these (autosave, mag card) without waiting, then read this mag's
    /// clips, if any.
    LogSend(Vec<Request>, Option<String>),
}

pub struct App {
    pub screen: Screen,
    pub user: String,
    /// Not the admin (the account serve runs as, `projects::is_admin`): the producer, or
    /// any other account. The Project manager only; shown in the header.
    pub producer: bool,
    pub data: Data,
    pub sel: usize,
    pub popup: Option<Popup>,
    /// What was sent to serve and waits for its answer: one tracker for every screen.
    pub requests: super::Requests,
    /// The last answer from serve (or why nothing was sent).
    pub status: Option<Note>,
    pub show_tech: bool,
    /// Encoder: the selected job.
    pub jsel: usize,
    /// Encoder: the selection follows the running job until ↑↓ moves it.
    pub jfollow: bool,
    /// The Logging screen.
    pub log: crate::tui::logging::Logbook,
    /// Where this account's last picked animals are kept; none in the tests.
    pub recent_file: Option<std::path::PathBuf>,
    /// Where a description saved as the window closed says what was there before (D67).
    pub closed_file: Option<std::path::PathBuf>,
    /// The Library screen.
    pub lib: super::library::Library,
    /// The Export bins browser.
    pub bins: super::bins::Bins,
    /// The Settings screen.
    pub settings: super::settings::Settings,
    /// The Logs viewer.
    pub logs: super::logs::Logs,
    /// The programs' keys (a generated private key lives here until it is written).
    pub clientkeys: super::clientkeys::KeyScreen,
    pub access: super::access::AccessScreen,
    /// The Zmag manager.
    pub zmag: super::zmag::Zmags,
    pub profiles: super::profiles::Profiles,
    /// The damaged mag's screen.
    pub damaged: super::damaged::Cursor,
    /// The dashboard's selected module (an index into [`App::menu`]).
    pub dsel: usize,
}

/// A module of the server dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module {
    Projects,
    Logging,
    Library,
    Bins,
    Logs,
    Encoder,
    Settings,
    Access,
    Zmag,
    Profiles,
}

/// One row of [`MODULES`]: the letter that opens the module, its name in the menu, its
/// short name in the keys line, and, for a module that is the admin's, what the producer
/// is told instead.
pub struct ModuleRow {
    pub module: Module,
    pub key: char,
    pub name: &'static str,
    pub short: &'static str,
    pub admin_only: &'static [&'static str],
}

/// The dashboard's modules, in menu order. This one table gives the menu, the letters, the
/// keys line and which modules are the admin's (D25: `↑↓` and `Enter` move and open, as the
/// letters do). It was written four times, and the admin rule six (maintainability audit
/// 2026-12-19, A5).
pub const MODULES: [ModuleRow; 10] = [
    ModuleRow { module: Module::Projects, key: 'm', name: "Projects", short: "Projects", admin_only: &[] },
    ModuleRow { module: Module::Logging, key: 'g', name: "Logging", short: "Logging", admin_only: &[] },
    ModuleRow { module: Module::Library, key: 'l', name: "Library", short: "Library", admin_only: &[] },
    ModuleRow { module: Module::Bins, key: 'e', name: "Export bins", short: "Export bins", admin_only: &[] },
    ModuleRow { module: Module::Logs, key: 'v', name: "Logs", short: "Logs", admin_only: &[] },
    ModuleRow {
        module: Module::Encoder,
        key: 't',
        name: "Encoder",
        short: "Encoder",
        admin_only: &["The Encoder is for the admin (magvault); this account has Projects only."],
    },
    ModuleRow {
        module: Module::Settings,
        key: 's',
        name: "Settings",
        short: "Settings",
        admin_only: &["Settings are the administrator's.", "Ask the administrator to change them."],
    },
    ModuleRow {
        module: Module::Access,
        key: 'k',
        name: "Access",
        short: "Access",
        admin_only: &["Who has access is the administrators' to say."],
    },
    ModuleRow {
        module: Module::Zmag,
        key: 'z',
        name: "Zmag manager",
        short: "Zmags",
        admin_only: &["Zmags are the administrator's: only they copy to them and look after their drives."],
    },
    ModuleRow {
        module: Module::Profiles,
        key: 'p',
        name: "Profile editor",
        short: "Profiles",
        admin_only: &["Camera and encoder profiles are the administrator's."],
    },
];

impl App {
    pub fn new(user: &str, producer: bool) -> App {
        App {
            screen: Screen::Dashboard,
            user: user.into(),
            producer,
            data: Data::default(),
            sel: 0,
            popup: None,
            requests: super::Requests::default(),
            status: None,
            show_tech: false,
            jsel: 0,
            jfollow: true,
            log: crate::tui::logging::Logbook::default(),
            recent_file: None,
            closed_file: None,
            lib: super::library::Library::default(),
            bins: super::bins::Bins::default(),
            settings: super::settings::Settings::default(),
            logs: super::logs::Logs::default(),
            clientkeys: super::clientkeys::KeyScreen::default(),
            access: super::access::AccessScreen::default(),
            zmag: super::zmag::Zmags::default(),
            profiles: super::profiles::Profiles::default(),
            damaged: super::damaged::Cursor::default(),
            dsel: 0,
        }
    }

    /// The dashboard's modules this account has.
    /// The modules this account has: all for the admin, the producer's own for the rest.
    pub fn menu(&self) -> Vec<&'static ModuleRow> {
        MODULES.iter().filter(|m| !self.producer || m.admin_only.is_empty()).collect()
    }

    pub fn set_data(&mut self, d: Data) {
        // Keep the selection on the same project when it is still listed.
        let id = self.selected().map(|p| p.id.clone());
        // The same for the selected encoder job: a priority change re-sorts the queue, and the
        // cursor must stay on that job, not on its old row.
        let job = self.selected_job().map(|j| j.id.clone());
        // What was said of a damaged mag was said of the state before.
        if self.screen == Screen::Damaged && self.data.damaged != d.damaged {
            self.status = None;
        }
        self.data = d;
        self.sel = id
            .and_then(|id| self.data.projects.iter().position(|p| p.id == id))
            .unwrap_or(self.sel)
            .min(self.data.projects.len().saturating_sub(1));
        self.jsel = job
            .and_then(|id| self.data.jobs.iter().position(|j| j.id == id))
            .unwrap_or(self.jsel)
            .min(self.data.jobs.len().saturating_sub(1));
        let running = self.data.jobs.iter().position(|j| j.status == crate::encoder::queue::JobStatus::Running);
        if let (true, Some(i)) = (self.jfollow, running) {
            self.jsel = i;
        }
    }

    pub fn selected(&self) -> Option<&Project> {
        self.data.projects.get(self.sel)
    }

    /// serve answered every request of the batch: show the answers (after the refusal of
    /// the batch before, if any), then refresh.
    pub fn answered(&mut self, answers: Vec<Outcome>, before: Option<String>) -> Action {
        let (ok, text) = summary(&answers);
        self.status = Some(match before {
            Some(refused) => Note::warn(format!("{refused}; then {text}")),
            None if ok => Note::good(text),
            None => Note::warn(text),
        });
        // The Access screen's own note said "sent to serve": the answer takes its place.
        if self.screen == super::Screen::Access && !ok && self.access_at_rest() {
            self.clientkeys.note = self.status.clone();
        }
        if self.profiles.pending.is_some() {
            return Action::Profiles(super::profiles::ProfAct::Answered { ok });
        }
        Action::Refresh
    }

    /// Nothing was sent (serve down, spool not writable), or no answer in time.
    pub fn not_sent(&mut self, why: String) {
        if self.profiles.pending.take().is_some() {
            self.profiles.note = Some(Note::warn(why.clone()));
        }
        self.status = Some(Note::warn(why));
    }

    pub fn selected_job(&self) -> Option<&crate::encoder::queue::Job> {
        self.data.jobs.get(self.jsel)
    }
}

/// What two joined answers may take on the status line, which is cut at the screen's width
/// (120 at the least) after its own words.
const STATUS_ROOM: usize = 100;

/// serve's answers on one line: each when there are one or two, else how many, with the
/// first refusal or failure, or the last answer (each answer is in the log).
fn summary(answers: &[Outcome]) -> (bool, String) {
    let ok = answers.iter().all(Outcome::ok);
    let said = Outcome::said;
    // One answer, or two that fit the status line (a rename and its requirements); else the
    // count with the first refusal or the last answer, so nothing is cut off the line.
    let both = answers.iter().map(said).collect::<Vec<_>>().join(" · ");
    if answers.len() <= 1 || (answers.len() == 2 && both.chars().count() <= STATUS_ROOM) {
        return (ok, both);
    }
    let n = answers.len();
    let refused: Vec<&Outcome> = answers.iter().filter(|o| !o.ok()).collect();
    match (refused.first(), answers.last()) {
        (Some(first), _) if refused.iter().all(|o| o.status == Status::Refused) => {
            (false, format!("{} of {n} refused: {}", refused.len(), first.message))
        }
        (Some(first), _) => (false, format!("{} of {n} not done; the first {}", refused.len(), first.said())),
        // Accepted, not done: a copy or a job serve accepted is queued. What it says comes
        // first, since the line may be cut.
        (None, Some(last)) => (true, format!("{n} taken by the server; the last: {}", last.message)),
        (None, None) => (true, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, app, ch, job, key, press, screen};
    use super::*;
    use crate::projects::RequestAction;
    use crate::tui::server::WAITING;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn the_encoder_selection_follows_the_running_job_until_moved() {
        let mut a = admin();
        let mut d = a.data.clone();
        d.jobs = vec![job(1, "320p", "running", "B"), job(2, "320p", "queued", "C"), job(3, "320p", "done", "A")];
        press(&mut a, &[ch('t')]);
        a.set_data(d.clone());
        assert_eq!(a.selected_job().unwrap().folder, "B");
        // B is done, C runs: the cursor goes with the running job.
        let mut d2 = d.clone();
        d2.jobs = vec![job(2, "320p", "running", "C"), job(1, "320p", "done", "B"), job(3, "320p", "done", "A")];
        a.set_data(d2.clone());
        assert_eq!(a.selected_job().unwrap().folder, "C");
        // Once moved by hand, it stays where it was put.
        press(&mut a, &[key(KeyCode::Down)]);
        assert_eq!(a.selected_job().unwrap().folder, "B");
        a.set_data(d2);
        assert_eq!(a.selected_job().unwrap().folder, "B");
    }

    #[test]
    fn answers_and_busy() {
        let mut a = app();
        press(&mut a, &[ch('m')]);
        a.requests.sent(vec![Request::new(RequestAction::Close).unwrap()], None);
        assert!(screen(&a, 120, 36).contains("1 change sent to the server, waiting"));
        // A key refused while waiting says so instead of being lost behind the waiting line.
        a.status = Some(Note::warn("the server has not answered the last change yet".into()));
        assert!(
            screen(&a, 120, 36).contains("the server has not answered the last change yet (1 change sent, waiting)")
        );
        // A key that would start a change says the same: one rule, one message.
        a.status = None;
        press(&mut a, &[ch('n')]);
        assert!(a.popup.is_none() && a.status == Some(Note::warn(WAITING.into())));
        a.requests = Default::default();
        let act = a.answered(
            vec![Outcome::refused("an open real project is already named \"ACME\"".into(), String::new())],
            None,
        );
        assert_eq!(act, Action::Refresh);
        assert!(screen(&a, 120, 36).contains("refused: an open real project is already named \"ACME\""));
        // A burst of answers is summed up, not strung into one line that is cut off.
        let o = |ok: bool, m: &str| {
            if ok {
                Outcome::done(m.into(), String::new())
            } else {
                Outcome::refused(m.into(), String::new())
            }
        };
        let six: Vec<Outcome> = (1..=6).map(|i| o(true, &format!("copy of mag {i} to zmag-11 queued"))).collect();
        assert_eq!(summary(&six), (true, "6 taken by the server; the last: copy of mag 6 to zmag-11 queued".into()));
        let mut mixed = six.clone();
        mixed[2] = o(false, "mag 3 is already on zmag-11");
        assert_eq!(summary(&mixed), (false, "1 of 6 refused: mag 3 is already on zmag-11".into()));
        assert_eq!(summary(&six[..2]).1, "copy of mag 1 to zmag-11 queued · copy of mag 2 to zmag-11 queued");
        // Two long answers (copies named by their folders) would not fit: the count instead.
        let long = |i: u8| {
            Outcome { message: format!("copy of 20261127_18915ef1-0000-4000-8000-00000000000{i} to zmag-02 queued; it runs when serve's copy worker is free"), ..six[0].clone() }
        };
        let two = summary(&[long(1), long(2)]).1;
        assert!(two.starts_with("2 taken by the server; the last: copy of 20261127_18915ef1"), "{two}");
        a.not_sent("serve down: not running; Projects needs serve running (nothing was sent)".into());
        assert!(screen(&a, 120, 36).contains("nothing was sent"));
    }

    #[test]
    fn encoder_cursor_follows_the_job_after_a_resort() {
        let mut a = admin();
        let mut d = a.data.clone();
        d.jobs = vec![job(1, "320p", "queued", "A"), job(2, "320p", "queued", "B"), job(3, "320p", "queued", "C")];
        a.set_data(d.clone());
        press(&mut a, &[ch('t'), key(KeyCode::Down)]);
        let b = a.selected_job().unwrap().id.clone();
        // The refresh lists B first now.
        let mut d2 = d.clone();
        d2.jobs.swap(0, 1);
        a.set_data(d2);
        assert_eq!((a.selected_job().unwrap().id.clone(), a.jsel), (b, 0), "the cursor stays on B");
        // A job that left the list: the cursor keeps its row.
        let mut d3 = d.clone();
        d3.jobs.remove(1);
        a.set_data(d3);
        assert_eq!(a.jsel, 0);
    }
}
