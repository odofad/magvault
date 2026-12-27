//! Drawing (layouts from docs/mockups/dashboard.md and docs/mockups/ingest.md). Reads the
//! `App` only. Focused pane: double border. Below 120x36 a "resize terminal" message.
//! One file per screen (dashboard, ingest, jobcard) and for a running step (job); the
//! popups draw themselves (`popups`). This file holds the shared wording and lines.
//!
//! Plain by default: card label, project, set name, pending / synced / empty, server
//! status, next action. Paths, UUIDs, device nodes and internal codes only with `d`.

mod dashboard;
mod ingest;
mod job;
mod jobcard;
mod settings;

use super::app::{set_state, App, Job, Pane, Screen, Stub, TargetRow, MENU};
use super::data::{DriveRow, LogEntry, ServerState};
use crate::client::staging::DumpStatus;
use crate::fieldset::Disk;
use crate::ingest::is_mag_folder;
use crate::tui::look;
use crate::tui::widgets::{good, look_mark, pane, show_keys, State};
use crate::util::{human, uuid_ok};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::path::Path;

pub const MIN_W: u16 = 120;
pub const MIN_H: u16 = 36;

// ---- plain wording ----------------------------------------------------------------------

/// A mag by its folder, where its name is not known (serve has not numbered it yet):
/// `20 May 2025 · Karoo · FX6`, the day alone for an old folder (D37, D65).
pub fn folder_name(folder: &str) -> String {
    let Some(f) = crate::shared::rules::mag_folder(folder) else { return folder.to_string() };
    let d = f.date;
    let day = crate::time::day_text(&format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]));
    match (f.location, f.camera) {
        (Some(l), Some(c)) => format!("{day} · {l} · {c}"),
        _ => day,
    }
}

fn mag_day(folder: &str) -> String {
    let name = folder_name(folder);
    if name == folder {
        name
    } else {
        format!("mag {name}")
    }
}

/// Hide technical tokens unless details are on: a mag folder becomes "mag 20 Nov 2026",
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
        // "Mag <folder>" reads "Mag 2025-05-20 …", not "Mag mag 2025-05-20 …".
        let after_mag = lead.is_empty() && out.last().is_some_and(|w: &String| w.eq_ignore_ascii_case("mag"));
        let plain = plain.map(|p| match p.strip_prefix("mag ") {
            Some(rest) if after_mag => rest.to_string(),
            _ => p,
        });
        match plain {
            Some(p) => out.push(format!("{lead}{p}{trail}")),
            None => out.push(tok.to_string()),
        }
    }
    out.join(" ")
}

/// The server's mark: here, or one that needs a look.
fn server_mark(s: &ServerState) -> (&'static str, Style) {
    match s {
        ServerState::Ready(_) => (look::NOW, good()),
        ServerState::CommitterDown(..) => (look::PARTLY, look_mark()),
        _ => (look::NOT_YET, look_mark()),
    }
}

pub(in crate::tui::client) fn server_text(s: &ServerState, tech: bool) -> String {
    let host = s.host();
    if tech && !host.is_empty() {
        format!("{} · {host}", s.plain())
    } else {
        s.plain().to_string()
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

/// A refusal like "/dev/sda already holds ZFS data: …" for the screen.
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

pub(in crate::tui::client) fn header(f: &mut Frame, area: Rect, title: &str, app: &App) {
    let server = server_text(&app.snap.server, app.show_tech);
    let quiet = app.quiet_text().unwrap_or_default();
    let (mark, style) = server_mark(&app.snap.server);
    let refreshing = if app.refreshing { "  · refreshing…" } else { "" };
    // The shoot day is guessed from it, so it is there on Ingest.
    let clock = match app.screen {
        Screen::Ingest => format!("  ·  {}", crate::time::now_line(app.now())),
        _ => String::new(),
    };
    let at = format!("{title}{clock}{refreshing}");
    crate::tui::widgets::header(f, area, &at, &quiet, &State { mark, style, says: &server });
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
        Screen::Ingest => ingest::draw(f, area, app),
        Screen::JobCard => jobcard::draw(f, area, app),
        Screen::Settings => settings::draw(f, area, app),
        Screen::Logging => super::logging::screen(f, area, app),
        Screen::Stub(s) => stub(f, area, app, s),
    }
    match &app.job {
        Some(j) if !j.inline && !j.quiet => job::draw(f, area, app, j),
        Some(j) if j.inline => {}
        _ => {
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
        Stub::ServerDashboard => {
            ("Server dashboard", "The server dashboard comes in Phase 2. It will open on the server over SSH (key h).")
        }
    };
    header(f, head, title, app);
    f.render_widget(Paragraph::new(format!("\n  {text}")).block(pane(title, true)), body);
    show_keys(f, foot, " Esc dashboard");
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

/// `━━━━━━──────` for a used / total ratio.
fn space_bar(used: u64, free: u64, w: usize) -> String {
    let total = used + free;
    let n = if total == 0 { 0 } else { ((used as f64 / total as f64) * w as f64).round() as usize }.min(w);
    format!("{}{}", "━".repeat(n), "─".repeat(w - n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;

    #[test]
    fn small_terminal_asks_to_resize() {
        let app = App::new(snapshot(), Vec::new());
        assert!(screen(&app, 100, 30, "small").contains("Resize the terminal"));
    }

    #[test]
    fn plain_wording_hides_paths_uuids_devices() {
        let raw = format!("Mag {F1} copied to /home/op/mvclient/staging/{F1} from /dev/sdd1 (project cce28b9f-0000-4000-8000-000000000001).");
        assert_eq!(scrub(&raw, false), "Mag 26 Nov 2026 copied to mag 26 Nov 2026 from drive (project …).");
        assert_eq!(scrub(&raw, true), raw);
        let named = "20250520_Maasai-Mara_FX6_video_cce28b9f-0000-4000-8000-000000000002";
        assert_eq!(scrub(&format!("Mag {named} synced."), false), "Mag 20 May 2025 · Maasai-Mara · FX6 synced.");
        assert_eq!(scrub(&format!("(earlier mag {named})"), false), "(earlier mag 20 May 2025 · Maasai-Mara · FX6)");
        assert_eq!(scrub(&format!("copied {named}"), false), "copied mag 20 May 2025 · Maasai-Mara · FX6");
    }
}
