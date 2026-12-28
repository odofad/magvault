//! Where the next mag goes (PLAN.md "Ingest", D63): Magvault copies to everything that is
//! there, so nobody picks. Local staging and the field set when the card fits on them, then
//! the server. A person chooses only between two field sets.

use super::app::{App, TargetRow};
use crate::client::client_ingest::Via;
use crate::fieldset::{FieldSet, SetStatus};
use crate::util::human;

/// Kept free beside a card's files, for the mag's own (its card, its hash lists).
const SPARE: u64 = 64 << 20;

impl App {
    /// The rows of the Targets pane.
    pub fn targets(&self) -> Vec<TargetRow> {
        let mut v = vec![TargetRow::Staging, TargetRow::Server];
        v.extend((0..self.snap.sets.len()).map(TargetRow::Set));
        v.extend((0..self.snap.drives.len()).map(TargetRow::Drive));
        v
    }

    /// What the card needs on a drive; 0 until it is read.
    fn card_needs(&self) -> u64 {
        match &self.preview {
            Some(Ok(p)) => p.total + SPARE,
            _ => 0,
        }
    }

    pub(super) fn fits_staging(&self) -> bool {
        self.snap.staging_usage.1 >= self.card_needs()
    }

    fn fits_set(&self, s: &FieldSet) -> bool {
        self.snap.set_free.get(&s.label).is_none_or(|free| *free >= self.card_needs())
    }

    /// The field set the mag is copied to: the one a person picked, or the first with room.
    pub fn set_now(&self) -> Option<&FieldSet> {
        let usable = || self.snap.sets.iter().filter(|s| s.status == SetStatus::Valid && self.fits_set(s));
        usable().find(|s| Some(&s.label) == self.picked_set.as_ref()).or_else(|| usable().next())
    }

    /// The route, in the options of `ingest --via` and `--mirror-set`.
    ///
    /// # Errors
    /// The card fits nowhere.
    pub fn route(&self) -> Result<(Via, bool), String> {
        match (self.fits_staging(), self.set_now().is_some(), self.snap.ready()) {
            (true, set, _) => Ok((Via::Staging, set)),
            (false, true, _) => Ok((Via::Set, false)),
            (false, false, true) => Ok((Via::Direct, false)),
            (false, false, false) => Err(format!(
                "room for the card ({} needed, {} free on this computer)",
                human(self.card_needs()),
                human(self.snap.staging_usage.1)
            )),
        }
    }

    /// The route in words.
    pub(super) fn route_text(&self) -> String {
        let set = self.set_now().map(|s| s.label.as_str()).unwrap_or_default();
        match self.route() {
            Ok((Via::Staging, false)) => "card → local staging → server".to_string(),
            Ok((Via::Staging, true)) => format!("card → local staging + field set {set} → server"),
            Ok((Via::Set, _)) => format!("card → field set {set} → server"),
            Ok((Via::Direct, _)) => "card → server (no local copy)".to_string(),
            Err(e) => format!("no {e}"),
        }
    }

    /// Why the card must be kept for now (PLAN.md: no backup, or the server has not confirmed).
    pub fn target_warning(&self) -> Option<String> {
        if self.set_now().is_some() {
            return None;
        }
        let full = self.snap.sets.iter().find(|s| s.status == SetStatus::Valid && !self.fits_set(s));
        let why = match full {
            Some(s) => format!("The card does not fit on field set {}", s.label),
            None => "No field backup".to_string(),
        };
        Some(match self.snap.ready() {
            true => format!("{why}: keep the card until the server confirms."),
            false => format!("{why}, and the server does not answer: keep the card until the mag is on the server."),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::data::ServerState;
    use crate::tui::client::tests::*;
    use ratatui::crossterm::event::KeyCode;

    #[test]
    fn a_mag_goes_to_everything_that_is_there_and_has_room() {
        let mut app = in_ingest_with_card();
        assert_eq!(app.route().unwrap(), (Via::Staging, false));
        assert!(
            screen(&app, 150, 42, "targets").contains("! No field backup: keep the card until the server confirms.")
        );
        app.snap.sets = vec![set("FIELD-A", None), set("FIELD-B", None)];
        assert_eq!((app.route().unwrap(), app.set_now().unwrap().label.as_str()), ((Via::Staging, true), "FIELD-A"));
        assert!(app.target_warning().is_none());
        // Two sets: a person may take the other one.
        to_targets_row(&mut app, 3);
        press(&mut app, &[key(KeyCode::Enter)]);
        assert_eq!(app.set_now().unwrap().label, "FIELD-B");
        assert!(app.route_text().contains("field set FIELD-B"));
        // It is full: the other one is used.
        app.snap.set_free.insert("FIELD-B".into(), 1);
        assert_eq!(app.set_now().unwrap().label, "FIELD-A");
        // This computer is full too: the field set takes the mag alone.
        app.snap.staging_usage = (9, 1);
        assert_eq!(app.route().unwrap(), (Via::Set, false));
        app.snap.set_free.insert("FIELD-A".into(), 1);
        assert_eq!(app.route().unwrap(), (Via::Direct, false));
        assert!(app.target_warning().unwrap().contains("does not fit on field set FIELD-A"));
        app.snap.server = ServerState::Offline("h".into(), "gone".into());
        assert!(app.route().is_err());
        assert!(app.missing().iter().any(|m| m.starts_with("room for the card (")), "{:?}", app.missing());
    }

    #[test]
    fn a_set_that_is_not_whole_is_no_target_and_says_why() {
        let mut app = in_ingest_with_card();
        let mut half = set("FIELD-A", None);
        half.status = SetStatus::Incomplete("no second drive".into());
        app.snap.sets = vec![half];
        assert_eq!(app.route().unwrap(), (Via::Staging, false));
        to_targets_row(&mut app, 2);
        press(&mut app, &[key(KeyCode::Enter)]);
        let said = screen(&app, 150, 42, "targets-half-set");
        assert!(said.contains("FIELD-A cannot be a target"), "{said}");
    }
}
