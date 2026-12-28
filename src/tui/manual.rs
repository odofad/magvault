//! The manual over any screen (F1, then F3): the page for where you are, and from there the
//! contents. Both windows use it.

use super::nav;
use super::widgets::{bold, dim, key_words, sel, wrap};
use crate::manual::{Block, Page, PAGES};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::{Line, Span};

const WIDTH: u16 = 110;
const TEXT: usize = WIDTH as usize - 8;
/// The rows of the popup that are not text, and what stays free around it.
const AROUND: u16 = 9;
/// Where the second column of a small table begins.
const COLUMN: usize = 34;

#[derive(Debug, Clone, PartialEq)]
pub struct Manual {
    page: usize,
    /// The first line shown.
    top: usize,
    /// The contents are open, at this page.
    contents: Option<usize>,
}

impl Manual {
    /// Open it at the page of this name.
    pub fn at(page: &str) -> Manual {
        Manual { page: PAGES.iter().position(|p| p.name == page).unwrap_or(0), top: 0, contents: None }
    }

    pub fn key(mut self, k: KeyEvent) -> Option<Manual> {
        match (k.code, self.contents) {
            (KeyCode::Esc, _) => return None,
            (KeyCode::Enter, Some(at)) => self = Manual { page: at, top: 0, contents: None },
            (c, Some(at)) => self.contents = Some(nav::step(c, at, PAGES.len())),
            (KeyCode::Tab, None) => self.contents = Some(self.page),
            (c, None) => self.top = nav::step(c, self.top, lines(&PAGES[self.page]).len()),
        }
        Some(self)
    }

    /// As much of it as a screen of this height has room for.
    pub fn panel(&self, height: u16) -> (String, Vec<Line<'static>>, u16) {
        let room = usize::from(height.saturating_sub(AROUND)).max(1);
        let mut l = vec![Line::raw("")];
        if let Some(at) = self.contents {
            let row = |(i, p): (usize, &Page)| Line::raw(format!("  {}{}", sel(i == at), p.title()));
            l.extend(PAGES.iter().enumerate().map(row));
            l.push(Line::raw(""));
            l.push(key_words("  ↑↓ choose · Enter open · Esc close"));
            return ("The manual".into(), l, WIDTH);
        }
        let page = &PAGES[self.page];
        let all = lines(page);
        let n = all.len();
        // Every page is as high as the screen has room for: it does not jump while it is read.
        l.extend(all.into_iter().chain(std::iter::repeat_with(|| Line::raw("")).take(room)).skip(self.top).take(room));
        l.push(Line::raw(""));
        let more = if self.top + room < n { "↓ more below" } else { "the end of this page" };
        l.push(Line::styled(format!("  {more}"), dim()));
        l.push(key_words("  ↑↓ PgUp PgDn move · Tab contents · Esc close"));
        (format!("The manual · {}", page.title()), l, WIDTH)
    }
}

/// A page as rows no wider than the popup.
fn lines(page: &Page) -> Vec<Line<'static>> {
    let mut l: Vec<Line<'static>> = Vec::new();
    let mut before: Option<Block> = None;
    for b in page.blocks() {
        let same =
            matches!((&before, &b), (Some(Block::Item(..)), Block::Item(..)) | (Some(Block::Code(_)), Block::Code(_)))
                || matches!((&before, &b), (Some(Block::Row(_)), Block::Row(r)) if r.len() == 2);
        if !same && before.is_some() {
            l.push(Line::raw(""));
        }
        match &b {
            Block::Heading(t) => l.push(Line::styled(format!("  {t}"), bold())),
            Block::Text(t) => l.extend(under("  ", t)),
            Block::Item(mark, t) => l.extend(under(&format!("  {mark:<3}"), t)),
            Block::Code(t) => l.push(Line::raw(format!("      {}", crate::util::cut(t, TEXT - 4)))),
            Block::Row(cells) => l.extend(row(cells)),
        }
        before = Some(b);
    }
    l
}

/// Text after `lead`, its next rows under its first word.
fn under(lead: &str, t: &str) -> Vec<Line<'static>> {
    let wide = lead.chars().count();
    let rows = wrap(t, TEXT - wide + 2);
    let lead = |i: usize| if i == 0 { lead.to_string() } else { " ".repeat(wide) };
    rows.iter().enumerate().map(|(i, r)| Line::raw(format!("{}{r}", lead(i)))).collect()
}

/// Two columns stand beside each other; more stand under the first, each with its name.
fn row(cells: &[(String, String)]) -> Vec<Line<'static>> {
    let Some(((_, first), rest)) = cells.split_first() else { return Vec::new() };
    let named = |t: &str| Line::styled(format!("  {t}"), bold());
    if let [(_, second)] = rest {
        let mut says = wrap(second, TEXT - COLUMN);
        let small = first.chars().count() < COLUMN - 2;
        let beside = if small && !says.is_empty() { says.remove(0) } else { String::new() };
        let mut l: Vec<Line> = match small {
            true => vec![Line::from(vec![Span::styled(format!("  {first:<COLUMN$}"), bold()), Span::raw(beside)])],
            false => wrap(first, TEXT).iter().map(|r| named(r)).collect(),
        };
        l.extend(says.into_iter().map(|s| Line::raw(format!("  {:COLUMN$}{s}", ""))));
        return l;
    }
    let mut l: Vec<Line> = wrap(first, TEXT).iter().map(|r| named(r)).collect();
    for (name, says) in rest.iter().filter(|(_, says)| !says.is_empty()) {
        l.extend(under("      ", &format!("{name}: {says}")));
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::testing::{key, render, row_has};
    use crate::tui::widgets::popup_frame;

    fn shown(m: &Manual) -> String {
        let draw = |f: &mut ratatui::Frame| {
            let (title, lines, w) = m.panel(f.area().height);
            popup_frame(f, f.area(), &title, lines, w);
        };
        render(150, 42, "manual", draw);
        render(120, 36, "manual", draw)
    }

    #[test]
    fn it_opens_at_the_page_and_every_page_fits_and_can_be_read_to_its_end() {
        for p in PAGES {
            let mut m = Manual::at(p.name);
            let s = shown(&m);
            assert!(s.contains(&format!("The manual · {}", p.title())), "{s}");
            let mut pages = 1;
            while !shown(&m).contains("the end of this page") {
                m = m.key(key(KeyCode::PageDown)).unwrap();
                pages += 1;
                assert!(pages < 60, "{} never ends", p.name);
            }
        }
        assert!(lines(&PAGES[1]).iter().all(|l| l.width() <= usize::from(WIDTH) - 2), "nothing is wrapped twice");
    }

    #[test]
    fn the_contents_open_another_page() {
        let m = Manual::at("cards").key(key(KeyCode::Tab)).unwrap();
        let s = shown(&m);
        assert!(row_has(&s, "▶ Cards: the book for whoever copies them") && s.contains("A lost or damaged"), "{s}");
        let m = m.key(key(KeyCode::Down)).unwrap().key(key(KeyCode::Enter)).unwrap();
        assert!(shown(&m).contains("Choose a mag and press Enter."), "{}", shown(&m));
        assert!(m.key(key(KeyCode::Esc)).is_none());
    }
}
