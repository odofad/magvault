//! Where the next mag goes (PLAN.md "Ingest", D63): Magvault copies to everything that is
//! there, so nobody picks. Local staging and the field set when the card fits on them, then
//! the server. A person chooses only between two field sets.

use super::app::{App, TargetRow};
use crate::client::client_ingest::Via;
use crate::fieldset::{FieldSet, SetStatus};
use crate::util::human;

/// Kept free beside a card's files, for the mag's own (its card, its hash lists).
const SPARE: u64 = 64 << 20;

/// A whole set that this login may add to.
fn may_take(s: &FieldSet) -> bool {
    s.status == SetStatus::Valid && !s.access.other_login
}

/// A field set's state in a few words.
pub fn set_state(s: &FieldSet) -> String {
    match &s.status {
        SetStatus::Incomplete(r) if s.not_read().is_some() => r.clone(),
        SetStatus::Valid => {
            let p = s.pending().len();
            if s.mags.is_empty() {
                "valid · empty".into()
            } else if p > 0 {
                format!("valid · {p} pending sync")
            } else {
                format!("valid · {} synced", s.mags.len())
            }
        }
        SetStatus::Incomplete(r) | SetStatus::Inconsistent(r) => format!("not usable: {r}"),
    }
}

impl App {
    /// What is said of the connected sets that another login prepared.
    pub fn set_notes(&self) -> Vec<String> {
        self.snap.sets.iter().filter_map(|s| s.not_read().or_else(|| s.not_added_to())).collect()
    }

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
        let usable = || self.snap.sets.iter().filter(|s| may_take(s) && self.fits_set(s));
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
        let full = self.snap.sets.iter().find(|s| may_take(s) && !self.fits_set(s));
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
    fn a_set_of_another_login_takes_no_mag_and_the_screen_says_so() {
        let mut app = in_ingest_with_card();
        let mut theirs = set("FIELD-A", Some(crate::fieldset::MagState::Pending));
        theirs.access.other_login = true;
        app.snap.sets = vec![theirs];
        assert_eq!(app.route().unwrap(), (Via::Staging, false), "as when no set is connected");
        assert!(app.target_warning().unwrap().starts_with("No field backup"));
        let said = screen(&app, 150, 42, "targets-other-login");
        let line =
            "Field set FIELD-A was prepared under another login. It can be read and sent from here, not added to.";
        assert!(said.contains(line), "{said}");
        assert!(!said.contains("copy here instead"), "{said}");
        to_targets_row(&mut app, 2);
        assert!(press(&mut app, &[key(KeyCode::Enter)]).is_empty());
        assert!(app.picked_set.is_none());
        press(&mut app, &[key(KeyCode::Esc)]);
        // One of this login's own is there too: it takes the mag.
        app.snap.sets.push(set("FIELD-B", None));
        assert_eq!(app.set_now().unwrap().label, "FIELD-B");
    }

    #[test]
    fn a_set_that_cannot_be_read_yet_is_opened_with_one_key_and_the_password() {
        let mut app = in_ingest_with_card();
        app.needs_sudo = true;
        let mut theirs = set("FIELD-A", Some(crate::fieldset::MagState::Pending));
        theirs.access = crate::fieldset::Access { other_login: true, closed: true, ..Default::default() };
        app.snap.sets = vec![theirs];
        let said = screen(&app, 150, 42, "targets-closed-set");
        for part in ["was filled under another login and cannot be read from here yet.", "Open it for every login"] {
            assert!(said.contains(part), "{part}\n{said}");
        }
        assert!(!app.sync_due(), "nothing on it can be sent yet");
        to_targets_row(&mut app, 2);
        assert!(press(&mut app, &[key(KeyCode::Enter)]).is_empty(), "the password first");
        let acts = press(&mut app, &[ch('x'), key(KeyCode::Enter)]);
        let opens = matches!(acts.as_slice(), [super::super::app::Action::OpenSet { label, password: Some(_) }] if label == "FIELD-A");
        assert!(opens, "{acts:?}");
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
