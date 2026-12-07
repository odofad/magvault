//! Drawing (layouts from docs/mockups/dashboard.md and docs/mockups/ingest.md). Reads the
//! `App` only. Focused pane: double border. Below 120x36 a "resize terminal" message.
//!
//! Plain by default: card label, project, set name, pending / synced / empty, server
//! status, next action. Paths, UUIDs, device nodes and internal codes only with `d`.

mod dashboard;
mod job;
mod jobcard;

use super::app::{set_state, App, Job, Pane, Screen, Stub, TargetRow, FIELDS, MENU};
use super::data::{DriveRow, LogEntry, ServerState};
use crate::client::staging::DumpStatus;
use crate::fieldset::Disk;
use crate::ingest::is_mag_folder;
use crate::tui::widgets::{centered, dim, good, pane, sel, warn};
use crate::util::{human, uuid_ok};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Gauge, Paragraph, Wrap};
use ratatui::Frame;
use std::path::Path;

pub const MIN_W: u16 = 120;
pub const MIN_H: u16 = 36;

// ---- plain wording ----------------------------------------------------------------------

fn mag_day(folder: &str) -> String {
    format!("mag {}-{}-{}", &folder[0..4], &folder[4..6], &folder[6..8])
}

/// Hide technical tokens unless details are on: a mag folder becomes "mag 2026-11-20",
/// a UUID "…", a device node "drive", an absolute path its last part.
pub fn scrub(s: &str, tech: bool) -> String {
    if tech {
        return s.to_string();
    }
    let mut out = Vec::new();
    for tok in s.split(' ') {
        let core = tok.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | ':' | '"' | '\'' | '[' | ']' | '.'));
        let start = tok.find(core).unwrap_or(0);
        let (lead, trail) = (&tok[..start], &tok[start + core.len()..]);
        let plain = if core.is_empty() {
            None
        } else if is_mag_folder(core) {
            Some(mag_day(core))
        } else if uuid_ok(core) {
            Some("…".to_string())
        } else if core.starts_with("/dev/") {
            Some("drive".to_string())
        } else if core.starts_with('/') && core.len() > 1 {
            let base = Path::new(core).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Some(if is_mag_folder(&base) { mag_day(&base) } else { base })
        } else {
            None
        };
        match plain {
            Some(p) => out.push(format!("{lead}{p}{trail}")),
            None => out.push(tok.to_string()),
        }
    }
    out.join(" ")
}

fn server_style(s: &ServerState) -> Style {
    match s {
        ServerState::Ready(_) => good(),
        _ => warn(),
    }
}

fn server_text(s: &ServerState, tech: bool) -> String {
    let dot = match s {
        ServerState::Ready(_) => "●",
        ServerState::CommitterDown(..) => "◐",
        _ => "○",
    };
    let host = s.host();
    if tech && !host.is_empty() {
        format!("{dot} {} · {host}", s.plain())
    } else {
        format!("{dot} {}", s.plain())
    }
}

/// "ST320LM010 · 320.1 GB · NEW_64" (plus the device with details).
pub(in crate::tui::client) fn disk_name(d: &Disk, tech: bool) -> String {
    let model = if d.model.is_empty() { "USB drive".to_string() } else { d.model.clone() };
    let mut s = format!("{model} · {}", human(d.size));
    if !d.label.is_empty() {
        s.push_str(&format!(" · {}", d.label));
    }
    if tech {
        s.push_str(&format!(" · {}", d.path));
        if let Some(m) = d.mounts.first() {
            s.push_str(&format!(" · {}", m.display()));
        }
    }
    s
}

/// A refusal like "/dev/sda has an existing ZFS signature; …" for the screen.
pub(in crate::tui::client) fn refusal(path: &str, why: &str, tech: bool) -> String {
    if tech || path.is_empty() {
        why.to_string()
    } else {
        why.replacen(&format!("{path} "), "this drive ", 1)
    }
}

pub(in crate::tui::client) fn drive_text(d: &DriveRow, tech: bool) -> String {
    match d {
        DriveRow::Disk(c) => match &c.disk {
            Ok(d) => format!("{}  ·  not prepared", disk_name(d, tech)),
            Err(why) => refusal(&c.path, why, tech),
        },
        DriveRow::Folder(p) => {
            let name = if tech { p.display().to_string() } else { card_label(p) };
            format!("{name}  ·  not prepared (a folder, not a drive)")
        }
    }
}

fn card_label(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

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

fn header(f: &mut Frame, area: Rect, title: &str, app: &App) {
    let s = server_text(&app.snap.server, app.show_tech);
    let refreshing = if app.refreshing { "  · refreshing…" } else { "" };
    let left = format!(" MAGVAULT  ·  {title}{refreshing}");
    let pad = (area.width as usize).saturating_sub(left.chars().count() + s.chars().count() + 1);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(left, Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(" ".repeat(pad)),
            Span::styled(s, server_style(&app.snap.server)),
        ])),
        area,
    );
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
    match app.screen {
        Screen::Dashboard => dashboard::draw(f, area, app),
        Screen::Ingest => ingest(f, area, app),
        Screen::JobCard => jobcard::draw(f, area, app),
        Screen::Stub(s) => stub(f, area, app, s),
    }
    match &app.job {
        Some(j) if !j.inline => job::draw(f, area, app, j),
        Some(_) => {}
        None => {
            if let Some(p) = &app.popup {
                super::popups::draw(f, area, app, p);
            }
        }
    }
}

fn stub(f: &mut Frame, area: Rect, app: &App, s: Stub) {
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let (title, text) = match s {
        Stub::Logging => ("Logging", "Logging comes in Phase 3 (PLAN.md roadmap)."),
        Stub::Library => ("Library", "Library comes in Phase 3 (PLAN.md roadmap)."),
        Stub::ServerDashboard => {
            ("Server dashboard", "The server dashboard comes in Phase 2. It will open on the server over SSH (key h).")
        }
        Stub::Settings => ("Settings", "Settings come in Phase 5 (PLAN.md roadmap). Until then: magvault.conf."),
    };
    header(f, head, title, app);
    f.render_widget(Paragraph::new(format!("\n  {text}")).block(pane(title, true)), body);
    f.render_widget(Paragraph::new(" Esc dashboard").style(dim()), foot);
}

// ---- ingest ---------------------------------------------------------------------------------

fn dump_style(d: &DumpStatus) -> Style {
    match d {
        DumpStatus::NotDumped => Style::default().fg(Color::Red),
        DumpStatus::Dumped { .. } | DumpStatus::Matches { .. } => Style::default().fg(Color::Yellow),
        DumpStatus::Safe { .. } => good(),
    }
}

/// Word-wrap `text` to `width` columns, every line starting with `indent`.
pub(in crate::tui::client) fn wrap_indent(text: &str, width: usize, indent: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::from(indent);
    for w in text.split_whitespace() {
        if cur.trim().is_empty() {
            cur.push_str(w);
        } else if cur.chars().count() + 1 + w.chars().count() <= width {
            cur.push(' ');
            cur.push_str(w);
        } else {
            out.push(std::mem::replace(&mut cur, format!("{indent}{w}")));
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// `██████░░░░░░` for a used / total ratio.
fn space_bar(used: u64, free: u64, w: usize) -> String {
    let total = used + free;
    let n = if total == 0 { 0 } else { ((used as f64 / total as f64) * w as f64).round() as usize }.min(w);
    format!("{}{}", "█".repeat(n), "░".repeat(w - n))
}

/// Dump status of the chosen card (None: a typed path, not a detected card).
fn chosen_dump(app: &App) -> Option<&DumpStatus> {
    let src = app.source.as_ref()?;
    let i = app.snap.cards.iter().position(|c| &c.volume.mount == src)?;
    app.snap.dump.get(i)
}

#[expect(clippy::too_many_lines, reason = "rework: wave 5, split it (rulebook §18)")]
fn ingest(f: &mut Frame, area: Rect, app: &App) {
    let tech = app.show_tech;
    let st = app.snap.display;
    let targets = app.targets();
    // The top row needs 23 lines (System time 3 + Project 7 + Details 13); Targets get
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
    let [clock, proj, details] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(8), Constraint::Fill(1)]).areas(right);
    let right_in = right_w.saturating_sub(2) as usize;
    let card_in = cardp.width.saturating_sub(2) as usize;
    let locked = app.job.as_ref().is_some_and(|j| j.inline);

    // 1 Detected: each card with its dump status (red / yellow / green).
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

    // 2 Card: a summary, no file list (PLAN.md "Time display").
    let mut l = vec![Line::raw("")];
    let check = app.req_check();
    let req = app.requirements();
    match (&app.source, &app.preview) {
        (None, _) => l.push(Line::styled(" pick a card in 1 Detected", dim())),
        (Some(s), None) => l.push(Line::raw(format!(" {}  · reading the card…", card_label(s)))),
        (Some(_), Some(Err(e))) => l.push(Line::styled(format!(" cannot ingest: {}", scrub(e, tech)), warn())),
        (Some(s), Some(Ok(p))) => {
            let sm = &p.summary;
            let name = app
                .snap
                .cards
                .iter()
                .find(|c| &c.volume.mount == s)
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
                None if !app.snap.cards.iter().any(|c| &c.volume.mount == s) => {
                    l.push(Line::styled(" Dump status  not checked (typed path)", dim()))
                }
                None => {}
            }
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
            for w in wrap_indent("One frame rate and one resolution for the whole card. Shows \"mixed\" when clips differ. No file list.", card_in, " ") {
                l.push(Line::styled(w, dim()));
            }
        }
    }
    f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }).block(pane("2 Card", app.pane == Pane::Card)), cardp);

    // System time (wall clock).
    f.render_widget(Paragraph::new(format!(" {}", st.now_line(app.now()))).block(pane("System time", false)), clock);

    // 3 Project: name, requirements, the warning.
    let chosen = match &app.project {
        Some(k) if tech => format!("{}  ({})", k.label(), k.id),
        Some(k) => k.label(),
        None => "(pick one)".into(),
    };
    let mut l = vec![Line::raw(format!("{}Project    {chosen}  ▾", sel(app.pane == Pane::Project)))];
    if let Some(k) = &app.project {
        l.push(Line::raw(format!("  Requires   {}", req.display())));
        if k.kind == crate::ingest::Kind::Temp {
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

    // 4 Details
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
    let vals = [cam, d.format.clone(), d.gamma.clone(), d.gamut.clone(), shoot, notes, model];
    let names = ["Camera", "Format", "Gamma", "Gamut", "Shoot day", "Notes", "Model"];
    let mut l = Vec::new();
    for i in 0..FIELDS.len() {
        let v = if vals[i].is_empty() { "-".to_string() } else { vals[i].clone() };
        let dd = if i < 4 { "  ▾" } else { "" };
        l.push(Line::raw(format!("{}{:<10} {v}{dd}", sel(app.pane == Pane::Details && i == app.detail_sel), names[i])));
    }
    let missing = app.missing();
    let has = |what: &str| !missing.iter().any(|m| m.contains(what));
    let tick = |ok: bool| if ok { "✓" } else { "✗" };
    let target_ok = app.route().is_ok() && !missing.iter().any(|m| m.contains("server ready"));
    l.push(Line::raw(if locked { " Inputs locked until verified" } else { " Confirm before pull" }));
    let line1 = format!(" {} camera  {} gamma/gamut", tick(has("camera")), tick(app.camera().is_some()));
    let line2 =
        format!(" {} project  {} shoot day  {} target", tick(has("project")), tick(has("shoot day")), tick(target_ok));
    let style = if missing.is_empty() { good() } else { Style::default() };
    l.push(Line::styled(line1, style));
    l.push(Line::styled(line2, style));
    f.render_widget(Paragraph::new(l).block(pane("4 Details", app.pane == Pane::Details)), details);

    // Ingest bar: PULL and the route, or the running pull (x ABORT, progress, stages).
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
                        " [ p  PULL ]  {dest}{server}  · originals + magcard.txt + ascmhl/ · SHA-256 verified"
                    )),
                    Line::styled(format!(" Next: {}", ingest_next(app)), Style::default().add_modifier(Modifier::BOLD)),
                ])
                .block(pane("Ingest", false)),
                bar,
            );
        }
    }

    // 5 Targets
    let mut l = Vec::new();
    let first =
        if app.pane == Pane::Targets { app.target_sel.saturating_sub(target_rows.saturating_sub(1)) } else { 0 };
    for (i, t) in targets.iter().enumerate().skip(first).take(target_rows) {
        let cur = sel(app.pane == Pane::Targets && i == app.target_sel);
        let check = |b: bool| if b { "[x]" } else { "[ ]" };
        let line = match t {
            TargetRow::Staging => {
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
            TargetRow::Server => {
                let st = match &app.snap.server {
                    // §14 allowed: the server state's on-screen word, not a stored state.
                    ServerState::Ready(_) => "ready".to_string(),
                    ServerState::CommitterDown(..) => {
                        format!("{} — the mag waits locally", crate::client::COMMITTER_DOWN)
                    }
                    ServerState::Offline(..) => "offline — the mag waits locally".to_string(),
                    ServerState::NotConfigured => "none configured".into(),
                };
                let host = if tech && !app.snap.server.host().is_empty() {
                    format!("  ({})", app.snap.server.host())
                } else {
                    String::new()
                };
                format!("{cur}{} Server          {st}{host}", check(app.use_server))
            }
            TargetRow::Set(k) => {
                let s = &app.snap.sets[*k];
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
            TargetRow::Drive(k) => match &app.snap.drives[*k] {
                DriveRow::Disk(c) if c.disk.is_ok() => {
                    format!("{cur}[ ] USB drive       {}  ·  [ o Prepare ]", drive_text(&app.snap.drives[*k], tech))
                }
                other => format!("{cur}[ ] USB drive       {}", drive_text(other, tech)),
            },
        };
        l.push(Line::raw(line));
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

    if log_h > 0 {
        let n = (log_h as usize).saturating_sub(2);
        let lines: Vec<Line> =
            app.log.iter().rev().take(n).rev().map(|s| Line::raw(format!(" {}", scrub(s, tech)))).collect();
        f.render_widget(Paragraph::new(lines).block(pane("Log", false)), logp);
    }
    let keys = if locked {
        " x abort ingest  ·  d details  ·  inputs locked until verified  ·  Esc blocked while copying"
    } else {
        " ←→ pane · ↑↓ item · Enter pick · n new temp project · r rescan · p PULL · o prepare · c clean · F1 help · Esc dashboard"
    };
    f.render_widget(Paragraph::new(keys).style(dim()), foot);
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
