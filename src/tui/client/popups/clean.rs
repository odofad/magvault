//! Clean a field backup set: once every mag on it is on the server, wipe the mags on
//! master and slave (the set stays valid and empty). Asked first, then the sudo password.

use super::*;
use crate::fieldset;
use crate::tui::widgets::key_words;

impl App {
    pub(super) fn clean_key(&mut self, label: String, mags: usize, k: KeyEvent) -> Option<Action> {
        match k.code {
            KeyCode::Esc => {
                self.log(format!("clean cancelled {label}; nothing deleted"));
                None
            }
            KeyCode::Enter => self.sudo_step(SudoOp::Clean { label }),
            _ => {
                self.popup = Some(Popup::Clean { label, mags });
                None
            }
        }
    }

    pub(in crate::tui::client) fn open_clean(&mut self) -> Option<Action> {
        let set = match self.targets().get(self.target_sel).cloned() {
            Some(TargetRow::Set(i)) if self.pane == Pane::Targets => Some(self.snap.sets[i].clone()),
            _ if self.snap.sets.len() == 1 => Some(self.snap.sets[0].clone()),
            _ => None,
        };
        let Some(set) = set else {
            self.popup =
                Some(Popup::Message(vec!["Select a field set row in Targets (Tab to Targets, ↑↓), then c.".into()]));
            return None;
        };
        self.ask_clean(&set)
    }

    /// The question before `set` is emptied, or why it may not be.
    pub(in crate::tui::client) fn ask_clean(&mut self, set: &fieldset::FieldSet) -> Option<Action> {
        match fieldset::clean_allowed(set) {
            Ok(()) => {
                self.popup = Some(Popup::Clean { label: set.label.clone(), mags: set.mags.len() });
                None
            }
            Err(e) => {
                self.popup = Some(Popup::Message(vec![format!("Clean is not offered: {}", e.msg())]));
                Some(Action::Refused(crate::fieldset::usb::refusal(&format!("Clean of {}", set.label), e.msg())))
            }
        }
    }
}

pub(super) fn panel(label: &str, mags: usize) -> Panel {
    let l = vec![
        Line::raw(""),
        Line::raw(format!("  All mags on {label} are on the server. Wipe master and slave?")),
        Line::raw(""),
        Line::raw(format!("  Deletes the {folders} on both drives.", folders = crate::util::count(mags, "mag folder"))),
        Line::raw("  Keeps the set: magvault-backup.txt, set id, size limit, and"),
        Line::raw("  the master / slave roles. No re-prepare."),
        Line::raw("  After clean the set is empty, still valid, ready for new mags."),
        Line::raw("  This action is logged."),
        Line::raw(""),
        key_words("  Enter  Wipe master and slave then the sudo password"),
        Line::raw(""),
        key_words("  Esc  Cancel · nothing is deleted until sudo is accepted"),
    ];
    (format!("Clean field backup set · {label}"), l, 78)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fieldset::MagState;

    use crate::tui::client::tests::*;

    #[test]
    fn clean_not_offered_while_pending_offered_when_synced() {
        let mut s = snapshot();
        s.sets = vec![set("TESTSET1", Some(MagState::Pending))];
        let mut app = App::new(s, Vec::new());
        app.needs_sudo = false;
        press(&mut app, &[ch('i')]);
        let shown = screen(&app, 150, 42, "clean-pending");
        assert!(
            crate::tui::testing::row_has(
                &shown,
                "USB set         TESTSET1  master + slave 320.0 GB · valid · 1 pending sync"
            ),
            "{shown}"
        );
        assert!(!shown.contains("   c Clean"), "{shown}");
        to_targets_row(&mut app, 2);
        // The refusal is shown and handed to the runtime for the log.
        let acts = press(&mut app, &[ch('c')]);
        assert!(
            matches!(acts.as_slice(), [Action::Refused(l)] if l == "Clean of TESTSET1 refused: TESTSET1 still holds 1 mag pending server sync; Clean is only offered when every mag is synced"),
            "{acts:?}"
        );
        assert!(
            matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("pending server sync; Clean is only offered when every mag is synced"))
        );
        press(&mut app, &[key(KeyCode::Esc)]);
        // Prepare is blocked on the set too.
        let acts = press(&mut app, &[ch('o')]);
        assert!(
            matches!(acts.as_slice(), [Action::Refused(l)] if l.starts_with("Prepare of TESTSET1 refused: TESTSET1 holds 1 mag pending server sync")),
            "{acts:?}"
        );
        assert!(
            matches!(&app.popup, Some(Popup::Message(m)) if m[0].contains("Prepare waits until every mag is on the server"))
        );
        press(&mut app, &[key(KeyCode::Esc)]);

        // After sync: Clean is offered, opens the popup, Esc cancels, Enter asks the runtime.
        let mut s = snapshot();
        s.sets = vec![set("TESTSET1", Some(MagState::Synced))];
        app.set_snapshot(s);
        let shown = screen(&app, 150, 42, "clean-synced");
        assert!(shown.contains("valid · 1 synced   c Clean"), "{shown}");
        press(&mut app, &[ch('c')]);
        let shown = screen(&app, 150, 42, "clean-popup");
        assert!(shown.contains("All mags on TESTSET1 are on the server. Wipe master and slave?"), "{shown}");
        assert!(shown.contains("Keeps the set: magvault-backup.txt, set id, size limit, and"), "{shown}");
        assert!(press(&mut app, &[key(KeyCode::Esc)]).is_empty());
        assert!(app.popup.is_none());
        assert_eq!(app.screen, Screen::Ingest);
        let acts = press(&mut app, &[ch('c'), key(KeyCode::Enter)]);
        assert!(
            matches!(acts.as_slice(), [Action::Clean { label, password: None }] if label == "TESTSET1"),
            "{acts:?}"
        );
    }
}
