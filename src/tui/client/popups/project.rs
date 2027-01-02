//! The temp project popups: the form to create or edit a local temp project (name, frame
//! rate, resolution, GOP, notes) and the question before one is deleted, with what the
//! runtime's answer does to the screen.

use super::*;
use crate::client::temps::{self, Known, Lock};
use crate::tui::forms::{Rate, ReqField};
use crate::tui::projects::on_screen;
use crate::tui::question::{answer, keys, Answer};
use crate::tui::widgets::{dim, key_words, needs_look_rows, wrap_line};

impl App {
    pub(super) fn project_form_key(&mut self, mut f: ProjectForm, k: KeyEvent) -> Option<Action> {
        f.error = None;
        match k.code {
            KeyCode::Esc => {
                self.log(if f.edit.is_some() { "edit cancelled".into() } else { "new project cancelled".into() });
                return None;
            }
            KeyCode::Up | KeyCode::BackTab => f.row = f.row.saturating_sub(1),
            KeyCode::Down | KeyCode::Tab => f.row = (f.row + 1).min(FORM_ROWS - 1),
            KeyCode::Left | KeyCode::Right if !f.text_row() => {
                let by = if k.code == KeyCode::Right { 1 } else { -1 };
                // Rows 1-3 are the requirements, after the name.
                ReqField::ALL[(f.row - 1).min(2)].step(&mut f.req, f.rate, by);
            }
            KeyCode::Backspace if f.text_row() => {
                if f.row == 0 {
                    f.name.pop();
                } else {
                    f.notes.pop();
                }
            }
            KeyCode::Char(c) if f.text_row() && !c.is_control() => {
                if f.row == 0 {
                    f.name.push(c)
                } else {
                    f.notes.push(c)
                }
            }
            KeyCode::Enter => {
                let rate = if f.rate == Rate::Needed { temps::need_rate(&f.req) } else { Ok(()) };
                let name = temps::check(&self.snap.projects, &f.name, &f.notes, f.edit.as_deref());
                match rate.and(name) {
                    Ok(name) => {
                        return Some(Action::SaveTemp {
                            id: f.edit,
                            name,
                            req: f.req,
                            notes: f.notes.trim().to_string(),
                        });
                    }
                    Err(e) => f.error = Some(e.into_msg()),
                }
            }
            _ => {}
        }
        self.popup = Some(Popup::ProjectForm(f));
        None
    }

    /// Enter deletes, Esc keeps the temp project.
    pub(super) fn delete_temp_key(&mut self, id: String, label: String, k: KeyEvent) -> Option<Action> {
        match answer(k) {
            Answer::Yes => Some(Action::DeleteTemp { id }),
            Answer::No => {
                self.log(format!("delete cancelled {label}"));
                None
            }
            Answer::NotYet => {
                self.popup = Some(Popup::DeleteTemp { id, label });
                None
            }
        }
    }

    /// `e`: edit a local temp project (only while it has no mags).
    pub(in crate::tui::client) fn edit_project(&mut self, k: Option<Known>) {
        let Some(k) = k else {
            self.popup = Some(Popup::Message(vec!["Pick a project first (Enter in Project).".into()]));
            return;
        };
        if let Some(why) = k.lock.why() {
            self.popup = Some(Popup::Message(vec![
                format!("{} cannot be edited here:", on_screen(&k.id, &k.name)),
                format!("  {why}"),
            ]));
            return;
        }
        let notes = self.snap.temp_notes.get(&k.id).cloned().unwrap_or_default();
        let req = self.snap.requirements.get(&k.id).copied().unwrap_or_default();
        self.popup = Some(Popup::ProjectForm(ProjectForm {
            edit: Some(k.id.clone()),
            name: k.name,
            rate: Rate::of(&req),
            req,
            notes,
            row: 0,
            error: None,
        }));
    }

    /// `x`: delete a local temp project (asks first).
    pub(in crate::tui::client) fn delete_project(&mut self, k: Option<Known>) {
        let Some(k) = k else {
            self.popup = Some(Popup::Message(vec!["Pick a project first (Enter in Project).".into()]));
            return;
        };
        match k.lock.why() {
            Some(why) => {
                self.popup = Some(Popup::Message(vec![
                    format!("{} cannot be deleted here:", on_screen(&k.id, &k.name)),
                    format!("  {why}"),
                ]))
            }
            None => self.popup = Some(Popup::DeleteTemp { id: k.id.clone(), label: on_screen(&k.id, &k.name) }),
        }
    }

    /// The temp project was saved (created or edited): choose it.
    pub fn temp_saved(&mut self, r: Result<crate::client::temps::Temp, String>, edited: bool) {
        match r {
            Err(e) => self.popup = Some(Popup::Message(vec!["The project was not saved:".into(), format!("  {e}")])),
            Ok(t) => {
                let k = Known {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    kind: crate::projects::Kind::Temp,
                    lock: Lock::Free,
                };
                self.reads.changed();
                self.snap.projects.retain(|p| p.id != t.id);
                self.snap.projects.push(k.clone());
                self.snap.requirements.insert(t.id.clone(), t.req);
                self.snap.temp_notes.insert(t.id.clone(), t.notes.clone());
                let what = if edited { "edited" } else { "new project" };
                self.log(format!(
                    "{what:<15} {} · requires {}",
                    on_screen(&k.id, &k.name),
                    crate::tui::forms::asks(&t.req, k.kind)
                ));
                self.project = Some(k);
            }
        }
    }

    /// The local temp was deleted.
    pub fn temp_deleted(&mut self, r: Result<crate::client::temps::Temp, String>) {
        match r {
            Err(e) => self.popup = Some(Popup::Message(vec!["The project was not deleted:".into(), format!("  {e}")])),
            Ok(t) => {
                self.reads.changed();
                self.snap.projects.retain(|p| p.id != t.id);
                if self.project.as_ref().is_some_and(|p| p.id == t.id) {
                    self.project = None;
                }
                self.log(format!("deleted         {}", on_screen(&t.id, &t.name)));
            }
        }
    }
}

pub(super) fn form_panel(fm: &ProjectForm) -> Panel {
    let [fps, res, gop] = ReqField::ALL.map(|f| (f.label(), f.value(&fm.req, fm.rate, "none"), false));
    let rows = [
        ("Name", format!("{}{}", fm.name, if fm.row == 0 { "▏" } else { "" }), true),
        fps,
        res,
        gop,
        ("Notes", format!("{}{}", fm.notes, if fm.row == 4 { "▏" } else { "" }), true),
    ];
    let (title, what) = match fm.edit {
        Some(_) => ("Edit project", "A project made here."),
        None => ("New project", "New project, made in the field."),
    };
    let what = format!("  {what} A producer approves it or merges it into another later.");
    let mut l = vec![Line::raw("")];
    l.extend(wrap_line(&Line::raw(what), 80));
    l.push(Line::raw(""));
    for (i, (label, val, _)) in rows.iter().enumerate() {
        l.push(Line::raw(format!("  {}{label:<11} {val}", sel(i == fm.row))));
    }
    l.push(Line::raw(""));
    if let Some(e) = &fm.error {
        l.extend(needs_look_rows(format!("  {e}"), 80));
        l.push(Line::raw(""));
    }
    let needs = match fm.rate {
        Rate::Needed => "Name and frame rate required · 24 25 30 50 60 · 4K HD SD · intra, long-GOP",
        Rate::FromCard => "Only a name is needed · 4K HD SD · intra, long-GOP",
        Rate::MayWait => "Only a name is needed: the first card with video sets the frame rate",
    };
    l.push(Line::styled(format!("  {needs}"), dim()));
    l.push(key_words("  ↑↓ row · type on Name / Notes · ←→ change a list · Enter save · Esc cancel"));
    (title.into(), l, 84)
}

pub(super) fn delete_panel(label: &str) -> Panel {
    let l = vec![
        Line::raw(""),
        Line::raw(format!("  Delete the project {label}?")),
        Line::raw("  It was made here and has no mags."),
        Line::raw(""),
        keys("delete it", "keep it"),
    ];
    ("Delete project".into(), l, 70)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cardinfo::Requirements;
    use crate::client::temps::{Known, Lock};

    use crate::projects::Kind;

    use crate::tui::client::tests::*;

    use std::path::PathBuf;

    #[test]
    fn temp_project_names_edit_delete_and_locks() {
        let mut app = in_ingest_with_card();
        // A name in use (any case) is refused in the form.
        press(&mut app, &[ch('n')]);
        for c in "cardtestfix".chars() {
            press(&mut app, &[ch(c)]);
        }
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Enter)]);
        assert!(
            matches!(&app.popup, Some(Popup::ProjectForm(f)) if f.error.as_deref().is_some_and(|e| e.contains("already used by CardTestFix"))),
            "{:?}",
            app.popup
        );
        assert!(press(&mut app, &[key(KeyCode::Esc)]).is_empty());
        assert!(app.popup.is_none() && app.project.is_none());
        // A real project cannot be edited or deleted on the client.
        while app.pane != Pane::Project {
            press(&mut app, &[key(KeyCode::Tab)]);
        }
        press(&mut app, &[key(KeyCode::Enter), key(KeyCode::Enter)]);
        press(&mut app, &[ch('e')]);
        assert!(
            matches!(&app.popup, Some(Popup::Message(m)) if m.join(" ").contains("in Projects")),
            "{:?}",
            app.popup
        );
        press(&mut app, &[key(KeyCode::Esc), key(KeyCode::Char('x'))]);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m.join(" ").contains("cannot be deleted")));
        press(&mut app, &[key(KeyCode::Esc)]);
        // A local temp: e edits (prefilled), Delete asks first.
        let fps25 = Requirements { fps: Some(25), ..Default::default() };
        app.snap.temp_notes.insert(TEMP_ID.into(), "B unit".into());
        app.temp_saved(Ok(saved("Night", fps25, "B unit")), false);
        press(&mut app, &[ch('e')]);
        assert!(
            matches!(&app.popup, Some(Popup::ProjectForm(f)) if f.edit.as_deref() == Some(TEMP_ID) && f.name == "Night" && f.notes == "B unit" && f.req == fps25)
        );
        for c in " 2".chars() {
            press(&mut app, &[ch(c)]);
        }
        let acts = press(&mut app, &[key(KeyCode::Enter)]);
        let [Action::SaveTemp { id: Some(id), name, .. }] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((id.as_str(), name.as_str()), (TEMP_ID, "Night 2"));
        app.temp_saved(Ok(saved("Night 2", fps25, "B unit")), true);
        assert_eq!(app.project.as_ref().map(crate::tui::projects::listed).as_deref(), Some("Night 2 · made here"));
        // In the dropdown: where it is from, requirements, keys.
        press(&mut app, &[key(KeyCode::Enter)]);
        assert!(
            matches!(&app.popup, Some(Popup::Picker { items, .. }) if items[0] == "CardTestFix" && items[1] == "Night 2 · made here  · requires 25 fps  · e edit, x delete"),
            "{:?}",
            app.popup
        );
        press(&mut app, &[key(KeyCode::Esc)]);
        press(&mut app, &[key(KeyCode::Char('x'))]);
        assert!(matches!(&app.popup, Some(Popup::DeleteTemp { .. })));
        let sc = screen(&app, 150, 42, "delete-temp");
        assert!(sc.contains("Delete the project Night 2?") && sc.contains("It was made here and has no mags."), "{sc}");
        assert!(press(&mut app, &[ch('n'), key(KeyCode::Esc)]).is_empty(), "Esc keeps it");
        assert!(app.popup.is_none() && app.project.is_some());
        let acts = press(&mut app, &[key(KeyCode::Char('x')), key(KeyCode::Enter)]);
        assert!(matches!(acts.as_slice(), [Action::DeleteTemp { id }] if id == TEMP_ID));
        app.temp_deleted(Ok(saved("Night 2", fps25, "")));
        assert!(app.project.is_none() && app.snap.projects.len() == 1);
        // Locked: a mag assigned here, or on the server.
        for (lock, want) in [(Lock::Pending(1), "locked: 1 mag"), (Lock::OnServer, "on the server")] {
            let k = Known { id: TEMP_ID.into(), name: "Night".into(), kind: Kind::Temp, lock };
            app.snap.projects.retain(|p| p.id != TEMP_ID);
            app.snap.projects.push(k.clone());
            app.project = Some(k);
            press(&mut app, &[ch('e')]);
            assert!(
                matches!(&app.popup, Some(Popup::Message(m)) if m.join(" ").contains(want)),
                "{want}: {:?}",
                app.popup
            );
            press(&mut app, &[key(KeyCode::Esc), key(KeyCode::Char('x'))]);
            assert!(matches!(&app.popup, Some(Popup::Message(m)) if m.join(" ").contains(want)));
            press(&mut app, &[key(KeyCode::Esc)]);
        }
        // A refresh keeps the choice with its new state, or drops it when it is gone.
        let mut s = app.snap.clone();
        s.projects.retain(|p| p.id != TEMP_ID);
        app.set_snapshot(s);
        assert!(app.project.is_none());
    }

    #[test]
    fn a_card_of_photos_only_asks_no_frame_rate_and_the_first_video_sets_it() {
        let mut app = in_ingest_with_card();
        let path = app.source.clone().unwrap();
        let mut photos = preview(&path);
        photos.summary = crate::cardinfo::Summary { photos: 9, ..crate::cardinfo::summarize_stored(&[]) };
        app.set_preview(path.clone(), Ok(photos));
        press(&mut app, &[ch('n')]);
        for c in "Stills".chars() {
            press(&mut app, &[ch(c)]);
        }
        let sc = screen(&app, 120, 36, "photo-project-form");
        assert!(sc.contains("◀ not set yet ▶") && sc.contains("Only a name is needed"), "{sc}");
        let acts = press(&mut app, &[key(KeyCode::Enter)]);
        assert!(matches!(acts.as_slice(), [Action::SaveTemp { req, .. }] if req.is_empty()), "{acts:?}");
        app.temp_saved(Ok(saved("Stills", Requirements::default(), "")), false);
        let sc = screen(&app, 120, 36, "photo-project");
        assert!(sc.contains("not set yet") && !sc.contains("Requires   none"), "{sc}");
        // A card with video next: its rate becomes the project's.
        app.set_preview(path.clone(), Ok(preview(&path)));
        assert!(screen(&app, 120, 36, "photo-project-video").contains("Frame rate 25 fps, from this card"));
        // Clips of several rates: the one question, with the commonest first.
        let mut mixed = preview(&path);
        let clip = |r: &str| (Some(r.to_string()), None, None);
        mixed.summary = crate::cardinfo::summarize_stored(&[clip("25"), clip("50"), clip("50")]);
        app.set_preview(path, Ok(mixed));
        press(&mut app, &[ch('n')]);
        let sc = screen(&app, 120, 36, "mixed-project-form");
        assert!(sc.contains("Frame rate  ◀ 50 fps ▶") && sc.contains("Name and frame rate required"), "{sc}");
    }

    #[test]
    fn requirements_warning_is_shown_and_new_project_carries_them() {
        // Existing project requires HD; the card is 4K: warning, not a stop.
        let mut s = snapshot();
        s.requirements.insert(
            "cce28b9f-0000-4000-8000-000000000001".into(),
            crate::cardinfo::Requirements::parse("fps=25 res=HD"),
        );
        let mut app = App::new(s, Vec::new());
        press(&mut app, &[ch('i'), key(KeyCode::Enter)]);
        let path = PathBuf::from("/media/op/A7SIII_128");
        app.set_preview(path.clone(), Ok(preview(&path)));
        app.details.location = Some("Maasai-Mara".into());
        press(&mut app, &[key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Enter), key(KeyCode::Enter)]);
        let sc = screen(&app, 150, 42, "requirements-warning");
        for want in [
            "Requires   25 fps · HD",
            "Camera footage does not meet project",
            "Not a hard stop. Logged to the project.",
            "Resolution   4K  (project requires HD)",
        ] {
            assert!(crate::tui::testing::row_has(&sc, want), "misses {want:?}\n{sc}");
        }
        assert!(
            crate::tui::testing::row_has(&sc, "Frame rate   25 fps") && !sc.contains("project requires 25 fps"),
            "{sc}"
        );
        assert!(app.missing().is_empty(), "not a hard stop");
        assert!(screen(&app, 120, 36, "requirements-warning-small").contains("Camera footage does not meet"));
        // A new temp project: the frame rate is the card's (←→ leave it); the resolution
        // from the fixed list, none, 4K … cycling back to SD.
        press(&mut app, &[ch('n')]);
        for c in "Night".chars() {
            press(&mut app, &[ch(c)]);
        }
        press(
            &mut app,
            &[key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Down), key(KeyCode::Left)],
        );
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Down)]);
        for c in "B unit".chars() {
            press(&mut app, &[ch(c)]);
        }
        let sc = screen(&app, 150, 42, "temp-project-form");
        for want in [
            "New project, made in the field. A producer approves it or merges it into",
            "Name        Night",
            "Frame rate  25 fps, from this card",
            "Resolution  ◀ SD ▶",
            "GOP         ◀ none ▶",
            "Notes       B unit",
        ] {
            assert!(crate::tui::testing::row_has(&sc, want), "form misses {want:?}\n{sc}");
        }
        let acts = press(&mut app, &[key(KeyCode::Enter)]);
        let [Action::SaveTemp { id: None, req, notes, .. }] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((req.render().as_str(), notes.as_str()), ("fps=25 res=SD", "B unit"));
        app.temp_saved(Ok(saved("Night", *req, "B unit")), false);
        assert_eq!(app.requirements().render(), "fps=25 res=SD");
        let sc = screen(&app, 150, 42, "temp-project-chosen");
        assert!(
            crate::tui::testing::row_has(&sc, "Project    Night") && sc.contains("made here · e edit · x delete"),
            "{sc}"
        );
    }
}
