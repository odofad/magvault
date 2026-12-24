//! The Encoder screen (PLAN.md "Encoder"): the queue and the selected job, its keys, and
//! the new-job steps (a mag, its clips, a profile). Files: this one (keys), `view`.

use super::*;

pub mod view;

impl App {
    pub(super) fn job_request(&self, action: RequestAction) -> Option<Request> {
        Request::on_job(action, &self.selected_job()?.id).ok()
    }

    pub(super) fn encoder_key(&mut self, k: KeyEvent) -> Option<Action> {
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
                let r = Request::bare(if self.data.paused { EncoderResume } else { EncoderPause }).ok()?;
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
            // `r` refreshes, as on every screen; retry is `R` and asks first (owner, 21
            // December 2026: `r` here once re-queued a job a tester meant to refresh).
            KeyCode::Char('r') => Some(Action::Refresh),
            KeyCode::Char('U') => {
                self.ask_every_320p();
                None
            }
            KeyCode::Char(c @ ('R' | 'c' | 'u' | '+' | '-')) => self.job_key(c),
            _ => None,
        }
    }

    /// `U`: every mag's 320p proxies again (PLAN.md D53), after a question with the counts.
    fn ask_every_320p(&mut self) {
        let every = &self.data.every_320p;
        let mut text = vec![
            format!("Encode every 320p proxy again: {}?", every.count()),
            "They run after every other job. A proxy is replaced when its new one is whole.".into(),
        ];
        if every.jobs.is_empty() {
            text = vec!["There is no 320p job to queue again.".into()];
        }
        text.extend(every.left().into_iter().map(|l| format!("{l}.")));
        self.popup = Some(match Request::bare(RequestAction::JobRequeueAll) {
            Ok(r) if !every.jobs.is_empty() => Popup::Confirm { text, reqs: vec![r] },
            _ => Popup::Message(text),
        });
    }

    /// A key on the selected job: `R` retry, `c` cancel, `u` re-queue (each asks first), `+`
    /// / `-` priority; refused, with why, for a job in a state it is not for.
    fn job_key(&mut self, c: char) -> Option<Action> {
        let short =
            |j: &crate::encoder::queue::Job| format!("{} job {} for {}", j.kind, crate::encoder::short(&j.id), j.name);
        let j = self.selected_job()?.clone();
        let ok = match c {
            'R' => matches!(j.status, JobStatus::Failed | JobStatus::Cancelled),
            'c' => matches!(j.status, JobStatus::Queued | JobStatus::Running),
            'u' => matches!(j.status, JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled),
            _ => matches!(j.status, JobStatus::Queued | JobStatus::Running),
        };
        if !ok {
            let what = match c {
                'R' => "retry is for a failed or cancelled job",
                'c' => "cancel is for a waiting or running job",
                'u' => "re-queue is for a done, failed or cancelled job",
                _ => "priority is for a waiting or running job",
            };
            self.popup = Some(Popup::Message(vec![format!("{} is {}: {what}.", short(&j), j.status)]));
            return None;
        }
        match c {
            'R' => {
                self.popup = Some(Popup::Confirm {
                    text: vec![
                        format!("Retry {}?", short(&j)),
                        "It is queued again; clips already done are kept.".into(),
                    ],
                    reqs: vec![self.job_request(RequestAction::JobRetry)?],
                });
                None
            }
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
                Some(Action::Submit(vec![Request::job_priority(&j.id, p).ok()?]))
            }
        }
    }

    pub(super) fn newjob_key(&mut self, mut nj: NewJob, k: KeyEvent) -> Option<Action> {
        match (nj.step, k.code) {
            (0, KeyCode::Esc) => return None,
            (_, KeyCode::Esc) => nj.step -= 1,
            (0, KeyCode::Up) => nj.msel = nj.msel.saturating_sub(1),
            (0, KeyCode::Down) => nj.msel = (nj.msel + 1).min(self.data.mags.len().saturating_sub(1)),
            (0, KeyCode::Enter) => {
                let id = self.data.mags.get(nj.msel)?.id.clone();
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
                let crate::tui::server::app::JobMag { folder, name, .. } = self.data.mags.get(nj.msel)?.clone();
                let (pid, _, summary) = self.data.profiles.get(nj.psel)?.clone();
                let files = if nj.whole {
                    Vec::new()
                } else {
                    nj.clips.iter().zip(&nj.picked).filter(|(_, p)| **p).map(|(c, _)| c.clone()).collect()
                };
                let n = if nj.whole { nj.clips.len() } else { files.len() };
                let r = Request::job_new(&folder, &pid, files, None).ok()?;
                self.popup = Some(Popup::Confirm {
                    text: vec![
                        format!("New job: {n} clip(s) of {name}, profile {pid} ({summary})."),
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
}

#[cfg(test)]
mod tests {
    use super::super::tests::{admin, app, ch, key, press, screen};
    use super::*;

    #[test]
    fn encoder_new_job_picks_files_and_profile() {
        let mut a = admin();
        press(&mut a, &[ch('t'), ch('n')]);
        assert!(screen(&a, 120, 36).contains("a temp project's mags wait for approval"), "why a mag is missing");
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
        assert!(text[0].contains("of 2026_12_02_ACME_FS5_Mag01,"), "the mag by its name (D1): {text:?}");
        assert_eq!(
            (
                reqs[0].action.as_str(),
                reqs[0].encoder().unwrap().mag.as_str(),
                reqs[0].encoder().unwrap().profile.as_str()
            ),
            ("job-new", "2026-12-02_A001", "prores-lt")
        );
        assert_eq!(reqs[0].encoder().unwrap().files, vec!["A001/C002.mov".to_string()]);
    }

    #[test]
    fn every_320p_proxy_is_encoded_again_after_a_question_with_the_counts() {
        let mut a = admin();
        press(&mut a, &[ch('t'), ch('U')]);
        assert!(screen(&a, 120, 36).contains("There is no 320p job to queue again."));
        press(&mut a, &[key(KeyCode::Esc)]);
        a.data.every_320p =
            crate::encoder::queue::Every320p { jobs: vec!["j1".into(), "j2".into()], clips: 41, away: 3, running: 0 };
        assert!(press(&mut a, &[ch('U')]).is_empty(), "asks first");
        let s = screen(&a, 120, 36);
        assert!(s.contains("2 320p job(s), 41 clip(s)?") && s.contains("3 mag(s) not on the server"), "{s}");
        let acts = press(&mut a, &[ch('y')]);
        assert!(matches!(acts.as_slice(), [Action::Submit(r)] if r[0].action == RequestAction::JobRequeueAll));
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
