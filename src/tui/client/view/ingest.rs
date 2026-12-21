//! The Ingest screen: detected cards (with their dump status), the chosen card, project,
//! details and targets, the route and its warnings, staging space, the inline pull and the
//! next action.

use super::*;
use crate::tui::client::data::Preview;

/// The one thing to do next, for Ingest.
fn ingest_next(app: &App) -> String {
    let m = app.missing();
    if m.is_empty() {
        "Ready: press p to pull.".into()
    } else if app.source.is_none() {
        "Pick a card in 1 Detected (Enter).".into()
    } else if m.iter().any(|x| x == "project") {
        "Pick a project in 3 Project (Enter), or n for a new one.".into()
    } else if m.iter().any(|x| x == "camera") {
        "Pick the camera in 4 Details.".into()
    } else {
        format!("Still needed: {}.", m.join(", "))
    }
}

fn dump_style(d: &DumpStatus) -> Style {
    match d {
        DumpStatus::NotDumped => Style::default().fg(Color::Red),
        DumpStatus::Dumped { .. } | DumpStatus::Matches { .. } => Style::default().fg(Color::Yellow),
        DumpStatus::Safe { .. } => good(),
    }
}

/// Dump status of the chosen card (None: a typed path, not a detected card).
fn chosen_dump(app: &App) -> Option<&DumpStatus> {
    let src = app.source.as_ref()?;
    let i = app.snap.cards.iter().position(|c| &c.volume.mount == src)?;
    app.snap.dump.get(i)
}

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let tech = app.show_tech;
    let st = app.snap.display;
    let targets = app.targets();
    // The top row needs 23 lines (System time 3 + Project 6 + Details 14); Targets get
    // what is left (they scroll), the Log only when there is room for it.
    // At 150x42 that leaves four target rows and the Log (as in the mockup); more targets
    // scroll inside the pane.
    let avail = area.height.saturating_sub(6) as usize;
    let log_h: u16 = if avail >= 23 + 3 + 4 + 6 { 6 } else { 0 };
    let target_rows = targets.len().min(8).min(avail.saturating_sub(23 + 3 + log_h as usize)).max(2);
    let target_h = target_rows as u16 + 3;
    let [head, mid, bar, tgt, logp, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(4),
        Constraint::Length(target_h),
        Constraint::Length(log_h),
        Constraint::Length(1),
    ])
    .areas(area);
    header(f, head, "Ingest", app);
    let (det_w, right_w) = if area.width >= 150 { (34, 52) } else { (30, 40) };
    let [det, cardp, right] =
        Layout::horizontal([Constraint::Length(det_w), Constraint::Fill(1), Constraint::Length(right_w)]).areas(mid);
    let [clock, proj, details_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(7), Constraint::Fill(1)]).areas(right);
    let right_in = right_w.saturating_sub(2) as usize;
    let card_in = cardp.width.saturating_sub(2) as usize;
    let locked = app.job.as_ref().is_some_and(|j| j.inline);

    detected_pane(f, det, app, det_w);
    card_pane(f, cardp, app, card_in);

    // System time (wall clock).
    f.render_widget(Paragraph::new(format!(" {}", st.now_line(app.now()))).block(pane("System time", false)), clock);

    project_pane(f, proj, app, right_in);
    details_pane(f, details_area, app);
    pull_bar(f, bar, app);
    targets_pane(f, tgt, app, &targets, target_rows);

    if log_h > 0 {
        let n = (log_h as usize).saturating_sub(2);
        let lines: Vec<Line> =
            app.log.iter().rev().take(n).rev().map(|s| Line::raw(format!(" {}", scrub(s, tech)))).collect();
        f.render_widget(Paragraph::new(lines).block(pane("Log", false)), logp);
    }
    let keys = if locked {
        " x abort ingest  ·  d details  ·  inputs locked until verified  ·  Esc blocked while copying"
    } else {
        " ←→ pane · Enter pick · n new temp · r rescan · p PULL · o prepare · c clean · y sync · l log · F1 help · Esc dashboard"
    };
    f.render_widget(Paragraph::new(keys).style(dim()), foot);
}

/// 1 Detected: each card with its dump status (red / yellow / green).
fn detected_pane(f: &mut Frame, det: Rect, app: &App, det_w: u16) {
    let tech = app.show_tech;
    let inner_w = det_w.saturating_sub(4) as usize;
    let mut l = vec![Line::raw("")];
    for (i, c) in app.snap.cards.iter().enumerate() {
        let name = c.camera.as_ref().map(|(_, n)| n.clone()).unwrap_or_else(|| "camera not recognised".into());
        let size = human(c.bytes);
        let pad = inner_w.saturating_sub(name.chars().count() + size.chars().count()).max(1);
        l.push(Line::raw(format!(
            "{}{name}{}{size}",
            sel(app.pane == Pane::Detected && i == app.card_sel),
            " ".repeat(pad)
        )));
        if tech {
            l.push(Line::styled(format!("  {} · {}", c.volume.device, c.volume.fstype), dim()));
            l.push(Line::styled(format!("  {}", c.volume.mount.display()), dim()));
        } else {
            l.push(Line::styled(format!("  {} · {}", card_label(&c.volume.mount), c.volume.fstype), dim()));
        }
        let chosen = if app.source.as_ref() == Some(&c.volume.mount) { " · selected" } else { "" };
        match (&c.problem, app.snap.dump.get(i)) {
            (Some(p), _) => l.push(Line::styled(format!("  ✖ {}", scrub(p, tech)), warn())),
            (None, Some(d)) => l.push(Line::from(vec![
                Span::styled("  ● ", dump_style(d)),
                Span::raw(format!("{}{chosen}", d.text())),
            ])),
            (None, None) => l.push(Line::raw(format!("  ● ready{chosen}"))),
        }
        l.push(Line::raw(""));
    }
    if app.snap.cards.is_empty() {
        l.push(Line::styled("  no camera card detected", dim()));
        l.push(Line::raw(""));
    }
    let manual = app.card_sel >= app.snap.cards.len();
    l.push(Line::raw(format!("{}type a path…", sel(app.pane == Pane::Detected && manual))));
    if let Some(s) = &app.source {
        if !app.snap.cards.iter().any(|c| &c.volume.mount == s) {
            l.push(Line::raw(format!("  ● {} · selected", if tech { s.display().to_string() } else { card_label(s) })));
        }
    }
    let used = l.len() as u16 + 2;
    for _ in used..det.height.saturating_sub(1) {
        l.push(Line::raw(""));
    }
    l.push(Line::styled(" r rescan    ↑↓ item", dim()));
    f.render_widget(Paragraph::new(l).block(pane("1 Detected", app.pane == Pane::Detected)), det);
}

/// 2 Card: a summary, no file list (PLAN.md "Time display").
fn card_pane(f: &mut Frame, cardp: Rect, app: &App, card_in: usize) {
    let tech = app.show_tech;
    let mut l = vec![Line::raw("")];
    match (&app.source, &app.preview) {
        (None, _) => l.push(Line::styled(" pick a card in 1 Detected", dim())),
        (Some(s), None) => l.push(Line::raw(format!(" {}  · reading the card…", card_label(s)))),
        (Some(_), Some(Err(e))) => l.push(Line::styled(format!(" cannot ingest: {}", scrub(e, tech)), warn())),
        (Some(s), Some(Ok(p))) => {
            l.extend(summary_lines(app, s, p));
            l.extend(dump_lines(app, s, card_in));
            l.extend(notes_lines(p, card_in));
        }
    }
    f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }).block(pane("2 Card", app.pane == Pane::Card)), cardp);
}

/// The card's summary: name and size, shoot date, clips, total size, and frame rate,
/// resolution and GOP against the project's requirements.
fn summary_lines(app: &App, s: &Path, p: &Preview) -> Vec<Line<'static>> {
    let tech = app.show_tech;
    let st = app.snap.display;
    let check = app.req_check();
    let req = app.requirements();
    let mut l = Vec::new();
    let sm = &p.summary;
    let name = app
        .snap
        .cards
        .iter()
        .find(|c| c.volume.mount == s)
        .and_then(|c| c.camera.as_ref().map(|(_, n)| n.clone()))
        .unwrap_or_else(|| card_label(s));
    l.push(Line::raw(format!(" Card         {name} · {}", human(p.total))));
    l.push(Line::styled(
        format!("              {}", if tech { s.display().to_string() } else { card_label(s) }),
        dim(),
    ));
    l.push(Line::raw(""));
    let shoot = sm.shoot_range(&st).unwrap_or_else(|| "unknown".into());
    l.push(Line::raw(format!(" Shoot date   {shoot}")));
    l.push(Line::raw(format!(" Clips        {}", sm.clips)));
    l.push(Line::raw(format!(" Total size   {}", human(sm.bytes))));
    let against = |want: Option<String>, bad: bool| match (want, bad) {
        (Some(w), true) => format!("  (project requires {w})"),
        _ => String::new(),
    };
    let bad = |what: &str| check.as_ref().is_some_and(|c| c.mismatches.iter().any(|m| m.starts_with(what)));
    let fr = against(req.fps.map(|f| format!("{f} fps")), bad("frame rate"));
    let rs = against(req.res.map(|r| r.as_str().to_string()), bad("resolution"));
    let gp = against(req.gop.map(|g| g.as_str().to_string()), bad("GOP"));
    let row = |label: &str, v: String, extra: String| {
        if extra.is_empty() {
            Line::raw(format!(" {label:<12} {v}"))
        } else {
            Line::from(vec![Span::raw(format!(" {label:<12} {v}")), Span::styled(extra, warn())])
        }
    };
    l.push(row("Frame rate", sm.fps_label(), fr));
    l.push(row("Resolution", sm.res_label(), rs));
    l.push(row("GOP", sm.gop_label(), gp));
    l.push(Line::raw(""));
    l
}

/// The card's dump status (with what a match from another volume means).
fn dump_lines(app: &App, s: &Path, card_in: usize) -> Vec<Line<'static>> {
    let tech = app.show_tech;
    let mut l = Vec::new();
    match chosen_dump(app) {
        Some(d @ DumpStatus::Matches { folder }) => {
            l.push(Line::from(vec![
                Span::raw(" Dump status  "),
                Span::styled("● ", dump_style(d)),
                Span::raw(d.text()),
            ]));
            let which = if tech { format!("mag {folder}") } else { "a mag".to_string() };
            for w in wrap_indent(&format!("The files match {which} ingested here from another volume (an image or copy of this card). This card itself was not dumped here."), card_in, "              ") {
                l.push(Line::styled(w, dim()));
            }
        }
        Some(d) => l.push(Line::from(vec![
            Span::raw(" Dump status  "),
            Span::styled("● ", dump_style(d)),
            Span::raw(d.text()),
        ])),
        None if !app.snap.cards.iter().any(|c| c.volume.mount == s) => {
            l.push(Line::styled(" Dump status  not checked (typed path)", dim()))
        }
        None => {}
    }
    l
}

/// What the card's reading could not do (no ffprobe), more than one camera, and the rule.
fn notes_lines(p: &Preview, card_in: usize) -> Vec<Line<'static>> {
    let mut l = Vec::new();
    if !p.ffprobe {
        l.push(Line::raw(""));
        for w in wrap_indent("⚠ ffprobe not found: frame rate, resolution, GOP and clip times are not read. Install ffmpeg or set ffprobe: in magvault.conf.", card_in, " ") {
            l.push(Line::styled(w, warn()));
        }
    }
    if !p.mixed.is_empty() {
        l.push(Line::raw(""));
        for w in wrap_indent(
            &format!(
                "⚠ More than one camera on this card: {}. One mag is one camera; Pull asks first.",
                p.mixed.join(", ")
            ),
            card_in,
            " ",
        ) {
            l.push(Line::styled(w, warn()));
        }
    }
    l.push(Line::raw(""));
    for w in wrap_indent(
        "One frame rate and one resolution for the whole card. Shows \"mixed\" when clips differ. No file list.",
        card_in,
        " ",
    ) {
        l.push(Line::styled(w, dim()));
    }
    l
}

/// 3 Project: name, requirements, the warning.
fn project_pane(f: &mut Frame, proj: Rect, app: &App, right_in: usize) {
    let tech = app.show_tech;
    let check = app.req_check();
    let req = app.requirements();
    let chosen = match &app.project {
        Some(k) if tech => format!("{}  ({})", k.label(), k.id),
        Some(k) => k.label(),
        None => "(pick one)".into(),
    };
    let mut l = vec![Line::raw(format!("{}Project    {chosen}  ▾", sel(app.pane == Pane::Project)))];
    if let Some(k) = &app.project {
        l.push(Line::raw(format!("  Requires   {}", req.display())));
        if k.kind == crate::projects::Kind::Temp {
            let state = match k.lock {
                crate::client::temps::Lock::Free => "  Temp · local · e edit · Del delete",
                crate::client::temps::Lock::Pending(_) => "  Temp · local · locked (mags assigned)",
                _ => "  Temp · on the server",
            };
            l.push(Line::styled(state, dim()));
        }
    }
    match &check {
        Some(c) if !c.ok() => {
            for w in wrap_indent(crate::cardinfo::WARNING, right_in, "  ") {
                l.push(Line::styled(w, warn()));
            }
            for w in wrap_indent("Not a hard stop. Logged to the project.", right_in, "  ") {
                l.push(Line::raw(w));
            }
        }
        Some(c) if !c.unchecked.is_empty() => {
            l.push(Line::styled(format!("  not checked: {}", c.unchecked.join(", ")), dim()))
        }
        Some(_) => l.push(Line::styled("  ✓ card meets the requirements", good())),
        None if app.project.is_none() => l.push(Line::styled("  Enter pick · n new temp project", dim())),
        None => {}
    }
    f.render_widget(Paragraph::new(l).block(pane("3 Project", app.pane == Pane::Project)), proj);
}

/// 4 Details
fn details_pane(f: &mut Frame, details: Rect, app: &App) {
    let locked = app.job.as_ref().is_some_and(|j| j.inline);
    let tech = app.show_tech;
    let st = app.snap.display;
    let d = &app.details;
    let cam = app.camera().map(|c| c.name.clone()).unwrap_or_else(|| "(pick one)".into());
    let shoot = if d.shoot_date.is_empty() {
        "(pick one)".to_string()
    } else {
        format!("{}  {}", st.iso_date(&d.shoot_date), if d.shoot_edited { "given" } else { "guessed" })
    };
    let notes = if d.notes.is_empty() { "(optional)".to_string() } else { d.notes.clone() };
    let model = match (&d.model, &d.model_hint) {
        (Some(m), _) => format!("{m}  (yours)"),
        (None, Some(h)) if tech => h.clone(),
        (None, Some(h)) => format!("{} (from card)", h.split(" (").next().unwrap_or(h)),
        (None, None) => "(not on the card)".to_string(),
    };
    let location = d.location.clone().unwrap_or_else(|| "(pick one)".into());
    let operator = match app.snap.lists.people.iter().find(|p| Some(&p.id) == d.operator.as_ref()) {
        Some(p) => p.name.clone(),
        None => "(not set)".into(),
    };
    let vals = [cam, d.format.clone(), d.gamma.clone(), d.gamut.clone(), shoot, notes, model, location, operator];
    let names = ["Camera", "Format", "Gamma", "Gamut", "Shoot day", "Notes", "Model", "Location", "Operator"];
    let mut l = Vec::new();
    for i in 0..FIELDS.len() {
        let v = if vals[i].is_empty() { "-".to_string() } else { vals[i].clone() };
        // A picker opens on these; the others are typed.
        use crate::tui::client::app::Field as F;
        let picked = matches!(FIELDS[i], F::Camera | F::Format | F::Gamma | F::Gamut | F::Location | F::Operator);
        let dd = if picked { "  ▾" } else { "" };
        l.push(Line::raw(format!("{}{:<10} {v}{dd}", sel(app.pane == Pane::Details && i == app.detail_sel), names[i])));
    }
    let missing = app.missing();
    let has = |what: &str| !missing.iter().any(|m| m.contains(what));
    let tick = |ok: bool| if ok { "✓" } else { "✗" };
    let target_ok = app.route().is_ok() && !missing.iter().any(|m| m.contains("server ready"));
    let line1 = format!(
        " {} camera  {} gamma/gamut  {} location",
        tick(has("camera")),
        tick(app.camera().is_some()),
        tick(has("location"))
    );
    let line2 =
        format!(" {} project  {} shoot day  {} target", tick(has("project")), tick(has("shoot day")), tick(target_ok));
    let style = if missing.is_empty() { good() } else { Style::default() };
    // Locked during a pull: the ticks of the inputs give way to the lock.
    l.push(if locked { Line::raw(" Inputs locked until verified") } else { Line::styled(line1, style) });
    l.push(Line::styled(line2, style));
    f.render_widget(Paragraph::new(l).block(pane("4 Details", app.pane == Pane::Details)), details);
}

/// The mag's folder name as the pull will make it (D37), the UUID left out: it is fixed for
/// good, so the operator sees it before pulling.
fn folder_preview(app: &App) -> String {
    let d = &app.details;
    let date = d.shoot_date.replace('-', "");
    let mixed = matches!(&app.preview, Some(Ok(p)) if !p.mixed.is_empty());
    let camera = match app.camera() {
        _ if mixed => crate::mag::names::MIXED.to_string(),
        Some(c) => c.short_name.clone(),
        None => "?".into(),
    };
    let kind = match &app.preview {
        Some(Ok(p)) => p.kind.clone(),
        _ => "?".into(),
    };
    let location = d.location.as_deref().unwrap_or("?");
    format!("{}_{location}_{camera}_{kind}_…", if date.is_empty() { "?" } else { &date })
}

/// Ingest bar: PULL and the route, or the running pull (x ABORT, progress, stages).
fn pull_bar(f: &mut Frame, bar: Rect, app: &App) {
    match app.job.as_ref().filter(|j| j.inline) {
        Some(j) => {
            let block = Block::default().borders(Borders::ALL).border_type(BorderType::Double).title(" Ingesting ");
            let inner = block.inner(bar);
            f.render_widget(block, bar);
            let [top, stages] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(inner);
            let [abort, gauge] = Layout::horizontal([Constraint::Length(11), Constraint::Fill(1)]).areas(top);
            f.render_widget(Paragraph::new(if j.cancelling { " aborting…" } else { " x ABORT" }).style(warn()), abort);
            if j.total > 0 {
                let ratio = (j.done as f64 / j.total as f64).clamp(0.0, 1.0);
                let label = format!("{} / {}  ({:.0}%)", human(j.done), human(j.total), ratio * 100.0);
                f.render_widget(Gauge::default().gauge_style(good()).ratio(ratio).label(label), gauge);
            } else {
                f.render_widget(Paragraph::new(format!(" {} …", j.stage)).style(dim()), gauge);
            }
            f.render_widget(Paragraph::new(pull_stages(&j.stage)), stages);
        }
        None => {
            let dest = match app.route() {
                Ok((v, m)) => {
                    let set = app.use_set.clone().unwrap_or_default();
                    match (v, m) {
                        (crate::client::client_ingest::Via::Staging, false) => {
                            "card → local staging → server".to_string()
                        }
                        (crate::client::client_ingest::Via::Staging, true) => {
                            format!("card → local staging + field set {set} → server")
                        }
                        (crate::client::client_ingest::Via::Set, _) => format!("card → field set {set} → server"),
                        (crate::client::client_ingest::Via::Direct, _) => "card → server (no local copy)".to_string(),
                    }
                }
                Err(e) => e,
            };
            let server = if app.use_server { "" } else { "  · server later (mag stays pending)" };
            f.render_widget(
                Paragraph::new(vec![
                    Line::raw(format!(
                        " [ p  PULL ]  {dest}{server}  · SHA-256 verified · folder {}",
                        folder_preview(app)
                    )),
                    Line::styled(format!(" Next: {}", ingest_next(app)), Style::default().add_modifier(Modifier::BOLD)),
                ])
                .block(pane("Ingest", false)),
                bar,
            );
        }
    }
}

/// 5 Targets
fn targets_pane(f: &mut Frame, tgt: Rect, app: &App, targets: &[TargetRow], target_rows: usize) {
    let mut l = Vec::new();
    let first =
        if app.pane == Pane::Targets { app.target_sel.saturating_sub(target_rows.saturating_sub(1)) } else { 0 };
    for (i, t) in targets.iter().enumerate().skip(first).take(target_rows) {
        let cur = sel(app.pane == Pane::Targets && i == app.target_sel);
        l.push(Line::raw(target_line(app, cur, t)));
    }
    // One footer line: the no-backup warning (PLAN.md copy options) and the staging rule.
    let (long, short) = if app.snap.autoclean {
        (
            "Staging auto-cleans once two backups exist. Can be disabled. Never cleaned if it is the only copy.",
            "Staging auto-cleans after two backups (can be disabled).",
        )
    } else {
        (
            "Staging auto-clean is off (staging_autoclean: no): staged mags stay until `magvault staging clean`.",
            "Staging auto-clean is off.",
        )
    };
    let width = tgt.width.saturating_sub(2) as usize;
    match app.target_warning() {
        Some(w) => {
            let w = format!("[!] {w}");
            let mut spans = vec![Span::styled(w.clone(), warn())];
            if w.chars().count() + 5 + short.chars().count() <= width {
                spans.push(Span::styled(format!("  ·  {short}"), dim()));
            }
            l.push(Line::from(spans));
        }
        None => l.push(Line::styled(format!("    {long}"), dim())),
    }
    let hidden = targets.len().saturating_sub(first + target_rows);
    let title = if hidden > 0 { format!("5 Targets · {hidden} more below (↓)") } else { "5 Targets".to_string() };
    f.render_widget(Paragraph::new(l).block(pane(&title, app.pane == Pane::Targets)), tgt);
}

/// One row of 5 Targets: the cursor, the checkbox and what the target is.
fn target_line(app: &App, cur: &str, t: &TargetRow) -> String {
    let tech = app.show_tech;
    match t {
        TargetRow::Staging => staging_row(app, cur),
        TargetRow::Server => server_row(app, cur),
        TargetRow::Set(k) => set_row(app, cur, *k),
        TargetRow::Drive(k) => match &app.snap.drives[*k] {
            DriveRow::Disk(c) if c.disk.is_ok() => {
                format!("{cur}[ ] USB drive       {}  ·  [ o Prepare ]", drive_text(&app.snap.drives[*k], tech))
            }
            other => format!("{cur}[ ] USB drive       {}", drive_text(other, tech)),
        },
    }
}

/// Local staging: its space, what it holds for the server, its path with `d`.
fn staging_row(app: &App, cur: &str) -> String {
    let tech = app.show_tech;
    let check = |b: bool| if b { "[x]" } else { "[ ]" };
    let (used, free) = app.snap.staging_usage;
    let path = if tech { format!("  {}", app.snap.staging.display()) } else { String::new() };
    let (p, k) = (app.snap.staging_pending.len(), app.snap.staging_synced.len());
    let mut held = Vec::new();
    if p > 0 {
        held.push(format!("{p} waiting"));
    }
    if k > 0 {
        held.push(format!("{k} on server, kept"));
    }
    let held = if held.is_empty() { String::new() } else { format!("  · {}", held.join(" · ")) };
    format!(
        "{cur}{} Local staging   {}  {} used / {} free{held}{path}",
        check(app.use_staging),
        space_bar(used, free, 20),
        human(used),
        human(free)
    )
}

/// The server: its state in plain words (never "reachable" when it does not commit).
fn server_row(app: &App, cur: &str) -> String {
    let tech = app.show_tech;
    let check = |b: bool| if b { "[x]" } else { "[ ]" };
    let st = match &app.snap.server {
        // §14 allowed: the server state's on-screen word, not a stored state.
        ServerState::Ready(_) => "ready".to_string(),
        ServerState::CommitterDown(..) => {
            format!("{} — the mag waits locally", crate::client::COMMITTER_DOWN)
        }
        ServerState::Offline(..) => "offline — the mag waits locally".to_string(),
        ServerState::NotConfigured => "none configured".into(),
        ServerState::Connecting => "connecting…".into(),
    };
    let host = if tech && !app.snap.server.host().is_empty() {
        format!("  ({})", app.snap.server.host())
    } else {
        String::new()
    };
    format!("{cur}{} Server          {st}{host}", check(app.use_server))
}

/// A field set: its roles, size, state and the action it offers (Clean or Prepare slave).
fn set_row(app: &App, cur: &str, k: usize) -> String {
    let check = |b: bool| if b { "[x]" } else { "[ ]" };
    let s = &app.snap.sets[k];
    let action = if crate::fieldset::clean_allowed(s).is_ok() {
        "  ·  [ c Clean ]"
    } else if s.master.is_some() && s.slave.is_none() && s.mags.is_empty() {
        "  ·  [ o Prepare slave ]"
    } else {
        ""
    };
    format!(
        "{cur}{} USB set         {}  {} {} · {}{action}",
        check(app.use_set.as_deref() == Some(&s.label)),
        s.label,
        s.roles(),
        human(s.set_size),
        set_state(s)
    )
}

/// `● hash  ○ copy  ○ verify  ○ server commit` from the current progress label.
fn pull_stages(stage: &str) -> Line<'static> {
    const STAGES: [(&str, &str); 4] =
        [("hash", "hashing"), ("copy", "copying"), ("verify", "verifying"), ("server commit", "server")];
    let s = stage.to_lowercase();
    let cur = STAGES.iter().position(|(_, k)| s.contains(k));
    let mut spans = vec![Span::raw(" ")];
    for (i, (name, _)) in STAGES.iter().enumerate() {
        let (dot, style) = match cur {
            Some(c) if i < c => ("✓ ", good()),
            Some(c) if i == c => ("● ", warn()),
            _ => ("○ ", dim()),
        };
        spans.push(Span::styled(format!("{dot}{name}"), style));
        spans.push(Span::raw("   "));
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;
    use crate::tui::client::view;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use std::path::PathBuf;

    #[test]
    fn dump_colours_staging_bar_and_clock() {
        use crate::client::staging::DumpStatus;
        let mut s = snapshot();
        s.cards = vec![card("A7SIII_128"), card("RED_256"), card("GENERIC_64")];
        s.dump = vec![
            DumpStatus::Safe { copies: 2 },
            DumpStatus::Dumped { copies: 1, server: false },
            DumpStatus::NotDumped,
        ];
        s.staging_usage = (122_000_000_000, 258_000_000_000);
        s.staging_synced = vec![F1.into()];
        let mut app = App::new(s, Vec::new());
        app.clock = Some(crate::time::days_from_civil(2026, 11, 28) * 86_400 + 12 * 3600);
        press(&mut app, &[ch('i')]);
        let sc = screen(&app, 150, 42, "dump-colours");
        for want in ["● 2 copies · on server", "● dumped · not yet safe", "● not dumped", "122.0 GB used / 258.0 GB free", "1 on server, kept", "No field backup selected: keep the card until the server confirms.  ·  Staging auto-cleans after two backups (can be disabled).", "28/11/2026"] {
            assert!(sc.contains(want), "misses {want:?}\n{sc}");
        }
        assert!(sc.contains("██████"), "space bar\n{sc}");
        // Colours: red, yellow, green dots.
        let mut t = Terminal::new(TestBackend::new(150, 42)).unwrap();
        t.draw(|f| view::draw(f, &app)).unwrap();
        let buf = t.backend().buffer();
        let mut dots = Vec::new();
        for y in 0..42 {
            for x in 0..34 {
                let c = buf.cell((x, y)).unwrap();
                if c.symbol() == "●" {
                    dots.push(c.fg);
                }
            }
        }
        use ratatui::style::Color;
        assert_eq!(dots, vec![Color::Green, Color::Yellow, Color::Red], "{dots:?}");
        app.snap.autoclean = false;
        assert!(screen(&app, 150, 42, "autoclean-off").contains("Staging auto-clean is off."));
        app.snap.autoclean = true;
        app.use_set = Some("X".into()); // a set target: no warning, the full rule
        app.snap.sets = vec![set("X", None)];
        app.snap.drives.truncate(1);
        assert!(screen(&app, 150, 42, "autoclean-note").contains(
            "Staging auto-cleans once two backups exist. Can be disabled. Never cleaned if it is the only copy."
        ));
        assert!(screen(&app, 150, 42, "log-visible").contains("┌ Log"), "the Log fits at 150x42 with four targets");
    }

    #[test]
    fn missing_ffprobe_is_said_on_screen() {
        let mut app = in_ingest_with_card();
        let path = PathBuf::from("/media/op/A7SIII_128");
        let mut p = preview(&path);
        p.ffprobe = false;
        app.set_preview(path, Ok(p));
        let s = screen(&app, 150, 42, "no-ffprobe");
        assert!(
            s.contains("⚠ ffprobe not found: frame rate, resolution, GOP and") && s.contains("set ffprobe: in"),
            "{s}"
        );
        assert!(app.log.iter().any(|l| l.contains("ffprobe not found")));
    }
}
