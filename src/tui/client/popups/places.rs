//! The Location picker of Ingest: the places on the list, narrowed as a name is typed. What
//! is typed and on no list can be used as a new place (PLAN.md, issue 36), so a card is never
//! held back for its place; the names near it stand above it first.

use super::*;
use crate::lists::places::{self, Typed};
use crate::lists::Location;
use crate::tui::nav;
use crate::tui::widgets::{dim, key_words, needs_look, wrap_line};

/// The most places shown at once; the others by typing or moving on.
const SHOWN: usize = 12;

/// A line of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    Listed(String),
    /// What was typed, in folder form: a new place.
    New(String),
}

/// What the typed text offers.
struct Offer {
    rows: Vec<Row>,
    /// The places are near what was typed, not what was typed.
    near: bool,
    /// Why the typed text cannot be a place.
    wrong: Option<String>,
}

fn offer(list: &[Location], typed: &str) -> Offer {
    let (names, near) = places::like(list, typed);
    let mut rows: Vec<Row> = names.into_iter().map(Row::Listed).collect();
    let mut wrong = None;
    if !typed.trim().is_empty() {
        match places::typed(list, typed) {
            Ok(Typed::New { name, .. }) => rows.push(Row::New(name)),
            // Spelt out, or a merged place: that one stands first.
            Ok(Typed::Known(name)) => {
                rows.retain(|r| *r != Row::Listed(name.clone()));
                rows.insert(0, Row::Listed(name));
            }
            Err(e) => wrong = Some(crate::tui::words::on_screen(&e)),
        }
    }
    Offer { rows, near, wrong }
}

impl App {
    /// Enter on Place: the places, the one that is set chosen.
    pub(in crate::tui::client) fn open_places(&mut self) {
        let rows = offer(&self.snap.lists.locations, "").rows;
        let now = self.details.location.clone().map(Row::Listed);
        let sel = rows.iter().position(|r| Some(r) == now.as_ref()).unwrap_or(0);
        self.popup = Some(Popup::Places { typed: String::new(), sel });
    }

    pub(super) fn places_key(&mut self, mut typed: String, mut sel: usize, k: KeyEvent) -> Option<Action> {
        let rows = offer(&self.snap.lists.locations, &typed).rows;
        match k.code {
            KeyCode::Esc => return None,
            KeyCode::Enter => {
                if let Some(row) = rows.get(sel) {
                    let (Row::Listed(name) | Row::New(name)) = row;
                    self.details.location = Some(name.clone());
                    self.details.new_place = matches!(row, Row::New(_));
                    return None;
                }
            }
            KeyCode::Backspace => {
                typed.pop();
                sel = 0;
            }
            c if nav::moves_beside_text(c) => sel = nav::step(c, sel, rows.len()),
            KeyCode::Char(c) if !c.is_control() => {
                typed.push(c);
                sel = 0;
            }
            _ => {}
        }
        self.popup = Some(Popup::Places { typed, sel });
        None
    }
}

/// `why_short`: why the list may be short here (empty: the server's, just read).
pub(super) fn panel(list: &[Location], typed: &str, at: usize, why_short: &str) -> Panel {
    let Offer { rows, near, wrong } = offer(list, typed);
    let mut l = vec![Line::raw(""), Line::raw(format!("  Type a name: {typed}▏")), Line::raw("")];
    if near {
        l.push(Line::raw("  Did you mean:"));
    }
    let from = at.saturating_sub(SHOWN - 1);
    for (i, row) in rows.iter().enumerate().skip(from).take(SHOWN) {
        let text = match row {
            Row::Listed(name) => name.clone(),
            Row::New(name) => format!("{name}  (a new place)"),
        };
        l.push(Line::raw(format!("  {}{text}", sel(i == at))));
    }
    if rows.len() > SHOWN {
        l.push(Line::styled(format!("  {} places; type to find one", rows.len()), dim()));
    }
    if rows.is_empty() && wrong.is_none() {
        l.push(Line::raw("  No places on this computer's list yet: type the name of this one."));
    }
    if let Some(e) = wrong {
        l.push(needs_look(format!("  {e}")));
    }
    l.push(Line::raw(""));
    if matches!(rows.get(at), Some(Row::New(_))) {
        l.push(Line::raw("  The mag's folder keeps this name. A producer confirms the place later."));
    }
    if !why_short.is_empty() {
        l.extend(wrap_line(&Line::styled(format!("  {why_short}"), dim()), 66));
    }
    l.push(key_words("  ↑↓ · Enter pick · Esc cancel"));
    ("Place".into(), l, 74)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::client::tests::*;

    fn type_in(app: &mut App, text: &str) {
        for c in text.chars() {
            press(app, &[ch(c)]);
        }
    }

    #[test]
    fn a_place_is_found_as_it_is_typed_and_a_new_one_goes_with_the_mag() {
        let mut app = in_ingest_with_card();
        app.project = app.snap.projects.first().cloned();
        app.open_places();
        type_in(&mut app, "mara");
        let s = screen(&app, 120, 36, "places-found");
        assert!(s.contains("Maasai-Mara") && s.contains("mara  (a new place)"), "{s}");
        press(&mut app, &[key(KeyCode::Enter)]);
        assert_eq!((app.details.location.as_deref(), app.details.new_place), (Some("Maasai-Mara"), false));

        // A letter wrong: the one on the list is asked first.
        app.open_places();
        type_in(&mut app, "Masai Mara");
        let s = screen(&app, 150, 42, "places-near");
        assert!(s.contains("Did you mean:") && s.contains("Masai-Mara  (a new place)"), "{s}");
        press(&mut app, &[key(KeyCode::Down), key(KeyCode::Enter)]);
        assert_eq!((app.details.location.as_deref(), app.details.new_place), (Some("Masai-Mara"), true));
        let s = screen(&app, 150, 42, "places-new");
        assert!(s.contains("Masai-Mara (new)"), "{s}");
        let a = app.pull_args().unwrap();
        assert_eq!((a.base.location.as_deref(), a.base.new_place), (Some("Masai-Mara"), true));

        app.open_places();
        type_in(&mut app, "Tsavo_");
        assert!(screen(&app, 120, 36, "places-wrong").contains("letters, digits and - only"));
        assert!(press(&mut app, &[key(KeyCode::Enter)]).is_empty());
        assert!(app.popup.is_some(), "nothing to pick");
        press(&mut app, &[key(KeyCode::Esc)]);
        assert_eq!(app.details.location.as_deref(), Some("Masai-Mara"), "Esc leaves it");
    }

    #[test]
    fn a_computer_without_a_list_still_takes_a_place() {
        let mut app = in_ingest_with_card();
        app.snap.lists = crate::ingest::PickLists { why_short: "never synced".into(), ..Default::default() };
        app.open_places();
        let s = screen(&app, 120, 36, "places-none");
        assert!(s.contains("type the name of this one") && s.contains("never synced"), "{s}");
        type_in(&mut app, "Tsavo");
        press(&mut app, &[key(KeyCode::Enter)]);
        assert_eq!((app.details.location.as_deref(), app.details.new_place), (Some("Tsavo"), true));
    }
}
