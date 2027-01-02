//! The client TUI's runtime: the screen loop, and the threads that gather the snapshot,
//! probe a card and run a step (Pull, Sync, Prepare, Clean, a Job card change) while the
//! TUI stays on screen.

use super::autosync::Stop;
use super::playlink::{Out, PlayLink};
use super::welcome;
use super::*;
use crate::cardinfo::Requirements;
use crate::client::client_ingest::ClientArgs;
use crate::fieldset::{Disk, Sudo};
use crate::tui::look;
use crate::tui::splash::{Loading, Splash};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::ops::ControlFlow;

enum Bg {
    /// What the screens show; with the set label Prepare master just prepared, its slave
    /// step is chosen once the cards are read again.
    /// The reading's number (`reads`), what was read, and the set label Prepare master prepared.
    Snapshot(u64, Snapshot, Option<String>),
    Preview(PathBuf, std::result::Result<Preview, String>),
    /// A step ended; for Prepare master, the set label it prepared.
    Done(std::result::Result<String, String>, Option<String>),
    /// serve's answer to a Job card change (project label, answer).
    JobCard(String, std::result::Result<String, String>),
    /// From Logging's thread to the server.
    Logging(loglink::Heard),
}

/// Read everything again on a worker thread: the gate calls (up to two minutes each) and
/// the walk of every mounted card never stop the screen (maintainability audit 2026-12-19,
/// B5). `then`: the set label Prepare master prepared.
fn spawn_refresh(tx: &Sender<Bg>, cc: &ClientConfig, roots: &[PathBuf], n: u64, then: Option<String>) {
    let (tx, cc, roots) = (tx.clone(), cc.clone(), roots.to_vec());
    std::thread::spawn(move || {
        // The TUI has quit: nobody is waiting for this result.
        let _ = tx.send(Bg::Snapshot(n, data::gather(&cc, &roots), then));
    });
}

/// How often the TUI looks whether staging changed.
const STAGING_LOOK: Duration = Duration::from_secs(2);

/// How often the dashboard reads everything again by itself, so the server's state follows
/// serve (a "committer down" stayed until `r`).
const DASHBOARD_LOOK: Duration = Duration::from_secs(30);

/// When the screen's data is read again by itself.
struct Looks {
    /// Staging as last seen: a change (a pull or sync here or in another session) reads the
    /// data again, so the Targets counts follow.
    stamp: (Option<std::time::SystemTime>, Option<std::time::SystemTime>),
    /// The mounted volumes as last seen: a card put in or pulled out shows by itself.
    mounts: Option<Vec<u8>>,
    looked: std::time::Instant,
    read_at: std::time::Instant,
}

impl Looks {
    fn new(cc: &ClientConfig) -> Self {
        let now = std::time::Instant::now();
        Self {
            stamp: crate::client::staging::stamp(&cc.staging),
            mounts: crate::discover::mounts_stamp(),
            looked: now,
            read_at: now,
        }
    }

    /// Staging changed, or the dashboard is due its own read.
    fn due(&mut self, app: &App, cc: &ClientConfig) -> bool {
        let mut due = dashboard_due(app, self.read_at.elapsed());
        if self.looked.elapsed() >= STAGING_LOOK && !app.refreshing && app.job.as_ref().is_none_or(|j| j.quiet) {
            self.looked = std::time::Instant::now();
            let now = crate::client::staging::stamp(&cc.staging);
            due |= now != self.stamp;
            self.stamp = now;
            let mounts = crate::discover::mounts_stamp();
            due |= mounts != self.mounts && matches!(app.screen, app::Screen::Dashboard | app::Screen::Ingest);
            self.mounts = mounts;
        }
        if due {
            self.read_at = std::time::Instant::now();
        }
        due
    }
}

/// The dashboard is due a read of its own, and Ingest while mags wait for the server: shown
/// with nothing on top, nothing running, the last read [`DASHBOARD_LOOK`] ago.
fn dashboard_due(app: &App, since: Duration) -> bool {
    let shown = match app.screen {
        app::Screen::Dashboard => true,
        app::Screen::Ingest => app.pending_total() > 0,
        _ => false,
    };
    since >= DASHBOARD_LOOK
        && shown
        && app.popup.is_none()
        && !app.refreshing
        && app.job.as_ref().is_none_or(|j| j.quiet)
}

fn spawn_probe(
    tx: &Sender<Bg>,
    cc: &ClientConfig,
    roots: &[PathBuf],
    path: PathBuf,
    cameras: Vec<crate::profiles::CameraProfile>,
) {
    let (tx, cc, roots) = (tx.clone(), cc.clone(), roots.to_vec());
    std::thread::spawn(move || {
        let r = data::preview(&path, &cameras).map(|p| data::with_dump(p, &path, &cc, &roots));
        // The TUI has quit: nobody is waiting for this result.
        let _ = tx.send(Bg::Preview(path, r));
    });
}

/// Run a step on a worker thread. Its output reaches the TUI through the `out` sink
/// (set for the whole TUI session), so nothing is printed to the terminal.
fn spawn_job<F>(tx: &Sender<Bg>, prepared: Option<String>, f: F)
where
    F: FnOnce() -> Result<String> + Send + 'static,
{
    let tx = tx.clone();
    std::thread::spawn(move || {
        interrupt::reset();
        let r = f().map_err(crate::error::Error::into_msg);
        let ok = r.is_ok();
        interrupt::reset();
        // The TUI has quit: nobody is waiting for this result.
        let _ = tx.send(Bg::Done(r, if ok { prepared } else { None }));
    });
}

/// What the screen loop and the steps it starts share.
struct Session<'a> {
    cc: &'a ClientConfig,
    scan_roots: Vec<PathBuf>,
    log: Log,
    /// Background results (snapshot, preview, a step's end, a Job card answer).
    tx: Sender<Bg>,
    /// What a step reports (the `out` sink and the job pane).
    otx: Sender<out::Msg>,
    orx: Receiver<out::Msg>,
    /// Logging's thread to the server; none without one.
    link: Option<Sender<loglink::Ask>>,
}

/// Start Logging's thread; it ends when the TUI drops the sender it gets here.
fn spawn_link(tx: &Sender<Bg>, cc: &ClientConfig) -> Option<Sender<loglink::Ask>> {
    let link = loglink::Link::new(cc)?;
    let (ask, asks) = channel();
    let tx = tx.clone();
    std::thread::spawn(move || {
        link.run(&asks, &|h| {
            // The TUI has quit: nobody is waiting for this.
            let _ = tx.send(Bg::Logging(h));
        })
    });
    Some(ask)
}

/// How the screens ended.
enum End {
    Quit,
    /// Settings were saved, with what was said about it: the screens start again on them.
    NewSettings(String, app::Screen),
    /// This computer is to be let in with a code: the Welcome screen.
    Join,
    /// The server's own screens, on this terminal.
    Server,
}

/// The client's screens, after the Welcome screen when it has no server yet.
///
/// # Errors
/// The terminal cannot be used, or the settings cannot be read.
pub fn run(cc: &ClientConfig, scan_roots: Vec<PathBuf>) -> Result<()> {
    interrupt::install();
    // A player that goes while it is written to is an error on the screen, not the end of the TUI.
    interrupt::ignore_sigpipe();
    let mut terminal = ratatui::init();
    let mut cc = cc.clone();
    let mut saved = None;
    let mut refused = None;
    let mut joining = cc.server.is_none();
    let mut splash = Splash::at_start(crate::tui::splash::opened());
    let res = loop {
        if std::mem::take(&mut joining) {
            match welcome::show(&cc, &mut terminal).and_then(|end| Ok((end, again(&cc)?))) {
                Ok((welcome::End::Closed, _)) => break Ok(()),
                Ok((welcome::End::Without, _)) => {}
                Ok((welcome::End::Joined, new)) => cc = new,
                Err(e) => break Err(e),
            }
        }
        match screens(&cc, &scan_roots, &mut terminal, (saved.take(), refused.take()), splash.take()) {
            Ok(End::NewSettings(said, at)) => match again(&cc) {
                Ok(new) => (cc, saved) = (new, Some((said, at))),
                Err(e) => break Err(e),
            },
            Ok(End::Join) => joining = true,
            Ok(End::Server) => match over(&cc, &mut terminal) {
                Ok(why) => refused = why,
                Err(e) => break Err(e),
            },
            Ok(End::Quit) => break Ok(()),
            Err(e) => break Err(e),
        }
    };
    out::set_sink(None);
    let res = crate::tui::leave(terminal, res);
    interrupt::default_sigpipe();
    res
}

/// The server's screens have the terminal until they are closed there; then it is this
/// program's again. Why they did not open, if they did not.
fn over(cc: &ClientConfig, terminal: &mut ratatui::DefaultTerminal) -> Result<Option<String>> {
    ratatui::restore();
    let ended = crate::client::Transport::new(cc).map(|t| t.server_screens());
    // The window was closed meanwhile: there is nothing to draw on.
    if !interrupt::closed() {
        *terminal = ratatui::try_init().map_err(crate::tui::terminal_error)?;
    }
    Ok(ended.and_then(Result::err).map(|e| e.into_msg()))
}

/// The settings as the files have them now; the issues for the server go on.
fn again(cc: &ClientConfig) -> Result<ClientConfig> {
    Ok(ClientConfig { issues: cc.issues.clone(), ..crate::config::load_client(&cc.dir)? })
}

/// The screens as they open, before anything is read.
fn fresh(cc: &ClientConfig, scan_roots: &[PathBuf], saved: Option<(String, app::Screen)>) -> App {
    let mut app = App::new(Snapshot::empty(cc.staging.clone()), scan_roots.to_vec());
    app.window = crate::window::kind();
    app.refreshing = true;
    app.needs_sudo = !fieldset::is_root();
    if let Some((_, app::Screen::Settings)) = saved {
        app.open_settings();
        super::settings::load(cc, &mut app.settings);
        app.settings_in_use();
    }
    app
}

/// Draw the screen, or the splash while it is on.
fn show(terminal: &mut ratatui::DefaultTerminal, splash: &mut Option<Splash>, app: &mut App) -> Result<()> {
    let loading = if app.refreshing { Loading::Running } else { Loading::Done };
    *splash = splash.take().filter(|s| !s.over(loading));
    loop {
        terminal.draw(|f| {
            look::frame(f, |f| match splash {
                Some(s) => s.draw(f),
                None => view::draw(f, app),
            });
        })?;
        if !app.logbook.picture.make() {
            return Ok(());
        }
    }
}

/// The screens on one set of settings; `saved` is what was said when these were saved, and
/// the screen that was open.
fn screens(
    cc: &ClientConfig,
    scan_roots: &[PathBuf],
    terminal: &mut ratatui::DefaultTerminal,
    (saved, refused): (Option<(String, app::Screen)>, Option<String>),
    splash: Option<Splash>,
) -> Result<End> {
    let (tx, rx): (Sender<Bg>, Receiver<Bg>) = channel();
    let (otx, orx) = channel::<out::Msg>();
    let log = Log::new(&cc.logs);
    crate::client::sweep_temps(cc, &log);
    let mut app = fresh(cc, scan_roots, saved);
    app.popup = refused.map(|why| app::Popup::Message(vec![why]));
    // Everything the shared code prints goes to the TUI while it runs.
    out::set_sink(Some(otx.clone()));
    let link = spawn_link(&tx, cc);
    let s = Session { cc, scan_roots: scan_roots.to_vec(), log, tx, otx, orx, link };
    s.refresh(&mut app);
    let res = s.turns(terminal, &rx, &mut app, splash);
    if res.is_err() || interrupt::closed() {
        super::logging::keep_typed(cc, &mut app, &s.log);
        s.wind_down(&app, &rx);
    }
    res
}

impl Session<'_> {
    /// Draw, listen and do, until the person quits, saves settings or closes the window.
    fn turns(
        &self,
        terminal: &mut ratatui::DefaultTerminal,
        rx: &Receiver<Bg>,
        app: &mut App,
        mut splash: Option<Splash>,
    ) -> Result<End> {
        let mut looks = Looks::new(self.cc);
        let mut play = PlayLink::new(self.cc, Log::new(&self.cc.logs));
        let mut awake = crate::awake::Awake::new(&self.cc.logs);
        while !interrupt::closed() {
            awake.during(app.job.as_ref().map(|j| j.title.as_str()));
            // A step that runs ends on the settings it began with.
            if let Some(said) = app.settings_due() {
                return Ok(End::NewSettings(said, app.screen));
            }
            if app.over {
                return Ok(End::Server);
            }
            if app.settings.joining {
                return Ok(End::Join);
            }
            if looks.due(app, self.cc) || std::mem::take(&mut app.reread) {
                self.refresh(app);
            }
            if app.sync_due() {
                app.start_quiet_sync();
                self.send_waiting();
            }
            while let Ok(m) = self.orx.try_recv() {
                app.job_msg(m);
            }
            while let Ok(m) = rx.try_recv() {
                if matches!(m, Bg::Logging(loglink::Heard::Fetched(Ok(())))) {
                    play.new_catalogue();
                }
                if self.background(app, m).is_break() {
                    return Ok(End::Quit);
                }
            }
            if self.player(app, &mut play).is_break() {
                return Ok(End::Quit);
            }
            show(terminal, &mut splash, app)?;
            if !crate::tui::event_within(Duration::from_millis(100))? {
                continue;
            }
            let Event::Key(k) = event::read()? else { continue };
            // The key that ends the splash does nothing else.
            if k.kind != KeyEventKind::Press || splash.take().is_some() {
                continue;
            }
            let Some(action) = app.on_key(k) else { continue };
            if self.act(app, &mut play, action).is_break() {
                return Ok(End::Quit);
            }
        }
        Ok(End::Quit)
    }

    /// The window was closed, or the terminal has gone: the step that runs stops as an abort
    /// does, and is waited for, so that nothing half copied stays behind.
    fn wind_down(&self, app: &App, rx: &Receiver<Bg>) {
        interrupt::close();
        let Some(job) = &app.job else { return };
        self.log.warn("system", &format!("the window was closed during \"{}\"; it is stopped first", job.title));
        while let Ok(m) = rx.recv() {
            if let Bg::Done(r, _) = m {
                let how = r.unwrap_or_else(|e| e);
                self.log.info("system", &format!("stopped: {}", how.lines().next().unwrap_or("")));
                return;
            }
        }
    }

    fn refresh(&self, app: &mut App) {
        self.read(app, None);
    }

    fn read(&self, app: &mut App, then: Option<String>) {
        app.refreshing = true;
        spawn_refresh(&self.tx, self.cc, &self.scan_roots, app.reads.number(), then);
    }

    /// A background result arrived. `Break` ends the TUI.
    fn background(&self, app: &mut App, m: Bg) -> ControlFlow<()> {
        match m {
            Bg::Snapshot(n, _, then) if !app.reads.take(n) => {
                if then.is_some() || app.reads.is_last(n) {
                    self.read(app, then);
                }
            }
            Bg::Snapshot(_, s, then) => {
                app.set_snapshot(s);
                if let Some(label) = then {
                    app.master_prepared(&label);
                }
                if let Some(read) = app.lone_card() {
                    return self.perform(app, read);
                }
            }
            Bg::JobCard(label, r) => {
                match &r {
                    Ok(m) => self.log.info("project", &crate::projects::jobcard::log_line(&label, Ok(m))),
                    Err(e) => self.log.warn("project", &crate::projects::jobcard::log_line(&label, Err(e))),
                }
                app.jobcard_done(r);
                self.refresh(app);
            }
            Bg::Preview(p, r) => app.set_preview(p, r),
            Bg::Logging(h) => super::logging::heard(self.cc, app, &self.log, h),
            Bg::Done(r, _) if app.quiet() => {
                while let Ok(m) = self.orx.try_recv() {
                    app.job_msg(m);
                }
                return match app.quiet_done(&r) {
                    Some(held) => self.perform(app, held),
                    None => {
                        self.refresh(app);
                        ControlFlow::Continue(())
                    }
                };
            }
            Bg::Done(r, prepared) => {
                while let Ok(m) = self.orx.try_recv() {
                    app.job_msg(m);
                }
                let cancelled = app.job.as_ref().is_some_and(|j| j.cancelling);
                app.job_done(r);
                if let Some(label) = prepared {
                    self.read(app, Some(label));
                } else {
                    if !cancelled {
                        app.source = app.source.take().filter(|_| app.popup.is_some());
                    }
                    self.refresh(app);
                }
            }
        }
        ControlFlow::Continue(())
    }

    /// The player's turn: what it said, a key pressed in its window among it. `Break` ends the TUI.
    fn player(&self, app: &mut App, play: &mut PlayLink) -> ControlFlow<()> {
        play.tick(app).into_iter().try_for_each(|o| {
            let action = match o {
                Out::Key(k) => from_player(app, k),
                Out::Tell(r) => Some(Action::Logging(super::logging::LogAct::Keep(vec![*r], None))),
            };
            action.map_or(ControlFlow::Continue(()), |a| self.act(app, play, a))
        })
    }

    /// Do what a key asked for, here or of the player. `Break` ends the TUI.
    fn act(&self, app: &mut App, play: &mut PlayLink, action: Action) -> ControlFlow<()> {
        if let Action::Play(p) = action {
            if app.window.is_some() && app.logbook.deck.begins(p) {
                self.said(app, crate::window::playing());
            }
            play.press(&mut app.logbook.deck, p);
            return ControlFlow::Continue(());
        }
        self.perform(app, action)
    }

    /// Do what a key asked for. `Break` ends the TUI.
    fn perform(&self, app: &mut App, action: Action) -> ControlFlow<()> {
        let action = match app.after_quiet(action) {
            Err(action) => *action,
            Ok(stop) => {
                if stop == Stop::Now {
                    interrupt::request();
                }
                return ControlFlow::Continue(());
            }
        };
        match action {
            Action::Quit => return ControlFlow::Break(()),
            Action::Refresh => self.refresh(app),
            // The player's: `act` has it.
            Action::Play(_) => {}
            Action::Logging(act) => super::logging::perform(self.cc, app, self.link.as_ref(), act),
            Action::Probe(path) => spawn_probe(&self.tx, self.cc, &self.scan_roots, path, app.snap.cameras.clone()),
            Action::Cancel => interrupt::request(),
            Action::Video | Action::Power(_) => self.of_the_window(app, &action),
            Action::PrepareCancelled(what) => self.log.info("usb", &what),
            Action::Refused(line) => self.log.warn("fieldset", &line),
            Action::JobCardRefused { label, why } => {
                self.log.warn("project", &crate::projects::jobcard::log_line(&label, Err(&why)));
            }
            Action::JobCard { project, label, req } => self.send_jobcard(project, label, req),
            Action::SetLoad => super::settings::load(self.cc, &mut app.settings),
            Action::SetSave(changes) => {
                let r = crate::config::save_settings(self.cc, &changes).map_err(|e| e.into_msg());
                match &r {
                    Ok(said) => self.log.info("settings", &format!("saved: {}", said.join("; "))),
                    Err(e) => self.log.warn("settings", &format!("not saved: {e}")),
                }
                super::settings::load(self.cc, &mut app.settings);
                app.settings_saved(r);
            }
            Action::SudoCancelled(what) => {
                self.log.warn("usb", &format!("{what}: cancelled at the password; nothing was written"));
                client::queue_issue(self.cc, Level::Warn, &format!("cancelled: {what}"));
            }
            Action::SaveTemp { id, name, req, notes } => self.save_temp(app, id, &name, req, &notes),
            Action::DeleteTemp { id } => {
                let r = crate::client::temps::delete(self.cc, &app.snap.projects, &id);
                if let Ok(t) = &r {
                    self.log.info("project", &format!("temp project {} deleted", t.name));
                }
                app.temp_deleted(r.map_err(|e| e.into_msg()));
            }
            Action::Pull(args) => self.pull(app, args),
            Action::Sync => self.sync(app),
            Action::PrepareMaster { disk, label, password } => self.prepare_master(app, disk, label, password),
            Action::PrepareSlave { disk, label, password } => self.prepare_slave(app, disk, label, password),
            Action::Clean { label, password } => self.clean(app, label, password),
            Action::OpenSet { label, password } => self.open_set(app, label, password),
        }
        ControlFlow::Continue(())
    }

    /// What the one window does: the video large, and leaving a computer without a desktop.
    fn of_the_window(&self, app: &mut App, action: &Action) {
        let done = match action {
            Action::Power(verb) => {
                self.log.info("system", &format!("{verb} asked for on the dashboard"));
                crate::window::power(verb)
            }
            _ => crate::window::video(),
        };
        self.said(app, done);
    }

    /// The window did not do what was asked.
    fn said(&self, app: &mut App, done: Result<()>) {
        if let Err(e) = done {
            self.log.warn("system", e.msg());
            app.popup = Some(super::app::Popup::Message(vec!["That did not work:".into(), e.into_msg()]));
        }
    }

    /// Hand a Job card change to serve on a thread; its answer comes back as `Bg::JobCard`.
    fn send_jobcard(&self, project: String, label: String, req: Requirements) {
        let (tx, cc2) = (self.tx.clone(), self.cc.clone());
        std::thread::spawn(move || {
            let r = match client::Transport::new(&cc2) {
                None => Err("no server configured".to_string()),
                Some(t) => t.jobcard(&project, &req).map_err(|e| e.into_msg()),
            };
            let r = r.map(|m| if m.is_empty() { format!("{label}: Job card changed") } else { m });
            // The TUI has quit: nobody is waiting for this result.
            let _ = tx.send(Bg::JobCard(label, r));
        });
    }

    fn save_temp(&self, app: &mut App, id: Option<String>, name: &str, req: Requirements, notes: &str) {
        app.popup = None;
        let r = match &id {
            None => crate::client::temps::create(self.cc, &app.snap.projects, name, req, notes),
            Some(id) => crate::client::temps::edit(self.cc, &app.snap.projects, id, name, req, notes),
        };
        if let Ok(t) = &r {
            let what = if id.is_some() { "edited" } else { "created" };
            self.log.info("project", &format!("temp project {} {what} (requires {})", t.name, t.req.display()));
        }
        app.temp_saved(r.map_err(|e| e.into_msg()), id.is_some());
    }

    fn pull(&self, app: &mut App, args: Box<ClientArgs>) {
        let src = args.base.source.clone();
        let label = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        app.start_pull(&format!("Pull {label}"), args.via);
        let cc2 = self.cc.clone();
        let pane = crate::tui::ui::JobPane::new(self.otx.clone());
        spawn_job(&self.tx, None, move || {
            let report = client_ingest::run(&cc2, *args, &pane)?;
            for line in report.lines() {
                pane.result(&line);
            }
            Ok(format!("ingested {}", report.folder))
        });
    }

    fn sync(&self, app: &mut App) {
        app.start_job("Send waiting mags");
        self.send_waiting();
    }

    /// Send every mag that waits to the server, on a thread; its end is a `Bg::Done`.
    fn send_waiting(&self) {
        let (cc2, roots) = (self.cc.clone(), self.scan_roots.clone());
        spawn_job(&self.tx, None, move || {
            let r = sync::run(&cc2, &roots, None)?;
            let mut s = format!("{} synced, {} failed", r.synced, r.failed);
            if !r.waiting.is_empty() {
                s.push_str(&format!(", waiting for both drives: {}", r.waiting.join(", ")));
            }
            if r.failed > 0 {
                return Err(crate::error::Error::new(s));
            }
            Ok(s)
        });
    }

    fn prepare_master(&self, app: &mut App, disk: Disk, label: String, password: Option<Secret>) {
        app.popup = None;
        app.start_job(&format!("Prepare the first drive of {label}"));
        let cc2 = self.cc.clone();
        let l2 = label.clone();
        spawn_job(&self.tx, Some(label), move || {
            usb::prepare_master(&cc2, &disk, &l2, true, Sudo::Given(password))?;
            Ok(format!("first drive of {l2} ready"))
        });
    }

    fn prepare_slave(&self, app: &mut App, disk: Disk, label: String, password: Option<Secret>) {
        app.popup = None;
        app.start_job(&format!("Prepare the second drive of {label}"));
        let (cc2, roots) = (self.cc.clone(), self.scan_roots.clone());
        spawn_job(&self.tx, None, move || {
            let master = usb::waiting_master(&roots, Some(&label))?;
            usb::prepare_slave(&cc2, &disk, &master, true, Sudo::Given(password))?;
            Ok(format!("second drive of {label} ready; set complete"))
        });
    }

    fn clean(&self, app: &mut App, label: String, password: Option<Secret>) {
        app.popup = None;
        app.start_job(&format!("Clean {label}"));
        let (cc2, roots) = (self.cc.clone(), self.scan_roots.clone());
        spawn_job(&self.tx, None, move || {
            usb::clean(&cc2, Some(&label), true, &roots, Sudo::Given(password))?;
            Ok(format!("{label} cleaned; set still valid and empty"))
        });
    }

    fn open_set(&self, app: &mut App, label: String, password: Option<Secret>) {
        app.popup = None;
        app.start_job(&format!("Open {label} for every login"));
        let (cc2, roots) = (self.cc.clone(), self.scan_roots.clone());
        spawn_job(&self.tx, None, move || {
            usb::open(&cc2, Some(&label), &roots, Sudo::Given(password))?;
            Ok(format!("{label} can be read by every login now"))
        });
    }
}

/// A key pressed in the player's window. In the one window it has the keyboard only while the
/// video is large: `Esc` or `f` makes that small first, and a key that opens something on the screens
/// brings them back, so that nobody types into what they cannot see.
fn from_player(app: &mut App, k: KeyEvent) -> Option<Action> {
    if app.window.is_none() {
        return app.on_key(k);
    }
    // When the window does not answer, the key is an ordinary one.
    if matches!(k.code, KeyCode::Esc | KeyCode::Char('f'))
        && !app.asks_something()
        && crate::window::small().unwrap_or(false)
    {
        return None;
    }
    let action = app.on_key(k);
    if app.asks_something() {
        // The same: then the question is seen once the window is back.
        let _ = crate::window::small();
    }
    action
}

#[cfg(test)]
mod tests {
    use super::super::tests::snapshot;
    use super::*;
    use crate::testkit;

    fn session(cc: &ClientConfig) -> Session<'_> {
        let (tx, _) = channel();
        let (otx, orx) = channel();
        Session { cc, scan_roots: Vec::new(), log: Log::new(&cc.logs), tx, otx, orx, link: None }
    }

    #[test]
    fn a_step_hands_back_its_result_and_the_prepared_label_only_when_it_succeeded() {
        let (tx, rx) = channel();
        spawn_job(&tx, Some("FIELD-A".into()), || Ok("first drive of FIELD-A ready".into()));
        let Ok(Bg::Done(r, prepared)) = rx.recv() else { panic!("a step's end") };
        assert_eq!((r.as_deref(), prepared.as_deref()), (Ok("first drive of FIELD-A ready"), Some("FIELD-A")));
        spawn_job(&tx, Some("FIELD-A".into()), || Err(crate::error::Error::new("refused".to_string())));
        let Ok(Bg::Done(r, prepared)) = rx.recv() else { panic!("a step's end") };
        assert_eq!((r, prepared), (Err("refused".to_string()), None), "a failed first drive is not prepared");
    }

    #[test]
    fn the_dashboard_reads_again_every_half_minute_when_nothing_else_is_going_on() {
        let mut app = App::new(snapshot(), Vec::new());
        let late = DASHBOARD_LOOK + Duration::from_secs(1);
        assert!(!dashboard_due(&app, Duration::from_secs(5)));
        assert!(dashboard_due(&app, late), "the server's state follows serve");
        app.refreshing = true;
        assert!(!dashboard_due(&app, late), "a read already runs");
        app.refreshing = false;
        app.screen = app::Screen::Ingest;
        assert!(!dashboard_due(&app, late), "another screen keeps its own reads");
    }

    /// The full test lost its project twice beside another run; a slow server does the same.
    #[test]
    fn a_reading_that_began_before_a_project_was_made_does_not_take_it_away() {
        let cc = ClientConfig::for_tests(&testkit::scratch("tui-client-old-reading"));
        let (tx, rx) = channel();
        let s = Session { tx, ..session(&cc) };
        let mut app = App::new(snapshot(), Vec::new());
        let before = app.reads.number();
        let req = Requirements { fps: Some(25), ..Default::default() };
        let save = Action::SaveTemp { id: None, name: "Dusk".into(), req, notes: String::new() };
        assert!(s.perform(&mut app, save).is_continue());
        assert!(s.background(&mut app, Bg::Snapshot(before, snapshot(), None)).is_continue());
        let chosen = |app: &App| app.project.as_ref().map(|p| p.name.clone());
        assert_eq!((chosen(&app).as_deref(), app.refreshing), (Some("Dusk"), true), "read once more");
        assert!(s.background(&mut app, rx.recv().unwrap()).is_continue());
        assert_eq!((chosen(&app).as_deref(), app.refreshing), (Some("Dusk"), false));
        let _ = std::fs::remove_dir_all(&cc.dir);
    }

    #[test]
    fn keys_end_the_tui_log_refusals_and_save_and_delete_temp_projects() {
        let cc = ClientConfig::for_tests(&testkit::scratch("tui-client-perform"));
        let s = session(&cc);
        let mut app = App::new(snapshot(), Vec::new());
        assert!(s.perform(&mut app, Action::Quit).is_break());
        assert!(s.perform(&mut app, Action::Refused("FIELD-A has pending mags".into())).is_continue());
        assert!(s
            .perform(&mut app, Action::PrepareCancelled("prepare cancelled; nothing written".into()))
            .is_continue());
        let req = Requirements { fps: Some(25), ..Default::default() };
        let save = Action::SaveTemp { id: None, name: "Dusk".into(), req, notes: "B unit".into() };
        assert!(s.perform(&mut app, save).is_continue());
        let temp = app.project.clone().expect("the new temp is chosen");
        assert_eq!((temp.name.as_str(), app.popup.is_none()), ("Dusk", true));
        assert!(s.perform(&mut app, Action::DeleteTemp { id: temp.id.clone() }).is_continue());
        assert!(!app.snap.projects.iter().any(|p| p.id == temp.id), "gone from the list");
        let log = testkit::log_text(&cc.logs);
        for (level, module, message) in [
            ("WARN", "fieldset", "FIELD-A has pending mags"),
            ("INFO", "usb", "prepare cancelled; nothing written"),
            ("INFO", "project", "temp project Dusk created (requires 25 fps)"),
            ("INFO", "project", "temp project Dusk deleted"),
        ] {
            let line = format!("  {level:<5}  {module:<8}  {message}\n");
            assert!(log.contains(&line), "{line:?} in\n{log}");
        }
        let _ = std::fs::remove_dir_all(&cc.dir);
    }
}
