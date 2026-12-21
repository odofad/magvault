//! Drawing the Project manager: the projects by group with the selected one's details and
//! log, and the create / edit form.

use super::super::view::Panel;
use super::super::view::{footer, header};
use super::super::*;
use crate::tui::forms::ReqField;

fn group(p: &Project) -> &'static str {
    match (p.open, p.kind) {
        (true, Kind::Real) => "Open real projects",
        (true, Kind::Temp) => "Temp projects (T): waiting for a producer",
        (true, Kind::Unassigned) => "Unassigned: mags not sorted into a project yet",
        (false, _) => "Closed",
    }
}

pub(in crate::tui::server) fn project_screen(f: &mut Frame, area: Rect, app: &App) {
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
        l.push(Line::raw(project_line(p, mark, list.width.saturating_sub(2) as usize)));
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
            (Kind::Temp, true) => "temp (T) · open · waiting to be merged or approved",
            (Kind::Temp, false) => "temp (T) · closed",
            (Kind::Unassigned, _) => "Unassigned · mags not sorted into a project yet",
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
            // A merged temp was merged, not approved.
            d.push(Line::raw(match p.merged_into.as_str() {
                "" => format!("  Approved   {} by {}", p.approved_at, p.approved_by),
                into => format!("  Merged     {} into {into} by {}", p.approved_at, p.approved_by),
            }));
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
            (_, Kind::Unassigned) => &["  fixed: never renamed, closed, approved or merged"],
            (false, _) => &["  c reopen"],
        };
        for a in actions {
            d.push(Line::styled(*a, dim()));
        }
        d.push(Line::raw(""));
        // The log before the mags, newest first: a long mag list never hides today's lines.
        let log = Log {
            lines: app.data.logs.get(&p.id).map_or(&[], Vec::as_slice),
            total: app.data.log_totals.get(&p.id).copied().unwrap_or(0),
            project: &p.name,
        };
        log_part(&mut d, &log, detail.width);
        d.push(Line::raw(""));
        // The mags get the rows left; the rest are counted, never drawn below the pane.
        let room = (detail.height as usize).saturating_sub(2 + d.len());
        mag_lines(&mut d, app.data.project_mags.get(&p.id).map_or(&[], Vec::as_slice), detail.width, room);
    }
    f.render_widget(Paragraph::new(d).wrap(Wrap { trim: false }).block(pane("Details", false)), detail);
}

/// A project's log for the pane: its latest lines, how many it has in all, its name.
struct Log<'a> {
    lines: &'a [LogLine],
    total: usize,
    project: &'a str,
}

/// How many log lines the pane shows: 4 when it is wide, 2 when narrow (a line wraps over
/// several rows there), so the mags below stay in sight.
fn log_shown(width: u16) -> usize {
    if width >= 90 {
        4
    } else {
        2
    }
}

/// The project's latest log lines, newest first; a long line wraps under its own start.
/// The rest are counted (all of the project's lines) and left to `magvault projects show`.
fn log_part(d: &mut Vec<Line<'static>>, log: &Log, width: u16) {
    d.push(Line::styled("  Project log (latest first)", Style::default().add_modifier(Modifier::BOLD)));
    if log.lines.is_empty() {
        d.push(Line::styled("  (nothing logged)", dim()));
    }
    let inner = (width as usize).saturating_sub(2);
    let shown = log_shown(width).min(log.lines.len());
    for LogLine { at, level, message: msg } in log.lines.iter().rev().take(shown) {
        let st = if level == crate::log::Level::Warn.as_str() { warn() } else { Style::default() };
        let line = Line::styled(format!("  {}  {level:<4}  {msg}", at.get(..16).unwrap_or(at)), st);
        d.extend(crate::tui::widgets::wrap_line(&line, inner));
    }
    let more = log.total.max(log.lines.len()).saturating_sub(shown);
    if more > 0 {
        let name = crate::util::shell_word(log.project);
        d.push(Line::styled(format!("  … {more} older line(s): magvault projects show {name} --all"), dim()));
    }
}

/// The selected project's mags, read only (PLAN.md D6): name, camera, frame rate, shoot
/// day, logged count. Sorting them into projects is the Library's.
fn mag_lines(d: &mut Vec<Line<'static>>, mags: &[super::super::app::ProjectMagRow], width: u16, room: usize) {
    let bold = Style::default().add_modifier(Modifier::BOLD);
    d.push(Line::styled(format!("  Mags ({})", mags.len()), bold));
    if mags.is_empty() {
        d.push(Line::styled("  (none)", dim()));
        return;
    }
    // Inside the borders (2): indent 2, the name, gap 2, camera 10, frame rate 12, day 12,
    // logged count 7 and the state 6 (`  cold`): the name gets the rest. Each column is cut
    // to leave a space before the next.
    let name_w = (width as usize).saturating_sub(2 + 2 + 2 + 10 + 12 + 12 + 7 + 6).clamp(16, 40);
    // The header took a row; a list longer than the rest ends with how many are left out.
    let fit = if mags.len() < room { mags.len() } else { room.saturating_sub(2) };
    for m in &mags[..fit] {
        let logged = format!("{}/{}", m.logged, m.clips);
        let text = format!(
            "  {:<name_w$}  {:<10}{:<12}{:<12}{logged}",
            crate::util::cut_name(&m.name, name_w),
            crate::tui::widgets::cut(&m.camera, 9),
            crate::tui::widgets::cut(&m.fps, 11),
            m.shoot_date
        );
        if m.state.is_empty() {
            d.push(Line::raw(text));
        } else {
            d.push(Line::styled(format!("{text}  {}", m.state), dim()));
        }
    }
    if fit < mags.len() {
        d.push(Line::styled(format!("  … {} more: the Library, or magvault mags --project", mags.len() - fit), dim()));
    }
}

/// A project in the list, fitted to `width`: the name and the mag count (`0 mag(s)` too)
/// always; then as many whole requirement items as fit (the details pane has them all),
/// never one cut in the middle.
fn project_line(p: &Project, mark: &str, width: usize) -> String {
    let head = format!(" {mark}{}  · {} mag(s)", p.label(), p.mags);
    let req = p.requirements.display();
    let items: Vec<&str> = req.split(" · ").collect();
    for n in (1..=items.len()).rev() {
        let more = if n < items.len() { " …" } else { "" };
        let line = format!("{head}  · requires {}{more}", items[..n].join(" · "));
        if line.chars().count() <= width {
            return line;
        }
    }
    head
}

/// The project form: create, edit or approve.
pub(in crate::tui::server) fn form_panel(fm: &Form) -> Panel {
    let mut rows = vec![("Name", format!("{}{}", fm.name, if fm.row == 0 { "▏" } else { "" }))];
    if fm.mode != FormMode::Approve {
        rows.extend(ReqField::ALL.map(|f| (f.label(), f.value(&fm.req, "none"))));
    }
    if fm.mode == FormMode::Create {
        rows.push(("Notes", format!("{}{}", fm.notes, if fm.row == 4 { "▏" } else { "" })));
    }
    let (title, intro) = match (fm.mode, &fm.project) {
        (FormMode::Create, _) => ("New real project".to_string(), "A real project, offered at ingest.".to_string()),
        (FormMode::Edit, Some(p)) => (
            format!("Edit {}", p.label()),
            "Requirements apply to later ingests; old mags are not rewritten.".to_string(),
        ),
        (FormMode::Approve, Some(p)) => (
            format!("Approve {}", p.label()),
            format!(
                "It becomes a real project with {} mag(s); their cards are rewritten. Keep or change the name.",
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

/// Esc on a changed form: discard what was typed?
pub(in crate::tui::server) fn discard_panel(fm: &Form) -> Panel {
    let lines = vec![
        Line::raw(""),
        Line::raw(format!("  Discard what was typed in {}?", form_panel(fm).0)),
        Line::raw(""),
        Line::styled("  y discard · any other key keeps editing", dim()),
    ];
    ("Discard changes?".into(), lines, 70)
}

/// The Project manager with its header, keys line and footer.
pub(in crate::tui::server) fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &App) {
    header(f, head, "Project manager", app);
    project_screen(f, body, app);
    f.render_widget(Paragraph::new(Line::styled(keys_line(app, keys.width), dim())), keys);
    footer(f, foot, app, "");
}

/// The keys line: in full where it fits, else in short words, so `F1` is never cut. `z` is
/// the admin's (D6): the producer's line does not show it.
fn keys_line(app: &App, width: u16) -> String {
    let z = if app.producer { "" } else { " · z to a zmag" };
    let full =
        format!(" ↑↓ project · n new real project · e edit · a approve (T) · m merge (T) · c close/reopen{z} · l lists · r refresh · Esc · F1");
    if full.chars().count() <= width as usize {
        return full;
    }
    let z = if app.producer { "" } else { " · z zmag" };
    format!(" ↑↓ · n new · e edit · a approve (T) · m merge (T) · c close/reopen{z} · l lists · r · Esc · F1")
}

pub(in crate::tui::server) fn help() -> Panel {
    let lines = [
        "",
        "  Real projects are made here only. Ingest creates temp projects (T).",
        "  The right pane lists the selected project's mags, read only: name,",
        "  camera, frame rate, shoot day and logged clips. Sorting mags into",
        "  projects is the Library's.",
        "  Every change is a request that serve checks and applies; the answer",
        "  shows at the bottom. serve logs it with your account.",
        "",
        "  n   new real project: name and frame rate required; resolution,",
        "      GOP and notes optional",
        "  e   edit an open project's name or requirements (later ingests",
        "      only; old mags are not rewritten)",
        "  a   approve a temp: it becomes a real project (the name can change);",
        "      its mags' cards are rewritten (every mag has its 320p job",
        "      from its commit)",
        "  m   merge a temp into an open real project: its mags move there and",
        "      their cards are rewritten; the temp is closed",
        "  c   close (hidden from ingest) or reopen; a temp with mags is merged",
        "      or approved, not closed",
        "  z   (admin) send the project to a zmag mounted here: its mags",
        "      not there yet are copied, after a free-space check; cold mags",
        "      are skipped",
        "  l   the locations and people lists ingest picks from: add a name,",
        "      retire a location (never taken again), correct a person's name",
        "  d   details (UUIDs) · r refresh · Esc dashboard",
        "",
    ];
    ("Help · Project manager".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 80)
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{app, ch, press, screen};

    #[test]
    fn the_projects_are_drawn_by_group_with_the_selected_ones_details() {
        let mut a = app();
        press(&mut a, &[ch('m')]);
        let s = screen(&a, 150, 42);
        let at = |t: &str| s.find(t).unwrap_or_else(|| panic!("misses {t:?}\n{s}"));
        assert!(at("Open real projects") < at("Temp projects (T): waiting for a producer"));
        assert!(at("Temp projects (T): waiting for a producer") < at("Closed"));
        assert!(
            s.contains("▶ ACME  · 3 mag(s)  · requires 25 fps")
                && crate::tui::testing::row_has(&s, "Kind       real · open")
        );
        assert!(s.contains("Mags (0)") && s.contains("(none)"), "{s}");
        assert!(!s.contains("z to a zmag"), "the producer's keys line");
        // A project with no mags says so; requirements that do not fit go whole, not mid-item.
        let mut p = a.data.projects[0].clone();
        p.mags = 0;
        p.requirements = crate::cardinfo::Requirements::parse("fps=25 res=HD gop=intra");
        assert_eq!(super::project_line(&p, "  ", 80), "   ACME  · 0 mag(s)  · requires 25 fps · HD · intra");
        assert_eq!(super::project_line(&p, "  ", 40), "   ACME  · 0 mag(s)  · requires 25 fps …");
        assert_eq!(super::project_line(&p, "  ", 22), "   ACME  · 0 mag(s)");
        let mut admin = super::super::super::tests::admin();
        admin.data.projects = a.data.projects.clone();
        press(&mut admin, &[ch('m')]);
        assert!(screen(&admin, 160, 42).contains("z to a zmag"));
        let narrow = screen(&admin, 120, 36);
        assert!(narrow.contains("z zmag · l lists · r · Esc · F1"), "F1 kept at 120\n{narrow}");
        assert!(super::keys_line(&a, 120).ends_with("Esc · F1") && !super::keys_line(&a, 120).contains("zmag"));
    }

    #[test]
    fn the_right_pane_lists_the_projects_mags_read_only() {
        use super::super::super::app::ProjectMagRow;
        let mut a = app();
        let row = |n: u8, camera: &str, fps: &str, logged, clips, state: &str| ProjectMagRow {
            id: format!("m{n}"),
            name: format!("2025_05_20_ACME_{camera}_Mag0{n}"),
            camera: camera.into(),
            fps: fps.into(),
            shoot_date: "2025-05-20".into(),
            logged,
            clips,
            state: state.into(),
        };
        let id = a.data.projects[0].id.clone();
        a.data.project_mags.insert(
            id,
            vec![
                row(1, "FX6", "25 fps", 4, 11, ""),
                row(2, "Mixed", "25/50 fps", 0, 3, "cold"),
                row(3, "sony-ilce-7m3", "25i/25/50 fps", 0, 2, ""),
            ],
        );
        press(&mut a, &[ch('m')]);
        let s = screen(&a, 150, 42);
        assert!(s.contains("Mags (3)"), "{s}");
        assert!(crate::tui::testing::row_has(&s, "2025_05_20_ACME_FX6_Mag01"), "{s}");
        let line = s.lines().find(|l| l.contains("ACME_FX6_Mag01")).unwrap();
        assert!(
            line.contains("FX6") && line.contains("25 fps") && line.contains("2025-05-20") && line.contains("4/11"),
            "{line}"
        );
        let cold = s.lines().find(|l| l.contains("ACME_Mixed_Mag02")).unwrap();
        assert!(cold.contains("25/50 fps") && cold.contains("0/3") && cold.contains("cold"), "{cold}");
        // The log comes before the mags, newest first.
        let log = |at: &str, msg: &str| crate::tui::server::LogLine {
            at: at.into(),
            level: "INFO".into(),
            message: msg.into(),
        };
        let id = a.data.projects[0].id.clone();
        a.data
            .logs
            .insert(id, vec![log("2026-12-13T00:53:00Z", "oldest line"), log("2026-12-21T09:00:00Z", "newest line")]);
        let s = screen(&a, 150, 42);
        let at = |t: &str| s.find(t).unwrap_or_else(|| panic!("misses {t:?}\n{s}"));
        assert!(at("newest line") < at("oldest line") && at("oldest line") < at("Mags (3)"), "{s}");
        // A long camera and frame rates are cut with a space left before the next column.
        let long = s.lines().find(|l| l.contains("Mag03")).unwrap();
        assert!(long.contains("sony-ilc… ") && long.contains("… 2025-05-20"), "{long}");
        // Many long WARN lines: the latest few, the rest counted, and the mags still in sight.
        let warn = |i: usize| crate::tui::server::LogLine {
            at: format!("2026-12-21T10:{i:02}:00Z"),
            level: "WARN".into(),
            message: format!(
                "line {i}: camera footage does not meet the project's frame rate, logged for the producer {}",
                "x".repeat(60)
            ),
        };
        let id = a.data.projects[0].id.clone();
        // The pane holds the latest 8 lines; the project has 13 in all.
        a.data.logs.insert(id.clone(), (4..12).map(warn).collect());
        a.data.log_totals.insert(id.clone(), 13);
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            assert!(s.contains("line 11:") && !s.contains("line 9:"), "{s}");
            assert!(
                s.contains("… 11 older line(s): magvault projects show ACME --all") && s.contains("ACME_FX6_Mag01"),
                "{s}"
            );
        }
        // More mags than rows: the rest are counted, never drawn below the pane.
        let many: Vec<ProjectMagRow> = (1..=9).cycle().take(30).map(|n| row(n, "FX6", "25 fps", 0, 1, "")).collect();
        a.data.project_mags.insert(id, many);
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            let more = s.lines().find(|l| l.contains(" more: the Library, or magvault mags --project"));
            assert!(more.is_some() && s.contains("Mags (30)"), "{w}x{h}\n{s}");
        }
    }
}
