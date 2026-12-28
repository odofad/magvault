//! A photo on the screen (PLAN.md D30, D40): a picture where the terminal can draw one, half
//! blocks elsewhere, and no word about which. The terminal itself is asked, once and when the
//! first photo is shown, so the answer is right through SSH too.
//!
//! A screen says what to show ([`Picture::show`]) and draws it ([`Picture::draw`]); its loop
//! calls [`Picture::make`] after each drawing, and draws again when that has something new.
//! Running through a list makes only the pictures it rests on.

use image::DynamicImage;
use ratatui::layout::{Rect, Size};
use ratatui::Frame;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;
use ratatui_image::{FilterType, Image, Resize};
use std::cell::Cell;
use std::path::{Path, PathBuf};

/// Whether something lies over the picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Over {
    #[default]
    Nothing,
    /// A list or a question. Some terminals paint a picture over text that was there before
    /// it, so none is made meanwhile.
    Something,
}

/// What a drawing came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    Yes,
    /// It is being made.
    NotYet,
    /// The file is no picture that can be read.
    Cannot,
}

/// The picture that was made last.
struct Made {
    file: PathBuf,
    /// The room it was made for.
    room: Size,
    /// `None`: it cannot be read.
    what: Option<Protocol>,
}

#[derive(Default)]
pub struct Picture {
    file: Option<PathBuf>,
    over: Over,
    /// What lay over it is gone: one drawing without it, so all of it is painted again.
    fresh: Cell<bool>,
    /// The room the last drawing had for it.
    asked: Cell<Option<Size>>,
    made: Option<Made>,
    /// What this terminal can draw; `None` until the first picture.
    terminal: Option<Picker>,
    /// How large its characters were when it was asked, in pixels.
    cell: Option<(u16, u16)>,
}

impl Picture {
    /// What the next drawing shows.
    pub fn show(&mut self, file: Option<PathBuf>, over: Over) {
        if self.over == Over::Something && over == Over::Nothing {
            self.fresh.set(true);
        }
        (self.file, self.over) = (file, over);
    }

    /// Whether there is a file to show.
    pub fn is_here(&self) -> bool {
        self.file.is_some()
    }

    fn ready(&self, room: Size) -> Option<&Made> {
        self.made.as_ref().filter(|m| Some(&m.file) == self.file.as_ref() && m.room == room)
    }

    /// The picture as large as `area` allows, in its middle.
    pub fn draw(&self, f: &mut Frame, area: Rect) -> Drawn {
        let room = Size { width: area.width, height: area.height };
        self.asked.set(Some(room));
        let Some(made) = self.ready(room) else { return Drawn::NotYet };
        let Some(p) = &made.what else { return Drawn::Cannot };
        if self.fresh.get() {
            return Drawn::NotYet;
        }
        let (w, h) = (p.size().width.min(area.width), p.size().height.min(area.height));
        let middle = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
        f.render_widget(Image::new(p), middle);
        Drawn::Yes
    }

    /// After a drawing: make the picture it had room for. Whether to draw again.
    pub fn make(&mut self) -> bool {
        let fresh = self.fresh.take();
        if self.terminal.is_some() && self.cell != cell() {
            // The window went to another screen: other characters, another picture.
            (self.terminal, self.made) = (None, None);
        }
        let (Some(room), Some(file)) = (self.asked.take(), self.file.clone()) else { return false };
        if room.width == 0 || room.height == 0 || self.ready(room).is_some() {
            return fresh;
        }
        // Something is over it, or the next key waits: the list is being run through.
        if self.over == Over::Something || crate::tui::key_waits() {
            return false;
        }
        self.cell = cell();
        let terminal = self.terminal.get_or_insert_with(ask_terminal);
        let what = match made(terminal, &file, room) {
            Ok(p) => Some(p),
            Err(why) => {
                crate::log::dbg("logging", &format!("{} is not shown: {why}", file.display()));
                None
            }
        };
        self.made = Some(Made { file, room, what });
        true
    }
}

/// How large the terminal's characters are, when it says so.
fn cell() -> Option<(u16, u16)> {
    let w = ratatui::crossterm::terminal::window_size().ok()?;
    Some((w.width.checked_div(w.columns)?, w.height.checked_div(w.rows)?))
}

/// What the terminal can draw, and how large its characters are.
fn ask_terminal() -> Picker {
    Picker::from_query_stdio().unwrap_or_else(|e| {
        crate::log::dbg("logging", &format!("the terminal did not say what it can draw: {e}"));
        Picker::halfblocks()
    })
}

fn made(terminal: &Picker, file: &Path, room: Size) -> Result<Protocol, String> {
    let picture: DynamicImage =
        image::ImageReader::open(file).map_err(|e| e.to_string())?.decode().map_err(|e| e.to_string())?;
    let fit = Resize::Scale(Some(FilterType::Triangle));
    terminal.new_protocol(picture, room, fit).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    const ROOM: Rect = Rect { x: 1, y: 1, width: 30, height: 10 };

    /// One turn of a screen's loop: what the drawing came to, whether it draws again, and how
    /// many cells the picture has.
    fn turn(p: &mut Picture) -> (Drawn, bool, usize) {
        let mut t = Terminal::new(TestBackend::new(40, 12)).unwrap();
        let mut drawn = Drawn::NotYet;
        let cells = t.draw(|f| drawn = p.draw(f, ROOM)).unwrap().buffer.content.clone();
        (drawn, p.make(), cells.iter().filter(|c| c.symbol() != " ").count())
    }

    #[test]
    fn a_picture_is_made_after_the_drawing_that_asks_and_painted_again_when_uncovered() {
        let dir = crate::testkit::scratch("tui-picture");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.jpg");
        image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([x as u8, y as u8, 50])).save(&file).unwrap();
        let mut p = Picture { terminal: Some(Picker::halfblocks()), ..Picture::default() };
        assert_eq!((turn(&mut p), p.is_here()), ((Drawn::NotYet, false, 0), false), "nothing to show");
        p.show(Some(file.clone()), Over::Nothing);
        assert_eq!(turn(&mut p), (Drawn::NotYet, true, 0));
        // 3:2, as wide as the room; a character is twice as high as it is wide.
        assert_eq!(turn(&mut p), (Drawn::Yes, false, 30 * 10));
        // A list over it: it stays. The list goes: one drawing without it, then it is back.
        p.show(Some(file.clone()), Over::Something);
        assert_eq!(turn(&mut p).0, Drawn::Yes);
        p.show(Some(file), Over::Nothing);
        assert_eq!(turn(&mut p), (Drawn::NotYet, true, 0));
        assert_eq!(turn(&mut p).0, Drawn::Yes);
        // Another photo while a list is over it waits; a file that is no picture says so.
        let bad = dir.join("b.jpg");
        std::fs::write(&bad, "no picture").unwrap();
        p.show(Some(bad.clone()), Over::Something);
        assert_eq!(turn(&mut p), (Drawn::NotYet, false, 0));
        p.show(Some(bad), Over::Nothing);
        assert!(turn(&mut p).1);
        assert_eq!(turn(&mut p).0, Drawn::Cannot);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
