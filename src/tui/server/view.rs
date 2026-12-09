//! Drawing the server TUI: header and footer, the dashboard, the Project manager, the
//! Encoder, and the popups.

use super::*;

fn header(f: &mut Frame, area: Rect, title: &str, app: &App) {
    let who = if app.producer { format!("{} · producer", app.user) } else { format!("{} · admin", app.user) };
    let left = format!(" MAGVAULT  ·  server  ·  {title}  ·  {who}");
    let st = if app.data.serve.is_empty() { "serve ?".to_string() } else { app.data.serve.clone() };
    let pad = (area.width as usize).saturating_sub(left.chars().count() + st.chars().count() + 1);
    let style = if st == "serve alive" { good() } else { warn() };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(left, Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(" ".repeat(pad)),
            Span::styled(st, style),
        ])),
        area,
    );
}

fn footer(f: &mut Frame, area: Rect, app: &App, keys: &str) {
    let line = match (&app.pending, &app.status) {
        (Some(p), _) => {
            Line::styled(format!(" sent {} request(s) to serve; waiting for the answer …", p.reqs.len()), warn())
        }
        (None, Some((ok, s))) => Line::styled(format!(" {s}"), if *ok { good() } else { warn() }),
        _ => Line::styled(keys.to_string(), dim()),
    };
    f.render_widget(Paragraph::new(line), area);
}

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    if area.width < MIN_W || area.height < MIN_H {
        f.render_widget(
            Paragraph::new(format!(
                "Magvault needs at least {MIN_W}x{MIN_H} cells (now {}x{}). Resize the terminal. q quits.",
                area.width, area.height
            ))
            .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let [head, body, keys, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)])
            .areas(area);
    match app.screen {
        Screen::Dashboard => {
            header(f, head, "Dashboard", app);
            dashboard(f, body, app);
            let k = if app.producer {
                " m Project manager · g Logging · l Library · e Export bins · v Logs · r refresh · d details · F1 help · q quit"
            } else {
                " m Project manager · g Logging · l Library · e Export bins · v Logs · t Encoder · s Settings · k Keys · r refresh · d details · F1 help · q quit"
            };
            f.render_widget(Paragraph::new(Line::styled(k, dim())), keys);
            footer(f, foot, app, "");
        }
        Screen::Encoder => {
            header(f, head, "Encoder", app);
            encoder_screen(f, body, app);
            f.render_widget(
                Paragraph::new(Line::styled(" ↑↓ job · n new job · p pause/resume · r retry · c cancel · u re-queue · +/- priority · e profiles · Esc", dim())),
                keys,
            );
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
        Screen::Logging => logging_screen(f, [head, body, keys, foot], app),
        Screen::Library => library_screen(f, [head, body, keys, foot], app),
        Screen::Bins => bins_screen(f, [head, body, keys, foot], app),
        Screen::Settings => settings_screen(f, [head, body, keys, foot], app),
        Screen::Logs => logs_screen(f, [head, body, keys, foot], app),
        Screen::Keys => keys_screen(f, [head, body, keys, foot], app),
    }
    if let Some(p) = &app.popup {
        popup(f, area, app, p);
    }
}

fn dashboard(f: &mut Frame, area: Rect, app: &App) {
    let [menu, right] = Layout::horizontal([Constraint::Length(30), Constraint::Fill(1)]).areas(area);
    let mut m = vec![
        Line::raw(""),
        Line::raw("  ▶ m  Project manager"),
        Line::raw("    g  Logging"),
        Line::raw("    l  Library"),
        Line::raw("    e  Export bins"),
        Line::raw("    v  Logs"),
    ];
    if !app.producer {
        m.push(Line::raw("    t  Encoder"));
        m.push(Line::raw("    s  Settings"));
        m.push(Line::raw("    k  Key module"));
    }
    m.extend([
        Line::raw(""),
        Line::styled("    Key manager and the full", dim()),
        Line::styled("    dashboard come later in", dim()),
        Line::styled("    Phase 2.", dim()),
    ]);
    f.render_widget(Paragraph::new(m).block(pane("Modules", true)), menu);
    let c = &app.data.counts;
    let mut l = vec![
        Line::raw(""),
        Line::from(vec![
            Span::raw("  serve        "),
            Span::styled(app.data.serve.clone(), if app.data.serve == "serve alive" { good() } else { warn() }),
        ]),
        Line::raw(""),
        Line::raw(format!("  Projects     {} open real · {} temp (T) · {} closed", c.open_real, c.temps, c.closed)),
    ];
    if c.temps > 0 {
        l.push(Line::styled(
            format!("  Waiting      {} mag(s) in temp projects: not encoded until a producer", c.temp_mags),
            warn(),
        ));
        l.push(Line::styled("               merges or approves them (m Project manager)", warn()));
    }
    let running = app
        .data
        .jobs
        .iter()
        .filter(|j| j.status == JobStatus::Running)
        .map(|j| format!("{} {}%", j.folder, j.progress))
        .collect::<Vec<_>>();
    l.push(Line::raw(format!(
        "  Encoder      {} job(s) queued{}{}",
        c.queued_jobs,
        if app.data.paused { " · PAUSED" } else { "" },
        if running.is_empty() { String::new() } else { format!(" · running {}", running.join(", ")) }
    )));
    if let Some(e) = &app.data.error {
        l.push(Line::raw(""));
        l.push(Line::styled(format!("  Database: {e}"), warn()));
    }
    f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }).block(pane("Status", false)), right);
}

fn encoder_screen(f: &mut Frame, area: Rect, app: &App) {
    let [left, right] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(42)]).areas(area);
    let mut l = Vec::new();
    let mut last = "";
    let mut sel_line = 0;
    for (i, j) in app.data.jobs.iter().enumerate() {
        let g = match j.status {
            JobStatus::Running => "Active",
            JobStatus::Queued => "Waiting",
            JobStatus::Failed => "Failed",
            _ => "Finished (latest)",
        };
        if g != last {
            if !l.is_empty() {
                l.push(Line::raw(""));
            }
            l.push(Line::styled(format!(" {g}"), Style::default().add_modifier(Modifier::BOLD)));
            last = g;
        }
        if i == app.jsel {
            sel_line = l.len();
        }
        let mark = if i == app.jsel { "▶ " } else { "  " };
        let head = format!(" {mark}{:<6} {}  {}  {}", j.kind, j.folder, j.project, j.profile);
        match j.status {
            JobStatus::Running => {
                l.push(Line::raw(head));
                l.push(Line::raw(format!(
                    "     {} {:>3}%  {}/{} clip(s){}",
                    bar(j.progress, 40),
                    j.progress,
                    j.clips_done,
                    j.clips_total,
                    if j.cancel_requested { " · cancelling" } else { "" }
                )));
            }
            JobStatus::Queued => {
                l.push(Line::raw(format!("{head}  · prio {:+} · {} clip(s)", j.priority, j.clips_total)))
            }
            JobStatus::Failed => {
                l.push(Line::styled(format!("{head}  ✖"), warn()));
                l.push(Line::styled(format!("     {}", j.error.chars().take(100).collect::<String>()), warn()));
            }
            st => l.push(Line::styled(
                format!("{head}  · {st} {}", j.finished_at.get(..16).unwrap_or(&j.finished_at)),
                dim(),
            )),
        }
    }
    if app.data.jobs.is_empty() {
        l.push(Line::styled(
            "  No encoder jobs. A mag assigned to a real project queues its 320p job; n starts an ad-hoc job.",
            dim(),
        ));
    }
    let h = left.height.saturating_sub(2) as usize;
    let skip = sel_line.saturating_sub(h.saturating_sub(3));
    let title = format!(
        "Queue · {} · depth {}",
        // §14 allowed: the queue's on-screen word (not paused), not a job state.
        if app.data.paused { "PAUSED" } else { "running" },
        app.data.jobs.iter().filter(|j| j.status == JobStatus::Queued).count()
    );
    f.render_widget(Paragraph::new(l.into_iter().skip(skip).collect::<Vec<_>>()).block(pane(&title, true)), left);

    let mut d = vec![Line::raw("")];
    if let Some(j) = app.selected_job() {
        d.push(Line::styled(
            format!("  {} job {}", j.kind, crate::encoder::short(&j.id)),
            Style::default().add_modifier(Modifier::BOLD),
        ));
        d.push(Line::raw(format!("  Mag      {}", j.folder)));
        d.push(Line::raw(format!("  Project  {}", j.project)));
        d.push(Line::raw(format!("  Profile  {}", j.profile)));
        d.push(Line::raw(format!("  Clips    {} of {}", j.clips_done, j.clips_total)));
        d.push(Line::raw(format!("  Status   {}", j.status)));
        d.push(Line::raw(format!("  Priority {:+}", j.priority)));
        d.push(Line::raw(format!("  Output   {}/", j.output_root)));
        if j.attempts > 1 {
            d.push(Line::raw(format!("  Runs     {}", j.attempts)));
        }
        if j.kind == JobType::Custom {
            d.push(Line::styled("  Not a Magvault proxy; not logged", dim()));
            d.push(Line::styled("  as an asset.", dim()));
        }
        if app.show_tech {
            d.push(Line::styled(format!("  {}", j.id), dim()));
        }
    }
    d.push(Line::raw(""));
    d.push(Line::styled("  Encoder", Style::default().add_modifier(Modifier::BOLD)));
    d.push(Line::raw(format!("  {}", app.data.backend)));
    for def in &app.data.defaults {
        d.push(Line::raw(format!("  {def}")));
    }
    d.push(Line::styled("  Rules: aspect kept, exact fps,", dim()));
    d.push(Line::styled("  no audio downmix.", dim()));
    f.render_widget(Paragraph::new(d).wrap(Wrap { trim: false }).block(pane("Selected job", false)), right);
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
            (true, Kind::Temp) => &[
                "  a approve as a real project (the name can change)",
                "  m merge into a real project · e edit · c close (empty only)",
            ],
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
                for LogLine { at, level, message: msg } in lines {
                    let st = if level == crate::log::Level::Warn.as_str() { warn() } else { Style::default() };
                    d.push(Line::styled(format!("  {}  {level:<4}  {msg}", at.get(..16).unwrap_or(at)), st));
                }
            }
            _ => d.push(Line::styled("  (nothing logged)", dim())),
        }
    }
    f.render_widget(Paragraph::new(d).wrap(Wrap { trim: false }).block(pane("Details", false)), detail);
}

fn popup(f: &mut Frame, area: Rect, app: &App, p: &Popup) {
    let (title, lines, w): (String, Vec<Line>, u16) = match p {
        Popup::Message(m) => {
            let mut l = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            (if app.screen == Screen::Encoder { "Encoder" } else { "Project manager" }.into(), l, 96)
        }
        Popup::Notice(title, m) => {
            let mut l = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            (title.clone(), l, 96)
        }
        Popup::Help if app.screen == Screen::Logging => logging_help(),
        Popup::Help if app.screen == Screen::Library => library_help(),
        Popup::Help if app.screen == Screen::Bins => bins_help(),
        Popup::Help if app.screen == Screen::Settings => settings_help(),
        Popup::Help if app.screen == Screen::Logs => logs_help(),
        Popup::Help if app.screen == Screen::Keys => keys_help(),
        Popup::Help => help_panel(app.screen),
        Popup::Confirm { text, .. } => {
            let mut l = vec![Line::raw("")];
            l.extend(text.iter().map(|s| Line::raw(format!("  {s}"))));
            l.push(Line::raw(""));
            l.push(Line::raw("  [ y  Send to serve ]"));
            l.push(Line::styled("  Esc / n cancels", dim()));
            ("Confirm".into(), l, 100)
        }
        Popup::NewJob(nj) => new_job_panel(app, nj),
        Popup::Merge { temp, into, sel: s } => {
            let mut l = vec![
                Line::raw(""),
                Line::raw(format!("  Merge {} ({} mag(s)) into:", temp.label(), temp.mags)),
                Line::raw(""),
            ];
            for (i, p) in into.iter().enumerate() {
                l.push(Line::raw(format!("  {}{}  · requires {}", sel(i == *s), p.name, p.requirements.display())));
            }
            l.push(Line::raw(""));
            l.push(Line::styled("  ↑↓ pick · Enter next · Esc cancel", dim()));
            ("Merge temp project".into(), l, 90)
        }
        Popup::Form(fm) => form_panel(fm),
    };
    popup_frame(f, area, &title, lines, w);
}

/// A popup's title, lines and width.
type Panel = (String, Vec<Line<'static>>, u16);

/// F1: the keys and rules of the screen it was opened on.
fn help_panel(screen: Screen) -> Panel {
    if screen == Screen::Encoder {
        (
            "Help · Encoder".into(),
            [
                "",
                "  serve runs one job at a time: highest priority first, then oldest.",
                "  320p proxies: height 320, aspect kept, exact fps, every audio stream",
                "  kept as is. GPU (VAAPI) when the device works, else CPU; a GPU failure",
                "  is redone on CPU (WARN in the log). Every key is a request to serve.",
                "",
                "  p   pause / resume the queue (a running clip finishes first)",
                "  r   retry a failed or cancelled job (clips already done are kept)",
                "  c   cancel a waiting or running job",
                "  u   re-queue a finished job: every clip is encoded again",
                "  +/- priority of a waiting or running job (-9 … 9)",
                "  n   new ad-hoc job: mag → whole or files → profile; the output goes",
                "      to custom_encode/<mag>/<profile>/ and is not a proxy",
                "  e   Profile Editor (Phase 5) · d details · Esc dashboard",
                "      (the queue refreshes every 2 s)",
                "",
                "  any key closes",
            ]
            .iter()
            .map(|s| Line::raw(s.to_string()))
            .collect(),
            80,
        )
    } else {
        (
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
        )
    }
}

/// The Logging screen with its header, keys line and footer.
fn logging_screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    let title = match app.log.mag() {
        Some(m) => format!("Logging  ·  {}", m.project),
        None => "Logging".to_string(),
    };
    header(f, head, &title, app);
    super::logging::draw(f, body, app);
    f.render_widget(
        Paragraph::new(Line::styled(
            " Tab pane · ↑↓ · Enter edit · 1-5 rate · m slow-mo · t tags · ][ unlogged · c done · v revert · Ctrl+Z undo · Esc",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
}

/// The Library screen with its header, keys line and footer.
fn library_screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Library", app);
    app.draw_library(f, body);
    f.render_widget(
        Paragraph::new(Line::styled(
            " Tab pane · ↑↓ move · Enter next pane · a add to list · e export · r refresh · F1 · Esc dashboard",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
}

/// The Key module with its header, keys line and footer.
fn keys_screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Key module  ·  server (admin)", app);
    super::clientkeys::view::draw(f, body, &app.clientkeys);
    f.render_widget(Paragraph::new(Line::styled(super::clientkeys::view::keys_line(&app.clientkeys), dim())), keys);
    footer(f, foot, app, "");
}

fn keys_help() -> Panel {
    let lines = [
        "",
        "  The client keys, by label (the client's name) and fingerprint. Admin only:",
        "  nobody else can grant access, and there is no self-service enrollment.",
        "",
        "  g  generate a key pair here: the public key goes to serve, the private key is",
        "     shown once; w writes it to a new file, u to a mounted USB drive",
        "     (magvault-client.key). Esc on the shown key (leaving without writing)",
        "     discards it and revokes its public key at once: a key nobody holds grants",
        "     nothing. A private key is never kept on the server.",
        "  p  paste a client's own public key (ssh-ed25519 …) with its label",
        "  x  revoke the selected key (asks first) · n new key (g or p)",
        "",
        "  Keys live in client-keys.txt in the config folder; sshd reads them through",
        "  `magvault authorized-keys` (see its --help). authorized_keys is not edited.",
        "",
        "  any key closes",
    ];
    ("Help · Key module".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 86)
}

/// The Logs viewer with its header (follow on or off), keys line and footer.
fn logs_screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    let follow = if app.logs.follow == super::logs::Follow::On { "ON" } else { "off" };
    header(f, head, &format!("Logs  ·  follow: {follow}"), app);
    super::logs::view::draw(f, body, &app.logs);
    let text = " Tab pane · ↑↓ move · Enter select · f follow · m module · l level · r refresh · F1 · Esc dashboard";
    f.render_widget(Paragraph::new(Line::styled(text, dim())), keys);
    footer(f, foot, app, "");
}

fn logs_help() -> Panel {
    let lines = [
        "",
        "  The daily log files logs/YYYY-MM-DD.log, newest first (never the database).",
        "  A divider starts each day file. The entry pane shows the whole entry and the",
        "  context lines that follow it.",
        "",
        "  m module · l level (round, all first) · in the Filter pane ↑↓ row, ←→ choice",
        "  f follow: the newest entry stays selected as lines arrive; moving ends it",
        "  Tab / Shift+Tab pane · ↑↓ entry · Enter next pane · r read again · Esc dashboard",
        "  Old day files are removed per log_retention_days in magvault.conf (shown only;",
        "  changed in magvault.conf, not here).",
        "",
        "  any key closes",
    ];
    ("Help · Logs".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 84)
}

/// The Settings screen with its header, keys line and footer.
fn settings_screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    let title = if app.settings.dirty() { "Settings (admin)  ·  unsaved changes" } else { "Settings (admin)" };
    header(f, head, title, app);
    super::settings::view::draw(f, body, &app.settings);
    f.render_widget(
        Paragraph::new(Line::styled(
            " ↑↓ move · Enter edit · Ctrl+S save · r reload from disk · F1 · Esc dashboard",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
}

fn settings_help() -> Panel {
    let lines = [
        "",
        "  The ten path.conf roots: where Magvault keeps mags, proxies, bins, the",
        "  database, logs, profiles, custom encodes and telemetry. Admin only.",
        "",
        "  ↑↓ root · Enter edit its value (Enter keeps it, Esc puts it back)",
        "  Each value is checked as it is typed: ✓ exists (and is writable),",
        "  + will be created by the save, ✖ what is wrong.",
        "  Ctrl+S sends the changed roots to serve, which checks them again, writes",
        "  path.conf and creates what is missing. Save is blocked while any root has",
        "  an error. A save moves no data: restart serve to use the new roots.",
        "  r reads path.conf again · Esc dashboard (both ask if something is unsaved)",
        "  magvault.conf has no settings yet.",
        "",
        "  any key closes",
    ];
    ("Help · Settings".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 82)
}

/// The Export bins browser with its header, keys line and footer.
fn bins_screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Export bins", app);
    super::bins::view::draw(f, body, app);
    f.render_widget(
        Paragraph::new(Line::styled(
            " Tab pane · ↑↓ move · Enter open · e / l edit in Library · r refresh · F1 · Esc dashboard",
            dim(),
        )),
        keys,
    );
    footer(f, foot, app, "");
}

fn bins_help() -> Panel {
    let lines = [
        "",
        "  Every export folder under bins/, found by reading its exportcard.txt",
        "  (the folders are the record). Read-only: no editing and no delete here.",
        "",
        "  Tab / Shift+Tab  pane · ↑↓ export · Enter open its card",
        "  e / l  open the export in the Library, where its list is edited",
        "  Status: done = every clip copied · copying = some copied or being copied",
        "          cold = a clip's mag is on a zmag only (a cold pull is needed)",
        "          warm = every mag online, nothing copied yet",
        "  The media copy comes in a later pass. d details · r read again · Esc dashboard",
        "",
        "  any key closes",
    ];
    ("Help · Export bins".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 82)
}

fn library_help() -> Panel {
    let lines = [
        "",
        "  Browse every project (closed ones too), its mags and their clips, and",
        "  build an export: the export list is the export card in bins/<name>/.",
        "  Every change is a request to serve.",
        "",
        "  Tab / ← →  pane · ↑↓ project, mag or clip · Enter next pane",
        "  a   add the selected clip to the export list; the first a asks for",
        "      the export's name (its folder in the bins). One project per",
        "      export. The card before each add is kept as exportcard.txt.backup",
        "  e   start the export: each cold mag on it gets a cold-pull request",
        "      for the Zmag manager (the media copy comes in a later pass)",
        "  warm = online on the server · cold = on a zmag only",
        "  d details · r refresh · Esc dashboard",
        "",
        "  any key closes",
    ];
    ("Help · Library".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}

fn logging_help() -> Panel {
    let lines = [
        "",
        "  Pick a mag, then a clip, then log its fields. Each change is saved when",
        "  you leave the field (a request to serve); the mag card gets the logging",
        "  when you leave the clip, the mag or the screen. The database wins; the",
        "  card before is kept as the single backup.",
        "",
        "  Tab / ← →  pane · ↑↓ mag, clip or field · Enter edit the field",
        "  Description, Technical note: type; Enter keeps, Esc asks",
        "  Tags, Camera operator, Director: type, then Enter on a match;",
        "      [create \"…\"] when none matches; Enter on an added one takes it off",
        "  1-5 rating (0 clears) · m slow motion · t tags · Ctrl+Z the field as",
        "      it was when the clip was picked",
        "  ] [ next / previous unlogged clip · c mark the mag complete (or open)",
        "  v revert the mag to its card backup · r refresh · Esc dashboard",
        "",
        "  any key closes",
    ];
    ("Help · Logging".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}

/// The ad-hoc job's three steps: the mag, the files, the profile.
fn new_job_panel(app: &App, nj: &NewJob) -> Panel {
    let mut l = vec![Line::raw("")];
    let (title, rows): (&str, Vec<String>) = match nj.step {
        0 => (
            "New job · 1 of 3 · mag",
            app.data
                .mags
                .iter()
                .enumerate()
                .map(|(i, m)| format!("{}{}  {}  · {} clip(s)", sel(i == nj.msel), m.1, m.2, m.3))
                .collect(),
        ),
        1 => {
            let mut v = vec![format!(
                "{}[{}] whole mag ({} clip(s))",
                sel(nj.csel == 0),
                if nj.whole { "x" } else { " " },
                nj.clips.len()
            )];
            v.extend(nj.clips.iter().zip(&nj.picked).enumerate().map(|(i, (c, p))| {
                format!("{}[{}] {c}", sel(nj.csel == i + 1), if nj.whole || *p { "x" } else { " " })
            }));
            ("New job · 2 of 3 · files", v)
        }
        _ => (
            "New job · 3 of 3 · profile",
            app.data
                .profiles
                .iter()
                .enumerate()
                .map(|(i, p)| format!("{}{}  ({})  {}", sel(i == nj.psel), p.0, p.1, p.2))
                .collect(),
        ),
    };
    let cur = match nj.step {
        0 => nj.msel,
        1 => nj.csel,
        _ => nj.psel,
    };
    let skip = cur.saturating_sub(14);
    l.extend(rows.into_iter().skip(skip).take(16).map(|r| Line::raw(format!("  {r}"))));
    l.push(Line::raw(""));
    l.push(Line::styled(
        match nj.step {
            0 => "  ↑↓ pick a mag · Enter next · Esc cancel",
            1 => "  ↑↓ move · Space toggle · a all · x none · Enter next · Esc back",
            _ => "  ↑↓ pick a profile · Enter confirm · Esc back · output: custom_encode/<mag>/<profile>/",
        },
        dim(),
    ));
    (title.to_string(), l, 110)
}

/// The project form: create, edit or approve.
fn form_panel(fm: &Form) -> Panel {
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
        (FormMode::Edit, Some(p)) => (
            format!("Edit {}", p.label()),
            "Requirements apply to later ingests; old mags are not rewritten.".to_string(),
        ),
        (FormMode::Approve, Some(p)) => (
            format!("Approve {}", p.label()),
            format!(
                "It becomes a real project with {} mag(s); their 320p jobs are queued. Keep or change the name.",
                p.mags
            ),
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

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press, screen};
    use super::*;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn dashboard_then_projects() {
        let mut a = app();
        let s = screen(&a, 120, 36);
        for want in [
            "server  ·  Dashboard  ·  magvault-producer · producer",
            "serve alive",
            "m  Project manager",
            "1 open real · 1 temp (T) · 1 closed",
            "2 mag(s) in temp projects",
            "3 job(s) queued",
        ] {
            assert!(s.contains(want), "dashboard misses {want:?}\n{s}");
        }
        assert!(!s.contains("read-only"), "the producer's changes go to serve: not read-only");
        assert_eq!(press(&mut a, &[ch('m')]), vec![Action::Refresh]);
        let s = screen(&a, 150, 42);
        for want in [
            "Open real projects",
            "▶ ACME  · requires 25 fps  · 3 mag(s)",
            "Temp projects (T): waiting for a producer",
            "Night (T)  · requires 25 fps",
            "Closed",
            "Kind       real · open",
        ] {
            assert!(s.contains(want), "projects misses {want:?}\n{s}");
        }
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty());
        assert_eq!(a.screen, Screen::Dashboard);
        assert_eq!(press(&mut a, &[ch('q')]), vec![Action::Quit]);
    }

    #[test]
    fn a_popup_with_wrapped_lines_keeps_its_last_lines_in_view() {
        // Regression (D3, Slice 4 report): the popup was as high as its line count, so long
        // lines that wrap pushed "Send to serve" and the cancel hint out of view.
        let mut a = app();
        let long = "a confirmation line long enough to wrap twice in a hundred-wide popup ".repeat(3);
        a.popup = Some(Popup::Confirm { text: vec![long.clone(), long.clone(), long], reqs: Vec::new() });
        let s = screen(&a, 120, 36);
        assert!(s.contains("[ y  Send to serve ]"), "the button is cut off\n{s}");
        assert!(s.contains("Esc / n cancels"), "the cancel hint is cut off\n{s}");
    }
}
