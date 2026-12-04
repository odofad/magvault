//! Server `magvault ui` (PLAN.md "Producer key", "Project manager — Phase 2"): a read-only
//! dashboard and the Project manager. The producer reaches it by SSH login as
//! `magvault-producer`; the admin (`magvault`) sees the same screens in this slice (the
//! Encoder, Key manager and full server dashboard come in later Phase 2 slices).
//!
//! Read-only by construction: the database is opened read-only, and every change is a
//! Project manager request (`projects::Request`) that `serve` checks and applies. The
//! screen shows serve's answer when it arrives. Nothing is written to the local log (the
//! producer cannot write it; serve logs every request with the account that sent it).

use super::widgets::{bar, dim, good, pane, popup_frame, sel, warn};
use crate::cardinfo::{Gop, Requirements, Res, FPS_LIST};
use crate::config::Config;
use crate::db::Db;
use crate::encoder::queue::{JobStatus, JobType};
use crate::error::Result;
use crate::ingest::Kind;
use crate::projects::store::{LogLine, Project};
use crate::projects::{self, Outcome, Request, RequestAction};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::time::{Duration, Instant};

mod keys;
mod view;
pub use view::draw;

pub const MIN_W: u16 = 120;
pub const MIN_H: u16 = 36;
/// How long the screen waits for serve's answer before saying it is still queued.
const ANSWER_WAIT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    Projects,
    /// PLAN.md "Encoder module" (admin only).
    Encoder,
}

/// What the dashboard counts (read from the database).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    pub open_real: usize,
    pub temps: usize,
    pub temp_mags: i64,
    pub closed: usize,
    pub queued_jobs: i64,
}

/// What a refresh reads.
#[derive(Debug, Clone, Default)]
pub struct Data {
    /// Encoder queue: running, waiting, failed, last done.
    pub jobs: Vec<crate::encoder::queue::Job>,
    pub paused: bool,
    /// "GPU · default-320p-gpu · /dev/dri/renderD128", or CPU and why.
    pub backend: String,
    /// Encoder profiles (id, type, summary) and the active defaults.
    pub profiles: Vec<(String, String, String)>,
    pub defaults: Vec<String>,
    /// Online mags with clips, for a new ad-hoc job: (id, folder, project label, clips).
    pub mags: Vec<(String, String, String, i64)>,
    pub projects: Vec<Project>,
    /// Last lines of each project's log (id → lines), for the details pane.
    pub logs: std::collections::BTreeMap<String, Vec<LogLine>>,
    pub counts: Counts,
    pub serve: String,
    pub error: Option<String>,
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
    fn rows(&self) -> usize {
        match self.mode {
            FormMode::Create => 5,
            FormMode::Edit => 4,
            FormMode::Approve => 1,
        }
    }
    fn text_row(&self) -> bool {
        self.row == 0 || self.row == 4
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
    /// y sends the request(s).
    Confirm {
        text: Vec<String>,
        reqs: Vec<Request>,
    },
    Message(Vec<String>),
    /// A message with its own title.
    Notice(String, Vec<String>),
    Help,
    /// New ad-hoc job: 0 mag, 1 files, 2 profile.
    NewJob(NewJob),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewJob {
    pub step: usize,
    pub msel: usize,
    /// The chosen mag's clips (relative paths) and which are picked; `whole` = all.
    pub clips: Vec<String>,
    pub picked: Vec<bool>,
    pub whole: bool,
    /// 0 = the "whole mag" row, then one row per clip.
    pub csel: usize,
    pub psel: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Quit,
    Refresh,
    /// Read the clips of a mag (id) for the new-job screen.
    LoadClips(String),
    /// Send these requests to serve (in order) and wait for the answers.
    Submit(Vec<Request>),
}

/// Requests sent and not answered yet.
#[derive(Debug, Clone)]
pub struct Pending {
    pub reqs: Vec<Request>,
    pub since: Instant,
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
    pub pending: Option<Pending>,
    /// The last answer from serve (or why nothing was sent).
    pub status: Option<(bool, String)>,
    pub show_tech: bool,
    /// Encoder: the selected job.
    pub jsel: usize,
}

impl App {
    pub fn new(user: &str, producer: bool) -> App {
        App {
            screen: Screen::Dashboard,
            user: user.into(),
            producer,
            data: Data::default(),
            sel: 0,
            popup: None,
            pending: None,
            status: None,
            show_tech: false,
            jsel: 0,
        }
    }

    pub fn set_data(&mut self, d: Data) {
        // Keep the selection on the same project when it is still listed.
        let id = self.selected().map(|p| p.id.clone());
        // The same for the selected encoder job: a priority change re-sorts the queue, and the
        // cursor must stay on that job, not on its old row (hardware test 2026-12-03).
        let job = self.selected_job().map(|j| j.id.clone());
        self.data = d;
        self.sel = id
            .and_then(|id| self.data.projects.iter().position(|p| p.id == id))
            .unwrap_or(self.sel)
            .min(self.data.projects.len().saturating_sub(1));
        self.jsel = job
            .and_then(|id| self.data.jobs.iter().position(|j| j.id == id))
            .unwrap_or(self.jsel)
            .min(self.data.jobs.len().saturating_sub(1));
    }

    pub fn selected(&self) -> Option<&Project> {
        self.data.projects.get(self.sel)
    }

    /// serve answered every pending request: show the answers, then refresh.
    pub fn answered(&mut self, answers: Vec<Outcome>) -> Action {
        self.pending = None;
        let ok = answers.iter().all(|o| o.ok);
        let text = answers
            .iter()
            .map(|o| if o.ok { o.message.clone() } else { format!("refused: {}", o.message) })
            .collect::<Vec<_>>()
            .join(" · ");
        self.status = Some((ok, text));
        Action::Refresh
    }

    /// Nothing was sent (serve down, spool not writable), or no answer in time.
    pub fn not_sent(&mut self, why: String) {
        self.pending = None;
        self.status = Some((false, why));
    }

    pub fn selected_job(&self) -> Option<&crate::encoder::queue::Job> {
        self.data.jobs.get(self.jsel)
    }

    /// The clips of the mag chosen in the new-job screen arrived.
    pub fn set_clips(&mut self, clips: Vec<String>) {
        if let Some(Popup::NewJob(nj)) = &mut self.popup {
            nj.picked = vec![true; clips.len()];
            nj.clips = clips;
            nj.whole = true;
            nj.csel = 0;
            nj.step = 1;
        }
    }
}

// ---- data -------------------------------------------------------------------------------------

/// Read everything the screens show (read-only database).
pub fn gather(cfg: &Config) -> Data {
    let mut d = Data { serve: crate::gate::serve_state(&projects::results_dir(cfg)), ..Default::default() };
    let r = (|| -> Result<()> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        d.projects = projects::store::list(&db)?;
        for p in &d.projects {
            d.logs.insert(p.id.clone(), projects::store::log_lines(&db, &p.id, 8)?);
        }
        d.jobs = crate::encoder::queue::jobs(&db, 8)?;
        d.paused = crate::encoder::paused(&db);
        // Online mags with clips, of real projects (the ad-hoc job's first step).
        let real: std::collections::BTreeMap<&str, &Project> =
            d.projects.iter().filter(|p| p.kind == Kind::Real).map(|p| (p.id.as_str(), p)).collect();
        d.mags = crate::mag::store::online_with_clips(&db)?
            .into_iter()
            .filter_map(|(m, n)| real.get(m.project_id.as_str()).map(|p| (m.id, m.folder, p.label(), n)))
            .collect();
        d.counts = Counts {
            open_real: d.projects.iter().filter(|p| p.open && p.kind == Kind::Real).count(),
            temps: d.projects.iter().filter(|p| p.open && p.kind == Kind::Temp).count(),
            temp_mags: d.projects.iter().filter(|p| p.open && p.kind == Kind::Temp).map(|p| p.mags).sum(),
            closed: d.projects.iter().filter(|p| !p.open).count(),
            queued_jobs: crate::encoder::queue::count_queued(&db)?,
        };
        Ok(())
    })();
    if let Err(e) = r {
        d.error = Some(e.into_msg());
    }
    let encs = crate::profiles::load_encoders(&cfg.paths.encoders).profiles;
    d.profiles = encs.iter().map(|e| (e.id.clone(), e.kind.clone(), e.summary())).collect();
    if let Ok(db) = Db::open_readonly(&cfg.paths.db_file()) {
        // What the running serve uses, not this account's reading of the config.
        let live = crate::encoder::live(cfg, &db);
        d.backend = if live.from_serve {
            live.backend
        } else {
            format!("serve not running; from magvault.conf: {}", live.backend)
        };
        if let Some(now) = live.config_changed {
            d.backend = format!("{} · magvault.conf changed ({now}): restart serve to use it", d.backend);
        }
        if live.ffmpeg_missing {
            d.backend = format!("{} · ffmpeg not found: jobs stay queued", d.backend);
        }
    }
    if let Ok(s) = crate::encoder::settings(cfg) {
        d.defaults = vec![format!("320p CPU  {}", s.cpu_profile), format!("320p GPU  {}", s.gpu_profile)];
    }
    d
}

/// The clips (relative paths) of a mag, for the new-job screen.
pub fn mag_clips(cfg: &Config, mag_id: &str) -> Vec<String> {
    Db::open_readonly(&cfg.paths.db_file())
        .and_then(|db| crate::mag::store::clips_of(&db, mag_id))
        .map(|clips| clips.into_iter().map(|c| c.relative_path).collect())
        .unwrap_or_default()
}

// ---- run ----------------------------------------------------------------------------------

pub fn run(cfg: &Config) -> Result<()> {
    let uid = projects::own_uid().unwrap_or(u32::MAX);
    let user = projects::user_name(uid);
    // Not the admin (the account serve runs as): the Project manager only, as the producer.
    let mut app = App::new(&user, !projects::is_admin(uid, projects::serve_uid(cfg)));
    app.set_data(gather(cfg));
    let mut terminal = ratatui::init();
    let mut last_refresh = Instant::now();
    let res = (|| -> Result<()> {
        loop {
            // Answers from serve for what was sent.
            if let Some(p) = &app.pending {
                let answers: Vec<Option<Outcome>> = p.reqs.iter().map(|r| projects::result(cfg, &r.id)).collect();
                if answers.iter().all(Option::is_some) {
                    let a = app.answered(answers.into_iter().flatten().collect());
                    if a == Action::Refresh {
                        app.set_data(gather(cfg));
                    }
                } else if p.since.elapsed() > ANSWER_WAIT {
                    app.not_sent(format!("no answer from serve within {} s; the request stays queued and is applied when serve gets to it", ANSWER_WAIT.as_secs()));
                }
            }
            let every = if app.screen == Screen::Encoder { 2 } else { 5 };
            if last_refresh.elapsed() > Duration::from_secs(every) && app.popup.is_none() {
                app.set_data(gather(cfg));
                last_refresh = Instant::now();
            }
            terminal.draw(|f| draw(f, &app)).map_err(|e| crate::error::Error::new(format!("terminal: {e}")))?;
            if !event::poll(Duration::from_millis(250))
                .map_err(|e| crate::error::Error::new(format!("terminal: {e}")))?
            {
                continue;
            }
            let Event::Key(k) = event::read().map_err(|e| crate::error::Error::new(format!("terminal: {e}")))? else {
                continue;
            };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            let Some(action) = app.on_key(k) else { continue };
            match action {
                Action::Quit => return Ok(()),
                Action::Refresh => {
                    app.set_data(gather(cfg));
                    last_refresh = Instant::now();
                }
                Action::LoadClips(mag) => app.set_clips(mag_clips(cfg, &mag)),
                Action::Submit(reqs) => {
                    app.status = None;
                    // Send in order; stop at the first that cannot be sent.
                    let mut sent = Vec::new();
                    let mut err = None;
                    for r in &reqs {
                        match projects::submit(cfg, r) {
                            Ok(()) => sent.push(r.clone()),
                            Err(e) => {
                                err = Some(e.into_msg());
                                break;
                            }
                        }
                    }
                    match err {
                        Some(e) if sent.is_empty() => app.not_sent(e),
                        _ => app.pending = Some(Pending { reqs: sent, since: Instant::now() }),
                    }
                }
            }
        }
    })();
    ratatui::restore();
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::KeyModifiers;
    use ratatui::Terminal;

    pub(super) fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }
    pub(super) fn ch(c: char) -> KeyEvent {
        key(KeyCode::Char(c))
    }
    pub(super) fn press(app: &mut App, keys: &[KeyEvent]) -> Vec<Action> {
        keys.iter().filter_map(|k| app.on_key(*k)).collect()
    }
    pub(super) fn screen(app: &App, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, app)).unwrap();
        let buf = t.backend().buffer();
        let mut out = String::new();
        for y in 0..h {
            for x in 0..w {
                out.push_str(buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "));
            }
            out.push('\n');
        }
        if let Ok(dir) = std::env::var("MAGVAULT_TUI_DUMP") {
            let _ = std::fs::create_dir_all(&dir);
            let name = format!(
                "server-{}-{w}x{h}-{}.txt",
                std::thread::current().name().unwrap_or("t").replace("::", "-"),
                out.len() % 9973
            );
            let _ = std::fs::write(std::path::Path::new(&dir).join(name), &out);
        }
        out
    }
    pub(super) fn project(id: u8, name: &str, kind: Kind, open: bool, fps: Option<u32>, mags: i64) -> Project {
        Project {
            id: format!("cce28b9f-0000-4000-8000-0000000000{id:02x}"),
            name: name.into(),
            kind,
            open,
            requirements: Requirements { fps, ..Default::default() },
            notes: String::new(),
            created_at: "2026-12-02T10:00:00Z".into(),
            approved_at: String::new(),
            approved_by: String::new(),
            mags,
        }
    }
    pub(super) fn app() -> App {
        let mut a = App::new("magvault-producer", true);
        a.set_data(Data {
            projects: vec![
                project(1, "ACME", Kind::Real, true, Some(25), 3),
                project(2, "Night", Kind::Temp, true, Some(25), 2),
                project(3, "Old", Kind::Real, false, None, 1),
            ],
            serve: "serve alive".into(),
            counts: Counts { open_real: 1, temps: 1, temp_mags: 2, closed: 1, queued_jobs: 3 },
            ..Default::default()
        });
        a
    }

    #[test]
    fn answers_and_busy() {
        let mut a = app();
        press(&mut a, &[ch('m')]);
        a.pending = Some(Pending { reqs: vec![Request::new(RequestAction::Close).unwrap()], since: Instant::now() });
        assert!(screen(&a, 120, 36).contains("sent 1 request(s) to serve; waiting for the answer"));
        press(&mut a, &[ch('n')]);
        assert!(matches!(&a.popup, Some(Popup::Message(m)) if m[0].contains("Waiting for serve")));
        press(&mut a, &[key(KeyCode::Esc)]);
        let act = a.answered(vec![Outcome {
            ok: false,
            message: "an open real project is already named \"ACME\"".into(),
            project: String::new(),
        }]);
        assert_eq!(act, Action::Refresh);
        assert!(screen(&a, 120, 36).contains("refused: an open real project is already named \"ACME\""));
        a.not_sent("serve down: not running; the Project manager needs serve running (nothing was sent)".into());
        assert!(screen(&a, 120, 36).contains("nothing was sent"));
    }

    pub(super) fn job(n: u8, kind: &str, status: &str, folder: &str) -> crate::encoder::queue::Job {
        crate::encoder::queue::Job {
            id: format!("aa{n:02x}0000-0000-4000-8000-000000000000"),
            kind: kind.parse().unwrap(),
            status: status.parse().unwrap(),
            folder: folder.into(),
            project: "ACME".into(),
            profile: if kind == "320p" { "default-320p".into() } else { "prores-lt".into() },
            clips_total: 4,
            clips_done: if status == "running" { 1 } else { 0 },
            progress: if status == "running" { 37 } else { 0 },
            error: if status == "failed" {
                "1 of 4 clip(s) failed; first: A001.mov: Unknown encoder 'nope'".into()
            } else {
                String::new()
            },
            output_root: format!("proxies/db/{folder}"),
            ..Default::default()
        }
    }
    pub(super) fn admin() -> App {
        let mut a = App::new("magvault", false);
        a.set_data(Data {
            jobs: vec![
                job(1, "320p", "running", "2026-12-02_A001"),
                job(2, "320p", "queued", "2026-12-02_A002"),
                job(3, "custom", "failed", "2026-12-02_A003"),
                job(4, "320p", "done", "2026-12-01_A009"),
            ],
            backend: "CPU · default-320p (GPU not usable: /dev/dri/renderD128: No such file or directory)".into(),
            defaults: vec!["320p CPU  default-320p".into(), "320p GPU  default-320p-gpu".into()],
            profiles: vec![
                ("default-320p".into(), "proxy".into(), "libx264 · 320p · crf 23 · mp4".into()),
                ("prores-lt".into(), "delivery".into(), "prores_ks · mov".into()),
            ],
            mags: vec![("m1".into(), "2026-12-02_A001".into(), "ACME".into(), 3)],
            serve: "serve alive".into(),
            ..Default::default()
        });
        a
    }

    #[test]
    fn encoder_queue_and_actions() {
        let mut a = admin();
        press(&mut a, &[ch('t')]);
        let s = screen(&a, 150, 42);
        for want in [
            "Queue · running · depth 1",
            "Active",
            "37%  1/4 clip(s)",
            "Waiting",
            "2026-12-02_A002",
            "prio +0",
            "Failed",
            "Unknown encoder 'nope'",
            "Finished (latest)",
            "GPU not usable",
            "320p GPU  default-320p-gpu",
            "no audio downmix",
        ] {
            assert!(s.contains(want), "encoder misses {want:?}\n{s}");
        }
        // Retry is refused on a running job; priority goes up on it.
        press(&mut a, &[ch('r')]);
        assert!(matches!(&a.popup, Some(Popup::Message(m)) if m[0].contains("retry is for a failed or cancelled job")));
        press(&mut a, &[key(KeyCode::Esc)]);
        let acts = press(&mut a, &[ch('+')]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action.as_str(), r[0].priority), ("job-priority", Some(1)));
        // Cancel the waiting job: confirm first.
        press(&mut a, &[key(KeyCode::Down), ch('c')]);
        assert!(matches!(&a.popup, Some(Popup::Confirm { .. })));
        let acts = press(&mut a, &[ch('y')]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action.as_str(), r[0].job.as_str()), ("job-cancel", a.data.jobs[1].id.as_str()));
        // Retry the failed one; re-queue the done one.
        a.pending = None;
        let acts = press(&mut a, &[key(KeyCode::Down), ch('r')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::JobRetry));
        a.pending = None;
        press(&mut a, &[key(KeyCode::Down), ch('u')]);
        assert!(
            matches!(&a.popup, Some(Popup::Confirm { text, .. }) if text[1].contains("All 4 clip(s) are encoded again"))
        );
        press(&mut a, &[key(KeyCode::Esc)]);
        let acts = press(&mut a, &[ch('p')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::EncoderPause));
        a.pending = None;
        press(&mut a, &[ch('e')]);
        assert!(matches!(&a.popup, Some(Popup::Message(m)) if m[0].contains("Profile Editor comes in Phase 5")));
    }

    #[test]
    fn encoder_cursor_follows_the_job_after_a_resort() {
        // Hardware test 2026-12-03: `+` re-sorted the queue and a second `+` raised another job.
        let mut a = admin();
        let mut d = a.data.clone();
        d.jobs = vec![job(1, "320p", "queued", "A"), job(2, "320p", "queued", "B"), job(3, "320p", "queued", "C")];
        a.set_data(d.clone());
        press(&mut a, &[ch('t'), key(KeyCode::Down)]);
        let b = a.selected_job().unwrap().id.clone();
        let acts = press(&mut a, &[ch('+')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].job == b && r[0].priority == Some(1)));
        // serve answered; the refresh lists B first now.
        a.pending = None;
        let mut d2 = d.clone();
        d2.jobs[1].priority = 1;
        d2.jobs.swap(0, 1);
        a.set_data(d2);
        assert_eq!(a.selected_job().unwrap().id, b, "the cursor stays on B");
        assert_eq!(a.jsel, 0);
        let acts = press(&mut a, &[ch('+')]);
        assert!(
            matches!(acts.as_slice(), [Action::Submit(r)] if r[0].job == b && r[0].priority == Some(2)),
            "{acts:?}"
        );
        // A job that left the list: the cursor keeps its row.
        a.pending = None;
        let mut d3 = d.clone();
        d3.jobs.remove(1);
        a.set_data(d3);
        assert_eq!(a.jsel, 0);
    }
}
