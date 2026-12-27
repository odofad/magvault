//! "Lately" on the dashboard (PLAN.md D65): what happened to this computer's mags
//! (`client::lately`), one plain line each, newest first.

use super::view::folder_name;
use crate::client::lately::{Entry, What};
use std::collections::BTreeMap;

/// One line of the pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub at: i64,
    pub text: String,
    /// Something is not as it should be.
    pub concern: bool,
}

/// The newest `n`; `names`: a mag's id and its display name, as far as the catalogue's copy
/// knows them.
pub fn events(entries: &[Entry], names: &BTreeMap<String, String>, n: usize) -> Vec<Event> {
    entries.iter().rev().take(n).map(|e| event(e, names)).collect()
}

fn event(e: &Entry, names: &BTreeMap<String, String>) -> Event {
    let id = e.about.len().checked_sub(36).and_then(|at| e.about.get(at..)).unwrap_or(&e.about);
    let mag = names.get(id).map_or_else(|| folder_name(&e.about), |n| crate::mag::shown::on_screen(n));
    let (text, concern) = match e.what {
        What::Dumped => (format!("{mag} is dumped to this computer"), false),
        What::DumpedToSet => (format!("{mag} is dumped to the field drives"), false),
        What::OnSet => (format!("{mag} is also on the field drives"), false),
        What::OnServer => (format!("{mag} is on the server and checked"), false),
        What::Left => (format!("{mag} left this computer: its backups are made"), false),
        What::Waits => (format!("{mag} waits for the server"), true),
        What::NotAsAsked => (format!("{mag} is not as its project asks: {}", e.detail), true),
        What::NotDumped => (format!("The card {} is not dumped: keep it", e.about), true),
    };
    Event { at: e.at, text, concern }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: &str = "20261127_Serengeti_FX6_video_0a6de819-6ee1-4f84-a7c6-4ba6a3607c07";

    #[test]
    fn a_line_names_the_mag_as_every_screen_does_and_says_what_happened() {
        let entry = |what, about: &str| Entry { at: 0, what, about: about.into(), detail: "50 fps".into() };
        let all = [entry(What::NotAsAsked, F), entry(What::OnServer, F), entry(What::NotDumped, "A7S_128")];
        let texts = |names: &BTreeMap<String, String>| -> Vec<String> {
            events(&all, names, 9).into_iter().map(|e| e.text).collect()
        };
        assert_eq!(
            texts(&BTreeMap::new()),
            [
                "The card A7S_128 is not dumped: keep it",
                "27 Nov 2026 · Serengeti · FX6 is on the server and checked",
                "27 Nov 2026 · Serengeti · FX6 is not as its project asks: 50 fps",
            ]
        );
        let names = BTreeMap::from([(F[F.len() - 36..].to_string(), "2026_11_27_Lions_At_Home_FX6_Mag03".to_string())]);
        assert_eq!(texts(&names)[1], "27 Nov 2026 · Lions At Home · FX6 · Mag 03 is on the server and checked");
        assert_eq!(events(&all, &names, 1).len(), 1);
    }
}
