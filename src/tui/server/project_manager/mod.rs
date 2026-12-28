//! The Project manager (PLAN.md "Project manager — Phase 2"): its keys, the merge popup and
//! the create / edit form, and the requests they send. Files: this one, `view`.

use super::*;
use crate::tui::forms::ReqField;
use crate::tui::nav;
use crate::tui::question::Question;

pub mod log;
pub mod view;

impl App {
    pub(super) fn projects_key(&mut self, k: KeyEvent) -> Option<Action> {
        let n = self.data.projects.len();
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            c if nav::moves(c) => {
                self.sel = nav::step(c, self.sel, n);
                None
            }
            KeyCode::Char('r') => Some(Action::Refresh),
            KeyCode::Char('l') => self.open_lists(),
            KeyCode::Enter => self.open_project_log(),
            KeyCode::Char('n') => {
                if !self.busy() {
                    self.popup = Some(Popup::Form(Form {
                        mode: FormMode::Create,
                        project: None,
                        name: String::new(),
                        req: Requirements::default(),
                        notes: String::new(),
                        row: 0,
                        error: None,
                    }));
                }
                None
            }
            KeyCode::Char(c @ ('e' | 'a' | 'm' | 'c')) => {
                let p = self.selected().cloned()?;
                if self.busy() {
                    return None;
                }
                if p.kind == Kind::Unassigned {
                    self.popup = Some(Popup::Message(vec![crate::projects::UNASSIGNED_FIXED.into()]));
                    return None;
                }
                self.popup = Some(match (c, p.open, p.kind) {
                    ('e', true, _) => Popup::Form(Form {
                        mode: FormMode::Edit,
                        name: p.name.clone(),
                        req: p.requirements,
                        notes: String::new(),
                        row: 0,
                        error: None,
                        project: Some(p),
                    }),
                    ('a', true, Kind::Temp) => Popup::Form(Form {
                        mode: FormMode::Approve,
                        name: p.name.clone(),
                        req: p.requirements,
                        notes: String::new(),
                        row: 0,
                        error: None,
                        project: Some(p),
                    }),
                    ('m', true, Kind::Temp) => {
                        let into: Vec<Project> =
                            self.data.projects.iter().filter(|q| q.open && q.kind == Kind::Real).cloned().collect();
                        if into.is_empty() {
                            Popup::Message(vec!["There is no open real project to merge into. Create one (n), or approve this temp (a).".into()])
                        } else {
                            Popup::Merge { temp: p, into, sel: 0 }
                        }
                    }
                    // serve refuses it: said before the question, in serve's words.
                    ('c', true, Kind::Temp) if p.mags > 0 => Popup::Message(vec![format!(
                        "{} holds {mags}; a temp with mags is merged (m) or approved (a), not closed.",
                        p.label(),
                        mags = crate::util::count(p.mags, "mag")
                    )]),
                    ('c', _, _) => {
                        let action = if p.open { RequestAction::Close } else { RequestAction::Reopen };
                        let r = Request::on_project(action, &p.id).ok()?;
                        let what = if p.open {
                            format!("Close {}? It is hidden from ingest; files do not move.", p.label())
                        } else {
                            format!("Reopen {}? It is offered at ingest again.", p.label())
                        };
                        Popup::Confirm(Question {
                            text: vec![what],
                            yes: if p.open { "close it" } else { "reopen it" },
                            reqs: vec![r],
                        })
                    }
                    ('e', false, _) => {
                        Popup::Message(vec![format!("{} is closed; reopen it (c) to change it.", p.label())])
                    }
                    (_, false, _) => Popup::Message(vec![format!("{} is closed.", p.label())]),
                    (_, true, Kind::Real) => Popup::Message(vec![format!(
                        "{} is a real project; approve (a) and merge (m) are for temp projects (T).",
                        p.label()
                    )]),
                    _ => return None,
                });
                None
            }
            _ => None,
        }
    }

    /// The merge popup: pick the project a temp goes into, then confirm.
    pub(super) fn merge_key(
        &mut self,
        temp: Project,
        into: Vec<Project>,
        mut sel: usize,
        k: KeyEvent,
    ) -> Option<Action> {
        match k.code {
            KeyCode::Esc => None,
            c if nav::moves(c) => {
                sel = nav::step(c, sel, into.len());
                self.popup = Some(Popup::Merge { temp, into, sel });
                None
            }
            KeyCode::Enter => {
                let target = &into[sel];
                let r = Request::merge(&temp.id, &target.id).ok()?;
                let mut text = vec![
                    format!("Merge {} into {}?", temp.label(), target.name),
                    format!(
                        "Its {mags} move to {}; their cards are rewritten; the temp is closed.",
                        target.name,
                        mags = crate::util::count(temp.mags, "mag")
                    ),
                ];
                if !target.requirements.is_empty() && target.requirements != temp.requirements {
                    text.push(format!(
                        "Requirements differ ({} vs {}): mags that do not meet them are logged to {}.",
                        temp.requirements.display(),
                        target.requirements.display(),
                        target.name
                    ));
                }
                self.popup = Some(Popup::Confirm(Question { text, yes: "merge them", reqs: vec![r] }));
                None
            }
            _ => {
                self.popup = Some(Popup::Merge { temp, into, sel });
                None
            }
        }
    }

    /// The create / edit form: rows, cycling the requirements, Enter sends.
    pub(super) fn form_key(&mut self, mut f: Form, k: KeyEvent) -> Option<Action> {
        f.error = None;
        match k.code {
            // A changed form asks first, so typed text is not lost to a stray Esc.
            KeyCode::Esc if f.changed() => {
                self.popup = Some(Popup::Discard(f));
                return None;
            }
            KeyCode::Esc => return None,
            KeyCode::Up | KeyCode::BackTab => f.row = f.row.saturating_sub(1),
            KeyCode::Down | KeyCode::Tab => f.row = (f.row + 1).min(f.rows() - 1),
            KeyCode::Left | KeyCode::Right if !f.text_row() => {
                let by = if k.code == KeyCode::Right { 1 } else { -1 };
                // Rows 1-3 are the requirements, after the name.
                ReqField::ALL[(f.row - 1).min(2)].step(&mut f.req, by);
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
            KeyCode::Enter => match form_requests(&f) {
                Ok(reqs) => return Some(Action::Submit(reqs)),
                Err(e) => f.error = Some(e),
            },
            _ => {}
        }
        self.popup = Some(Popup::Form(f));
        None
    }
}

/// The request(s) a form sends. Checks what the screen can check; serve checks again.
pub fn form_requests(f: &Form) -> std::result::Result<Vec<Request>, String> {
    let name = f.name.trim().to_string();
    if name.is_empty() {
        return Err("a project needs a name".into());
    }
    crate::textfile::check_card_field("project name", &name).map_err(|e| e.into_msg())?;
    crate::textfile::check_card_field("project notes", &f.notes).map_err(|e| e.into_msg())?;
    let made = |r: crate::error::Result<Request>| r.map_err(|e| e.into_msg());
    match (f.mode, &f.project) {
        (FormMode::Create, _) => {
            if f.req.fps.is_none() {
                return Err(format!("a frame rate is required ({})", crate::cardinfo::fps_choices()));
            }
            Ok(vec![made(Request::create(&name, Some(f.req), f.notes.trim()))?])
        }
        (FormMode::Approve, Some(p)) => {
            // The temp's own name is kept: none is sent.
            let new_name = if name != p.name { name.as_str() } else { "" };
            Ok(vec![made(Request::named(RequestAction::Approve, &p.id, new_name))?])
        }
        (FormMode::Edit, Some(p)) => {
            if f.req.fps.is_none() {
                return Err(format!("a frame rate is required ({})", crate::cardinfo::fps_choices()));
            }
            let mut v = Vec::new();
            if name != p.name {
                v.push(made(Request::named(RequestAction::Rename, &p.id, &name))?);
            }
            if f.req != p.requirements {
                v.push(made(Request::requirements(&p.id, f.req))?);
            }
            if v.is_empty() {
                return Err("nothing changed".into());
            }
            Ok(v)
        }
        _ => Err("no project".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, ch, key, press, screen};
    use super::*;

    #[test]
    fn create_needs_name_and_fps() {
        let mut a = app();
        press(&mut a, &[ch('m'), ch('n')]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&a.popup, Some(Popup::Form(f)) if f.error.as_deref() == Some("a project needs a name")));
        for c in "Summer".chars() {
            press(&mut a, &[ch(c)]);
        }
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(
            matches!(&a.popup, Some(Popup::Form(f)) if f.error.as_deref().is_some_and(|e| e.contains("frame rate")))
        );
        press(
            &mut a,
            &[key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Down), key(KeyCode::Right), key(KeyCode::Right)],
        );
        let s = screen(&a, 120, 36);
        assert!(
            s.contains("New real project") && s.contains("Frame rate  ◀ 24 fps ▶") && s.contains("Resolution  ◀ HD ▶"),
            "{s}"
        );
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down)]);
        for c in "B cam".chars() {
            press(&mut a, &[ch(c)]);
        }
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (
                r[0].action.as_str(),
                r[0].project_body().unwrap().name.as_str(),
                r[0].project_body().unwrap().notes.as_str()
            ),
            ("create", "Summer", "B cam")
        );
        assert_eq!(r[0].project_body().unwrap().requirements.unwrap().render(), "fps=24 res=HD");
    }

    #[test]
    fn temp_actions_merge_approve_and_real_refusals() {
        let mut a = app();
        press(&mut a, &[ch('m')]);
        // On a real project: approve / merge explain themselves.
        press(&mut a, &[ch('a')]);
        assert!(
            matches!(&a.popup, Some(Popup::Message(m)) if m[0].contains("approve (a) and merge (m) are for temp projects"))
        );
        press(&mut a, &[key(KeyCode::Esc)]);
        // The temp: merge into the open real project, confirm, send.
        press(&mut a, &[key(KeyCode::Down), ch('m')]);
        assert!(screen(&a, 120, 36).contains("Merge Night (T) (2 mags) into:"));
        press(&mut a, &[key(KeyCode::Enter)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Merge Night (T) into ACME?") && s.contains("Enter merge them"), "{s}");
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (
                r[0].action.as_str(),
                r[0].project_body().unwrap().project.as_str(),
                r[0].project_body().unwrap().target.as_str()
            ),
            ("merge", a.data.projects[1].id.as_str(), a.data.projects[0].id.as_str())
        );
        // A temp with mags is not closed: said at once, no question.
        press(&mut a, &[ch('c')]);
        assert!(
            matches!(&a.popup, Some(Popup::Message(m)) if m[0] == "Night (T) holds 2 mags; a temp with mags is merged (m) or approved (a), not closed."),
            "{:?}",
            a.popup
        );
        press(&mut a, &[key(KeyCode::Esc)]);
        // Approve under a new name.
        press(&mut a, &[ch('a')]);
        for _ in 0.."Night".len() {
            press(&mut a, &[key(KeyCode::Backspace)]);
        }
        for c in "Night 2026".chars() {
            press(&mut a, &[ch(c)]);
        }
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!((r[0].action.as_str(), r[0].project_body().unwrap().name.as_str()), ("approve", "Night 2026"));
        // Edit: rename and requirements are two requests; nothing changed is refused.
        press(&mut a, &[ch('e')]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&a.popup, Some(Popup::Form(f)) if f.error.as_deref() == Some("nothing changed")));
        press(&mut a, &[ch('X'), key(KeyCode::Down), key(KeyCode::Right)]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(r.iter().map(|x| x.action.as_str()).collect::<Vec<_>>(), vec!["rename", "requirements"]);
        // Esc on a changed form asks first; any key but y goes back to it.
        press(&mut a, &[ch('e'), ch('Z'), key(KeyCode::Esc)]);
        assert!(screen(&a, 120, 36).contains("Discard what was typed in Edit"), "{}", screen(&a, 120, 36));
        press(&mut a, &[ch('n')]);
        assert!(matches!(&a.popup, Some(Popup::Form(f)) if f.name.ends_with('Z')), "back to the form, text kept");
        press(&mut a, &[key(KeyCode::Esc), key(KeyCode::Enter)]);
        assert!(a.popup.is_none(), "discarded");
        press(&mut a, &[ch('e'), key(KeyCode::Esc)]);
        assert!(a.popup.is_none(), "an unchanged form closes at once");
        // Close / reopen asks first.
        press(&mut a, &[key(KeyCode::Down), ch('c')]);
        assert!(
            matches!(&a.popup, Some(Popup::Confirm(q)) if q.text[0].starts_with("Reopen Old?") && q.reqs[0].action == RequestAction::Reopen)
        );
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none());
    }
}
