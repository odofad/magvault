//! How the window is divided (PLAN.md D71): the terminal gets as many characters as the
//! screens are drawn for, the text as large as that allows, and the player the rest.

/// The rows and columns of the two sizes every screen is drawn for.
const SMALL: (u32, u32) = (120, 36);
const LARGE: (u32, u32) = (150, 42);
/// A screen this wide gets the larger one.
const WIDE: u32 = 2560;
/// The terminal's share of the width beside the player, in hundredths.
const SHARE: u32 = 63;
/// The narrowest character that is read well, in pixels. Where 120 of them leave the player
/// no room, the player is not beside the terminal.
const NARROWEST: u32 = 8;

/// The terminal's text, and the player's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    /// The size of the text, in pixels.
    pub font: u32,
    /// How wide the player is; `None`: behind the terminal, for the large picture only.
    pub player: Option<u32>,
}

/// The size of text whose characters are `cell` pixels wide (DejaVu Sans Mono: 0.602 of its
/// size, rounded by the terminal).
fn font(cell: u32) -> u32 {
    (cell * 1000 + 301) / 602
}

/// The fit for a window of this many pixels.
pub fn of((width, height): (u32, u32)) -> Fit {
    let (columns, rows) = if width >= WIDE { LARGE } else { SMALL };
    // A row is a little more than twice as high as a character is wide.
    let high = height * 100 / (rows * 215);
    let beside = (width * SHARE / 100 / columns).min(high);
    if beside >= NARROWEST {
        return Fit { font: font(beside), player: Some(width - columns * beside) };
    }
    Fit { font: font((width / columns).min(high).max(1)), player: None }
}

/// How much larger than at the start everything is drawn, for text that was `begun` with to
/// have the size that fits now: the terminal keeps the size it was started with.
pub fn scale(begun: &Fit, now: &Fit) -> f64 {
    f64::from(now.font) / f64::from(begun.font)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_as_large_as_the_screen_allows_and_the_player_gets_the_rest() {
        assert_eq!(of((1920, 1080)), Fit { font: 17, player: Some(720) });
        assert_eq!(of((1600, 900)), Fit { font: 13, player: Some(640) });
        assert_eq!(of((2560, 1440)), Fit { font: 17, player: Some(1060) });
        assert_eq!(of((3840, 2160)), Fit { font: 27, player: Some(1440) });
    }

    #[test]
    fn a_window_that_goes_to_another_screen_is_drawn_larger_or_smaller() {
        let (small, large) = (of((1366, 768)), of((3840, 2160)));
        assert_eq!(scale(&small, &small), 1.0);
        assert_eq!((scale(&small, &large) * f64::from(small.font)).round(), 27.0);
    }

    #[test]
    fn on_a_small_screen_the_terminal_has_it_all() {
        assert_eq!(of((1366, 768)), Fit { font: 15, player: None });
        assert_eq!(of((1280, 720)), Fit { font: 15, player: None });
        assert!(of((200, 100)).font > 0, "never no text");
    }
}
