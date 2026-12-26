//! Drawing helpers shared by the client and the server TUI (rulebook §20: one set of
//! widgets). Popups are sized from their wrapped lines, so a long line never pushes the
//! last one (the key hint) out of the box.

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

/// The last line of every popup that any key closes.
pub fn closes() -> Line<'static> {
    Line::styled("  any key closes", dim())
}

/// A help popup: the screen's help text, then the lines every help has: the keys of
/// every list, F2 for the About page and [`closes`]. A screen's help text has no closing line of its own.
pub fn help_popup<T>((title, mut lines, w): (T, Vec<Line<'static>>, u16)) -> (T, Vec<Line<'static>>, u16) {
    lines.push(Line::styled("  In a list: ↑↓, PgUp PgDn, Home End · ? or F1: this help", dim()));
    lines.push(Line::styled("  F2 About Magvault: version, licence, third-party software", dim()));
    lines.push(closes());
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
    l.push(closes());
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

/// How a note under a screen reads: good news, or something to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
}

/// A line for the operator under a screen or in a pane (a status, a refusal, a result).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub tone: Tone,
    pub text: String,
}

impl Note {
    pub fn good(text: String) -> Note {
        Note { tone: Tone::Good, text }
    }

    pub fn warn(text: String) -> Note {
        Note { tone: Tone::Warn, text }
    }

    /// Good news?
    pub fn ok(&self) -> bool {
        self.tone == Tone::Good
    }

    pub fn style(&self) -> Style {
        match self.tone {
            Tone::Good => good(),
            Tone::Warn => warn(),
        }
    }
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

/// The rows `lines` take inside a box `w` wide (border included), once wrapped at words.
pub fn wrapped_height(lines: &[Line], w: u16) -> u16 {
    let inner = (w as usize).saturating_sub(2);
    lines.iter().map(|l| wrap_line(l, inner).len() as u16).sum()
}

/// A popup in the middle of `area`: `width` wide (at most the area), as high as its
/// wrapped lines plus the border. The lines are wrapped here, at words, and drawn as they
/// are, so the box is exactly as high as what it shows. Counting characters instead was
/// short when words did not pack, and the last lines (the button, the cancel hint) fell
/// out of the box (Phase 2 audit D3; again in the maintainability audit 2026-12-19, A1).
pub fn popup_frame(f: &mut Frame, area: Rect, title: &str, lines: Vec<Line>, width: u16) {
    let w = width.min(area.width);
    let inner = (w as usize).saturating_sub(2);
    let lines: Vec<Line> = lines.iter().flat_map(|l| wrap_line(l, inner)).collect();
    let r = centered(area, w, lines.len() as u16 + 2);
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).block(pane(title, true)), r);
}

/// `line` word-wrapped to `width` cells, each piece keeping its span's style. A word longer
/// than the width is broken after a `/`, `_` or `-` where it can be, else where the row ends;
/// a continuation line drops the spaces it would start with and
/// takes the line's own indent instead (when that leaves room), so wrapped text stays lined
/// up with its first row.
pub fn wrap_line(line: &Line, width: usize) -> Vec<Line<'static>> {
    let width = width.max(1);
    let text = line.to_string();
    let indent = text.chars().take_while(|c| *c == ' ').count();
    let indent = if indent * 2 < width { indent } else { 0 };
    let mut rows: Vec<Vec<Span<'static>>> = vec![Vec::new()];
    let mut used = 0;
    let new_row = |rows: &mut Vec<Vec<Span<'static>>>| {
        rows.push(if indent > 0 { vec![Span::raw(" ".repeat(indent))] } else { Vec::new() });
        indent
    };
    for span in &line.spans {
        for run in runs(&span.content).into_iter().flat_map(|r| pieces(r, width - indent)) {
            let w = Span::raw(run).width();
            let space = run.starts_with(char::is_whitespace);
            if space && used == indent && rows.len() > 1 {
                continue;
            }
            if used + w > width && used > indent {
                used = new_row(&mut rows);
                if space {
                    continue;
                }
            }
            for ch in run.chars() {
                let cw = Span::raw(ch.to_string()).width();
                if used + cw > width && used > indent {
                    used = new_row(&mut rows);
                }
                push_text(rows.last_mut().expect("rows is never empty"), ch, span.style);
                used += cw;
            }
        }
    }
    rows.into_iter()
        .map(|spans| {
            let mut l = Line::from(spans).style(line.style);
            l.alignment = line.alignment;
            l
        })
        .collect()
}

/// `text` cut into runs of spaces and runs of other characters, in order.
/// A word wider than a row in pieces broken after a `/`, `_` or `-` (a path, a folder name),
/// so it wraps there; a piece still too wide is broken where the row ends.
fn pieces(run: &str, room: usize) -> Vec<&str> {
    if Span::raw(run).width() <= room || run.starts_with(char::is_whitespace) {
        return vec![run];
    }
    run.split_inclusive(['/', '_', '-']).collect()
}

fn runs(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut prev: Option<bool> = None;
    for (i, ch) in text.char_indices() {
        let space = ch.is_whitespace();
        if prev.is_some_and(|p| p != space) {
            out.push(&text[start..i]);
            start = i;
        }
        prev = Some(space);
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Add `ch` to a row, to its last span when the style is the same.
fn push_text(row: &mut Vec<Span<'static>>, ch: char, style: Style) {
    match row.last_mut() {
        Some(last) if last.style == style => last.content.to_mut().push(ch),
        _ => row.push(Span::styled(ch.to_string(), style)),
    }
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

// The text helpers `cut` and `cut_left` live in `util`, so the command line uses them without
// the TUI; the screens keep reaching them here.
pub use crate::util::{cut, cut_left, cut_name};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_of_words_that_do_not_pack_shows_its_last_lines() {
        // A1 of the 2026-12-19 audit: six 30-character words in a 60-wide box. Counting
        // characters gave 8 rows; wrapped at words they take 11, and the button and the
        // cancel hint fell out.
        use ratatui::backend::TestBackend;
        let word = "abcdefghijklmnopqrstuvwxyz0123";
        let text = [word; 6].join(" ");
        let lines = vec![
            Line::raw(text.clone()),
            Line::raw(text),
            Line::raw(""),
            Line::styled("[ y  Send to serve ]", good()),
            Line::styled("Esc / n cancels", dim()),
        ];
        let mut t = ratatui::Terminal::new(TestBackend::new(80, 30)).unwrap();
        t.draw(|f| popup_frame(f, f.area(), "Confirm", lines.clone(), 60)).unwrap();
        let shown: String = t.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert!(shown.contains("[ y  Send to serve ]") && shown.contains("Esc / n cancels"), "cut off");
        assert_eq!(wrapped_height(&lines, 60), 6 + 6 + 1 + 1 + 1, "two words a row: 3 rows a line");
    }

    #[test]
    fn wrapping_keeps_styles_breaks_long_words_and_keeps_the_indent() {
        let l = Line::from(vec![Span::raw("  key "), Span::styled("value that wraps", good())]);
        let rows = wrap_line(&l, 12);
        let text: Vec<String> = rows.iter().map(|r| r.to_string()).collect();
        assert_eq!(text, ["  key value ", "  that wraps"], "the continuation keeps the indent");
        assert_eq!(rows[1].spans[1].style, good(), "the style goes with the words");
        let long = wrap_line(&Line::raw("abcdefghij"), 4);
        assert_eq!(long.iter().map(|r| r.to_string()).collect::<Vec<_>>(), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap_line(&Line::raw(""), 10).len(), 1, "an empty line keeps its row");
        // A path wider than the row wraps after a `/`, `_` or `-`, not inside a word.
        let path = Line::raw("  custom_encode/20261127_Olduvai-Gorge_A7III_video_0633749d/default-320p/");
        let rows: Vec<String> = wrap_line(&path, 30).iter().map(|r| r.to_string()).collect();
        assert_eq!(rows, ["  custom_encode/20261127_", "  Olduvai-Gorge_A7III_video_", "  0633749d/default-320p/"]);
    }

    #[test]
    fn text_wraps_at_words_and_a_long_word_is_cut() {
        assert_eq!(wrap("✖ not writable by this account", 16), ["✖ not writable", "by this account"]);
        assert_eq!(wrap("/a/very/long/path", 8), ["/a/very…"]);
        assert!(wrap("", 10).is_empty());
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
