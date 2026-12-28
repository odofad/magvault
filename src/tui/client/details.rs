//! The Details pane's state on Ingest (PLAN.md "Ingest", D63): what the card and its camera's
//! profile say, what a person set, and which lines ask.

use super::app::{App, Field};
use crate::ingest::picture::{CardSays, Known};

/// The lines that can be asked, top to bottom. Format, gamma and gamut are asked only when
/// neither the card nor the camera's profile settles them ([`App::fields`]).
const FIELDS: [Field; 9] = [
    Field::Camera,
    Field::Format,
    Field::Gamma,
    Field::Gamut,
    Field::ShootDate,
    Field::Notes,
    Field::Model,
    Field::Location,
    Field::Operator,
];

#[derive(Debug, Clone, Default)]
pub struct DetailsState {
    pub camera: Option<String>,
    pub format: String,
    pub gamma: String,
    pub gamut: String,
    /// How the format, the gamma and the gamut are known.
    pub known: [Known; 3],
    pub says: CardSays,
    /// A card of photos alone: format, gamma and gamut are facts of video and not here (D40).
    pub photos: bool,
    pub shoot_date: String,
    pub shoot_src: String,
    /// The operator changed the shoot day (passed as --shoot-date; otherwise ingest guesses
    /// it again with ffprobe, as on the command line).
    pub shoot_edited: bool,
    pub notes: String,
    /// Model hint read from the card (with its source).
    pub model_hint: Option<String>,
    /// The operator's own model name (passed as --model).
    pub model: Option<String>,
    /// A name on the locations list (passed as --location).
    pub location: Option<String>,
    /// It is on no list: a new place (passed as --new-place).
    pub new_place: bool,
    /// A person's id on the people list (passed as --operator); `None`: not on the list.
    pub operator: Option<String>,
}

/// The place of a field in [`DetailsState::known`].
fn picture(f: Field) -> Option<usize> {
    match f {
        Field::Format => Some(0),
        Field::Gamma => Some(1),
        Field::Gamut => Some(2),
        _ => None,
    }
}

impl DetailsState {
    /// A person picked the format, the gamma or the gamut.
    pub(super) fn give(&mut self, f: Field, v: String) {
        let Some(i) = picture(f) else { return };
        *[&mut self.format, &mut self.gamma, &mut self.gamut][i] = v;
        self.known[i] = Known::Given;
    }

    /// Shown as a value nobody confirmed.
    pub(super) fn is_guess(&self, f: Field) -> bool {
        self.camera.is_some() && picture(f).is_some_and(|i| self.known[i] == Known::Guess)
    }

    /// The format, gamma and gamut that need no question.
    pub(super) fn facts(&self) -> String {
        let all = [("format", &self.format), ("gamma", &self.gamma), ("gamut", &self.gamut)];
        let of = all.iter().zip(self.known).filter(|((_, v), k)| k.is_fact() && !v.is_empty());
        of.map(|((what, v), _)| format!("{what} {v}")).collect::<Vec<_>>().join(" · ")
    }
}

impl App {
    /// The Details pane's lines now.
    pub(super) fn fields(&self) -> Vec<Field> {
        let asked = |f: &Field| match picture(*f) {
            Some(_) if self.details.photos => false,
            Some(i) => self.details.camera.is_some() && !self.details.known[i].is_fact(),
            None => true,
        };
        FIELDS.into_iter().filter(asked).collect()
    }

    /// The selected line.
    pub(super) fn field(&self) -> Field {
        let all = self.fields();
        all[self.detail_sel.min(all.len() - 1)]
    }

    pub(in crate::tui::client) fn set_camera(&mut self, id: &str) {
        let Some(c) = self.snap.cameras.iter().find(|c| c.id == id).cloned() else { return };
        let d = &mut self.details;
        let (format, gamma, gamut) = (d.says.format(&c), d.says.gamma(&c), d.says.gamut(&c));
        d.camera = Some(c.id.clone());
        if d.photos {
            (d.format, d.gamma, d.gamut) = Default::default();
            return;
        }
        d.known = [format.known, gamma.known, gamut.known];
        (d.format, d.gamma, d.gamut) = (format.value, gamma.value, gamut.value);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn format_gamma_and_gamut_are_asked_only_when_nothing_settles_them() {
        let mut a = in_ingest_with_card();
        assert!(a.fields().contains(&Field::Format), "two formats, and the card does not say");
        for s in [screen(&a, 120, 36, "details-guess-small"), screen(&a, 150, 42, "details-guess")] {
            assert!(s.contains("! a guess"), "{s}");
        }
        a.details.known = [Known::Card, Known::Profile, Known::Card];
        assert_eq!(a.fields().len(), FIELDS.len() - 3);
        let facts = a.details.facts();
        assert!(facts.starts_with("format XAVC S · gamma "), "each with its name: {facts}");
        for s in [screen(&a, 120, 36, "details-facts-small"), screen(&a, 150, 42, "details-facts")] {
            assert!(s.contains("format XAVC S") && !s.contains("Gamma ") && !s.contains("a guess"), "{s}");
        }
        // One a person picked stays, to pick again.
        a.details.give(Field::Gamma, "S-Log2".into());
        assert!(a.fields().contains(&Field::Gamma) && !a.details.is_guess(Field::Gamma));
    }
}
