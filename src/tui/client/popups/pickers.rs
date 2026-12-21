//! The pickers and the text inputs of Ingest: a list of values from the camera profile
//! (or the projects, with e edit and Del delete), and a line to type (card path, shoot day,
//! notes, set label, camera model). Enter takes the value, Esc leaves it unchanged.

use super::*;
use crate::fieldset;
use std::path::PathBuf;

impl App {
    pub(super) fn input_key(&mut self, kind: InputKind, mut text: String, k: KeyEvent) -> Option<Action> {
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

    pub(super) fn picker_key(
        &mut self,
        field: Field,
        items: Vec<String>,
        mut sel: usize,
        k: KeyEvent,
    ) -> Option<Action> {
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
                    Field::Location => self.details.location = Some(v),
                    // The last choice is "not on the list": no operator.
                    Field::Operator => {
                        self.details.operator = self.snap.lists.people.get(sel).map(|p| p.id.clone());
                    }
                    _ => {}
                }
            }
            _ => self.popup = Some(Popup::Picker { field, items, sel }),
        }
        None
    }

    pub(in crate::tui::client) fn input_done(&mut self, kind: InputKind, text: String) -> Option<Action> {
        match kind {
            InputKind::ManualPath => {
                if text.is_empty() {
                    return None;
                }
                let p = PathBuf::from(&text);
                if !p.is_dir() {
                    self.popup = Some(Popup::Message(vec![format!("{text} is not a directory")]));
                    return None;
                }
                return self.choose_source(p);
            }
            InputKind::ShootDate => {
                let Some(iso) = self.snap.display.read_date(&text) else {
                    let example = self.snap.display.date(2026, 11, 27);
                    self.popup = Some(Popup::Message(vec![format!("{text:?} is not a date (e.g. {example})")]));
                    return None;
                };
                self.details.shoot_date = iso;
                self.details.shoot_src = "given".into();
                self.details.shoot_edited = true;
            }
            InputKind::Model => {
                if text.contains('|') || text.chars().any(char::is_control) {
                    self.popup = Some(Popup::Message(vec!["The model name cannot contain '|'.".into()]));
                    return None;
                }
                self.details.model = (!text.is_empty()).then_some(text);
            }
            InputKind::Notes => {
                if text.contains('|') || text.chars().any(char::is_control) {
                    self.popup = Some(Popup::Message(vec!["Notes cannot contain '|'.".into()]));
                    return None;
                }
                self.details.notes = text;
            }
            InputKind::SetLabel => {
                let label = text.to_uppercase();
                let mut back = self.prepare_stash.take();
                if !fieldset::valid_label(&label) {
                    self.popup = Some(Popup::Message(vec![format!(
                        "set label {label:?}: use A-Z, 0-9 and '-', at most 12 characters"
                    )]));
                    return None;
                }
                if let Some(Popup::Prepare(p)) = &mut back {
                    p.label = label;
                }
                self.popup = back;
            }
        }
        None
    }
}

pub(super) fn input_panel(kind: InputKind, text: &str) -> Panel {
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

/// `lists_from`: why the lists may be short here (empty: the server's, just read), said in
/// the footer of the Location and Operator pickers.
pub(super) fn picker_panel(field: Field, items: &[String], s: usize, lists_from: &str) -> Panel {
    let name = match field {
        Field::Project => "Project",
        Field::Camera => "Camera profile",
        Field::Format => "File format",
        Field::Gamma => "Gamma",
        Field::Gamut => "Gamut",
        Field::Location => "Location",
        Field::Operator => "Camera operator",
        _ => "",
    };
    let mut l = vec![Line::raw("")];
    for (i, it) in items.iter().enumerate() {
        l.push(Line::raw(format!("  {}{it}", sel(i == s))));
    }
    l.push(Line::raw(""));
    let foot = match field {
        Field::Project => "  open projects only · (T) temp · Enter pick · e edit · Del delete · Esc cancel".to_string(),
        // Offline: the copy this client keeps, with its time.
        Field::Location | Field::Operator if !lists_from.is_empty() => {
            format!("  {lists_from} · Enter pick · Esc cancel")
        }
        Field::Location | Field::Operator => "  the server's list only · Enter pick · Esc cancel".to_string(),
        _ => "  values from existing profiles only · Enter pick · Esc cancel".to_string(),
    };
    l.extend(crate::tui::widgets::wrap_line(&Line::styled(foot, dim()), 66));
    (name.into(), l, 70)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tui::client::tests::*;

    #[test]
    fn location_and_operator_are_picked_from_the_synced_lists_and_pull_passes_them() {
        let mut app = in_ingest_with_card();
        app.details.location = None;
        assert!(app.missing().contains(&"location".to_string()));
        while app.pane != Pane::Details {
            press(&mut app, &[key(KeyCode::Tab)]);
        }
        let to = |app: &mut App, f: Field| {
            let want = FIELDS.iter().position(|x| *x == f).unwrap();
            for _ in 0..FIELDS.len() {
                let k = if app.detail_sel < want { KeyCode::Down } else { KeyCode::Up };
                if app.detail_sel != want {
                    press(app, &[key(k)]);
                }
            }
            assert_eq!(FIELDS[app.detail_sel], f);
        };
        to(&mut app, Field::Location);
        press(&mut app, &[key(KeyCode::Enter)]);
        assert!(matches!(&app.popup, Some(Popup::Picker { items, .. }) if items == &vec!["Maasai-Mara".to_string()]));
        press(&mut app, &[key(KeyCode::Enter)]);
        assert_eq!(app.details.location.as_deref(), Some("Maasai-Mara"));
        to(&mut app, Field::Operator);
        press(&mut app, &[key(KeyCode::Enter)]);
        assert!(
            matches!(&app.popup, Some(Popup::Picker { items, .. }) if items.last().map(String::as_str) == Some(crate::ingest::NOT_ON_LIST))
        );
        press(&mut app, &[key(KeyCode::Enter)]);
        let anna = "cce28b9f-0000-4000-8000-0000000000b1";
        assert_eq!(app.details.operator.as_deref(), Some(anna));
        let s = screen(&app, 150, 42, "location-operator");
        assert!(s.contains("Operator   Anna Kirui") && s.contains("folder 20110430_Maasai-Mara_"), "{s}");
        // The last choice: nobody on the list.
        press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Down), key(KeyCode::Enter)]);
        assert_eq!(app.details.operator, None);
        app.details.operator = Some(anna.into());
        app.project = app.snap.projects.first().cloned();
        let a = app.pull_args().unwrap();
        assert_eq!((a.base.location.as_deref(), a.base.operator.as_deref()), (Some("Maasai-Mara"), Some(anna)));
        // Offline: the footer says it is this client's copy, with its time.
        app.snap.lists.why_short =
            "this client's list, synced 21/12/2026 16:21: connect and sync for the server's".into();
        to(&mut app, Field::Location);
        press(&mut app, &[key(KeyCode::Enter)]);
        let s = screen(&app, 150, 42, "location-offline");
        assert!(
            s.contains("this client's list, synced 21/12/2026 16:21") && !s.contains("the server's list only"),
            "{s}"
        );
        press(&mut app, &[key(KeyCode::Esc)]);
        // No list on this client: say why, offer nothing.
        app.snap.lists = crate::ingest::PickLists { why_short: "never synced".into(), ..Default::default() };
        to(&mut app, Field::Location);
        press(&mut app, &[key(KeyCode::Enter)]);
        assert!(
            matches!(&app.popup, Some(Popup::Message(m)) if m[0] == "No locations on this client's list (never synced).")
        );
    }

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
