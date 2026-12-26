//! Drawing the Zmag manager's main view (docs/mockups/zmag-manager.md): 1 Server mags and 2
//! Zmag contents side by side, 3 Operations below; the sudo questions; the screen's header,
//! keys line and help. The secondary screens draw themselves (`snaps`, `health`, `create`).

use super::{Ask, Pane, Place, Sub, Tab, Zmags};
use crate::mag::store::MagSize;
use crate::tui::input::Focus;
use crate::tui::widgets::{bar, cut, dim, good, pane, popup_frame, sel, warn};
use crate::util::human;
use crate::zmag::store::Station;
use crate::zmag::store::{CopyJobStatus, CopyStep, PlacementStatus};
use crate::zmag::Auto;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

/// A mag as the lists show it: its display name (PLAN.md D1), cut to [`NAME_W`] as D2 says.
pub fn short(names: &std::collections::BTreeMap<String, String>, folder: &str) -> String {
    crate::tui::widgets::cut_name(names.get(folder).map_or(folder, String::as_str), NAME_W)
}

/// How wide a mag's name is in the lists: `2026_11_27 A7III Mag13` whole.
pub const NAME_W: usize = 22;

/// A mag in the mag list: inside its project when the list is filtered on one
/// (`2026_11_27 A7III Mag13`, D1), else [`short`].
fn listed(z: &Zmags, folder: &str) -> String {
    match (z.project_id(), z.data.names.get(folder)) {
        (Some(_), Some(n)) => crate::util::cut_in_project(n, NAME_W),
        _ => short(&z.data.names, folder),
    }
}

/// The whole screen: header, the view on show, keys line, footer, a question on top.
pub fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &super::App) {
    let z = &app.zmag;
    let (title, line) = match &z.sub {
        Sub::Main => ("two-pane", main_keys(body.width)),
        Sub::Bin(_) => ("recycle bin", super::bin::keys_line()),
        Sub::Pulls(_) => ("cold pulls", super::pulls::keys_line(&z.data)),
        Sub::Snaps(_) => ("snapshots", super::snaps::keys_line()),
        Sub::Health(_) => ("pool health", super::health::keys_line()),
        Sub::Create(_) => ("new zmag", super::create::keys_line()),
    };
    super::super::view::header(f, head, &format!("Zmag manager  ·  {title}"), app);
    match &z.sub {
        Sub::Main => draw(f, body, z),
        Sub::Bin(b) => super::bin::draw(f, body, b, &z.data),
        Sub::Pulls(p) => super::pulls::draw(f, body, p, &z.data),
        Sub::Snaps(s) => super::snaps::draw(f, body, s, &z.data),
        Sub::Health(h) => super::health::draw(f, body, h, &z.data),
        Sub::Create(c) => super::create::draw(f, body, c),
    }
    f.render_widget(Paragraph::new(Line::styled(line, dim())), keys);
    super::super::view::footer(f, foot, app, "");
    if let Some(a) = &z.ask {
        ask(f, body, a, &z.data.names, app.data.snapshots.on_clear());
    }
}

fn main_keys(w: u16) -> &'static str {
    if w >= 150 {
        " Tab ↑↓ ←→ · c copy · v/V check · e evict · b bin · u pulls · f proj · a auto · i import · x eject · n new · s snaps · p health · F1 · Esc dashboard"
    } else {
        " Tab ↑↓ ←→ · c copy · v/V check · e evict · b bin · u pulls · f proj · a auto · i/x · n new · s · p health · F1 · Esc"
    }
}

/// The main view.
pub fn draw(f: &mut Frame, area: Rect, z: &Zmags) {
    let [top, ops] = Layout::vertical([Constraint::Fill(1), Constraint::Length(7)]).areas(area);
    let left_w = if area.width >= 150 { 68 } else { 56 };
    let [left, right] = Layout::horizontal([Constraint::Length(left_w), Constraint::Fill(1)]).areas(top);
    mags_pane(f, left, z);
    contents_pane(f, right, z);
    ops_pane(f, ops, z);
}

/// A mag's mark on a zmag: complete, on its way, failed, none.
fn dot(z: &Zmags, mag: &str, zmag: &str) -> &'static str {
    match z.data.placement(mag, zmag).map(|p| p.status) {
        Some(PlacementStatus::Complete) => "●",
        Some(PlacementStatus::Copying) => "…",
        Some(PlacementStatus::Failed | PlacementStatus::Suspect) => "✗",
        None => "·",
    }
}

fn mag_row(z: &Zmags, m: &MagSize, on: Focus, cols: &[&Tab]) -> Line<'static> {
    let n = z.data.copies(&m.id).len();
    let style = if n >= 2 { good() } else { warn() };
    let mut spans = vec![
        Span::raw(format!(" {}{:<24}{:<11}", sel(on == Focus::On), listed(z, &m.folder), human(m.size))),
        Span::styled(format!("{n:^6}"), style),
        Span::raw("  "),
    ];
    for t in cols {
        spans.push(Span::raw(format!("{:<COL$}", dot(z, &m.id, &t.id))));
    }
    Line::from(spans)
}

/// The width of one zmag's column in the mag list.
const COL: usize = 3;

/// The zmags the mag list has a column for, as many as `room` allows: forgotten ones only
/// when selected (their copies do not count), scrolled so the selected zmag has one. Also
/// how many have no column.
fn columns(z: &Zmags, room: usize) -> (Vec<&Tab>, usize) {
    let selected = z.data.tabs.get(z.tab).map(|t| t.id.as_str());
    let all: Vec<&Tab> = z.data.tabs.iter().filter(|t| !t.forgotten() || Some(t.id.as_str()) == selected).collect();
    let at = all.iter().position(|t| Some(t.id.as_str()) == selected).unwrap_or(0);
    let start = (at + 1).saturating_sub(room).min(all.len().saturating_sub(room));
    let shown: Vec<&Tab> = all.iter().skip(start).take(room).copied().collect();
    let hidden = all.len() - shown.len();
    (shown, hidden)
}

fn mags_pane(f: &mut Frame, area: Rect, z: &Zmags) {
    let w = area.width.saturating_sub(2) as usize;
    let room = w.saturating_sub(48) / COL;
    let (cols, hidden) = columns(z, room);
    let more = if hidden > 0 { format!("+{hidden}") } else { String::new() };
    let mut lines = vec![
        Line::raw(""),
        Line::raw(cut(&format!(" project {} ▾   (f)", z.project_name()), w)),
        Line::raw(""),
        Line::styled(
            format!(
                " {:<26}{:<11}{:<8}{}{more}",
                "  mag",
                "size",
                "copies",
                cols.iter().map(|t| format!("{:<COL$}", t.short())).collect::<String>()
            ),
            dim(),
        ),
    ];
    let shown = z.shown();
    let room_rows = (area.height as usize).saturating_sub(2 + lines.len() + 4);
    let start = (z.msel + 1).saturating_sub(room_rows);
    for (i, m) in shown.iter().enumerate().skip(start).take(room_rows) {
        let on = if i == z.msel && z.pane == Pane::Mags { Focus::On } else { Focus::Off };
        lines.push(mag_row(z, m, on, &cols));
    }
    if shown.is_empty() {
        lines.push(Line::styled("   no online mags", dim()));
    }
    lines.push(Line::raw(""));
    let note = if w >= 58 {
        " copies = placements across zmags. 0 or 1 shown in amber."
    } else {
        " copies = zmags holding it; 0 or 1 in amber."
    };
    lines.push(Line::styled(note, dim()));
    pad_to(&mut lines, area, 2);
    lines.push(Line::raw(cut(" c copy to selected zmag (whole mag)", w)));
    lines.push(Line::raw(cut(" s snapshots   p pool health   n new zmag", w)));
    f.render_widget(Paragraph::new(lines).block(pane("1 Server mags", z.pane == Pane::Mags)), area);
}

/// Empty lines so that `foot` more lines end at the bottom of the pane.
fn pad_to(lines: &mut Vec<Line<'static>>, area: Rect, foot: usize) {
    let room = (area.height as usize).saturating_sub(2);
    lines.truncate(room.saturating_sub(foot));
    while lines.len() + foot < room {
        lines.push(Line::raw(""));
    }
}

/// The tab strip: each zmag that fits in `w`, the selected one bracketed and always shown
/// (the strip scrolls to it); `‹` / `›` say there are more before or after.
fn tab_strip(z: &Zmags, w: usize) -> Line<'static> {
    let tabs = &z.data.tabs;
    let width = |i: usize| tabs[i].id.chars().count() + if i == z.tab { 2 } else { 0 } + 3;
    // From the selected tab, take tabs to the left while they fit, then to the right.
    let room = w.saturating_sub(6);
    let (mut first, mut last) = (z.tab.min(tabs.len().saturating_sub(1)), z.tab);
    let mut used = if tabs.is_empty() { 0 } else { width(first) };
    while last + 1 < tabs.len() && used + width(last + 1) <= room {
        last += 1;
        used += width(last);
    }
    while first > 0 && used + width(first - 1) <= room {
        first -= 1;
        used += width(first);
    }
    let mut spans = vec![Span::raw(if first > 0 { " ‹ " } else { "   " })];
    for (i, t) in tabs.iter().enumerate().take(last + 1).skip(first) {
        let (text, style) = if i == z.tab {
            (format!("[{}]", t.id), Style::default().add_modifier(Modifier::REVERSED))
        } else {
            (t.id.clone(), Style::default())
        };
        spans.push(Span::styled(text, style));
        spans.push(Span::raw("   "));
    }
    if last + 1 < tabs.len() {
        spans.push(Span::raw("›"));
    }
    Line::from(spans)
}

/// `zmag-02  backup · local · ONLINE` and the usage line.
pub fn tab_head(t: &Tab, held: usize) -> [Line<'static>; 2] {
    let role = t.role.map_or("role ?", |r| r.as_str());
    let (place, style) = match &t.place {
        Place::Local { mounted: true } => (format!("local · {}", t.health), health_style(&t.health)),
        Place::Local { mounted: false } => (format!("local · {} · not mounted", t.health), warn()),
        Place::Away { station: Station::Forgotten } => ("forgotten · its copies do not count".to_string(), dim()),
        Place::Away { station: Station::Local } => {
            (format!("not plugged in · last seen {}", t.last_seen.get(..10).unwrap_or("?")), dim())
        }
        Place::Away { station: Station::Remote(name) } => (format!("remote station {name} · status only"), dim()),
    };
    let usage = if t.alloc > 0 {
        format!(" {} used of {} · {held} mags", human(t.alloc), human(t.size))
    } else {
        format!(" {} · {held} mags", human(t.size))
    };
    [Line::from(vec![Span::raw(format!(" {}  {role} · ", t.id)), Span::styled(place, style)]), Line::raw(usage)]
}

pub fn health_style(h: &str) -> Style {
    if h == "ONLINE" {
        good()
    } else {
        warn()
    }
}

fn contents_pane(f: &mut Frame, area: Rect, z: &Zmags) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines = vec![Line::raw(""), tab_strip(z, w), Line::raw("")];
    match z.zmag() {
        None => {
            lines.push(Line::raw(" No zmag here yet."));
            lines.push(Line::styled(" Plug one in (serve lists it), or n makes one from 2 to 12 raw drives.", dim()));
        }
        Some(t) => {
            let rows = z.data.contents(&t.id);
            let held = rows.iter().filter(|(p, _, _)| p.status == PlacementStatus::Complete).count();
            lines.extend(tab_head(t, held));
            lines.push(Line::raw(""));
            lines.push(Line::styled(format!(" {:<26}{}", "mag", "size"), dim()));
            let room = (area.height as usize).saturating_sub(2 + lines.len() + 3);
            let start = (z.csel + 1).saturating_sub(room);
            for (i, (p, folder, size)) in rows.iter().enumerate().skip(start).take(room) {
                let note = match p.status {
                    PlacementStatus::Complete if p.check_asked => Span::styled("check waits", warn()),
                    PlacementStatus::Complete => Span::styled(z.data.state_word(&p.mag_id), dim()),
                    PlacementStatus::Copying => Span::styled("copying", warn()),
                    PlacementStatus::Failed | PlacementStatus::Suspect => {
                        Span::styled(cut(&format!("{}: {}", p.status, p.error), w.saturating_sub(40)), warn())
                    }
                };
                let on = i == z.csel && z.pane == Pane::Contents;
                lines.push(Line::from(vec![
                    Span::raw(format!(" {}{:<24}{:<12}", sel(on), short(&z.data.names, folder), human(*size))),
                    note,
                ]));
            }
            if rows.is_empty() {
                lines.push(Line::styled("   no mags on it yet", dim()));
            }
        }
    }
    pad_to(&mut lines, area, 2);
    lines.push(Line::raw(cut(" ← → switch zmag   v check a copy   V all of them", w)));
    let remote = z.data.tabs.iter().filter(|t| t.remote()).map(|t| t.id.as_str()).collect::<Vec<_>>();
    lines.push(match remote.as_slice() {
        [] => Line::raw(""),
        [one] => Line::styled(format!(" {one} is a remote station (SSH): status only"), dim()),
        many => Line::styled(cut(&format!(" {} are remote stations (SSH): status only", many.join(", ")), w), dim()),
    });
    f.render_widget(Paragraph::new(lines).block(pane("2 Zmag contents", z.pane == Pane::Contents)), area);
}

fn ops_pane(f: &mut Frame, area: Rect, z: &Zmags) {
    let w = area.width.saturating_sub(2) as usize;
    let d = &z.data;
    let auto = match d.auto {
        Auto::On => Line::from(vec![
            Span::raw(" Auto-backup   "),
            Span::styled("ON", good()),
            Span::raw("  each mounted zmag receives the mags its role still needs"),
        ]),
        Auto::Off => {
            Line::from(vec![Span::raw(" Auto-backup   "), Span::styled("off", dim()), Span::raw("  a turns it on")])
        }
    };
    let mut lines = vec![auto];
    match d.jobs.iter().find(|j| j.status == CopyJobStatus::Running) {
        Some(j) => {
            let (doing, done) = match j.step() {
                CopyStep::Copying(n) => ("rsync · whole mag directory · hash check after copy", n),
                CopyStep::Checking(n) => ("copied · checking every file's hash", n),
            };
            let head = format!(" ▶ {} → {}   {doing}", short(&z.data.names, &j.folder), j.zmag_id);
            lines.push(Line::raw(cut(&head, w)));
            let pct = j.step().percent(j.bytes_total);
            let tail = format!("  {pct:>3}%  {} / {}", human(done.max(0) as u64), human(j.bytes_total.max(0) as u64));
            let bw = w.saturating_sub(tail.chars().count() + 2);
            lines.push(Line::raw(format!(" {}{tail}", bar(pct, bw))));
        }
        None => {
            lines.push(checks_line(z, w));
            lines.push(last_finished(z, w));
        }
    }
    lines.push(queued_line(z, w));
    lines.push(pulls_line(z, w));
    f.render_widget(Paragraph::new(lines).block(pane("3 Operations", false)), area);
}

/// The checks still to come on the zmags mounted here, when no copy runs.
fn checks_line(z: &Zmags, w: usize) -> Line<'static> {
    let of = |t: &Tab| (t.usable() && z.data.checks_of(&t.id) > 0).then(|| (t.id.clone(), z.data.checks_of(&t.id)));
    match z.data.tabs.iter().find_map(of) {
        Some((id, n)) => {
            let text = format!(" ▶ Checking the copies on {id}: {n} to go · every file's hash · V there stops it");
            Line::raw(cut(&text, w))
        }
        None => Line::styled(" No copy running.", dim()),
    }
}

fn last_finished(z: &Zmags, w: usize) -> Line<'static> {
    let done = z.data.jobs.iter().find(|j| !matches!(j.status, CopyJobStatus::Queued | CopyJobStatus::Running));
    match done {
        Some(j) if j.status == CopyJobStatus::Failed => Line::styled(
            cut(&format!(" last: {} → {} failed: {}", short(&z.data.names, &j.folder), j.zmag_id, j.error), w),
            warn(),
        ),
        Some(j) => Line::styled(
            cut(&format!(" last: {} → {} {}", short(&z.data.names, &j.folder), j.zmag_id, j.status), w),
            dim(),
        ),
        None => Line::raw(""),
    }
}

/// `queued  a · b → zmag-02`, per zmag; a zmag not mounted here waits.
fn queued_line(z: &Zmags, w: usize) -> Line<'static> {
    let mut by: Vec<(String, Vec<String>)> = Vec::new();
    for j in z.data.jobs.iter().filter(|j| j.status == CopyJobStatus::Queued) {
        match by.iter_mut().find(|(id, _)| *id == j.zmag_id) {
            Some((_, v)) => v.push(short(&z.data.names, &j.folder)),
            None => by.push((j.zmag_id.clone(), vec![short(&z.data.names, &j.folder)])),
        }
    }
    if by.is_empty() {
        return Line::styled(" queued  nothing", dim());
    }
    let parts: Vec<String> = by
        .iter()
        .map(|(id, v)| {
            let here = z.data.tabs.iter().any(|t| t.id == *id && t.usable());
            format!("{} → {id}{}", v.join(" · "), if here { "" } else { " (waits until it is mounted)" })
        })
        .collect();
    Line::raw(cut(&format!(" queued  {}", parts.join("   ")), w))
}

/// The oldest pull that waits, with what it waits for; `u` lists them all.
fn pulls_line(z: &Zmags, w: usize) -> Line<'static> {
    let p = &z.data.pulls;
    let Some(first) = p.first() else { return Line::styled(" Cold pulls  none", dim()) };
    let more = if p.len() > 1 { format!(" · and {} more", p.len() - 1) } else { String::new() };
    let mag = short(&z.data.names, &first.folder);
    let text = format!(" Cold pulls  {mag} {}: {}{more} · u lists them", first.asked(), first.waits_for());
    Line::styled(cut(&text, w), warn())
}

/// The question before mags are cleared from the server.
fn clear_lines(
    mags: &[(String, String, u64)],
    text: &crate::tui::input::TextInput,
    names: &std::collections::BTreeMap<String, String>,
    on_clear: Option<String>,
) -> Vec<Line<'static>> {
    let total: u64 = mags.iter().map(|(_, _, size)| size).sum();
    let mut l = vec![
        Line::raw(""),
        Line::raw(format!("  Clear {} mag(s) from the server, {} in all:", mags.len(), human(total))),
    ];
    l.extend(mags.iter().take(6).map(|(_, f, size)| Line::raw(format!("    {}  {}", short(names, f), human(*size)))));
    if mags.len() > 6 {
        l.push(Line::raw(format!("    and {} more", mags.len() - 6)));
    }
    l.extend([Line::raw(""), Line::raw("  Their working copies are deleted; the zmag copies stay.")]);
    l.extend(
        on_clear.iter().flat_map(|t| crate::tui::widgets::wrap(t, 70)).map(|t| Line::styled(format!("  {t}"), dim())),
    );
    l.extend([
        Line::raw(format!("  Type yes to clear:  {}", text.with_cursor(30))),
        Line::raw(""),
        Line::styled("  Enter clear · Esc cancel", dim()),
    ]);
    l
}

/// The confirmation or the sudo password, over the screen.
fn ask(
    f: &mut Frame,
    area: Rect,
    a: &Ask,
    names: &std::collections::BTreeMap<String, String>,
    on_clear: Option<String>,
) {
    match a {
        Ask::Confirm { lines, .. } => {
            let mut l: Vec<Line> = vec![Line::raw("")];
            l.extend(lines.iter().map(|t| Line::raw(format!(" {t}"))));
            popup_frame(f, area, "Confirm destroy", l, 76);
        }
        Ask::Forget { zmag, text } => {
            let l = vec![
                Line::raw(""),
                Line::raw(format!("  Forget {zmag}: it is destroyed or retired, gone for good.")),
                Line::raw("  Its copies stop counting (evict needs copies on two zmags);"),
                Line::raw("  nothing is deleted. If it is ever plugged in again it shows,"),
                Line::raw("  its copies still not counted."),
                Line::raw(""),
                Line::raw(format!("  Type {zmag} to forget it:  {}", text.with_cursor(30))),
                Line::raw(""),
                Line::styled("  Enter forget · Esc cancel", dim()),
            ];
            popup_frame(f, area, "Forget a zmag", l, 76);
        }
        Ask::Clear { mags, text } => {
            popup_frame(f, area, "Clear from the recycle bin", clear_lines(mags, text, names, on_clear), 76);
        }
        Ask::Password { op, text } => {
            // The action can be long (a create names up to twelve drives): wrapped inside the
            // popup's margin, never into its border.
            let mut l = vec![Line::raw("")];
            let ask = format!("{} needs your sudo password.", op.what());
            l.extend(crate::tui::widgets::wrap(&ask, 70).into_iter().map(|t| Line::raw(format!("  {t}"))));
            l.extend([
                Line::raw(""),
                Line::raw(format!("  Password  {}▏", "•".repeat(text.0.chars().count()))),
                Line::raw(""),
                Line::styled("  Enter run · Esc or Ctrl-C cancel (nothing is run)", dim()),
                Line::styled("  The password goes to sudo only; it is never logged.", dim()),
            ]);
            popup_frame(f, area, "sudo", l, 76);
        }
    }
}

/// F1 on the Zmag manager.
pub fn help(z: &Zmags) -> (String, Vec<Line<'static>>, u16) {
    let lines: &[&str] = match &z.sub {
        Sub::Main => &[
            "",
            "  Left: online server mags (f cycles the project). copies = how many zmags hold",
            "  the mag (0 or 1 in amber); a column per zmag: ● copy, … copying, ✗ failed.",
            "  Right: the selected zmag (← →): role, where it is, state, usage, its mags.",
            "  A remote station's zmag is status only here.",
            "",
            "  c copies the selected mag to the selected zmag: rsync of the whole mag",
            "    directory by serve, then every file is checked against its SHA-256.",
            "  v checks every file of the selected mag's copy on the selected zmag again;",
            "    V does it for every copy on that zmag, and pressed again stops the rest.",
            "    A copy found damaged is suspect: c copies the mag there again.",
            "  e evicts the selected mag to cold once it has verified copies on two zmags;",
            "    it stays on the server (hot & cold) until b, the recycle bin, clears it.",
            "  i imports the zmags on attached drives; x ejects the selected zmag, or forgets",
            "    one not plugged in (destroyed or retired): its copies stop counting.",
            "  A copy marked suspect does not count: folder missing (not on its mounted zmag),",
            "    pool made again (the zmag was re-created under its name), zmag forgotten.",
            "  A cold mag an export or a program asks for comes back by itself when its zmag is",
            "    docked; u lists them, with the zmag to dock.",
            "  a turns auto-backup on or off: each mounted zmag receives the mags that",
            "    have no copy on a zmag of its role yet (primary, then backup).",
            "  s snapshots · p pool health · n new zmag (2 to 12 raw drives) · r read again",
            "  Pool and drive actions ask for the sudo password every time.",
            "",
        ],
        Sub::Snaps(_) => super::snaps::HELP,
        Sub::Bin(_) => super::bin::HELP,
        Sub::Pulls(_) => super::pulls::HELP,
        Sub::Health(_) => super::health::HELP,
        Sub::Create(_) => super::create::HELP,
    };
    ("Help · Zmag manager".into(), lines.iter().map(|s| Line::raw(s.to_string())).collect(), 84)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use crate::tui::server::tests::screen;

    #[test]
    fn a_copy_being_checked_says_so_and_starts_again_at_zero() {
        let mut a = zmag_app();
        let mut d = a.zmag.data.clone();
        let j = d.jobs.iter_mut().find(|j| j.status == super::CopyJobStatus::Running).unwrap();
        j.bytes_done = j.bytes_total + j.bytes_total / 4;
        a.zmag.set_data(d);
        let s = screen(&a, 150, 42);
        assert!(crate::tui::testing::row_has(&s, "→ zmag-02   copied · checking every file's hash"), "{s}");
        assert!(crate::tui::testing::row_has(&s, " 25%  53.0 GB / 212.0 GB"), "{s}");
    }

    #[test]
    fn the_main_view_at_both_sizes() {
        let a = zmag_app();
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            for want in [
                "Zmag manager  ·  two-pane",
                "1 Server mags",
                "2 Zmag contents",
                "3 Operations",
                "project all projects",
                "[zmag-01]",
                "zmag-01  primary · local · ONLINE",
                "3.5 TB used of 15.0 TB · 5 mags",
                "Auto-backup   ON",
                "▶ Bamba_FX6_Mag02 → zmag-02   rsync · whole mag directory · hash check after copy",
                " 41%  87.0 GB / 212.0 GB",
                "queued  Bamba_FX6_Mag06 · Bamba_FX6_Mag05 → zmag-02",
                "Cold pulls  Bamba_FX6_Mag05 for the export Bamba_Cutaways: dock zmag-03 · u lists them",
                "zmag-03 is a remote station (SSH): status only",
            ] {
                assert!(crate::tui::testing::row_has(&s, want), "{w}x{h}: {want}\n{s}");
            }
            assert!(crate::tui::testing::row_has(&s, "▶ Bamba_FX6_Mag01  84.0 GB      0"), "{w}x{h}\n{s}");
        }
        // A column per zmag where there is room: three at 150, two at 120 (and how many more).
        assert!(screen(&a, 150, 42).contains("copies  01 02 03 "));
        // Help is on the key line at both sizes.
        assert!(screen(&a, 120, 36).contains("p health · F1 · Esc"));
        assert!(screen(&a, 150, 42).contains("copies = placements across zmags. 0 or 1 shown in amber."));
        assert!(screen(&a, 120, 36).contains("copies = zmags holding it; 0 or 1 in amber."));
        let narrow = screen(&a, 120, 36);
        assert!(narrow.contains("copies  01 02 +1"), "{narrow}");
        assert!(crate::tui::testing::row_has(&narrow, "Bamba_FX6_Mag03  96.0 GB      2     ●  ●"), "{narrow}");
        // The columns follow the selected zmag; a forgotten one has none unless selected.
        let mut a = zmag_app();
        a.zmag.tab = 2;
        assert!(screen(&a, 120, 36).contains("copies  02 03 +1"), "{}", screen(&a, 120, 36));
        a.zmag.tab = 0;
        a.zmag.data.tabs[1].place = crate::zmag::view::Place::Away { station: crate::zmag::store::Station::Forgotten };
        assert!(screen(&a, 150, 42).contains("copies  01 03 "), "{}", screen(&a, 150, 42));
        // Nine zmags: the tab strip scrolls to the selected one and marks what is cut off.
        let mut a = zmag_app();
        let base = a.zmag.data.tabs[0].clone();
        a.zmag.data.tabs =
            (1..=9).map(|n| crate::zmag::view::Tab { id: format!("zmag-{n:02}"), ..base.clone() }).collect();
        a.zmag.tab = 8;
        for (w, h) in [(150, 42), (120, 36)] {
            let s = screen(&a, w, h);
            assert!(
                s.contains("[zmag-09]") && s.contains(" ‹ ") && !crate::tui::testing::row_has(&s, "zmag-01   "),
                "{w}x{h}\n{s}"
            );
        }
        a.zmag.tab = 0;
        let s = screen(&a, 150, 42);
        assert!(s.contains("[zmag-01]") && s.contains("›") && !s.contains(" ‹ "), "{s}");
    }
}
