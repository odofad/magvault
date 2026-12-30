//! The words of the screens where Magvault's own texts keep the stored one (Forgejo issue
//! 81): what serve answers and what a command prints says location and Unassigned, a screen
//! says place and Unsorted. One spot, so a text is written once.

use crate::config::Config;

/// The stored word and the screen's.
const WORDS: [(&str, &str); 5] = [
    ("location", "place"),
    ("locations", "places"),
    ("Location", "Place"),
    ("Locations", "Places"),
    ("Unassigned", "Unsorted"),
];

/// `text` in the screens' words. What a person types or finds on a disk stays: a command
/// between backticks, a flag, a file's or a folder's name.
pub fn on_screen(text: &str) -> String {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '.');
    let mut out = String::new();
    for (i, stretch) in text.split('`').enumerate() {
        if i > 0 {
            out.push('`');
        }
        if i % 2 == 1 {
            out.push_str(stretch);
            continue;
        }
        for piece in stretch.split_inclusive(|c| !part(c)) {
            let whole = piece.trim_end_matches(|c| !part(c));
            let word = whole.trim_end_matches('.');
            let shown = WORDS.iter().find(|(stored, _)| *stored == word).map_or(word, |(_, s)| s);
            out.push_str(shown);
            out.push_str(&piece[word.len()..]);
        }
    }
    out
}

/// An answer of serve on a screen: its mags by their names, and the screens' words.
pub fn answer(cfg: &Config, text: &str) -> String {
    on_screen(&crate::mag::names::in_answer(cfg, text, crate::mag::shown::on_screen))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_said_in_the_screens_words_and_what_is_typed_stays() {
        for (stored, shown) in [
            ("location Kruger added", "place Kruger added"),
            (
                "it is only in Unassigned: a mag always has a project",
                "it is only in Unsorted: a mag always has a project",
            ),
            ("back in Unassigned.", "back in Unsorted."),
            (
                "location \"X\" is not on the locations list; see `magvault locations`",
                "place \"X\" is not on the places list; see `magvault locations`",
            ),
            ("--yes needs --location <name>", "--yes needs --location <name>"),
            (
                "cannot replace /srv/locations.txt or locations.cache",
                "cannot replace /srv/locations.txt or locations.cache",
            ),
            ("27 Nov 2026 · Unassigned · FX6 · Mag 03", "27 Nov 2026 · Unsorted · FX6 · Mag 03"),
            ("2026_11_27_Unassigned_FX6_Mag03", "2026_11_27_Unassigned_FX6_Mag03"),
            ("", ""),
        ] {
            assert_eq!(on_screen(stored), shown);
        }
    }
}
