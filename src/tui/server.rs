//! Server `magvault ui` (PLAN.md "Producer key", "Project manager — Phase 2"): a read-only
//! dashboard and the Project manager. The producer reaches it by SSH login as
//! `magvault-producer`; the admin (`magvault`) sees the same screens in this slice (the
//! Encoder, Key manager and full server dashboard come in later Phase 2 slices).
//!
//! Read-only by construction: the database is opened read-only, and every change is a
//! Project manager request (`projects::Request`) that `serve` checks and applies. The
//! screen shows serve's answer when it arrives. Nothing is written to the local log (the
//! producer cannot write it; serve logs every request with the account that sent it).

use crate::cardinfo::{Gop, Requirements, Res, FPS_LIST};
use crate::config::Config;
use crate::db::Db;
use crate::error::Result;
use crate::ingest::Kind;
use crate::projects::{self, Outcome, Project, Request};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;
use std::time::{Duration, Instant};

pub const MIN_W: u16 = 120;
pub const MIN_H: u16 = 36;
/// How long the screen waits for serve's answer before saying it is still queued.
const ANSWER_WAIT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    Projects,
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
    pub projects: Vec<Project>,
    /// Last lines of each project's log (id → lines), for the details pane.
    pub logs: std::collections::BTreeMap<String, Vec<(String, String, String)>>,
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
    Merge { temp: Project, into: Vec<Project>, sel: usize },
    /// y sends the request(s).
    Confirm { text: Vec<String>, reqs: Vec<Request> },
    Message(Vec<String>),
    Help,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Quit,
    Refresh,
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
    /// Database not writable by this account (the producer): shown in the header.
    pub producer: bool,
    pub data: Data,
    pub sel: usize,
    pub popup: Option<Popup>,
    pub pending: Option<Pending>,
    /// The last answer from serve (or why nothing was sent).
    pub status: Option<(bool, String)>,
    pub show_tech: bool,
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
        }
    }

    pub fn set_data(&mut self, d: Data) {
        // Keep the selection on the same project when it is still listed.
        let id = self.selected().map(|p| p.id.clone());
        self.data = d;
        self.sel = id
            .and_then(|id| self.data.projects.iter().position(|p| p.id == id))
            .unwrap_or(self.sel)
            .min(self.data.projects.len().saturating_sub(1));
    }

    pub fn selected(&self) -> Option<&Project> {
        self.data.projects.get(self.sel)
    }

    /// serve answered every pending request: show the answers, then refresh.
    pub fn answered(&mut self, answers: Vec<Outcome>) -> Action {
        self.pending = None;
        let ok = answers.iter().all(|o| o.ok);
        let text = answers.iter().map(|o| if o.ok { o.message.clone() } else { format!("refused: {}", o.message) }).collect::<Vec<_>>().join(" · ");
        self.status = Some((ok, text));
        Action::Refresh
    }

    /// Nothing was sent (serve down, spool not writable), or no answer in time.
    pub fn not_sent(&mut self, why: String) {
        self.pending = None;
        self.status = Some((false, why));
    }

    pub fn on_key(&mut self, k: KeyEvent) -> Option<Action> {
        if let Some(p) = self.popup.take() {
            return self.popup_key(p, k);
        }
        if k.code == KeyCode::F(1) {
            self.popup = Some(Popup::Help);
            return None;
        }
        if k.code == KeyCode::Char('d') {
            self.show_tech = !self.show_tech;
            return None;
        }
        match self.screen {
            Screen::Dashboard => match k.code {
                KeyCode::Char('q') => Some(Action::Quit),
                KeyCode::Char('m') | KeyCode::Enter => {
                    self.screen = Screen::Projects;
                    Some(Action::Refresh)
                }
                KeyCode::Char('r') => Some(Action::Refresh),
                _ => None,
            },
            Screen::Projects => self.projects_key(k),
        }
    }

    fn busy(&mut self) -> bool {
        if self.pending.is_some() {
            self.popup = Some(Popup::Message(vec!["Waiting for serve to answer the last request.".into()]));
            return true;
        }
        false
    }

    fn projects_key(&mut self, k: KeyEvent) -> Option<Action> {
        let n = self.data.projects.len();
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            KeyCode::Up => {
                self.sel = self.sel.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                self.sel = (self.sel + 1).min(n.saturating_sub(1));
                None
            }
            KeyCode::Char('r') => Some(Action::Refresh),
            KeyCode::Char('n') => {
                if !self.busy() {
                    self.popup = Some(Popup::Form(Form {
                        mode: FormMode::Create,
                        project: None,
                        name: String::new(),
                        req: Requirements::default(),
                        notes: String::new(),
                        row: 0,
                        error: None,
                    }));
                }
                None
            }
            KeyCode::Char(c @ ('e' | 'a' | 'm' | 'c')) => {
                let p = self.selected().cloned()?;
                if self.busy() {
                    return None;
                }
                self.popup = Some(match (c, p.open, p.kind) {
                    ('e', true, _) => Popup::Form(Form { mode: FormMode::Edit, name: p.name.clone(), req: p.requirements, notes: String::new(), row: 0, error: None, project: Some(p) }),
                    ('a', true, Kind::Temp) => Popup::Form(Form { mode: FormMode::Approve, name: p.name.clone(), req: p.requirements, notes: String::new(), row: 0, error: None, project: Some(p) }),
                    ('m', true, Kind::Temp) => {
                        let into: Vec<Project> = self.data.projects.iter().filter(|q| q.open && q.kind == Kind::Real).cloned().collect();
                        if into.is_empty() {
                            Popup::Message(vec!["There is no open real project to merge into. Create one (n), or approve this temp (a).".into()])
                        } else {
                            Popup::Merge { temp: p, into, sel: 0 }
                        }
                    }
                    ('c', _, _) => {
                        let action = if p.open { "close" } else { "reopen" };
                        let mut r = Request::new(action).ok()?;
                        r.project = p.id.clone();
                        let what = if p.open {
                            format!("Close {}? It is hidden from ingest; files do not move.", p.label())
                        } else {
                            format!("Reopen {}? It is offered at ingest again.", p.label())
                        };
                        Popup::Confirm { text: vec![what], reqs: vec![r] }
                    }
                    ('e', false, _) => Popup::Message(vec![format!("{} is closed; reopen it (c) to change it.", p.label())]),
                    (_, false, _) => Popup::Message(vec![format!("{} is closed.", p.label())]),
                    (_, true, Kind::Real) => Popup::Message(vec![format!(
                        "{} is a real project; approve (a) and merge (m) are for temp projects (T).",
                        p.label()
                    )]),
                    _ => return None,
                });
                None
            }
            _ => None,
        }
    }

    fn popup_key(&mut self, p: Popup, k: KeyEvent) -> Option<Action> {
        match p {
            Popup::Message(_) | Popup::Help => None,
            Popup::Confirm { reqs, text } => match k.code {
                KeyCode::Char('y') => Some(Action::Submit(reqs)),
                KeyCode::Esc | KeyCode::Char('n') => None,
                _ => {
                    self.popup = Some(Popup::Confirm { reqs, text });
                    None
                }
            },
            Popup::Merge { temp, into, mut sel } => match k.code {
                KeyCode::Esc => None,
                KeyCode::Up => {
                    sel = sel.saturating_sub(1);
                    self.popup = Some(Popup::Merge { temp, into, sel });
                    None
                }
                KeyCode::Down => {
                    sel = (sel + 1).min(into.len().saturating_sub(1));
                    self.popup = Some(Popup::Merge { temp, into, sel });
                    None
                }
                KeyCode::Enter => {
                    let target = &into[sel];
                    let mut r = Request::new("merge").ok()?;
                    r.project = temp.id.clone();
                    r.target = target.id.clone();
                    let mut text = vec![
                        format!("Merge {} into {}?", temp.label(), target.name),
                        format!("Its {} mag(s) move to {}; their 320p jobs are queued; the temp is closed.", temp.mags, target.name),
                    ];
                    if !target.requirements.is_empty() && target.requirements != temp.requirements {
                        text.push(format!(
                            "Requirements differ ({} vs {}): mags that do not meet them are logged to {}.",
                            temp.requirements.display(),
                            target.requirements.display(),
                            target.name
                        ));
                    }
                    self.popup = Some(Popup::Confirm { text, reqs: vec![r] });
                    None
                }
                _ => {
                    self.popup = Some(Popup::Merge { temp, into, sel });
                    None
                }
            },
            Popup::Form(mut f) => {
                f.error = None;
                match k.code {
                    KeyCode::Esc => return None,
                    KeyCode::Up | KeyCode::BackTab => f.row = f.row.saturating_sub(1),
                    KeyCode::Down | KeyCode::Tab => f.row = (f.row + 1).min(f.rows() - 1),
                    KeyCode::Left | KeyCode::Right if !f.text_row() => {
                        let fwd = k.code == KeyCode::Right;
                        match f.row {
                            1 => f.req.fps = cycle_some(&FPS_LIST, f.req.fps, fwd),
                            2 => f.req.res = cycle(&Res::ALL, f.req.res, fwd),
                            _ => f.req.gop = cycle(&Gop::ALL, f.req.gop, fwd),
                        }
                    }
                    KeyCode::Backspace if f.text_row() => {
                        if f.row == 0 {
                            f.name.pop();
                        } else {
                            f.notes.pop();
                        }
                    }
                    KeyCode::Char(c) if f.text_row() && !c.is_control() => {
                        if f.row == 0 {
                            f.name.push(c)
                        } else {
                            f.notes.push(c)
                        }
                    }
                    KeyCode::Enter => match form_requests(&f) {
                        Ok(reqs) => return Some(Action::Submit(reqs)),
                        Err(e) => f.error = Some(e),
                    },
                    _ => {}
                }
                self.popup = Some(Popup::Form(f));
                None
            }
        }
    }
}

/// The request(s) a form sends. Checks what the screen can check; serve checks again.
pub fn form_requests(f: &Form) -> std::result::Result<Vec<Request>, String> {
    let name = f.name.trim().to_string();
    if name.is_empty() {
        return Err("a project needs a name".into());
    }
    crate::textfile::check_card_field("project name", &name).map_err(|e| e.0)?;
    crate::textfile::check_card_field("project notes", &f.notes).map_err(|e| e.0)?;
    let new = |a: &str| Request::new(a).map_err(|e| e.0);
    match (f.mode, &f.project) {
        (FormMode::Create, _) => {
            if f.req.fps.is_none() {
                return Err("a frame rate is required (24, 25, 30, 50 or 60)".into());
            }
            let mut r = new("create")?;
            r.name = name;
            r.requirements = Some(f.req);
            r.notes = f.notes.trim().to_string();
            Ok(vec![r])
        }
        (FormMode::Approve, Some(p)) => {
            let mut r = new("approve")?;
            r.project = p.id.clone();
            if name != p.name {
                r.name = name;
            }
            Ok(vec![r])
        }
        (FormMode::Edit, Some(p)) => {
            if f.req.fps.is_none() {
                return Err("a frame rate is required (24, 25, 30, 50 or 60)".into());
            }
            let mut v = Vec::new();
            if name != p.name {
                let mut r = new("rename")?;
                r.project = p.id.clone();
                r.name = name;
                v.push(r);
            }
            if f.req != p.requirements {
                let mut r = new("requirements")?;
                r.project = p.id.clone();
                r.requirements = Some(f.req);
                v.push(r);
            }
            if v.is_empty() {
                return Err("nothing changed".into());
            }
            Ok(v)
        }
        _ => Err("no project".into()),
    }
}

fn cycle_some<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    match cur.and_then(|c| list.iter().position(|x| *x == c)) {
        None => Some(if fwd { list[0] } else { list[list.len() - 1] }),
        Some(i) => Some(list[if fwd { (i + 1) % list.len() } else { (i + list.len() - 1) % list.len() }]),
    }
}

fn cycle<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    let n = list.len() + 1;
    let i = match cur {
        None => 0,
        Some(c) => list.iter().position(|x| *x == c).map(|p| p + 1).unwrap_or(0),
    };
    let j = if fwd { (i + 1) % n } else { (i + n - 1) % n };
    if j == 0 {
        None
    } else {
        Some(list[j - 1])
    }
}

// ---- data -------------------------------------------------------------------------------------

/// Read everything the screens show (read-only database).
pub fn gather(cfg: &Config) -> Data {
    let mut d = Data { serve: crate::gate::serve_state(&projects::results_dir(cfg)), ..Default::default() };
    let r = (|| -> Result<()> {
        let db = Db::open_readonly(&cfg.paths.db_file())?;
        d.projects = projects::list(&db)?;
        for p in &d.projects {
            d.logs.insert(p.id.clone(), projects::log_lines(&db, &p.id, 8)?);
        }
        d.counts = Counts {
            open_real: d.projects.iter().filter(|p| p.open && p.kind == Kind::Real).count(),
            temps: d.projects.iter().filter(|p| p.open && p.kind == Kind::Temp).count(),
            temp_mags: d.projects.iter().filter(|p| p.open && p.kind == Kind::Temp).map(|p| p.mags).sum(),
            closed: d.projects.iter().filter(|p| !p.open).count(),
            queued_jobs: db
                .query_one("SELECT COUNT(*) FROM encoder_jobs WHERE status = 'queued'", &[])?
                .and_then(|r| r[0].int())
                .unwrap_or(0),
        };
        Ok(())
    })();
    if let Err(e) = r {
        d.error = Some(e.0);
    }
    d
}

// ---- drawing ------------------------------------------------------------------------------

fn pane(title: &str, focused: bool) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(if focused { BorderType::Double } else { BorderType::Plain })
        .title(format!(" {title} "))
}

fn dim() -> Style {
    Style::default().fg(Color::DarkGray)
}

fn warn() -> Style {
    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
}

fn good() -> Style {
    Style::default().fg(Color::Green)
}

fn header(f: &mut Frame, area: Rect, title: &str, app: &App) {
    let who = if app.producer { format!("{} · producer (read-only)", app.user) } else { format!("{} · admin", app.user) };
    let left = format!(" MAGVAULT  ·  server  ·  {title}  ·  {who}");
    let st = if app.data.serve.is_empty() { "serve ?".to_string() } else { app.data.serve.clone() };
    let pad = (area.width as usize).saturating_sub(left.chars().count() + st.chars().count() + 1);
    let style = if st == "serve alive" { good() } else { warn() };
    f.render_widget(
        Paragraph::new(Line::from(vec![Span::styled(left, Style::default().add_modifier(Modifier::BOLD)), Span::raw(" ".repeat(pad)), Span::styled(st, style)])),
        area,
    );
}

fn footer(f: &mut Frame, area: Rect, app: &App, keys: &str) {
    let line = match (&app.pending, &app.status) {
        (Some(p), _) => Line::styled(format!(" sent {} request(s) to serve; waiting for the answer …", p.reqs.len()), warn()),
        (None, Some((ok, s))) => Line::styled(format!(" {s}"), if *ok { good() } else { warn() }),
        _ => Line::styled(keys.to_string(), dim()),
    };
    f.render_widget(Paragraph::new(line), area);
}

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    if area.width < MIN_W || area.height < MIN_H {
        f.render_widget(
            Paragraph::new(format!("Magvault needs at least {MIN_W}x{MIN_H} cells (now {}x{}). Resize the terminal. q quits.", area.width, area.height))
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let [head, body, keys, foot] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)]).areas(area);
    match app.screen {
        Screen::Dashboard => {
            header(f, head, "Dashboard", app);
            dashboard(f, body, app);
            f.render_widget(Paragraph::new(Line::styled(" m Project manager · r refresh · d details · F1 help · q quit", dim())), keys);
            footer(f, foot, app, "");
        }
        Screen::Projects => {
            header(f, head, "Project manager", app);
            project_screen(f, body, app);
            f.render_widget(
                Paragraph::new(Line::styled(
                    " ↑↓ project · n new real project · e edit · a approve (T) · m merge (T) · c close/reopen · r refresh · Esc · F1",
                    dim(),
                )),
                keys,
            );
            footer(f, foot, app, "");
        }
    }
    if let Some(p) = &app.popup {
        popup(f, area, app, p);
    }
}

fn dashboard(f: &mut Frame, area: Rect, app: &App) {
    let [menu, right] = Layout::horizontal([Constraint::Length(30), Constraint::Fill(1)]).areas(area);
    let m = vec![
        Line::raw(""),
        Line::raw("  ▶ m  Project manager"),
        Line::raw(""),
        Line::styled("    Encoder, Key manager and", dim()),
        Line::styled("    the full dashboard come", dim()),
        Line::styled("    later in Phase 2.", dim()),
    ];
    f.render_widget(Paragraph::new(m).block(pane("Modules", true)), menu);
    let c = &app.data.counts;
    let mut l = vec![
        Line::raw(""),
        Line::from(vec![Span::raw("  serve        "), Span::styled(app.data.serve.clone(), if app.data.serve == "serve alive" { good() } else { warn() })]),
        Line::raw(""),
        Line::raw(format!("  Projects     {} open real · {} temp (T) · {} closed", c.open_real, c.temps, c.closed)),
    ];
    if c.temps > 0 {
        l.push(Line::styled(format!("  Waiting      {} mag(s) in temp projects: not encoded until a producer", c.temp_mags), warn()));
        l.push(Line::styled("               merges or approves them (m Project manager)", warn()));
    }
    l.push(Line::raw(format!("  Encoder      {} 320p job(s) queued", c.queued_jobs)));
    l.push(Line::styled("               (the encoder that runs them comes in a later Phase 2 slice)", dim()));
    if let Some(e) = &app.data.error {
        l.push(Line::raw(""));
        l.push(Line::styled(format!("  Database: {e}"), warn()));
    }
    f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }).block(pane("Status", false)), right);
}

fn group(p: &Project) -> &'static str {
    match (p.open, p.kind) {
        (true, Kind::Real) => "Open real projects",
        (true, Kind::Temp) => "Temp projects (T): waiting for a producer",
        (false, _) => "Closed",
    }
}

fn project_screen(f: &mut Frame, area: Rect, app: &App) {
    let [list, detail] = Layout::horizontal([Constraint::Percentage(45), Constraint::Fill(1)]).areas(area);
    let mut l = Vec::new();
    let mut last = "";
    let mut sel_line = 0usize;
    for (i, p) in app.data.projects.iter().enumerate() {
        let g = group(p);
        if g != last {
            if !l.is_empty() {
                l.push(Line::raw(""));
            }
            l.push(Line::styled(format!(" {g}"), Style::default().add_modifier(Modifier::BOLD)));
            last = g;
        }
        if i == app.sel {
            sel_line = l.len();
        }
        let mark = if i == app.sel { "▶ " } else { "  " };
        let mags = if p.mags > 0 { format!("  · {} mag(s)", p.mags) } else { String::new() };
        l.push(Line::raw(format!(" {mark}{}  · requires {}{mags}", p.label(), p.requirements.display())));
    }
    if app.data.projects.is_empty() {
        l.push(Line::styled("  No projects yet. n creates a real project.", dim()));
    }
    let h = list.height.saturating_sub(2) as usize;
    let skip = sel_line.saturating_sub(h.saturating_sub(2));
    let l: Vec<Line> = l.into_iter().skip(skip).collect();
    f.render_widget(Paragraph::new(l).block(pane("Projects", true)), list);

    let mut d = Vec::new();
    if let Some(p) = app.selected() {
        let kind = match (p.kind, p.open) {
            (Kind::Real, true) => "real · open",
            (Kind::Real, false) => "real · closed",
            (Kind::Temp, true) => "temp (T) · open · not encoded until merged or approved",
            (Kind::Temp, false) => "temp (T) · closed",
        };
        d.push(Line::raw(""));
        d.push(Line::styled(format!("  {}", p.label()), Style::default().add_modifier(Modifier::BOLD)));
        d.push(Line::raw(format!("  Kind       {kind}")));
        d.push(Line::raw(format!("  Requires   {}", p.requirements.display())));
        d.push(Line::raw(format!("  Mags       {}", p.mags)));
        if !p.notes.is_empty() {
            d.push(Line::raw(format!("  Notes      {}", p.notes)));
        }
        d.push(Line::raw(format!("  Created    {}", p.created_at)));
        if !p.approved_by.is_empty() {
            d.push(Line::raw(format!("  Approved   {} by {}", p.approved_at, p.approved_by)));
        }
        if app.show_tech {
            d.push(Line::styled(format!("  UUID       {}", p.id), dim()));
        }
        d.push(Line::raw(""));
        let actions: &[&str] = match (p.open, p.kind) {
            (true, Kind::Temp) => &["  a approve as a real project (the name can change)", "  m merge into a real project · e edit · c close (empty only)"],
            (true, Kind::Real) => &["  e edit name / requirements · c close"],
            (false, _) => &["  c reopen"],
        };
        for a in actions {
            d.push(Line::styled(*a, dim()));
        }
        d.push(Line::raw(""));
        d.push(Line::styled("  Project log (latest)", Style::default().add_modifier(Modifier::BOLD)));
        match app.data.logs.get(&p.id) {
            Some(lines) if !lines.is_empty() => {
                for (at, level, msg) in lines {
                    let st = if level == "WARN" { warn() } else { Style::default() };
                    d.push(Line::styled(format!("  {}  {level:<4}  {msg}", at.get(..16).unwrap_or(at)), st));
                }
            }
            _ => d.push(Line::styled("  (nothing logged)", dim())),
        }
    }
    f.render_widget(Paragraph::new(d).wrap(Wrap { trim: false }).block(pane("Details", false)), detail);
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn sel(on: bool) -> &'static str {
    if on {
        "▶ "
    } else {
        "  "
    }
}

fn popup(f: &mut Frame, area: Rect, _app: &App, p: &Popup) {
    let (title, lines, w): (String, Vec<Line>, u16) = match p {
        Popup::Message(m) => {
            let mut l = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            ("Project manager".into(), l, 96)
        }
        Popup::Help => (
            "Help · Project manager".into(),
            [
                "",
                "  Real projects are made here only. Ingest creates temp projects (T).",
                "  Every change is a request that serve checks and applies; the answer",
                "  shows at the bottom. serve logs it with your account.",
                "",
                "  n   new real project: name and frame rate required; resolution,",
                "      GOP and notes optional",
                "  e   edit an open project's name or requirements (later ingests",
                "      only; old mags are not rewritten)",
                "  a   approve a temp: it becomes a real project (the name can change);",
                "      its mags get their 320p jobs and their cards are rewritten",
                "  m   merge a temp into an open real project: its mags move there and",
                "      get their 320p jobs; the temp is closed",
                "  c   close (hidden from ingest) or reopen; a temp with mags is merged",
                "      or approved, not closed",
                "  d   details (UUIDs) · r refresh · Esc dashboard",
                "",
                "  any key closes",
            ]
            .iter()
            .map(|s| Line::raw(s.to_string()))
            .collect(),
            80,
        ),
        Popup::Confirm { text, .. } => {
            let mut l = vec![Line::raw("")];
            l.extend(text.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(Line::raw("  [ y  Send to serve ]"));
            l.push(Line::styled("  Esc / n cancels", dim()));
            ("Confirm".into(), l, 100)
        }
        Popup::Merge { temp, into, sel: s } => {
            let mut l = vec![Line::raw(""), Line::raw(format!("  Merge {} ({} mag(s)) into:", temp.label(), temp.mags)), Line::raw("")];
            for (i, p) in into.iter().enumerate() {
                l.push(Line::raw(format!("  {}{}  · requires {}", sel(i == *s), p.name, p.requirements.display())));
            }
            l.push(Line::raw(""));
            l.push(Line::styled("  ↑↓ pick · Enter next · Esc cancel", dim()));
            ("Merge temp project".into(), l, 90)
        }
        Popup::Form(fm) => {
            let v = |o: Option<String>, none: &str| o.unwrap_or_else(|| none.into());
            let mut rows = vec![("Name", format!("{}{}", fm.name, if fm.row == 0 { "▏" } else { "" }))];
            if fm.mode != FormMode::Approve {
                rows.push(("Frame rate", v(fm.req.fps.map(|f| format!("◀ {f} fps ▶")), "◀ required ▶")));
                rows.push(("Resolution", v(fm.req.res.map(|r| format!("◀ {} ▶", r.as_str())), "◀ none ▶")));
                rows.push(("GOP", v(fm.req.gop.map(|g| format!("◀ {} ▶", g.as_str())), "◀ none ▶")));
            }
            if fm.mode == FormMode::Create {
                rows.push(("Notes", format!("{}{}", fm.notes, if fm.row == 4 { "▏" } else { "" })));
            }
            let (title, intro) = match (fm.mode, &fm.project) {
                (FormMode::Create, _) => ("New real project".to_string(), "A real project: its mags are encoded.".to_string()),
                (FormMode::Edit, Some(p)) => (format!("Edit {}", p.label()), "Requirements apply to later ingests; old mags are not rewritten.".to_string()),
                (FormMode::Approve, Some(p)) => (
                    format!("Approve {}", p.label()),
                    format!("It becomes a real project with {} mag(s); their 320p jobs are queued. Keep or change the name.", p.mags),
                ),
                _ => ("Project".into(), String::new()),
            };
            let mut l = vec![Line::raw(""), Line::raw(format!("  {intro}")), Line::raw("")];
            for (i, (label, val)) in rows.iter().enumerate() {
                l.push(Line::raw(format!("  {}{label:<11} {val}", sel(i == fm.row))));
            }
            if fm.mode == FormMode::Approve {
                l.push(Line::raw(format!("    Requires    {}", fm.req.display())));
            }
            l.push(Line::raw(""));
            if let Some(e) = &fm.error {
                l.push(Line::styled(format!("  {e}"), warn()));
                l.push(Line::raw(""));
            }
            l.push(Line::styled("  ↑↓ row · type the name · ←→ change a list · Enter send to serve · Esc cancel", dim()));
            (title, l, 96)
        }
    };
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = centered(area, w, h);
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).block(pane(&title, true)), r);
}

// ---- run ----------------------------------------------------------------------------------

/// Is the database read-only for this account (the producer)?
pub fn read_only(cfg: &Config) -> bool {
    std::fs::OpenOptions::new().write(true).open(cfg.paths.db_file()).is_err()
}

pub fn run(cfg: &Config) -> Result<()> {
    let user = projects::user_name(std::fs::metadata("/proc/self").map(|m| std::os::unix::fs::MetadataExt::uid(&m)).unwrap_or(u32::MAX));
    let mut app = App::new(&user, read_only(cfg));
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
            if last_refresh.elapsed() > Duration::from_secs(5) && app.popup.is_none() {
                app.set_data(gather(cfg));
                last_refresh = Instant::now();
            }
            terminal.draw(|f| draw(f, &app)).map_err(|e| crate::error::Error(format!("terminal: {e}")))?;
            if !event::poll(Duration::from_millis(250)).map_err(|e| crate::error::Error(format!("terminal: {e}")))? {
                continue;
            }
            let Event::Key(k) = event::read().map_err(|e| crate::error::Error(format!("terminal: {e}")))? else { continue };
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
                Action::Submit(reqs) => {
                    app.status = None;
                    // Send in order; stop at the first that cannot be sent.
                    let mut sent = Vec::new();
                    let mut err = None;
                    for r in &reqs {
                        match projects::submit(cfg, r) {
                            Ok(()) => sent.push(r.clone()),
                            Err(e) => {
                                err = Some(e.0);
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

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }
    fn ch(c: char) -> KeyEvent {
        key(KeyCode::Char(c))
    }
    fn press(app: &mut App, keys: &[KeyEvent]) -> Vec<Action> {
        keys.iter().filter_map(|k| app.on_key(*k)).collect()
    }
    fn screen(app: &App, w: u16, h: u16) -> String {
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
            let name = format!("server-{}-{w}x{h}-{}.txt", std::thread::current().name().unwrap_or("t").replace("::", "-"), out.len() % 9973);
            let _ = std::fs::write(std::path::Path::new(&dir).join(name), &out);
        }
        out
    }
    fn project(id: u8, name: &str, kind: Kind, open: bool, fps: Option<u32>, mags: i64) -> Project {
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
    fn app() -> App {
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
    fn dashboard_then_projects() {
        let mut a = app();
        let s = screen(&a, 120, 36);
        for want in ["server  ·  Dashboard  ·  magvault-producer · producer (read-only)", "serve alive", "m  Project manager", "1 open real · 1 temp (T) · 1 closed", "2 mag(s) in temp projects", "3 320p job(s) queued"] {
            assert!(s.contains(want), "dashboard misses {want:?}\n{s}");
        }
        assert_eq!(press(&mut a, &[ch('m')]), vec![Action::Refresh]);
        let s = screen(&a, 150, 42);
        for want in ["Open real projects", "▶ ACME  · requires 25 fps  · 3 mag(s)", "Temp projects (T): waiting for a producer", "Night (T)  · requires 25 fps", "Closed", "Kind       real · open"] {
            assert!(s.contains(want), "projects misses {want:?}\n{s}");
        }
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert_eq!(a.screen, Screen::Dashboard);
        assert_eq!(press(&mut a, &[ch('q')]), vec![Action::Quit]);
    }

    #[test]
    fn create_needs_name_and_fps() {
        let mut a = app();
        press(&mut a, &[ch('m'), ch('n')]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&a.popup, Some(Popup::Form(f)) if f.error.as_deref() == Some("a project needs a name")));
        for c in "Summer".chars() {
            press(&mut a, &[ch(c)]);
        }
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&a.popup, Some(Popup::Form(f)) if f.error.as_deref().is_some_and(|e| e.contains("frame rate"))));
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Right)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("New real project") && s.contains("Frame rate  ◀ 24 fps ▶") && s.contains("Resolution  ◀ HD ▶"), "{s}");
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]);
        for c in "B cam".chars() {
            press(&mut a, &[ch(c)]);
        }
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action.as_str(), r[0].name.as_str(), r[0].notes.as_str()), ("create", "Summer", "B cam"));
        assert_eq!(r[0].requirements.unwrap().render(), "fps=24 res=HD");
    }

    #[test]
    fn temp_actions_merge_approve_and_real_refusals() {
        let mut a = app();
        press(&mut a, &[ch('m')]);
        // On a real project: approve / merge explain themselves.
        press(&mut a, &[ch('a')]);
        assert!(matches!(&a.popup, Some(Popup::Message(m)) if m[0].contains("approve (a) and merge (m) are for temp projects")));
        press(&mut a, &[key(KeyCode::Esc)]);
        // The temp: merge into the open real project, confirm, send.
        press(&mut a, &[key(KeyCode::Down), ch('m')]);
        assert!(screen(&a, 120, 36).contains("Merge Night (T) (2 mag(s)) into:"));
        press(&mut a, &[key(KeyCode::Enter)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Merge Night (T) into ACME?") && s.contains("[ y  Send to serve ]"), "{s}");
        let acts = press(&mut a, &[ch('y')]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action.as_str(), r[0].project.as_str(), r[0].target.as_str()), ("merge", a.data.projects[1].id.as_str(), a.data.projects[0].id.as_str()));
        // Approve under a new name.
        press(&mut a, &[ch('a')]);
        for _ in 0.."Night".len() {
            press(&mut a, &[key(KeyCode::Backspace)]);
        }
        for c in "Night 2026".chars() {
            press(&mut a, &[ch(c)]);
        }
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action.as_str(), r[0].name.as_str()), ("approve", "Night 2026"));
        // Edit: rename and requirements are two requests; nothing changed is refused.
        press(&mut a, &[ch('e')]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&a.popup, Some(Popup::Form(f)) if f.error.as_deref() == Some("nothing changed")));
        press(&mut a, &[ch('X'), key(KeyCode::Down), key(KeyCode::Right)]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(r.iter().map(|x| x.action.as_str()).collect::<Vec<_>>(), vec!["rename", "requirements"]);
        // Close / reopen asks first.
        press(&mut a, &[key(KeyCode::Down), ch('c')]);
        assert!(matches!(&a.popup, Some(Popup::Confirm { text, reqs }) if text[0].starts_with("Reopen Old?") && reqs[0].action == "reopen"));
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none());
    }

    #[test]
    fn answers_and_busy() {
        let mut a = app();
        press(&mut a, &[ch('m')]);
        a.pending = Some(Pending { reqs: vec![Request::new("close").unwrap()], since: Instant::now() });
        assert!(screen(&a, 120, 36).contains("sent 1 request(s) to serve; waiting for the answer"));
        press(&mut a, &[ch('n')]);
        assert!(matches!(&a.popup, Some(Popup::Message(m)) if m[0].contains("Waiting for serve")));
        press(&mut a, &[key(KeyCode::Esc)]);
        let act = a.answered(vec![Outcome { ok: false, message: "an open real project is already named \"ACME\"".into(), project: String::new() }]);
        assert_eq!(act, Action::Refresh);
        assert!(screen(&a, 120, 36).contains("refused: an open real project is already named \"ACME\""));
        a.not_sent("serve down: not running; the Project manager needs serve running (nothing was sent)".into());
        assert!(screen(&a, 120, 36).contains("nothing was sent"));
    }
}
