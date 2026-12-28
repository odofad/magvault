//! Moving in a list: the same keys on every screen (PLAN.md D8). A screen asks [`moves`] or,
//! where text is typed beside the list, [`moves_beside_text`], and takes the new place from
//! [`step`].

use ratatui::crossterm::event::KeyCode;

/// How far `PgUp` and `PgDn` go.
const PAGE: i32 = 10;
/// Farther than any list is long.
const FAR: i32 = 1 << 24;

/// How many rows this key goes, up below zero; 0: it does not move.
pub fn by(k: KeyCode) -> i32 {
    match k {
        KeyCode::Up => -1,
        KeyCode::Down => 1,
        KeyCode::PageUp => -PAGE,
        KeyCode::PageDown => PAGE,
        KeyCode::Home => -FAR,
        KeyCode::End => FAR,
        _ => 0,
    }
}

pub fn moves(k: KeyCode) -> bool {
    by(k) != 0
}

/// The next (1) or the one before (-1) of a form's fields: `Tab` and `↓`, `Shift+Tab` and `↑`.
pub fn field(k: KeyCode) -> Option<i32> {
    match k {
        KeyCode::Tab | KeyCode::Down => Some(1),
        KeyCode::BackTab | KeyCode::Up => Some(-1),
        _ => None,
    }
}

/// `Home` and `End` are the text's there.
pub fn moves_beside_text(k: KeyCode) -> bool {
    moves(k) && !matches!(k, KeyCode::Home | KeyCode::End)
}

/// The place `d` rows from `at` in a list of `len`, never past its ends.
pub fn go(at: usize, d: i32, len: usize) -> usize {
    at.saturating_add_signed(d as isize).min(len.saturating_sub(1))
}

/// Where the key goes from `at` in a list of `len`.
pub fn step(k: KeyCode, at: usize, len: usize) -> usize {
    go(at, by(k), len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_is_walked_with_tab_and_the_arrows() {
        assert_eq!([KeyCode::Tab, KeyCode::Down, KeyCode::BackTab, KeyCode::Up].map(field), [1, 1, -1, -1].map(Some));
        assert_eq!(field(KeyCode::Home), None);
    }

    #[test]
    fn a_list_is_walked_and_its_ends_hold() {
        let from_12 = |k| step(k, 12, 30);
        assert_eq!([KeyCode::Up, KeyCode::Down].map(from_12), [11, 13]);
        assert_eq!([KeyCode::PageUp, KeyCode::PageDown].map(from_12), [2, 22]);
        assert_eq!([KeyCode::Home, KeyCode::End].map(from_12), [0, 29]);
        assert_eq!((step(KeyCode::PageUp, 3, 5), step(KeyCode::Down, 4, 5), step(KeyCode::End, 0, 0)), (0, 4, 0));
        assert!(!moves(KeyCode::Tab) && !moves_beside_text(KeyCode::Home) && moves_beside_text(KeyCode::PageUp));
    }
}
