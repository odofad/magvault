//! The client TUI's runtime: the screen loop, and the threads that gather the snapshot,
//! probe a card and run a step (Pull, Sync, Prepare, Clean, a Job card change) while the
//! TUI stays on screen.

use super::*;
use crate::cardinfo::Requirements;
use crate::client::client_ingest::ClientArgs;
use crate::fieldset::{Disk, Sudo};
use std::ops::ControlFlow;

enum Bg {
    /// What the screens show; with the set label Prepare master just prepared, its slave
    /// step is chosen once the cards are read again.
    Snapshot(Snapshot, Option<String>),
    Preview(PathBuf, std::result::Result<Preview, String>),
    /// A step ended; for Prepare master, the set label it prepared.
    Done(std::result::Result<String, String>, Option<String>),
    /// serve's answer to a Job card change (project label, answer).
    JobCard(String, std::result::Result<String, String>),
    /// A Library read (its number, what the gate answered).
    Library(u64, std::result::Result<crate::tui::library::Loaded, String>),
    /// serve's answers to export requests (the last one's, or the refusal).
    LibAnswer(std::result::Result<String, String>),
    /// A proxy pull ended (the mag folder, how many proxies).
    LibPulled(String, std::result::Result<usize, String>),
}

/// Read everything again on a worker thread: the gate calls (up to two minutes each) and
/// the walk of every mounted card never stop the screen (maintainability audit 2026-12-19,
/// B5). `then`: the set label Prepare master prepared.
fn spawn_refresh(tx: &Sender<Bg>, cc: &ClientConfig, roots: &[PathBuf], then: Option<String>) {
    let (tx, cc, roots) = (tx.clone(), cc.clone(), roots.to_vec());
    std::thread::spawn(move || {
        // The TUI has quit: nobody is waiting for this result.
        let _ = tx.send(Bg::Snapshot(data::gather(&cc, &roots), then));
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
    looked: std::time::Instant,
    read_at: std::time::Instant,
}

impl Looks {
    fn new(cc: &ClientConfig) -> Self {
        let now = std::time::Instant::now();
        Self { stamp: crate::client::staging::stamp(&cc.staging), looked: now, read_at: now }
    }

    /// Staging changed, or the dashboard is due its own read.
    fn due(&mut self, app: &App, cc: &ClientConfig) -> bool {
        let mut due = dashboard_due(app, self.read_at.elapsed());
        if self.looked.elapsed() >= STAGING_LOOK && !app.refreshing && app.job.is_none() {
            self.looked = std::time::Instant::now();
            let now = crate::client::staging::stamp(&cc.staging);
            due |= now != self.stamp;
            self.stamp = now;
        }
        if due {
            self.read_at = std::time::Instant::now();
        }
        due
    }
}

/// The dashboard is due a read of its own: shown with nothing on top, nothing running, the
/// last read [`DASHBOARD_LOOK`] ago.
fn dashboard_due(app: &App, since: Duration) -> bool {
    since >= DASHBOARD_LOOK
        && app.screen == app::Screen::Dashboard
        && app.popup.is_none()
        && !app.refreshing
        && app.job.is_none()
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
}

pub fn run(cc: &ClientConfig, scan_roots: Vec<PathBuf>) -> Result<()> {
    let (tx, rx): (Sender<Bg>, Receiver<Bg>) = channel();
    let (otx, orx) = channel::<out::Msg>();
    let log = Log::new(&cc.logs);
    crate::client::sweep_temps(cc, &log);
    let mut app = App::new(Snapshot::empty(cc.staging.clone()), scan_roots.clone());
    app.lib.cache = cc.proxy_cache.clone();
    app.refreshing = true;
    app.needs_sudo = !fieldset::is_root();
    if cc.server.is_some() {
        app.use_server = true;
    }
    // Everything the shared code prints goes to the TUI while it runs.
    out::set_sink(Some(otx.clone()));
    interrupt::install();
    let s = Session { cc, scan_roots, log, tx, otx, orx };
    spawn_refresh(&s.tx, cc, &s.scan_roots, None);
    let mut terminal = ratatui::init();
    let mut looks = Looks::new(cc);
    let res = (|| -> Result<()> {
        loop {
            if looks.due(&app, cc) {
                s.refresh(&mut app);
            }
            while let Ok(m) = s.orx.try_recv() {
                app.job_msg(m);
            }
            while let Ok(m) = rx.try_recv() {
                s.background(&mut app, m);
            }
            terminal.draw(|f| view::draw(f, &app))?;
            if !event::poll(Duration::from_millis(100))? {
                continue;
            }
            let Event::Key(k) = event::read()? else { continue };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            let Some(action) = app.on_key(k) else { continue };
            if s.perform(&mut app, action).is_break() {
                return Ok(());
            }
        }
    })();
    ratatui::restore();
    out::set_sink(None);
    res
}

impl Session<'_> {
    fn refresh(&self, app: &mut App) {
        app.refreshing = true;
        spawn_refresh(&self.tx, self.cc, &self.scan_roots, None);
    }

    /// A background result arrived.
    fn background(&self, app: &mut App, m: Bg) {
        match m {
            Bg::Snapshot(s, then) => {
                app.set_snapshot(s);
                if let Some(label) = then {
                    app.master_prepared(&label);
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
            Bg::Library(gen, r) => app.lib.loaded(gen, r),
            Bg::LibAnswer(r) => {
                app.lib.answered(r);
                self.lib_load(app);
            }
            Bg::LibPulled(folder, r) => {
                match &r {
                    Ok(n) => self.log.info("library", &format!("pulled {n} proxies of {folder}")),
                    Err(e) => self.log.warn("library", &format!("proxy pull of {folder} failed: {e}")),
                }
                app.lib.pulled(&folder, r);
            }
            Bg::Done(r, prepared) => {
                while let Ok(m) = self.orx.try_recv() {
                    app.job_msg(m);
                }
                let cancelled = app.job.as_ref().is_some_and(|j| j.cancelling);
                app.job_done(r);
                if let Some(label) = prepared {
                    app.refreshing = true;
                    spawn_refresh(&self.tx, self.cc, &self.scan_roots, Some(label));
                } else {
                    if !cancelled {
                        app.source = app.source.take().filter(|_| app.popup.is_some());
                    }
                    self.refresh(app);
                }
            }
        }
    }

    /// Do what a key asked for. `Break` ends the TUI.
    fn perform(&self, app: &mut App, action: Action) -> ControlFlow<()> {
        match action {
            Action::Quit => return ControlFlow::Break(()),
            Action::Refresh => self.refresh(app),
            Action::Probe(path) => spawn_probe(&self.tx, self.cc, &self.scan_roots, path, app.snap.cameras.clone()),
            Action::Cancel => interrupt::request(),
            Action::PrepareCancelled(what) => self.log.info("usb", &what),
            Action::Refused(line) => self.log.warn("fieldset", &line),
            Action::JobCardRefused { label, why } => {
                self.log.warn("project", &crate::projects::jobcard::log_line(&label, Err(&why)));
            }
            Action::JobCard { project, label, req } => self.send_jobcard(project, label, req),
            Action::LibLoad => self.lib_load(app),
            Action::LibSend(reqs) => self.lib_send(reqs),
            Action::LibPull { folder, rels } => self.lib_pull(folder, rels),
            Action::SetLoad => super::settings::load(self.cc, &mut app.settings),
            Action::SetSave(changes) => {
                let r = crate::config::save_settings(self.cc, &changes).map_err(|e| e.into_msg());
                match &r {
                    Ok(said) => self.log.info("settings", &format!("path.conf saved: {}", said.join("; "))),
                    Err(e) => self.log.warn("settings", &format!("path.conf not saved: {e}")),
                }
                super::settings::load(self.cc, &mut app.settings);
                app.settings_saved(r);
            }
            Action::SudoCancelled(what) => {
                self.log.warn("usb", &format!("{what}: sudo cancelled by the operator; nothing written"));
                client::queue_issue(self.cc, Level::Warn, &format!("sudo cancelled: {what}"));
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
        }
        ControlFlow::Continue(())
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

    /// Read the Library through the gate on a thread; the answer comes back as
    /// `Bg::Library`.
    fn lib_load(&self, app: &mut App) {
        let ask = app.lib.ask();
        let (tx, cc) = (self.tx.clone(), self.cc.clone());
        std::thread::spawn(move || {
            let r = match client::Transport::new(&cc) {
                None => Err("no server configured: the Library reads from the server".to_string()),
                Some(t) => crate::tui::library::load(&t, &ask).map_err(|e| e.into_msg()),
            };
            // The TUI has quit: nobody is waiting for this result.
            let _ = tx.send(Bg::Library(ask.gen, r));
        });
    }

    /// Send export requests through the gate in order, each waiting for serve's answer; the
    /// first refusal stops the rest. Logged in the client's log.
    fn lib_send(&self, reqs: Vec<crate::projects::Request>) {
        let (tx, cc, log) = (self.tx.clone(), self.cc.clone(), Log::new(&self.cc.logs));
        std::thread::spawn(move || {
            let Some(t) = client::Transport::new(&cc) else {
                // The TUI has quit: nobody is waiting for this result.
                let _ = tx.send(Bg::LibAnswer(Err("no server configured; nothing was sent".into())));
                return;
            };
            let mut r = Ok(String::new());
            for q in &reqs {
                let args = crate::library::gate::request_words(q);
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                r = t.export_request(q.action, &args).map_err(|e| e.into_msg());
                match &r {
                    Ok(m) => log.info("library", &format!("{}: {m}", q.action)),
                    Err(e) => log.warn("library", &format!("{} not applied: {e}", q.action)),
                }
                if r.is_err() {
                    break;
                }
            }
            // The TUI has quit: nobody is waiting for this result.
            let _ = tx.send(Bg::LibAnswer(r));
        });
    }

    /// Pull a mag's missing proxies on a thread; the end comes back as `Bg::LibPulled`.
    fn lib_pull(&self, folder: String, rels: Vec<String>) {
        let (tx, cc) = (self.tx.clone(), self.cc.clone());
        std::thread::spawn(move || {
            let r = match client::Transport::new(&cc) {
                None => Err("no server configured".to_string()),
                Some(t) => {
                    t.pull_proxies(&folder, &rels, &cc.proxy_cache).map(|()| rels.len()).map_err(|e| e.into_msg())
                }
            };
            // The TUI has quit: nobody is waiting for this result.
            let _ = tx.send(Bg::LibPulled(folder, r));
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
        app.start_pull(&format!("Pull {label}"));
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
        app.start_job("Sync pending mags");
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
        app.start_job(&format!("Prepare master of {label}"));
        let cc2 = self.cc.clone();
        let l2 = label.clone();
        spawn_job(&self.tx, Some(label), move || {
            usb::prepare_master(&cc2, &disk, &l2, true, Sudo::Given(password))?;
            Ok(format!("master of {l2} ready"))
        });
    }

    fn prepare_slave(&self, app: &mut App, disk: Disk, label: String, password: Option<Secret>) {
        app.popup = None;
        app.start_job(&format!("Prepare slave of {label}"));
        let (cc2, roots) = (self.cc.clone(), self.scan_roots.clone());
        spawn_job(&self.tx, None, move || {
            let master = usb::waiting_master(&roots, Some(&label))?;
            usb::prepare_slave(&cc2, &disk, &master, true, Sudo::Given(password))?;
            Ok(format!("slave of {label} ready; set complete"))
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
}

#[cfg(test)]
mod tests {
    use super::super::tests::snapshot;
    use super::*;
    use crate::testkit;

    fn session(cc: &ClientConfig) -> Session<'_> {
        let (tx, _) = channel();
        let (otx, orx) = channel();
        Session { cc, scan_roots: Vec::new(), log: Log::new(&cc.logs), tx, otx, orx }
    }

    #[test]
    fn a_step_hands_back_its_result_and_the_prepared_label_only_when_it_succeeded() {
        let (tx, rx) = channel();
        spawn_job(&tx, Some("FIELD-A".into()), || Ok("master of FIELD-A ready".into()));
        let Ok(Bg::Done(r, prepared)) = rx.recv() else { panic!("a step's end") };
        assert_eq!((r.as_deref(), prepared.as_deref()), (Ok("master of FIELD-A ready"), Some("FIELD-A")));
        spawn_job(&tx, Some("FIELD-A".into()), || Err(crate::error::Error::new("refused".to_string())));
        let Ok(Bg::Done(r, prepared)) = rx.recv() else { panic!("a step's end") };
        assert_eq!((r, prepared), (Err("refused".to_string()), None), "a failed master is not prepared");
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
