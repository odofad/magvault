//! Drawing helpers shared by the client and the server TUI (rulebook §20: one set of
//! widgets). Popups are sized from their wrapped lines, so a long line never pushes the
//! last one (the key hint) out of the box.

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

/// A help popup with the line every help has: `a` opens the About page. It goes above a
/// closing "any key closes".
pub fn with_about_hint<T>((title, mut lines, w): (T, Vec<Line<'static>>, u16)) -> (T, Vec<Line<'static>>, u16) {
    let hint = Line::styled("  a  About Magvault: version, licence, third-party software", dim());
    let closes = lines.last().is_some_and(|l| l.to_string().contains("any key closes"));
    let at = if closes { lines.len() - 1 } else { lines.len() };
    lines.insert(at, hint);
    (title, lines, w)
}

/// The About page (PLAN.md "About"; `magvault about` prints all of it): the rhino in grey,
/// then the version, licence and third-party software. Its title and width, as popups take.
pub fn about_panel() -> (String, Vec<Line<'static>>, u16) {
    let rhino = crate::about::RHINO.len();
    let mut l = vec![Line::raw("")];
    for (i, s) in crate::about::short().into_iter().enumerate() {
        let style = if i < rhino { dim() } else { Style::default() };
        l.push(Line::styled(format!("  {s}"), style));
    }
    l.push(Line::raw(""));
    l.push(Line::styled("  any key closes", dim()));
    ("About Magvault".into(), l, 100)
}

/// A bordered pane; the focused one has a double border.
pub fn pane(title: &str, focused: bool) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(if focused { BorderType::Double } else { BorderType::Plain })
        .title(format!(" {title} "))
}

/// The selection marker in front of a row.
pub fn sel(on: bool) -> &'static str {
    if on {
        "▶ "
    } else {
        "  "
    }
}

pub fn dim() -> Style {
    Style::default().fg(Color::DarkGray)
}

pub fn warn() -> Style {
    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
}

/// Something that must not be used (a drive SMART calls failing).
pub fn bad() -> Style {
    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
}

pub fn good() -> Style {
    Style::default().fg(Color::Green)
}

/// A `w`×`h` rectangle in the middle of `area` (clipped to it).
pub fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

/// A text progress bar `w` cells wide, filled to `pct` percent.
pub fn bar(pct: i64, w: usize) -> String {
    let n = ((pct.clamp(0, 100) as usize) * w) / 100;
    format!("{}{}", "█".repeat(n), "░".repeat(w - n))
}

/// The rows `lines` take inside a box `w` wide (border included), once wrapped.
pub fn wrapped_height(lines: &[Line], w: u16) -> u16 {
    let inner = (w as usize).saturating_sub(2).max(1);
    lines.iter().map(|l| l.width().max(1).div_ceil(inner) as u16).sum()
}

/// A popup in the middle of `area`: `width` wide (at most the area), as high as its
/// wrapped lines plus the border.
pub fn popup_frame(f: &mut Frame, area: Rect, title: &str, lines: Vec<Line>, width: u16) {
    let w = width.min(area.width);
    let r = centered(area, w, wrapped_height(&lines, w) + 2);
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).block(pane(title, true)), r);
}

/// `text` word-wrapped to lines of at most `width` characters (a longer word is cut).
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > width {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(&cut(word, width));
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A string cut to `w` characters.
/// The end of a text that does not fit, `…` in front: a path keeps its file name
/// (`…STREAM/00000.MTS`).
pub fn cut_left(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n <= w {
        return s.to_string();
    }
    let keep: String = s.chars().skip(n + 1 - w.max(1)).collect();
    format!("…{keep}")
}

pub fn cut(s: &str, w: usize) -> String {
    if s.chars().count() <= w {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(w.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_wraps_at_words_and_a_long_word_is_cut() {
        assert_eq!(wrap("✖ not writable by this account", 16), ["✖ not writable", "by this account"]);
        assert_eq!(wrap("/a/very/long/path", 8), ["/a/very…"]);
        assert!(wrap("", 10).is_empty());
        assert_eq!(cut("abcdef", 4), "abc…");
    }

    #[test]
    fn a_long_line_counts_as_the_rows_it_wraps_to() {
        let lines = vec![Line::raw("x".repeat(100)), Line::raw(""), Line::raw("  [ y  Send to serve ]")];
        // 98 cells inside a 100-wide box: 100 characters take 2 rows, the empty line 1.
        assert_eq!(wrapped_height(&lines, 100), 4);
        assert_eq!(wrapped_height(&lines, 200), 3);
    }

    #[test]
    fn centered_stays_inside_the_area_and_bar_fills_by_percent() {
        let r = centered(Rect::new(0, 0, 40, 10), 100, 4);
        assert_eq!((r.x, r.width, r.y, r.height), (0, 40, 3, 4));
        assert_eq!(bar(50, 4), "██░░");
        assert_eq!(bar(150, 2), "██");
    }
}
