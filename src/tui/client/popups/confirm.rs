//! The questions before a pull: the card is already dumped (Redump), it has no clips (Empty),
//! or its clips name more than one camera (Mixed). Enter pulls, Esc cancels; each is logged.

use super::*;
use crate::client::client_ingest::ClientArgs;

impl App {
    pub(super) fn redump_key(&mut self, args: Box<ClientArgs>, text: String, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Enter => {
                let mut a = *args;
                a.base.force = true;
                self.log("already dumped  pulled again by the operator (new mag)".into());
                self.pull_or_ask_mixed(a)
            }
            KeyCode::Esc => {
                self.log("pull cancelled  already dumped; nothing copied".into());
                None
            }
            _ => {
                self.popup = Some(Popup::Redump { args, text });
                None
            }
        }
    }

    pub(super) fn mixed_key(&mut self, args: Box<ClientArgs>, models: Vec<String>, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Enter => {
                let mut a = *args;
                a.base.mixed_ok = true;
                self.log(format!("mixed cameras   accepted by the operator ({})", models.join(", ")));
                Some(Action::Pull(Box::new(a)))
            }
            KeyCode::Esc => {
                self.log("pull cancelled  mixed cameras; nothing copied".into());
                None
            }
            _ => {
                self.popup = Some(Popup::Mixed { args, models });
                None
            }
        }
    }

    /// Enter on "no clips": pull the card's files anyway.
    pub(super) fn empty_key(&mut self, args: Box<ClientArgs>, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Enter => {
                let mut a = *args;
                a.base.allow_empty = true;
                self.log("no clips        the card's files pulled anyway by the operator".into());
                self.pull_or_ask_mixed(a)
            }
            KeyCode::Esc => {
                self.log("pull cancelled  no clips on this card; nothing copied".into());
                None
            }
            _ => {
                self.popup = Some(Popup::Empty { args });
                None
            }
        }
    }

    pub(in crate::tui::client) fn pull_or_ask_mixed(&mut self, a: ClientArgs) -> Option<Action> {
        // No clips: asked first (owner, 21 December 2026); then mixed cameras.
        let no_clips = matches!(&self.preview, Some(Ok(p)) if p.summary.clips == 0);
        if no_clips && !a.base.allow_empty {
            self.popup = Some(Popup::Empty { args: Box::new(a) });
            return None;
        }
        let mixed = match &self.preview {
            Some(Ok(p)) => p.mixed.clone(),
            _ => Vec::new(),
        };
        if mixed.is_empty() {
            Some(Action::Pull(Box::new(a)))
        } else {
            self.popup = Some(Popup::Mixed { args: Box::new(a), models: mixed });
            None
        }
    }
}

pub(super) fn redump_panel(text: &str) -> Panel {
    let mut l = vec![Line::raw("")];
    for w in wrap_indent(text, 78, "  ") {
        l.push(Line::styled(w, warn()));
    }
    l.push(Line::raw(""));
    l.push(Line::raw("  Pulling again makes a second mag of the same files."));
    l.push(Line::raw(""));
    l.push(Line::raw("  [ Enter  Pull again as a new mag ]"));
    l.push(Line::styled("  Esc  Cancel · nothing is copied", dim()));
    ("Already dumped".into(), l, 84)
}

pub(super) fn mixed_panel(models: &[String], args: &ClientArgs) -> Panel {
    let cam = args.base.camera.clone().unwrap_or_default();
    let l = vec![
        Line::raw(""),
        Line::styled(format!("  This card holds clips from more than one camera: {}.", models.join(", ")), warn()),
        Line::raw(""),
        Line::raw("  One mag is one camera. Pulling makes the whole card one mag"),
        Line::raw(format!("  labelled {cam}. The mag card records both models.")),
        Line::raw(""),
        Line::raw("  [ Enter  Pull as one mag anyway ]"),
        Line::styled("  Esc  Cancel · nothing is copied", dim()),
    ];
    ("Mixed cameras".into(), l, 84)
}

pub(super) fn reopen_panel(text: &[String]) -> Panel {
    let mut l = vec![Line::raw("")];
    l.extend(text.iter().map(|t| Line::raw(format!("  {t}"))));
    l.push(Line::raw(""));
    l.push(Line::raw("  [ Enter  Open it again ]"));
    l.push(Line::styled("  Esc  Cancel · it stays complete", dim()));
    ("Open again".into(), l, 84)
}

pub(super) fn empty_panel() -> Panel {
    let l = vec![
        Line::raw(""),
        Line::styled("  No clips on this card.", warn()),
        Line::raw(""),
        Line::raw("  Pulling keeps its files as a mag: no 320p proxies, nothing to log."),
        Line::raw(""),
        Line::raw("  [ Enter  Pull its files anyway ]"),
        Line::styled("  Esc  Cancel · nothing is copied", dim()),
    ];
    ("No clips".into(), l, 84)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tui::client::tests::*;
    use crate::tui::client::view;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use std::path::PathBuf;

    #[test]
    fn mixed_camera_card_asks_before_pull() {
        let mut app = in_ingest_with_card();
        let path = PathBuf::from("/media/op/A7SIII_128");
        let mut p = preview(&path);
        p.mixed = vec!["ILCE-7M3".into(), "FDR-AX53".into()];
        app.set_preview(path, Ok(p));
        press(&mut app, &[key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Enter), key(KeyCode::Enter)]);
        assert!(screen(&app, 150, 42, "mixed-card").contains("More than one camera on this card: ILCE-7M3, FDR-AX53"));
        assert!(press(&mut app, &[ch('p')]).is_empty(), "never pulled silently");
        let s = screen(&app, 150, 42, "mixed-popup");
        assert!(s.contains("This card holds clips from more than one camera: ILCE-7M3, FDR-AX53."), "{s}");
        assert!(press(&mut app, &[key(KeyCode::Esc)]).is_empty());
        assert!(app.popup.is_none());
        let acts = press(&mut app, &[ch('p'), key(KeyCode::Enter)]);
        let [Action::Pull(a)] = acts.as_slice() else { panic!("{acts:?}") };
        assert!(a.base.mixed_ok);
    }

    #[test]
    fn a_card_with_no_clips_asks_before_pull() {
        let mut app = in_ingest_with_card();
        let path = PathBuf::from("/media/op/A7SIII_128");
        let mut p = preview(&path);
        p.summary.clips = 0;
        app.set_preview(path, Ok(p));
        press(&mut app, &[key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Enter), key(KeyCode::Enter)]);
        assert!(press(&mut app, &[ch('p')]).is_empty(), "never pulled silently");
        let s = screen(&app, 150, 42, "no-clips-popup");
        assert!(s.contains("No clips on this card.") && s.contains("Pull its files anyway"), "{s}");
        assert!(press(&mut app, &[key(KeyCode::Esc)]).is_empty());
        assert!(app.log.iter().any(|l| l.contains("no clips on this card; nothing copied")));
        let acts = press(&mut app, &[ch('p'), key(KeyCode::Enter)]);
        let [Action::Pull(a)] = acts.as_slice() else { panic!("{acts:?}") };
        assert!(a.base.allow_empty, "the TUI yes is the --allow-empty");
    }

    #[test]
    fn already_dumped_card_asks_before_pull_and_matches_are_yellow() {
        use crate::client::staging::DumpStatus;
        let mut app = in_ingest_with_card();
        app.snap.dump = vec![DumpStatus::Safe { copies: 2 }];
        let path = PathBuf::from("/media/op/A7SIII_128");
        app.set_preview(path, Ok(preview(&PathBuf::new())));
        press(&mut app, &[key(KeyCode::Right), key(KeyCode::Right), key(KeyCode::Enter), key(KeyCode::Enter)]);
        assert!(press(&mut app, &[ch('p')]).is_empty(), "never pulled again silently");
        let s = screen(&app, 150, 42, "redump-popup");
        assert!(s.contains("Already dumped: this card was ingested here (2 copies · on server)."), "{s}");
        assert!(press(&mut app, &[key(KeyCode::Esc)]).is_empty());
        assert!(app.log.iter().any(|l| l.contains("already dumped; nothing copied")));
        let acts = press(&mut app, &[ch('p'), key(KeyCode::Enter)]);
        let [Action::Pull(a)] = acts.as_slice() else { panic!("{acts:?}") };
        assert!(a.base.force, "the TUI yes is the --force");
        // Files that match a mag from another volume: yellow, with the note; also asks.
        app.snap.dump = vec![DumpStatus::Matches { folder: F1.into() }];
        let s = screen(&app, 150, 42, "dump-matches");
        assert!(s.contains("● files match an ingested mag"), "{s}");
        assert!(s.contains("The files match a mag ingested here from another"), "{s}");
        assert!(press(&mut app, &[ch('p')]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::Redump { text, .. }) if text.contains("from another volume")));
        let mut t = Terminal::new(TestBackend::new(150, 42)).unwrap();
        app.popup = None;
        t.draw(|f| view::draw(f, &app)).unwrap();
        let buf = t.backend().buffer();
        let dot = (0..42)
            .flat_map(|y| (0..34).map(move |x| (x, y)))
            .map(|p| buf.cell(p).unwrap())
            .find(|c| c.symbol() == "●")
            .unwrap();
        assert_eq!(dot.fg, ratatui::style::Color::Yellow, "never green on a match from another volume");
        // A typed path is checked as a detected card is: its preview carries the status.
        app.popup = None;
        app.snap.cards.clear();
        app.snap.dump.clear();
        if let Some(Ok(p)) = app.preview.as_mut() {
            p.dump = Some(DumpStatus::Safe { copies: 2 });
        }
        assert!(press(&mut app, &[ch('p')]).is_empty());
        assert!(matches!(&app.popup, Some(Popup::Redump { .. })), "a typed path asks too");
    }
}
