//! The Ingest screen: detected cards (with their dump status), the chosen card, project,
//! details and targets, the route and its warnings, staging space, the inline pull and, under
//! the header, the next action.

use super::*;
use crate::client::client_ingest::Via;
use crate::tui::client::data::Preview;
use crate::tui::look;
use crate::tui::widgets::{bad, bold, dim, good, key_words, look_mark, needs_look, needs_look_rows, next_keys, sel};

/// The one thing to do next, for Ingest.
fn ingest_next(app: &App) -> String {
    let m = app.missing();
    if m.is_empty() {
        "Ready: press p to pull.".into()
    } else if app.source.is_none() {
        "pick a card (Enter).".into()
    } else if m.iter().any(|x| x == "project") {
        "pick a project (Enter in Project), or n for a new one.".into()
    } else if m.iter().any(|x| x == "camera") {
        "pick the camera in Details.".into()
    } else {
        format!("still needed: {}.", m.join(", "))
    }
}

/// A card's dump status as a mark in its colour: the words after it say the same.
fn dump_mark(d: &DumpStatus) -> Span<'static> {
    let (mark, style) = match d {
        DumpStatus::NotDumped => (look::NOT_YET, bad()),
        DumpStatus::Dumped | DumpStatus::Matches { .. } => (look::LOOK, look_mark()),
        DumpStatus::Safe { .. } => (look::DONE, good()),
    };
    Span::styled(format!("{mark} "), style)
}

/// Dump status of the chosen card (None: not read yet).
fn chosen_dump(app: &App) -> Option<&DumpStatus> {
    app.chosen_dump()
}

pub(super) fn draw(f: &mut Frame, area: Rect, app: &App) {
    let tech = app.show_tech;
    let targets = app.targets();
    let locked = app.locked();
    // The top row needs 20 lines (Project 7 + Details 13); Targets get what is left (they
    // scroll). The Log is the progress of a pull: shown while one runs, when there is room.
    // A pull has two lines in the bar, and the next card's own under them once it may go in.
    let put_off = app.put_off();
    let bar_h: u16 = if locked { 4 + u16::from(put_off.is_some()) } else { 3 + 2 * u16::from(app.sending().is_some()) };
    let avail = area.height.saturating_sub(3 + bar_h.max(3)) as usize;
    let log_h: u16 = if locked && avail >= 20 + 3 + 4 + 6 { 6 } else { 0 };
    let notes = set_notes(app, area.width.saturating_sub(2) as usize);
    let target_rows = targets.len().min(8).min(avail.saturating_sub(20 + 3 + notes.len() + log_h as usize)).max(2);
    let target_h = (target_rows + notes.len()) as u16 + 3;
    let [head, next, mid, bar, tgt, logp, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(bar_h),
        Constraint::Length(target_h),
        Constraint::Length(log_h),
        Constraint::Length(1),
    ])
    .areas(area);
    header(f, head, "Ingest", app);
    let (det_w, right_w) = if area.width >= 150 { (34, 52) } else { (30, 40) };
    let [det, cardp, right] =
        Layout::horizontal([Constraint::Length(det_w), Constraint::Fill(1), Constraint::Length(right_w)]).areas(mid);
    let [proj, details_area] = Layout::vertical([Constraint::Length(7), Constraint::Fill(1)]).areas(right);
    let right_in = right_w.saturating_sub(2) as usize;
    let card_in = cardp.width.saturating_sub(2) as usize;

    detected_pane(f, det, app, det_w);
    card_pane(f, cardp, app, card_in);

    f.render_widget(Paragraph::new(format!(" Next: {}", what_next(app))).style(bold()), next);
    project_pane(f, proj, app, right_in);
    details_pane(f, details_area, app);
    pull_bar(f, bar, app);
    targets_pane(f, tgt, app, (&targets, target_rows), notes);

    if log_h > 0 {
        let n = (log_h as usize).saturating_sub(2);
        let lines: Vec<Line> =
            app.log.iter().rev().take(n).rev().map(|s| Line::raw(format!(" {}", scrub(s, tech)))).collect();
        f.render_widget(Paragraph::new(lines).block(pane("Log", false)), logp);
    }
    let keys = if locked {
        let until =
            if app.job.as_ref().is_some_and(|j| j.direct) { "the mag is on the server" } else { "the copy is checked" };
        format!(" x abort ingest · F1 all keys · the rest waits until {until}")
    } else {
        let pull = if app.source.is_some() { "p pull" } else { "" };
        next_keys(&[pull, "Enter pick", "←→ pane", "n new project"], "Esc dashboard")
    };
    show_keys(f, foot, &keys);
}

/// What the person can do now, or why nothing else can be done.
fn what_next(app: &App) -> String {
    match &app.job {
        Some(j) if app.locked() => j.why_locked(),
        _ if app.sending().is_some() && app.source.is_none() => {
            "You can take in the next card. This mag is sent after it.".into()
        }
        _ => ingest_next(app),
    }
}

/// Detected: each card with its dump status (red / yellow / green).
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
            (Some(p), _) => l.push(needs_look(format!("  ✖ {}", scrub(p, tech)))),
            (None, Some(d)) => {
                l.push(Line::from(vec![Span::raw("  "), dump_mark(d), Span::raw(format!("{}{chosen}", d.short()))]))
            }
            (None, None) => l.push(Line::raw(format!("  ready{chosen}"))),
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
            l.push(Line::raw(format!("  {} · selected", if tech { s.display().to_string() } else { card_label(s) })));
        }
    }
    let used = l.len() as u16 + 2;
    for _ in used..det.height.saturating_sub(1) {
        l.push(Line::raw(""));
    }
    f.render_widget(Paragraph::new(l).block(pane("Detected", app.pane == Pane::Detected)), det);
}

/// Card: a summary, no file list (PLAN.md "Time display").
fn card_pane(f: &mut Frame, cardp: Rect, app: &App, card_in: usize) {
    let tech = app.show_tech;
    let mut l = vec![Line::raw("")];
    match (&app.source, &app.preview) {
        (None, _) => l.push(Line::styled(" pick a card (Enter)", dim())),
        (Some(s), None) => l.push(Line::raw(format!(" {}  · reading the card…", card_label(s)))),
        (Some(_), Some(Err(e))) => l.push(needs_look(format!(" cannot ingest: {}", scrub(e, tech)))),
        (Some(s), Some(Ok(p))) => {
            l.extend(summary_lines(app, s, p));
            l.extend(dump_lines(app, s, card_in));
            l.extend(notes_lines(p, card_in));
        }
    }
    f.render_widget(Paragraph::new(l).wrap(Wrap { trim: false }).block(pane("Card", app.pane == Pane::Card)), cardp);
}

/// The card's summary: name and size, shoot date, clips, total size, and frame rate,
/// resolution and GOP against the project's requirements.
fn summary_lines(app: &App, s: &Path, p: &Preview) -> Vec<Line<'static>> {
    let tech = app.show_tech;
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
    let shoot = sm.shoot_range().unwrap_or_else(|| "unknown".into());
    l.push(Line::raw(format!(" Shoot date   {shoot}")));
    l.push(Line::raw(format!(" Holds        {}", sm.media())));
    l.push(Line::raw(format!(" Total size   {}", human(sm.bytes))));
    if sm.only_photos() {
        l.push(Line::raw(""));
        return l;
    }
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
            Line::from(vec![
                Span::raw(format!(" {label:<12} {v}")),
                Span::styled(format!("  {}", look::LOOK), look_mark()),
                Span::raw(extra.trim_start().replacen('(', " (", 1)),
            ])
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
            l.push(Line::from(vec![Span::raw(" Dump status  "), dump_mark(d), Span::raw(d.text())]));
            let which = if tech { format!("mag {folder}") } else { "a mag".to_string() };
            for w in wrap_indent(&format!("The files match {which} ingested here from another volume (an image or copy of this card). This card itself was not dumped here."), card_in, "              ") {
                l.push(Line::styled(w, dim()));
            }
        }
        Some(d) => {
            l.push(Line::from(vec![Span::raw(" Dump status  "), dump_mark(d), Span::raw(d.text())]));
            if *d == DumpStatus::Dumped {
                let why = "Its mag is not on the server yet, nor on both field drives.";
                l.extend(wrap_indent(why, card_in, "              ").into_iter().map(|w| Line::styled(w, dim())));
            }
        }
        None if !app.snap.cards.iter().any(|c| c.volume.mount == s) => {
            l.push(Line::styled(" Dump status  being checked", dim()))
        }
        None => {}
    }
    l
}

/// What the card's reading could not do (a tool is missing), more than one camera, and the rule.
fn notes_lines(p: &Preview, card_in: usize) -> Vec<Line<'static>> {
    let mut l = Vec::new();
    for missing in &p.missing {
        l.push(Line::raw(""));
        l.extend(needs_look_rows(format!(" {missing}"), card_in));
    }
    if !p.mixed.is_empty() {
        l.push(Line::raw(""));
        let cameras = p.mixed.join(", ");
        let why = format!(" More than one camera on this card: {cameras}. One mag is one camera; Pull asks first.");
        l.extend(needs_look_rows(why, card_in));
    }
    if p.summary.only_photos() {
        return l;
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

/// Project: name, requirements, the warning.
fn project_pane(f: &mut Frame, proj: Rect, app: &App, right_in: usize) {
    let tech = app.show_tech;
    let check = app.req_check();
    let req = app.requirements();
    let chosen = match &app.project {
        Some(k) if tech => format!("{}  ({})", crate::tui::projects::on_screen(&k.id, &k.name), k.id),
        Some(k) => crate::tui::projects::on_screen(&k.id, &k.name),
        None => "(pick one)".into(),
    };
    let mut l = vec![Line::raw(format!("{}Project    {chosen}  ▾", sel(app.pane == Pane::Project)))];
    if let Some(k) = &app.project {
        let card = app.card().and_then(|c| c.rate());
        let asks = match card.filter(|_| req.fps.is_none() && k.kind != crate::projects::Kind::Unassigned) {
            Some(fps) => format!("Frame rate {}", crate::tui::forms::from_card(fps)),
            None => format!("Requires   {}", crate::tui::forms::asks(&req, k.kind)),
        };
        l.extend(wrap_indent(&asks, right_in, "  ").into_iter().map(Line::raw));
        if k.kind == crate::projects::Kind::Temp {
            let state = match k.lock {
                crate::client::temps::Lock::Free => "  made here · e edit · x delete",
                crate::client::temps::Lock::Pending(_) => "  made here · locked (mags assigned)",
                _ => "  from the field, waiting for a producer",
            };
            l.push(Line::styled(state, dim()));
        }
    }
    match &check {
        Some(c) if !c.ok() => {
            l.extend(needs_look_rows(format!("  {}", crate::cardinfo::WARNING), right_in));
            for w in wrap_indent("Not a hard stop. Logged to the project.", right_in, "  ") {
                l.push(Line::raw(w));
            }
        }
        Some(c) if !c.unchecked.is_empty() => {
            l.push(Line::styled(format!("  not checked: {}", c.unchecked.join(", ")), dim()))
        }
        Some(_) => l.push(Line::styled("  ✓ card meets the requirements", good())),
        None if app.project.is_none() && !app.locked() => {
            for w in wrap_indent("its frame rate and size are checked against the card", right_in, "  ") {
                l.push(Line::styled(w, dim()));
            }
        }
        None => {}
    }
    f.render_widget(Paragraph::new(l).block(pane("Project", app.pane == Pane::Project)), proj);
}

/// The rows of Details: what a person can set, and the facts under the camera.
fn detail_rows(app: &App, width: usize) -> Vec<Line<'static>> {
    let tech = app.show_tech;
    let d = &app.details;
    let cam = app.camera().map(|c| c.name.clone()).unwrap_or_else(|| "(pick one)".into());
    let shoot = if d.shoot_date.is_empty() {
        "(pick one)".to_string()
    } else {
        format!("{}  {}", crate::time::day_text(&d.shoot_date), if d.shoot_edited { "given" } else { "guessed" })
    };
    let notes = if d.notes.is_empty() { "(optional)".to_string() } else { d.notes.clone() };
    let model = match (&d.model, &d.model_hint) {
        (Some(m), _) => format!("{m}  (yours)"),
        (None, Some(h)) if tech => h.clone(),
        (None, Some(h)) => format!("{} (from card)", h.split(" (").next().unwrap_or(h)),
        (None, None) => "(not on the card)".to_string(),
    };
    let new = if d.new_place { " (new)" } else { "" };
    let location = d.location.as_ref().map_or_else(|| "(pick one)".into(), |l| format!("{l}{new}"));
    let operator = match app.snap.lists.people.iter().find(|p| Some(&p.id) == d.operator.as_ref()) {
        Some(p) => p.name.clone(),
        None => "(not set)".into(),
    };
    let fields = app.fields();
    let mut l = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        use crate::tui::client::app::Field as F;
        let (name, v) = match f {
            F::Camera | F::Project => ("Camera", &cam),
            F::Format => ("Format", &d.format),
            F::Gamma => ("Gamma", &d.gamma),
            F::Gamut => ("Gamut", &d.gamut),
            F::ShootDate => ("Shoot day", &shoot),
            F::Notes => ("Notes", &notes),
            F::Model => ("Model", &model),
            F::Location => ("Place", &location),
            F::Operator => (if d.photos { "Photographer" } else { "Operator" }, &operator),
        };
        // A picker opens on these; the others are typed.
        let picked = !matches!(f, F::ShootDate | F::Notes | F::Model);
        let cursor = sel(app.pane == Pane::Details && i == app.detail_sel.min(fields.len() - 1));
        let v = if v.is_empty() { "-" } else { v };
        let wide = if d.photos { 12 } else { 10 };
        let mut line = Line::raw(format!("{cursor}{name:<wide$} {v}{}", if picked { "  ▾" } else { "" }));
        if d.is_guess(*f) {
            line.spans.push(Span::styled(format!("  {}", look::LOOK), look_mark()));
            line.spans.push(Span::styled(" a guess", dim()));
        }
        l.push(line);
        if *f == F::Camera && !d.facts().is_empty() {
            l.extend(wrap_indent(&d.facts(), width, "     ").into_iter().map(|w| Line::styled(w, dim())));
        }
    }
    l
}

/// Details: its rows, and a tick for each thing a pull needs.
fn details_pane(f: &mut Frame, details: Rect, app: &App) {
    let locked = app.locked();
    let mut l = detail_rows(app, usize::from(details.width.saturating_sub(2)));
    let missing = app.missing();
    let has = |what: &str| !missing.iter().any(|m| m.contains(what));
    let tick = |ok: bool| if ok { "✓" } else { "✖" };
    let target_ok = app.route().is_ok();
    let line1 = format!(" {} camera  {} place", tick(has("camera")), tick(has("place")));
    let line2 =
        format!(" {} project  {} shoot day  {} target", tick(has("project")), tick(has("shoot day")), tick(target_ok));
    let style = if missing.is_empty() { good() } else { Style::default() };
    // Locked during a pull: the ticks of the inputs give way to the lock.
    l.push(if locked { Line::raw(" Inputs locked until verified") } else { Line::styled(line1, style) });
    l.push(Line::styled(line2, style));
    f.render_widget(Paragraph::new(l).block(pane("Details", app.pane == Pane::Details)), details);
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

/// Ingest bar: `p` and the route; the running pull (progress, stages); or both, once the
/// pull only sends.
fn pull_bar(f: &mut Frame, bar: Rect, app: &App) {
    let pull =
        with_key(" p pull", format!("   {}  · every file checked · folder {}", app.route_text(), folder_preview(app)));
    let Some(j) = app.job.as_ref().filter(|j| j.inline) else {
        f.render_widget(Paragraph::new(pull).block(pane("Ingest", false)), bar);
        return;
    };
    let block = pane(if j.quiet { "Ingest" } else { "Ingesting" }, !j.quiet);
    let inner = block.inner(bar);
    f.render_widget(block, bar);
    let [top, stages, next] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Fill(1)]).areas(inner);
    let doing = j.doing();
    let [says, gauge] =
        Layout::horizontal([Constraint::Length(doing.chars().count() as u16 + 3), Constraint::Fill(1)]).areas(top);
    f.render_widget(Paragraph::new(format!(" {doing}")).style(dim()), says);
    if j.total > 0 {
        f.render_widget(super::job::progress_of(j, gauge), gauge);
    }
    f.render_widget(Paragraph::new(j.row()), stages);
    let below = app.put_off().map_or(pull, |p| Line::styled(format!(" {p}"), dim()));
    f.render_widget(Paragraph::new(below), next);
}

/// Why a connected field set takes no mag from here, or is not read yet, under the rows.
fn set_notes(app: &App, width: usize) -> Vec<Line<'static>> {
    let lines = app.set_notes().into_iter().flat_map(|n| wrap_indent(&n, width, "    "));
    lines.map(Line::raw).collect()
}

/// Targets
fn targets_pane(
    f: &mut Frame,
    tgt: Rect,
    app: &App,
    (targets, target_rows): (&[TargetRow], usize),
    notes: Vec<Line<'static>>,
) {
    let mut l = Vec::new();
    let first =
        if app.pane == Pane::Targets { app.target_sel.saturating_sub(target_rows.saturating_sub(1)) } else { 0 };
    for (i, t) in targets.iter().enumerate().skip(first).take(target_rows) {
        let cur = sel(app.pane == Pane::Targets && i == app.target_sel);
        l.push(target_line(app, cur, t));
    }
    l.extend(notes);
    // One footer line: what the card is still needed for, and the staging rule.
    let rule = "Staging is cleaned once two backups exist, never when it is the only copy.";
    let width = tgt.width.saturating_sub(2) as usize;
    match app.target_warning() {
        Some(w) => {
            let room = w.chars().count() + 8 + rule.chars().count() <= width;
            let mut spans = needs_look(format!(" {w}")).spans;
            spans.extend(room.then(|| Span::styled(format!("  ·  {rule}"), dim())));
            l.push(Line::from(spans));
        }
        None => l.push(Line::styled(format!("    {rule}"), dim())),
    }
    let hidden = targets.len().saturating_sub(first + target_rows);
    let title = if hidden > 0 { format!("Targets · {hidden} more below (↓)") } else { "Targets".to_string() };
    f.render_widget(Paragraph::new(l).block(pane(&title, app.pane == Pane::Targets)), tgt);
}

/// One row of Targets: the cursor, whether the mag goes there, and what the target is.
fn target_line(app: &App, cur: &str, t: &TargetRow) -> Line<'static> {
    let tech = app.show_tech;
    match t {
        TargetRow::Staging => Line::raw(staging_row(app, cur)),
        TargetRow::Server => Line::raw(server_row(app, cur)),
        TargetRow::Set(k) => set_row(app, cur, *k),
        TargetRow::Drive(k) => match &app.snap.drives[*k] {
            DriveRow::Disk(c) if c.disk.is_ok() => {
                let row = format!("{cur}  USB drive       {}", drive_text(&app.snap.drives[*k], tech));
                key_after(row, "o Prepare")
            }
            other => Line::raw(format!("{cur}  USB drive       {}", drive_text(other, tech))),
        },
    }
}

/// The mark of a target: the mag does not go to it, or it does.
const GOES: [&str; 2] = [" ", "→"];

/// Local staging: its space, what it holds for the server, its path with `d`.
fn staging_row(app: &App, cur: &str) -> String {
    let tech = app.show_tech;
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
        GOES[usize::from(app.route().is_ok_and(|(v, _)| v == Via::Staging))],
        space_bar(used, free, 20),
        human(used),
        human(free)
    )
}

/// The server: its state in plain words (never "reachable" when it does not commit).
fn server_row(app: &App, cur: &str) -> String {
    let tech = app.show_tech;
    let st = match &app.snap.server {
        // §14 allowed: the server state's on-screen word, not a stored state.
        ServerState::Ready(_) => "ready".to_string(),
        ServerState::CommitterDown(..) => "not taking mags right now: the mag waits here".to_string(),
        ServerState::NoAccess(_) => "no access: the mag waits here".to_string(),
        ServerState::Offline(..) => "offline: the mag waits here".to_string(),
        ServerState::NotConfigured => "none configured".into(),
        ServerState::Connecting => "connecting…".into(),
    };
    let host = if tech && !app.snap.server.host().is_empty() {
        format!("  ({})", app.snap.server.host())
    } else {
        String::new()
    };
    format!("{cur}{} Server          {st}{host}", GOES[usize::from(app.snap.server != ServerState::NotConfigured)])
}

/// A field set: its roles, size, state and the action it offers (Clean or Prepare slave).
fn set_row(app: &App, cur: &str, k: usize) -> Line<'static> {
    let s = &app.snap.sets[k];
    let used = app.set_now().is_some_and(|n| n.label == s.label);
    let action = if s.not_read().is_some() {
        "Enter Open it for every login"
    } else if crate::fieldset::clean_allowed(s).is_ok() {
        "c Clean"
    } else if s.master.is_some() && s.slave.is_none() && s.mags.is_empty() {
        "o Prepare second drive"
    } else if !used && !s.access.other_login && s.status == crate::fieldset::SetStatus::Valid {
        "Enter copy here instead"
    } else {
        ""
    };
    // The size is in the list, which may be closed.
    let size = if s.set_size > 0 { format!(" {}", human(s.set_size)) } else { String::new() };
    let goes = GOES[usize::from(used)];
    let row = format!("{cur}{goes} USB set         {}  {}{size} · {}", s.label, s.roles(), set_state(s));
    key_after(row, action)
}

/// `text`, then the key it offers, as on the foot line.
fn key_after(text: String, key: &str) -> Line<'static> {
    let mut l = Line::raw(text);
    if !key.is_empty() {
        l.push_span(Span::raw("   "));
        l.spans.extend(key_words(key).spans);
    }
    l
}

/// A key, then what it would do now.
fn with_key(key: &str, text: String) -> Line<'static> {
    let mut l = key_words(key);
    l.push_span(Span::raw(text));
    l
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
        s.dump = vec![DumpStatus::Safe { server: true }, DumpStatus::Dumped, DumpStatus::NotDumped];
        s.staging_usage = (122_000_000_000, 258_000_000_000);
        s.staging_synced = vec![F1.into()];
        let mut app = App::new(s, Vec::new());
        app.clock = Some(crate::time::days_from_civil(2026, 11, 28) * 86_400 + 12 * 3600);
        press(&mut app, &[ch('i')]);
        let sc = screen(&app, 150, 42, "dump-colours");
        for want in [
            "✓ safe to format",
            "! dumped · keep the card",
            "○ not dumped",
            "122.0 GB used / 258.0 GB free",
            "1 on server, kept",
            "No field backup: keep the card until the server confirms.  ·  Staging is cleaned once two backups exist",
            "28 Nov 2026",
        ] {
            assert!(sc.contains(want), "misses {want:?}\n{sc}");
        }
        assert!(sc.contains("━━━━━━"), "space bar\n{sc}");
        // Colours: red, yellow, green dots.
        let mut t = Terminal::new(TestBackend::new(150, 42)).unwrap();
        t.draw(|f| view::draw(f, &app)).unwrap();
        let buf = t.backend().buffer();
        let mut dots = Vec::new();
        for y in 0..42 {
            for x in 0..34 {
                let c = buf.cell((x, y)).unwrap();
                if ["✓", "!", "○"].contains(&c.symbol()) && c.fg != ratatui::style::Color::Reset {
                    dots.push(c.fg);
                }
            }
        }
        assert_eq!(dots[..3], [good(), look_mark(), bad()].map(|s| s.fg.unwrap()), "{dots:?}");
        app.snap.sets = vec![set("X", None)];
        app.snap.drives.truncate(1);
        let sc = screen(&app, 150, 42, "autoclean-note");
        assert!(sc.contains("Staging is cleaned once two backups exist") && !sc.contains("! No"), "{sc}");
        assert!(sc.contains("→ USB set         X") && !sc.contains("╭─ Log"), "{sc}");
        app.start_pull("Pull X", Via::Staging);
        assert!(screen(&app, 150, 42, "log-visible").contains("╭─ Log"), "the progress of a pull");
    }

    #[test]
    fn missing_ffprobe_is_said_on_screen() {
        let mut app = in_ingest_with_card();
        let path = PathBuf::from("/media/op/A7SIII_128");
        let mut p = preview(&path);
        p.missing = vec![crate::probe::FFPROBE_MISSING];
        app.set_preview(path, Ok(p));
        let s = screen(&app, 150, 42, "no-ffprobe");
        assert!(s.contains("! ffprobe not found") && s.contains("sudo apt install ffmpeg"), "{s}");
        assert!(app.log.iter().any(|l| l.contains("ffprobe not found")));
    }
}
