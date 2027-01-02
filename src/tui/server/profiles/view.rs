//! Drawing the Profile editor (docs/mockups/profile-editor.md): 1 Type, 2 the type's files,
//! 3 Edit (one row per schema field), 4 File on disk / checks; the questions over them.

use super::{Ask, Pane, Profiles, Start, Then, WHICH};
use crate::profile_edit::{Group, Mark, ProfileKind, Row, LOCKED};
use crate::tui::look;
use crate::tui::question;
use crate::tui::widgets::{
    bad, cut, dim, good, key_words, look_mark, needs_look, next_keys, pane, popup_frame, sel, show_keys,
};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn screen(f: &mut Frame, [head, body, keys, foot]: [Rect; 4], app: &super::App) {
    let p = &app.profiles;
    let unsaved = if p.dirty() { "  ·  unsaved changes" } else { "" };
    let title = format!("Profile editor  ·  {} profiles{unsaved}", p.kind);
    super::super::view::header(f, head, &title, app);
    draw(f, body, p);
    show_keys(f, keys, &keys_line(&app.profiles));
    super::super::view::footer(f, foot, app);
}

pub fn keys_line(p: &Profiles) -> String {
    let save = if p.dirty() { "Ctrl+S save" } else { "" };
    let enter = if p.pane == Pane::Files { "Enter open it" } else { "Enter edit" };
    next_keys(&[save, enter, "n new", "c duplicate", "x delete"], "Esc dashboard")
}

pub fn draw(f: &mut Frame, area: Rect, p: &Profiles) {
    let wide = area.width >= 150;
    let [t, files, edit, disk] = Layout::horizontal([
        Constraint::Length(if wide { 22 } else { 17 }),
        Constraint::Length(if wide { 30 } else { 26 }),
        Constraint::Fill(1),
        Constraint::Length(if wide { 42 } else { 32 }),
    ])
    .areas(area);
    type_pane(f, t, p);
    files_pane(f, files, p);
    edit_pane(f, edit, p);
    disk_pane(f, disk, p);
    if let Some(a) = &p.ask {
        ask(f, area, p, a);
    }
}

fn type_pane(f: &mut Frame, area: Rect, p: &Profiles) {
    let mut lines = vec![Line::raw("")];
    for k in ProfileKind::ALL {
        let name = match k {
            ProfileKind::Camera => "Camera",
            ProfileKind::Encoder => "Encoder",
        };
        lines.push(Line::raw(format!(" {}{name}", sel(*k == p.kind))));
        lines.push(Line::raw(""));
    }
    lines.push(Line::styled(" future types", dim()));
    lines.push(Line::styled(" appear here", dim()));
    let room = area.height.saturating_sub(4) as usize;
    while lines.len() < room {
        lines.push(Line::raw(""));
    }
    lines.push(key_words(" r reload disk"));
    f.render_widget(Paragraph::new(lines).block(pane("Type", p.pane == Pane::Type)), area);
}

fn files_pane(f: &mut Frame, area: Rect, p: &Profiles) {
    let w = area.width.saturating_sub(2) as usize;
    let folder = match p.kind {
        ProfileKind::Camera => "cameras/",
        ProfileKind::Encoder => "encoders/",
    };
    let mut lines = vec![Line::raw("")];
    let mut group = None;
    for (i, e) in p.files.iter().enumerate() {
        if e.group != group {
            if i > 0 {
                lines.push(Line::raw(""));
            }
            group = e.group;
            lines.extend(group.map(|g| Line::styled(format!(" {}", g.heading()), dim())));
        }
        let name = cut(&format!("{}.{}", e.id, p.kind.ext()), w.saturating_sub(4));
        let mut line = Line::raw(format!(" {}{name}", sel(i == p.fsel && p.draft.as_ref().is_some_and(|d| !d.new))));
        if e.problem.is_some() {
            line.push_span(Span::styled(format!(" {}", look::LOOK), look_mark()));
        }
        lines.push(line);
    }
    if let Some(d) = p.draft.as_ref().filter(|d| d.new) {
        lines.push(Line::raw(cut(&format!(" {}{}.{} (new)", sel(true), d.id(), p.kind.ext()), w)));
    }
    if p.files.is_empty() && p.draft.is_none() {
        lines.push(Line::styled(" no profiles yet: n makes one", dim()));
    }
    let foot = ["n new", "c duplicate", "x delete (asks)", "Ctrl+S save", ""];
    let room = area.height.saturating_sub(2) as usize;
    while lines.len() + foot.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(foot.iter().map(|t| Line::styled(format!(" {t}"), dim())));
    f.render_widget(Paragraph::new(lines).block(pane(folder, p.pane == Pane::Files)), area);
}

fn edit_pane(f: &mut Frame, area: Rect, p: &Profiles) {
    let w = area.width.saturating_sub(2) as usize;
    let title = match &p.draft {
        Some(d) => format!("Edit {}.{}", d.id(), p.kind.ext()),
        None => "Edit".to_string(),
    };
    let about = p.draft.as_ref().and_then(|d| d.group()).map(|g| cut(&format!(" {}", g.about()), w));
    let mut lines = vec![Line::styled(about.unwrap_or_default(), dim())];
    if let Some(d) = &p.draft {
        let vw = w.saturating_sub(23).max(8);
        for (i, r) in p.rows().iter().enumerate() {
            let on = i == p.row && p.pane == Pane::Edit;
            let (key, value, style) = match r {
                Row::Key(k) => match (&p.editing, on) {
                    (Some(t), true) => (*k, t.with_cursor(vw), Style::default()),
                    _ => (*k, cut(d.value(k), vw), Style::default()),
                },
                Row::Locked(what) => (*what, LOCKED.to_string(), dim()),
                Row::Fact(what, value) => (*what, value.to_string(), dim()),
            };
            lines.push(Line::from(vec![Span::raw(format!(" {}{key:<20}", sel(on))), Span::styled(value, style)]));
        }
    } else {
        lines.push(Line::styled(" no profile open", dim()));
    }
    let foot = if p.editing.is_some() {
        " Enter keep · Esc put back"
    } else {
        " Enter edit · Tab next pane · Esc dashboard"
    };
    let note: Vec<Line> = p.note.iter().flat_map(|n| n.rows(1, w)).collect();
    let room = (area.height.saturating_sub(3) as usize).saturating_sub(note.len());
    lines.truncate(room);
    while lines.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(note);
    lines.push(Line::styled(foot, dim()));
    f.render_widget(Paragraph::new(lines).block(pane(&title, p.pane == Pane::Edit)), area);
}

fn disk_pane(f: &mut Frame, area: Rect, p: &Profiles) {
    let w = area.width.saturating_sub(2) as usize;
    let mut lines: Vec<Line> = Vec::new();
    let mut checks = Vec::new();
    if let Some(d) = &p.draft {
        let text = d.text();
        let body: Vec<&str> =
            text.lines().filter(|l| !l.trim_start().starts_with('#') && !l.starts_with("format:")).collect();
        lines.extend(body.iter().map(|l| Line::raw(cut(&format!(" {l}"), w))));
        checks = d.checks();
        checks.extend(p.in_use.iter().cloned());
    }
    let mut tail = vec![Line::styled(format!(" {}", "─".repeat(w.saturating_sub(2))), dim()), Line::raw(" Checks")];
    for c in &checks {
        let (mark, style) = match c.mark {
            Mark::Ok => ("✓", good()),
            Mark::Bad => ("✖", bad()),
            Mark::Warn => (look::LOOK, look_mark()),
        };
        for (i, part) in wrap(&c.text, w.saturating_sub(4)).into_iter().enumerate() {
            let lead = if i == 0 { mark } else { " " };
            let says = cut(&part, w.saturating_sub(3));
            tail.push(Line::from(vec![Span::styled(format!(" {lead} "), style), Span::raw(says)]));
        }
    }
    if checks.iter().any(|c| c.mark == Mark::Bad) {
        tail.push(needs_look(" Save blocked until valid."));
    }
    let room = (area.height.saturating_sub(2) as usize).saturating_sub(tail.len());
    lines.truncate(room);
    while lines.len() < room {
        lines.push(Line::raw(""));
    }
    lines.extend(tail);
    f.render_widget(Paragraph::new(lines).block(pane("File on disk / checks", p.pane == Pane::Disk)), area);
}

/// `text` in lines of at most `width` characters, broken at spaces (the mockup wraps a
/// check: "✖ default_gamma must be one of / gamma list: …").
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match out.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= width.max(8) => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

/// What a new encoder profile is for.
fn which(at: Group) -> Vec<Line<'static>> {
    let mut l = vec![Line::raw("")];
    for g in WHICH {
        let (name, says) = match g {
            Group::People => ("File for people", "any format, such as ProRes for an edit"),
            Group::Proxies => ("Proxy", "H.264, 8-bit: Magvault plays it"),
        };
        l.push(Line::from(vec![Span::raw(format!("  {}{name:<17}", sel(g == at))), Span::styled(says, dim())]));
    }
    l.extend([Line::raw(""), key_words("  ↑↓ choose · Enter go on · Esc cancel")]);
    l
}

fn ask(f: &mut Frame, area: Rect, p: &Profiles, a: &Ask) {
    let (title, lines) = match a {
        Ask::Which(at) => ("New profile", which(*at)),
        Ask::NewId { from, text } => {
            let copy = *from == Start::Copy;
            let what = if copy { "Duplicate as" } else { "New profile" };
            let from =
                p.draft.as_ref().filter(|_| copy).map(|d| format!(" (a copy of {})", d.id())).unwrap_or_default();
            (
                what,
                vec![
                    Line::raw(""),
                    Line::raw(format!("  id{from}: {}", text.with_cursor(40))),
                    Line::styled(
                        format!("  lower-case letters, digits and -; the file is <id>.{}", p.kind.ext()),
                        dim(),
                    ),
                    Line::raw(""),
                    key_words("  Enter make it · Esc cancel"),
                ],
            )
        }
        Ask::Delete => {
            let id = p.draft.as_ref().map(|d| d.id()).unwrap_or_default();
            let mut l = vec![Line::raw(""), Line::raw(format!("  Delete {id}.{}?", p.kind.ext()))];
            l.extend(p.in_use.iter().map(|c| needs_look(format!("  ! {}", c.text))));
            l.extend([
                Line::styled("  The file is removed from the folder.", dim()),
                Line::raw(""),
                question::keys("delete it", "keep it"),
            ]);
            ("Delete profile?", l)
        }
        Ask::Discard(t) => {
            let what = match t {
                Then::Leave => "leave the Profile editor",
                Then::Reload => "read the files again",
                Then::File(_) | Then::Kind(_) => "open another profile",
            };
            (
                "Discard changes?",
                vec![
                    Line::raw(""),
                    Line::raw(format!("  Discard changes and {what}?")),
                    Line::styled("  The edited values are not saved.", dim()),
                    Line::raw(""),
                    question::keys("discard them", "keep editing"),
                ],
            )
        }
    };
    popup_frame(f, area, title, lines, 64);
}

/// F1.
pub fn help() -> (String, Vec<Line<'static>>, u16) {
    let lines = [
        "",
        "  Camera (.cam) and encoder (.enc) profiles: the files in the cameras and",
        "  encoders folders are what counts. For administrators.",
        "",
        "  Tab pane · ↑↓ type, file or field · Enter edit a field (Enter keeps, Esc puts",
        "  it back). The id is the file name: c duplicates under another id.",
        "  Pane 4 shows the file as a save writes it (only changed lines change;",
        "  comments and other keys stay) and its checks: ✖ blocks the save, ! warns",
        "  (an encoder profile that waiting jobs or the settings use).",
        "  Encoders: frame rate, aspect and audio channels are always the source's. A proxy",
        "  is always H.264, 8-bit, so that Magvault plays it; a file for people is of any",
        "  format, such as ProRes for an edit, and stays in custom_encode.",
        "",
        "  n new · c duplicate · x delete (asks) · r reload · Ctrl+S save",
        "  Esc dashboard (asks when there are unsaved changes). Saves and deletes are",
        "  logged (profiles).",
        "",
    ];
    ("Help · Profile editor".into(), lines.iter().map(|l| Line::raw(*l)).collect(), 86)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_check_wraps_at_spaces() {
        assert_eq!(
            super::wrap("default_gamma must be one of gamma: S-Log3, Rec.709", 24),
            ["default_gamma must be", "one of gamma: S-Log3,", "Rec.709"]
        );
    }
}
