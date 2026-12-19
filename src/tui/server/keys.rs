//! Keys of the server TUI: the dashboard, the Project manager and its popups, the Encoder and
//! its new-job steps. A key changes the screen state or returns an [`Action`].

use super::*;

impl App {
    /// A key. The status line belongs to the screen it was said on: it goes when the key
    /// leaves that screen (serval retest 5a74744, finding 7).
    pub fn on_key(&mut self, k: KeyEvent) -> Option<Action> {
        let before = self.screen;
        let action = self.screen_key(k);
        if self.screen != before {
            self.status = None;
        }
        action
    }

    fn screen_key(&mut self, k: KeyEvent) -> Option<Action> {
        if let Some(p) = self.popup.take() {
            return self.popup_key(p, k);
        }
        // These screens take every key themselves (F1 and d too).
        match self.screen {
            Screen::Logging => return self.logging_key(k),
            Screen::Library => return self.library_key(k),
            Screen::Bins => return self.bins_key(k),
            Screen::Settings => return self.settings_key(k),
            Screen::Logs => return self.logs_key(k),
            Screen::Keys => return self.keys_key(k),
            Screen::Zmag => return self.zmag_key(k),
            Screen::Profiles => return self.profiles_key(k),
            Screen::Dashboard | Screen::Projects | Screen::Encoder => {}
        }
        if k.code == KeyCode::F(1) {
            self.popup = Some(Popup::Help);
            return None;
        }
        if k.code == KeyCode::Char('d') {
            self.show_tech = !self.show_tech;
            return None;
        }
        match self.screen {
            Screen::Dashboard => self.dashboard_key(k),
            Screen::Projects => self.projects_key(k),
            Screen::Encoder => self.encoder_key(k),
            Screen::Logging
            | Screen::Library
            | Screen::Bins
            | Screen::Settings
            | Screen::Logs
            | Screen::Keys
            | Screen::Zmag
            | Screen::Profiles => None,
        }
    }

    /// A dashboard key: a module's letter ([`MODULES`]) opens it; `↑↓` and `Enter` too.
    fn dashboard_key(&mut self, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Up => {
                self.dsel = self.dsel.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                self.dsel = (self.dsel + 1).min(self.menu().len() - 1);
                None
            }
            KeyCode::Enter => {
                let menu = self.menu();
                let m = menu[self.dsel.min(menu.len() - 1)].module;
                self.open_module(m)
            }
            KeyCode::Char('r') => Some(Action::Refresh),
            KeyCode::Char(c) => MODULES.iter().find(|m| m.key == c).and_then(|m| self.open_module(m.module)),
            _ => None,
        }
    }

    /// Open a module. One that is the admin's is refused here for the producer, with what
    /// [`MODULES`] says; the Encoder also tells serve, which logs the attempt.
    pub(super) fn open_module(&mut self, m: Module) -> Option<Action> {
        let row = MODULES.iter().find(|r| r.module == m)?;
        if self.producer && !row.admin_only.is_empty() {
            self.popup = Some(Popup::Notice(row.name.into(), row.admin_only.iter().map(|l| l.to_string()).collect()));
            // serve refuses it and logs the attempt, as for the CLI; its answer lands in the
            // status line.
            if m != Module::Encoder || self.pending.is_some() {
                return None;
            }
            return Some(Action::Submit(vec![Request::new(RequestAction::EncoderOpen).ok()?]));
        }
        match m {
            Module::Projects => {
                self.screen = Screen::Projects;
                Some(Action::Refresh)
            }
            Module::Logging => {
                self.screen = Screen::Logging;
                self.log = super::logging::Logbook::default();
                Some(Action::LogLoad)
            }
            Module::Library => Some(self.open_library()),
            Module::Bins => Some(self.open_bins()),
            Module::Logs => Some(self.open_logs()),
            Module::Encoder => {
                self.screen = Screen::Encoder;
                self.jfollow = true;
                Some(Action::Refresh)
            }
            Module::Settings => self.open_settings(),
            Module::Keys => self.open_keys(),
            Module::Zmag => self.open_zmag(),
            Module::Profiles => self.open_profiles(crate::profile_edit::ProfileKind::Camera),
        }
    }

    pub(super) fn job_request(&self, action: RequestAction) -> Option<Request> {
        let j = self.selected_job()?;
        let mut r = Request::new(action).ok()?;
        r.job = j.id.clone();
        Some(r)
    }

    pub(super) fn encoder_key(&mut self, k: KeyEvent) -> Option<Action> {
        let short = |j: &crate::encoder::queue::Job| {
            format!("{} job {} for {}", j.kind, crate::encoder::short(&j.id), j.folder)
        };
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            KeyCode::Up => {
                self.jsel = self.jsel.saturating_sub(1);
                self.jfollow = false;
                None
            }
            KeyCode::Down => {
                self.jsel = (self.jsel + 1).min(self.data.jobs.len().saturating_sub(1));
                self.jfollow = false;
                None
            }
            _ if self.busy() => None,
            KeyCode::Char('p') => {
                use RequestAction::{EncoderPause, EncoderResume};
                let r = Request::new(if self.data.paused { EncoderResume } else { EncoderPause }).ok()?;
                Some(Action::Submit(vec![r]))
            }
            KeyCode::Char('e') => self.open_profiles(crate::profile_edit::ProfileKind::Encoder),
            KeyCode::Char('n') => {
                if self.data.mags.is_empty() {
                    self.popup = Some(Popup::Message(vec!["No online mag with clips.".into()]));
                } else {
                    self.popup = Some(Popup::NewJob(NewJob {
                        step: 0,
                        msel: 0,
                        clips: Vec::new(),
                        picked: Vec::new(),
                        whole: true,
                        csel: 0,
                        psel: 0,
                    }));
                }
                None
            }
            KeyCode::Char(c @ ('r' | 'c' | 'u' | '+' | '-')) => {
                let j = self.selected_job()?.clone();
                let ok = match c {
                    'r' => matches!(j.status, JobStatus::Failed | JobStatus::Cancelled),
                    'c' => matches!(j.status, JobStatus::Queued | JobStatus::Running),
                    'u' => matches!(j.status, JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled),
                    _ => matches!(j.status, JobStatus::Queued | JobStatus::Running),
                };
                if !ok {
                    let what = match c {
                        'r' => "retry is for a failed or cancelled job",
                        'c' => "cancel is for a waiting or running job",
                        'u' => "re-queue is for a done, failed or cancelled job",
                        _ => "priority is for a waiting or running job",
                    };
                    self.popup = Some(Popup::Message(vec![format!("{} is {}: {what}.", short(&j), j.status)]));
                    return None;
                }
                match c {
                    'r' => Some(Action::Submit(vec![self.job_request(RequestAction::JobRetry)?])),
                    'c' => {
                        self.popup = Some(Popup::Confirm {
                            text: vec![
                                format!("Cancel {}?", short(&j)),
                                "A running clip stops; clips already done stay.".into(),
                            ],
                            reqs: vec![self.job_request(RequestAction::JobCancel)?],
                        });
                        None
                    }
                    'u' => {
                        self.popup = Some(Popup::Confirm {
                            text: vec![
                                format!("Re-queue {}?", short(&j)),
                                format!("All {} clip(s) are encoded again; the old output is replaced.", j.clips_total),
                            ],
                            reqs: vec![self.job_request(RequestAction::JobRequeue)?],
                        });
                        None
                    }
                    _ => {
                        let p = (j.priority + if c == '+' { 1 } else { -1 }).clamp(-9, 9);
                        let mut r = self.job_request(RequestAction::JobPriority)?;
                        r.priority = Some(p);
                        Some(Action::Submit(vec![r]))
                    }
                }
            }
            _ => None,
        }
    }

    pub(super) fn newjob_key(&mut self, mut nj: NewJob, k: KeyEvent) -> Option<Action> {
        match (nj.step, k.code) {
            (0, KeyCode::Esc) => return None,
            (_, KeyCode::Esc) => nj.step -= 1,
            (0, KeyCode::Up) => nj.msel = nj.msel.saturating_sub(1),
            (0, KeyCode::Down) => nj.msel = (nj.msel + 1).min(self.data.mags.len().saturating_sub(1)),
            (0, KeyCode::Enter) => {
                let id = self.data.mags.get(nj.msel)?.0.clone();
                self.popup = Some(Popup::NewJob(nj));
                return Some(Action::LoadClips(id));
            }
            (1, KeyCode::Up) => nj.csel = nj.csel.saturating_sub(1),
            (1, KeyCode::Down) => nj.csel = (nj.csel + 1).min(nj.clips.len()),
            (1, KeyCode::Char(' ')) => {
                if nj.csel == 0 {
                    nj.whole = !nj.whole;
                } else {
                    nj.whole = false;
                    nj.picked[nj.csel - 1] = !nj.picked[nj.csel - 1];
                }
            }
            (1, KeyCode::Char('a')) => nj.picked.iter_mut().for_each(|p| *p = true),
            (1, KeyCode::Char('x')) => {
                nj.whole = false;
                nj.picked.iter_mut().for_each(|p| *p = false);
            }
            (1, KeyCode::Enter) => {
                if !nj.whole && !nj.picked.iter().any(|p| *p) {
                    self.popup = Some(Popup::NewJob(nj));
                    return None;
                }
                nj.step = 2;
            }
            (2, KeyCode::Up) => nj.psel = nj.psel.saturating_sub(1),
            (2, KeyCode::Down) => nj.psel = (nj.psel + 1).min(self.data.profiles.len().saturating_sub(1)),
            (2, KeyCode::Enter) => {
                let (_, folder, _, _) = self.data.mags.get(nj.msel)?.clone();
                let (pid, _, summary) = self.data.profiles.get(nj.psel)?.clone();
                let mut r = Request::new(RequestAction::JobNew).ok()?;
                r.mag = folder.clone();
                r.profile = pid.clone();
                if !nj.whole {
                    r.files = nj.clips.iter().zip(&nj.picked).filter(|(_, p)| **p).map(|(c, _)| c.clone()).collect();
                }
                let n = if nj.whole { nj.clips.len() } else { r.files.len() };
                self.popup = Some(Popup::Confirm {
                    text: vec![
                        format!("New job: {n} clip(s) of {folder}, profile {pid} ({summary})."),
                        format!("Destination (fixed): custom_encode/{folder}/{pid}/"),
                        "Pure encoder output: not a proxy, not linked, not logged as an asset.".into(),
                    ],
                    reqs: vec![r],
                });
                return None;
            }
            _ => {}
        }
        self.popup = Some(Popup::NewJob(nj));
        None
    }

    pub(super) fn busy(&mut self) -> bool {
        if self.pending.is_some() {
            self.popup = Some(Popup::Message(vec!["Waiting for serve to answer the last request.".into()]));
            return true;
        }
        false
    }

    pub(super) fn projects_key(&mut self, k: KeyEvent) -> Option<Action> {
        let n = self.data.projects.len();
        match k.code {
            KeyCode::Esc => {
                self.screen = Screen::Dashboard;
                None
            }
            KeyCode::Up => {
                self.sel = self.sel.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                self.sel = (self.sel + 1).min(n.saturating_sub(1));
                None
            }
            KeyCode::Char('r') => Some(Action::Refresh),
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
                    ('c', _, _) => {
                        let action = if p.open { RequestAction::Close } else { RequestAction::Reopen };
                        let mut r = Request::new(action).ok()?;
                        r.project = p.id.clone();
                        let what = if p.open {
                            format!("Close {}? It is hidden from ingest; files do not move.", p.label())
                        } else {
                            format!("Reopen {}? It is offered at ingest again.", p.label())
                        };
                        Popup::Confirm { text: vec![what], reqs: vec![r] }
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

    pub(super) fn popup_key(&mut self, p: Popup, k: KeyEvent) -> Option<Action> {
        match p {
            Popup::NewJob(nj) => self.newjob_key(nj, k),
            Popup::Help if k.code == KeyCode::Char('a') => {
                self.popup = Some(Popup::About);
                None
            }
            Popup::Message(_) | Popup::Notice(..) | Popup::Help | Popup::About => None,
            Popup::Confirm { reqs, text } => match k.code {
                KeyCode::Char('y') => Some(Action::Submit(reqs)),
                KeyCode::Esc | KeyCode::Char('n') => None,
                _ => {
                    self.popup = Some(Popup::Confirm { reqs, text });
                    None
                }
            },
            Popup::Merge { temp, into, mut sel } => match k.code {
                KeyCode::Esc => None,
                KeyCode::Up => {
                    sel = sel.saturating_sub(1);
                    self.popup = Some(Popup::Merge { temp, into, sel });
                    None
                }
                KeyCode::Down => {
                    sel = (sel + 1).min(into.len().saturating_sub(1));
                    self.popup = Some(Popup::Merge { temp, into, sel });
                    None
                }
                KeyCode::Enter => {
                    let target = &into[sel];
                    let mut r = Request::new(RequestAction::Merge).ok()?;
                    r.project = temp.id.clone();
                    r.target = target.id.clone();
                    let mut text = vec![
                        format!("Merge {} into {}?", temp.label(), target.name),
                        format!(
                            "Its {} mag(s) move to {}; their 320p jobs are queued; the temp is closed.",
                            temp.mags, target.name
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
                    self.popup = Some(Popup::Confirm { text, reqs: vec![r] });
                    None
                }
                _ => {
                    self.popup = Some(Popup::Merge { temp, into, sel });
                    None
                }
            },
            Popup::Form(mut f) => {
                f.error = None;
                match k.code {
                    KeyCode::Esc => return None,
                    KeyCode::Up | KeyCode::BackTab => f.row = f.row.saturating_sub(1),
                    KeyCode::Down | KeyCode::Tab => f.row = (f.row + 1).min(f.rows() - 1),
                    KeyCode::Left | KeyCode::Right if !f.text_row() => {
                        let fwd = k.code == KeyCode::Right;
                        match f.row {
                            1 => f.req.fps = cycle_some(&FPS_LIST, f.req.fps, fwd),
                            2 => f.req.res = cycle(&Res::ALL, f.req.res, fwd),
                            _ => f.req.gop = cycle(&Gop::ALL, f.req.gop, fwd),
                        }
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
    let new = |a: RequestAction| Request::new(a).map_err(|e| e.into_msg());
    match (f.mode, &f.project) {
        (FormMode::Create, _) => {
            if f.req.fps.is_none() {
                return Err("a frame rate is required (24, 25, 30, 50 or 60)".into());
            }
            let mut r = new(RequestAction::Create)?;
            r.name = name;
            r.requirements = Some(f.req);
            r.notes = f.notes.trim().to_string();
            Ok(vec![r])
        }
        (FormMode::Approve, Some(p)) => {
            let mut r = new(RequestAction::Approve)?;
            r.project = p.id.clone();
            if name != p.name {
                r.name = name;
            }
            Ok(vec![r])
        }
        (FormMode::Edit, Some(p)) => {
            if f.req.fps.is_none() {
                return Err("a frame rate is required (24, 25, 30, 50 or 60)".into());
            }
            let mut v = Vec::new();
            if name != p.name {
                let mut r = new(RequestAction::Rename)?;
                r.project = p.id.clone();
                r.name = name;
                v.push(r);
            }
            if f.req != p.requirements {
                let mut r = new(RequestAction::Requirements)?;
                r.project = p.id.clone();
                r.requirements = Some(f.req);
                v.push(r);
            }
            if v.is_empty() {
                return Err("nothing changed".into());
            }
            Ok(v)
        }
        _ => Err("no project".into()),
    }
}

fn cycle_some<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    match cur.and_then(|c| list.iter().position(|x| *x == c)) {
        None => Some(if fwd { list[0] } else { list[list.len() - 1] }),
        Some(i) => Some(list[if fwd { (i + 1) % list.len() } else { (i + list.len() - 1) % list.len() }]),
    }
}

fn cycle<T: Copy + PartialEq>(list: &[T], cur: Option<T>, fwd: bool) -> Option<T> {
    let n = list.len() + 1;
    let i = match cur {
        None => 0,
        Some(c) => list.iter().position(|x| *x == c).map(|p| p + 1).unwrap_or(0),
    };
    let j = if fwd { (i + 1) % n } else { (i + n - 1) % n };
    if j == 0 {
        None
    } else {
        Some(list[j - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, app, ch, key, press, screen};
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
        assert_eq!((r[0].action.as_str(), r[0].name.as_str(), r[0].notes.as_str()), ("create", "Summer", "B cam"));
        assert_eq!(r[0].requirements.unwrap().render(), "fps=24 res=HD");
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
        assert!(screen(&a, 120, 36).contains("Merge Night (T) (2 mag(s)) into:"));
        press(&mut a, &[key(KeyCode::Enter)]);
        let s = screen(&a, 120, 36);
        assert!(s.contains("Merge Night (T) into ACME?") && s.contains("[ y  Send to serve ]"), "{s}");
        let acts = press(&mut a, &[ch('y')]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(
            (r[0].action.as_str(), r[0].project.as_str(), r[0].target.as_str()),
            ("merge", a.data.projects[1].id.as_str(), a.data.projects[0].id.as_str())
        );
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
        assert_eq!((r[0].action.as_str(), r[0].name.as_str()), ("approve", "Night 2026"));
        // Edit: rename and requirements are two requests; nothing changed is refused.
        press(&mut a, &[ch('e')]);
        assert!(press(&mut a, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&a.popup, Some(Popup::Form(f)) if f.error.as_deref() == Some("nothing changed")));
        press(&mut a, &[ch('X'), key(KeyCode::Down), key(KeyCode::Right)]);
        let acts = press(&mut a, &[key(KeyCode::Enter)]);
        let [Action::Submit(r)] = acts.as_slice() else { panic!("{acts:?}") };
        assert_eq!(r.iter().map(|x| x.action.as_str()).collect::<Vec<_>>(), vec!["rename", "requirements"]);
        // Close / reopen asks first.
        press(&mut a, &[key(KeyCode::Down), ch('c')]);
        assert!(
            matches!(&a.popup, Some(Popup::Confirm { text, reqs }) if text[0].starts_with("Reopen Old?") && reqs[0].action == RequestAction::Reopen)
        );
        assert!(press(&mut a, &[key(KeyCode::Esc)]).is_empty() && a.popup.is_none());
    }

    #[test]
    fn encoder_new_job_picks_files_and_profile() {
        let mut a = admin();
        press(&mut a, &[ch('t'), ch('n')]);
        assert_eq!(press(&mut a, &[key(KeyCode::Enter)]), vec![Action::LoadClips("m1".into())]);
        a.set_clips(vec!["A001/C001.mov".into(), "A001/C002.mov".into(), "A001/C003.mov".into()]);
        assert!(screen(&a, 150, 42).contains("[x] whole mag (3 clip(s))"));
        // Pick none, then only C002: Enter with nothing picked stays.
        press(&mut a, &[ch('x')]);
        press(&mut a, &[key(KeyCode::Enter)]);
        assert!(matches!(&a.popup, Some(Popup::NewJob(nj)) if nj.step == 1));
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Down), ch(' '), key(KeyCode::Enter)]);
        assert!(screen(&a, 150, 42).contains("New job · 3 of 3 · profile"));
        press(&mut a, &[key(KeyCode::Down), key(KeyCode::Enter)]);
        let Some(Popup::Confirm { text, reqs }) = a.popup.clone() else { panic!("{:?}", a.popup) };
        assert!(text[1].contains("custom_encode/2026-12-02_A001/prores-lt/"), "{text:?}");
        assert_eq!(
            (reqs[0].action.as_str(), reqs[0].mag.as_str(), reqs[0].profile.as_str()),
            ("job-new", "2026-12-02_A001", "prores-lt")
        );
        assert_eq!(reqs[0].files, vec!["A001/C002.mov".to_string()]);
    }

    #[test]
    fn encoder_is_admin_only() {
        let mut a = app();
        assert!(!screen(&a, 120, 36).contains("t  Encoder"));
        // The producer stays on the dashboard; serve gets the attempt (it refuses and logs it).
        let acts = press(&mut a, &[ch('t')]);
        assert!(
            matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::EncoderOpen),
            "{acts:?}"
        );
        assert_eq!(a.screen, Screen::Dashboard);
        assert!(
            matches!(&a.popup, Some(Popup::Notice(t, m)) if t == "Encoder" && m[0].contains("Encoder is for the admin"))
        );
        assert!(screen(&a, 120, 36).contains("Encoder"));
        let mut a = admin();
        assert!(screen(&a, 120, 36).contains("t  Encoder"));
        assert_eq!(press(&mut a, &[ch('t')]), vec![Action::Refresh]);
        assert_eq!(a.screen, Screen::Encoder);
    }
}
