//! The client TUI's popups: their keys (popup_key) and their drawing (draw). A popup
//! takes the keys while it is open; Esc closes it (and logs what was cancelled).

mod clean;
mod confirm;
mod jobcard;
mod password;
mod prepare;
mod project;

use super::app::*;
use super::data::DriveRow;
use super::view::*;
use crate::tui::widgets::{dim, popup_frame, sel, warn};
use crate::util::human;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::Frame;

/// A popup's title, lines and width.
type Panel = (String, Vec<Line<'static>>, u16);

impl App {
    pub(in crate::tui::client) fn popup_key(&mut self, k: KeyEvent) -> Option<Action> {
        let popup = self.popup.take().expect("popup");
        match popup {
            Popup::Message(_) | Popup::Help(_) | Popup::Log => None, // any key closes
            Popup::Password { .. } => None,                          // handled in password_key
            Popup::Redump { args, text } => self.redump_key(args, text, k),
            Popup::Mixed { args, models } => self.mixed_key(args, models, k),
            Popup::ProjectForm(f) => self.project_form_key(f, k),
            Popup::JobCard { project, req, row, .. } => self.jobcard_popup_key(project, req, row, k),
            Popup::DeleteTemp { id, label } => self.delete_temp_key(id, &label, k),
            Popup::Input { kind, mut text } => {
                match k.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => return self.input_done(kind, text.trim().to_string()),
                    KeyCode::Backspace => {
                        text.pop();
                        self.popup = Some(Popup::Input { kind, text });
                    }
                    KeyCode::Char(c) if !c.is_control() => {
                        text.push(c);
                        self.popup = Some(Popup::Input { kind, text });
                    }
                    _ => self.popup = Some(Popup::Input { kind, text }),
                }
                None
            }
            Popup::Picker { field, items, mut sel } => {
                match k.code {
                    KeyCode::Esc => {}
                    KeyCode::Up => {
                        sel = sel.saturating_sub(1);
                        self.popup = Some(Popup::Picker { field, items, sel });
                    }
                    KeyCode::Down => {
                        sel = (sel + 1).min(items.len().saturating_sub(1));
                        self.popup = Some(Popup::Picker { field, items, sel });
                    }
                    KeyCode::Enter if field == Field::Project => {
                        let list = self.projects();
                        match list.get(sel).cloned() {
                            Some(p) => {
                                self.project = Some(p);
                                self.project_sel = sel;
                            }
                            None => self.popup = Some(Popup::ProjectForm(ProjectForm::new())),
                        }
                    }
                    KeyCode::Char('e') if field == Field::Project => {
                        let p = self.projects().get(sel).cloned();
                        match p {
                            Some(p) => self.edit_project(Some(p)),
                            None => self.popup = Some(Popup::Picker { field, items, sel }),
                        }
                    }
                    KeyCode::Delete if field == Field::Project => {
                        let p = self.projects().get(sel).cloned();
                        match p {
                            Some(p) => self.delete_project(Some(p)),
                            None => self.popup = Some(Popup::Picker { field, items, sel }),
                        }
                    }
                    KeyCode::Enter => {
                        let v = items[sel].clone();
                        match field {
                            Field::Camera => self.set_camera(&v),
                            Field::Format => self.details.format = v,
                            Field::Gamma => self.details.gamma = v,
                            Field::Gamut => self.details.gamut = v,
                            _ => {}
                        }
                    }
                    _ => self.popup = Some(Popup::Picker { field, items, sel }),
                }
                None
            }
            Popup::Clean { label, mags } => self.clean_key(label, mags, k),
            Popup::Prepare(p) => self.prepare_key(p, k),
        }
    }
}

pub(in crate::tui::client) fn draw(f: &mut Frame, area: Rect, app: &App, p: &Popup) {
    let tech = app.show_tech;
    let (title, lines, w): (String, Vec<Line>, u16) = match p {
        Popup::Help(screen) => {
            let (t, h) = help_lines(*screen);
            let mut l: Vec<Line> = vec![Line::raw("")];
            l.extend(h.into_iter().map(Line::raw));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            (t, l, 96)
        }
        Popup::Log => {
            let mut l: Vec<Line> = vec![Line::raw("")];
            if app.log.is_empty() {
                l.push(Line::styled("  nothing logged yet", dim()));
            }
            l.extend(app.log.iter().rev().take(24).rev().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            ("Ingest log".into(), l, 110)
        }
        Popup::ProjectForm(fm) => project::form_panel(fm),
        Popup::JobCard { project, req, row, error } => jobcard::panel(project, req, *row, error.as_deref()),
        Popup::DeleteTemp { label, .. } => project::delete_panel(label),
        Popup::Redump { text, .. } => confirm::redump_panel(text),
        Popup::Mixed { models, args } => confirm::mixed_panel(models, args),
        Popup::Message(m) => {
            let mut l: Vec<Line> = vec![Line::raw("")];
            l.extend(m.iter().map(|s| Line::raw(format!("  {}", scrub(s, tech)))));
            l.push(Line::raw(""));
            l.push(Line::styled("  any key closes", dim()));
            ("Magvault".into(), l, 84)
        }
        Popup::Password { op, text } => password::panel(op, text),
        Popup::Input { kind, text } => {
            let what = match kind {
                InputKind::ManualPath => "Card path (a mounted card or a folder)",
                InputKind::ShootDate => "Shoot day (DD/MM/YYYY or YYYY-MM-DD)",
                InputKind::Notes => "Mag notes (optional)",
                InputKind::SetLabel => "Set label (A-Z, 0-9, '-', up to 12)",
                InputKind::Model => "Camera model as you name it (empty = keep what the card says)",
            };
            let l = vec![
                Line::raw(""),
                Line::raw(format!("  {what}")),
                Line::raw(""),
                Line::raw(format!("  > {text}▏")),
                Line::raw(""),
                Line::styled("  Enter accept · Esc cancel", dim()),
            ];
            ("Input".into(), l, 80)
        }
        Popup::Picker { field, items, sel: s } => {
            let name = match field {
                Field::Project => "Project",
                Field::Camera => "Camera profile",
                Field::Format => "File format",
                Field::Gamma => "Gamma",
                Field::Gamut => "Gamut",
                _ => "",
            };
            let mut l = vec![Line::raw("")];
            for (i, it) in items.iter().enumerate() {
                l.push(Line::raw(format!("  {}{it}", sel(i == *s))));
            }
            l.push(Line::raw(""));
            l.push(Line::styled(
                if *field == Field::Project {
                    "  open projects only · (T) temp · Enter pick · e edit · Del delete · Esc cancel"
                } else {
                    "  values from existing profiles only · Enter pick · Esc cancel"
                },
                dim(),
            ));
            (name.into(), l, 70)
        }
        Popup::Clean { label, mags } => clean::panel(label, *mags),
        Popup::Prepare(ps) => prepare::panel(app, ps),
    };
    popup_frame(f, area, &title, lines, w);
}

/// Next / previous value of a fixed list with no "none" (FPS is required).
fn cycle_some<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    match cur.and_then(|c| list.iter().position(|x| *x == c)) {
        None => Some(if fwd { list[0] } else { list[list.len() - 1] }),
        Some(i) => Some(list[if fwd { (i + 1) % list.len() } else { (i + list.len() - 1) % list.len() }]),
    }
}

/// Next / previous value of a fixed list, with "none" before the first.
fn cycle<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    let pos = cur.and_then(|c| list.iter().position(|x| *x == c));
    let n = list.len() + 1; // slot 0 = none
    let i = pos.map(|p| p + 1).unwrap_or(0);
    let j = if fwd { (i + 1) % n } else { (i + n - 1) % n };
    if j == 0 {
        None
    } else {
        Some(list[j - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tui::client::tests::*;

    #[test]
    fn details_pickers_offer_profile_values_only_and_new_project() {
        let mut app = in_ingest_with_card();
        while app.pane != Pane::Details {
            press(&mut app, &[key(KeyCode::Tab)]);
        }
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Enter)]); // Format
        assert!(
            matches!(&app.popup, Some(Popup::Picker { items, .. }) if items == &vec!["XAVC S".to_string(), "ProRes RAW".to_string()])
        );
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Enter)]);
        assert_eq!(app.details.format, "ProRes RAW");
        // Shoot day typed: passed as --shoot-date.
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Down), key(KeyCode::Enter)]);
        for _ in 0..10 {
            press(&mut app, &[key(KeyCode::Backspace)]);
        }
        for c in "2026-11-20".chars() {
            press(&mut app, &[ch(c)]);
        }
        press(&mut app, &[key(KeyCode::Enter)]);
        assert_eq!(app.details.shoot_date, "2026-11-20");
        // n: the temp project screen; name and frame rate required.
        press(&mut app, &[ch('n')]);
        for c in "Night".chars() {
            press(&mut app, &[ch(c)]);
        }
        assert!(press(&mut app, &[key(KeyCode::Enter)]).is_empty(), "no frame rate: not saved");
        assert!(
            matches!(&app.popup, Some(Popup::ProjectForm(f)) if f.error.as_deref().is_some_and(|e| e.contains("frame rate")))
        );
        let acts = press(&mut app, &[key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Enter)]);
        let [Action::SaveTemp { id: None, name, req, notes }] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((name.as_str(), req.render().as_str(), notes.as_str()), ("Night", "fps=24", ""));
        app.temp_saved(Ok(saved("Night", *req, "")), false);
        let acts = press(&mut app, &[ch('p')]);
        let [Action::Pull(a)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (a.base.project.as_deref(), a.base.project_id.as_deref()),
            (None, Some(TEMP_ID)),
            "every project has a UUID"
        );
        assert!(a.base.requirements.is_none());
        assert_eq!(a.base.shoot_date.as_deref(), Some("2026-11-20"));
        assert_eq!(a.base.format.as_deref(), Some("ProRes RAW"));
    }
}
