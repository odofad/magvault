//! The server's Library screen (PLAN.md "Library module"; docs/mockups/library.md): the
//! shared screen ([`crate::tui::library`]) read from the database (`data`), its changes
//! sent to serve as requests; the screen reads the database again when serve answers.
//!
//! Files: this one, `keys`, `data` (what it reads), `tests`.

use super::{Action, App};
pub use crate::tui::library::{Back, ClipRow, Library, Pane, Selected};

mod data;
mod keys;
pub mod view;
pub use data::{ask_back, load};

#[cfg(test)]
mod tests;

impl App {
    /// The Library screen opened from the dashboard: a fresh screen, read from the database.
    pub fn open_library(&mut self) -> Action {
        self.screen = super::Screen::Library;
        self.lib = Library::default();
        Action::LibLoad
    }

    /// Draw the Library in `area`.
    pub fn draw_library(&self, f: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        use crate::tui::library::view::{Detail, Viewer};
        let detail = if self.show_tech { Detail::Tech } else { Detail::Plain };
        let viewer = if self.producer { Viewer::Producer } else { Viewer::Admin };
        crate::tui::library::draw(f, area, &self.lib, (detail, viewer));
    }
}
