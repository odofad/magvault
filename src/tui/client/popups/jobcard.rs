//! The Job card change (producer key): frame rate, resolution and GOP of a project, sent
//! to the server through the gate; serve answers.

use super::*;
use crate::cardinfo::{Gop, Requirements, Res, FPS_LIST};
use crate::client::temps::Known;

impl App {
    pub(super) fn jobcard_popup_key(
        &mut self,
        project: Known,
        mut req: Requirements,
        mut row: usize,
        k: KeyEvent,
    ) -> Option<Action> {
        let mut error = None;
        match k.code {
            KeyCode::Esc => return None,
            KeyCode::Up | KeyCode::BackTab => row = row.saturating_sub(1),
            KeyCode::Down | KeyCode::Tab => row = (row + 1).min(2),
            KeyCode::Left | KeyCode::Right => {
                let by = if k.code == KeyCode::Right { 1 } else { -1 };
                match row {
                    0 => req.fps = crate::tui::input::step_some(&FPS_LIST, req.fps, by),
                    1 => req.res = crate::tui::input::step_or_none(&Res::ALL, req.res, by),
                    _ => req.gop = crate::tui::input::step_or_none(&Gop::ALL, req.gop, by),
                }
            }
            KeyCode::Enter => {
                let cur = self.snap.requirements.get(&project.id).copied().unwrap_or_default();
                if req.fps.is_none() {
                    error = Some(format!("a frame rate is required ({})", crate::cardinfo::fps_choices()));
                } else if req == cur {
                    error = Some("nothing changed".to_string());
                } else {
                    self.jc_sending = true;
                    self.log(format!("job card        {} → {} (sent to the server)", project.label(), req.display()));
                    return Some(Action::JobCard { project: project.id.clone(), label: project.label(), req });
                }
            }
            _ => {}
        }
        self.popup = Some(Popup::JobCard { project, req, row, error });
        None
    }

    /// serve answered a Job card change.
    pub fn jobcard_done(&mut self, r: std::result::Result<String, String>) {
        self.jc_sending = false;
        match r {
            Ok(m) => {
                self.log(format!("job card        {m}"));
                self.popup = Some(Popup::Message(vec![m]));
            }
            Err(e) => {
                self.log(format!("job card        not changed: {e}"));
                self.popup = Some(Popup::Message(vec!["The Job card was not changed:".into(), format!("  {e}")]));
            }
        }
    }
}

pub(super) fn panel(project: &Known, req: &Requirements, row: usize, error: Option<&str>) -> Panel {
    let v = |o: Option<String>, none: &str| o.unwrap_or_else(|| none.into());
    let rows = [
        ("Frame rate", v(req.fps.map(|f| format!("◀ {f} fps ▶")), "◀ required ▶")),
        ("Resolution", v(req.res.map(|r| format!("◀ {} ▶", r.as_str())), "◀ any ▶")),
        ("GOP", v(req.gop.map(|g| format!("◀ {} ▶", g.as_str())), "◀ any ▶")),
    ];
    let mut l =
        vec![Line::raw(""), Line::raw(format!("  Job card of {} (producer key)", project.label())), Line::raw("")];
    for (i, (label, val)) in rows.iter().enumerate() {
        l.push(Line::raw(format!("  {}{label:<11} {val}", sel(i == row))));
    }
    l.push(Line::raw(""));
    if let Some(e) = error {
        l.push(Line::styled(format!("  {e}"), warn()));
        l.push(Line::raw(""));
    }
    l.push(Line::styled("  Later ingests are checked against it; mags already in are not rewritten.", dim()));
    l.push(Line::styled("  ↑↓ row · ←→ change · Enter send to the server · Esc cancel", dim()));
    ("Change the Job card".into(), l, 84)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cardinfo::Requirements;
    use crate::client::temps::{Known, Lock};

    use crate::projects::Kind;
    use crate::tui::client::data::ServerState;
    use crate::tui::client::tests::*;

    #[test]
    fn job_card_read_only_unless_producer() {
        let mut s = snapshot();
        let real_id = "cce28b9f-0000-4000-8000-000000000001";
        s.requirements
            .insert(real_id.into(), Requirements { fps: Some(25), res: Some(crate::cardinfo::Res::Hd), gop: None });
        s.projects.push(Known { id: TEMP_ID.into(), name: "Night".into(), kind: Kind::Temp, lock: Lock::Free });
        s.producer = Some(false);
        let mut app = App::new(s, Vec::new());
        assert!(screen(&app, 120, 36, "dashboard-jobcard").contains("[j] Job card"));
        assert_eq!(press(&mut app, &[ch('j')]).len(), 1, "j opens the Job card (and refreshes)");
        assert_eq!(app.screen, Screen::JobCard);
        let sc = screen(&app, 120, 36, "jobcard");
        for want in [
            "▶ CardTestFix",
            "Night (T)",
            "Frame rate   25 fps",
            "Resolution   HD",
            "GOP          any",
            "This key: read-only",
        ] {
            assert!(crate::tui::testing::row_has(&sc, want), "job card misses {want:?}\n{sc}");
        }
        // A normal key: read-only; the attempt is logged (nothing is sent).
        let acts = press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].starts_with("Only a producer key")));
        assert!(
            matches!(acts.as_slice(), [Action::JobCardRefused { label, why }] if label == "CardTestFix" && why.starts_with("this key is not a producer key")),
            "{acts:?}"
        );
        assert_eq!(
            crate::projects::jobcard::log_line(
                "CardTestFix",
                Err("this key is not a producer key; the Job card is read-only for it")
            ),
            "Job card of CardTestFix not changed: this key is not a producer key; the Job card is read-only for it"
        );
        assert_eq!(
            crate::projects::jobcard::log_line("Field", Ok("Field now requires 25 fps · HD")),
            "Job card of Field: Field now requires 25 fps · HD"
        );
        press(&mut app, &[key(KeyCode::Esc)]);
        // A local temp is changed in Ingest, producer or not (not a refusal: nothing logged).
        app.snap.producer = Some(true);
        assert!(press(&mut app, &[key(KeyCode::Down), ch('e')]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("local temp project")));
        assert!(screen(&app, 120, 36, "jobcard-temp").contains("No requirements set"));
        press(&mut app, &[key(KeyCode::Esc), key(KeyCode::Up)]);
        // A producer key: frame rate 25 → 30, nothing changed is refused, Enter sends.
        press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::JobCard { .. })));
        assert!(press(&mut app, &[key(KeyCode::Enter)]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::JobCard { error: Some(e), .. }) if e == "nothing changed"));
        press(&mut app, &[key(KeyCode::Right)]);
        assert!(screen(&app, 120, 36, "jobcard-form").contains("Frame rate  ◀ 30 fps ▶"));
        let acts = press(&mut app, &[key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::JobCard { project, req, .. }] if project == real_id && req.render() == "fps=30 res=HD"),
            "{acts:?}"
        );
        assert!(app.jc_sending);
        press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("on its way")));
        app.jobcard_done(Err("refused by serve: CardTestFix is closed".into()));
        assert!(
            !app.jc_sending && matches!(&app.popup, Some(Popup::Message(m)) if m[1].contains("CardTestFix is closed"))
        );
        // Offline: only online.
        app.popup = None;
        app.snap.server = ServerState::Offline("magvaultclient@courage".into(), "no route".into());
        press(&mut app, &[ch('e')]);
        assert!(matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("not reachable")));
        press(&mut app, &[key(KeyCode::Esc), key(KeyCode::Esc)]);
        assert_eq!(app.screen, Screen::Dashboard);
    }
}
