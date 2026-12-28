//! Drawing helpers shared by the client and the server TUI (rulebook §20: one set of
//! widgets). Popups are sized from their wrapped lines, so a long line never pushes the
//! last one (the key hint) out of the box.

use super::look::{self, Depth, Role};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::Frame;

/// The last line of every popup that any key closes.
pub fn closes() -> Line<'static> {
    Line::styled("  any key closes", dim())
}

/// A help popup: the screen's help text, then the lines every help has: the keys of
/// every list, F2 for the About page and [`closes`]. A screen's help text has no closing line of its own.
pub fn help_popup<T>(panel: (T, Vec<Line<'static>>, u16)) -> (T, Vec<Line<'static>>, u16) {
    with_ends(panel, "")
}

/// [`help_popup`] of a screen: F3 opens its page in the manual.
pub fn screen_help<T>(panel: (T, Vec<Line<'static>>, u16)) -> (T, Vec<Line<'static>>, u16) {
    with_ends(panel, " · F3: the manual")
}

fn with_ends<T>((title, mut lines, w): (T, Vec<Line<'static>>, u16), manual: &str) -> (T, Vec<Line<'static>>, u16) {
    lines.push(Line::styled(format!("  In a list: ↑↓, PgUp PgDn, Home End · ? or F1: this help{manual}"), dim()));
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

/// A bordered pane; the one in use has its border and title in the accent (without colour, a
/// double border).
pub fn pane(title: &str, focused: bool) -> Block<'static> {
    let (border, name) = match focused {
        true => (look::ink(Role::Accent), look::ink(Role::Accent).add_modifier(Modifier::BOLD)),
        false => (look::ink(Role::Line), dim()),
    };
    let double = focused && look::depth() == Depth::Plain;
    Block::default()
        .borders(Borders::ALL)
        .border_type(if double { BorderType::Double } else { BorderType::Rounded })
        .border_style(border)
        .title(Line::from(vec![
            Span::styled(if double { "═" } else { "─" }, border),
            Span::styled(format!(" {title} "), name),
        ]))
}

/// The selection marker in front of a row; `look::frame` draws the bar under it.
pub fn sel(on: bool) -> &'static str {
    if on {
        "▶ "
    } else {
        "  "
    }
}

/// Labels, hints, times and units: quieter than what a person came to read.
pub fn dim() -> Style {
    look::ink(Role::Quiet)
}

/// A name or a value that stands out.
pub fn bold() -> Style {
    Style::default().add_modifier(Modifier::BOLD)
}

/// The chosen one of a few that stand in a row: a tab, a filter, a field of a form.
pub fn chosen() -> Style {
    match look::depth() {
        Depth::Plain => bold().add_modifier(Modifier::REVERSED),
        _ => accent().add_modifier(Modifier::BOLD),
    }
}

/// Where you are, and the progress of what runs.
pub fn accent() -> Style {
    look::ink(Role::Accent)
}

/// The colour of a mark that needs a look (PLAN.md D65, rules 9 and 10): for the mark alone,
/// never for words. A line that needs one is [`needs_look`].
pub fn look_mark() -> Style {
    look::ink(Role::Look)
}

/// The mark at the head of `text`, and its colour, where the text brings one.
fn own_mark(text: &str) -> Option<(&str, Style)> {
    let marks = [
        (look::LOOK, look_mark()),
        (look::FAILED, bad()),
        (look::PARTLY, look_mark()),
        (look::NOT_YET, look_mark()),
        (look::NOW, look_mark()),
    ];
    marks.into_iter().find(|(m, _)| text.starts_with(&format!("{m} ")))
}

/// A line that needs a look: `!` in its colour, and what is so in the text's. The spaces in
/// front stay, and a mark that the text brings is the one shown.
pub fn needs_look(text: impl AsRef<str>) -> Line<'static> {
    let (lead, says) = split_lead(text.as_ref());
    match own_mark(says) {
        Some((m, style)) => Line::from(vec![
            Span::raw(lead.to_string()),
            Span::styled(m.to_string(), style),
            Span::raw(says[m.len()..].to_string()),
        ]),
        None => Line::from(vec![
            Span::raw(lead.to_string()),
            Span::styled(look::LOOK, look_mark()),
            Span::raw(format!(" {says}")),
        ]),
    }
}

/// [`needs_look`] over rows of `width` cells, the later ones under the first word.
pub fn needs_look_rows(text: impl AsRef<str>, width: usize) -> Vec<Line<'static>> {
    let (lead, says) = split_lead(text.as_ref());
    let under = " ".repeat(lead.len() + 2);
    let own = own_mark(says).map_or("", |(m, _)| m);
    let rows = wrap(says[own.len()..].trim_start(), width.saturating_sub(under.len()));
    let row = |(i, t): (usize, String)| match (i, own) {
        (0, "") => needs_look(format!("{lead}{t}")),
        (0, m) => needs_look(format!("{lead}{m} {t}")),
        _ => Line::raw(format!("{under}{t}")),
    };
    rows.into_iter().enumerate().map(row).collect()
}

fn split_lead(text: &str) -> (&str, &str) {
    text.split_at(text.len() - text.trim_start().len())
}

/// Something that failed, or must not be used (a drive SMART calls failing).
pub fn bad() -> Style {
    look::ink(Role::Stop).add_modifier(Modifier::BOLD)
}

/// The right edge of a screen's first line: a mark in its colour, and what it says.
pub struct State<'a> {
    pub mark: &'static str,
    pub style: Style,
    pub says: &'a str,
}

/// The first line of a screen: whose it is, where you are, and at the right edge `who` is
/// here and the server's state.
pub fn header(f: &mut Frame, area: Rect, at: &str, who: &str, state: &State) {
    let name = " MAGVAULT ";
    let gap = if who.is_empty() { "" } else { "   " };
    let who = format!("{who}{gap}");
    let used = name.len() + 2 + Span::raw(at).width() + Span::raw(&who).width() + 2 + Span::raw(state.says).width() + 1;
    let line = Line::from(vec![
        Span::styled(name, look::block()),
        Span::styled(format!("  {at}"), bold()),
        Span::raw(" ".repeat(usize::from(area.width).saturating_sub(used))),
        Span::styled(who, dim()),
        Span::styled(format!("{} ", state.mark), state.style),
        Span::raw(state.says.to_string()),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

/// Is this word of a keys line a key to press?
fn is_key(word: &str) -> bool {
    let named = ["Enter", "Esc", "Tab", "Space", "PgUp", "PgDn", "Home", "End"];
    let one = |w: &str| {
        let f_key = w.len() <= 3 && w.starts_with('F') && w[1..].parse::<u8>().is_ok();
        w.chars().count() == 1
            || named.contains(&w)
            || f_key
            || w.starts_with("Ctrl+")
            || w.starts_with("Ctrl-")
            || w.starts_with('^')
    };
    !word.is_empty() && (word == "/" || word.split('/').all(one) || word.chars().all(|c| "↑↓←→".contains(c)))
}

/// A screen's last line (PLAN.md D65): what matters `now`, the most useful first and empty
/// ones left out, then F1 for all the keys and the way out. Three to six in all.
pub fn next_keys(now: &[&str], leave: &str) -> String {
    let now = now.iter().filter(|k| !k.is_empty()).take(4);
    let all: Vec<&str> = now.copied().chain(["F1 all keys", leave]).collect();
    format!(" {}", all.join(" · "))
}

/// The keys line of a screen, on its own row.
pub fn show_keys(f: &mut Frame, area: Rect, text: &str) {
    f.render_widget(Paragraph::new(key_words(text)), area);
}

/// Keys with their words, ` Enter open · i ingest`: each key bold, its word quiet, a gap
/// between them. The spaces in front stay.
pub fn key_words(text: &str) -> Line<'static> {
    let key = look::ink(Role::Text).add_modifier(Modifier::BOLD);
    let mut spans = vec![Span::raw(" ".repeat(text.len() - text.trim_start().len()))];
    let parts = text.split('·').flat_map(|p| p.split("   ")).map(str::trim).filter(|p| !p.is_empty());
    for (i, part) in parts.enumerate() {
        if i > 0 {
            spans.push(Span::raw("   "));
        }
        let mut words = part.split_whitespace().peekable();
        let mut at_keys = true;
        while let Some(w) = words.next() {
            let lead = at_keys && w.len() > 1 && w.ends_with(':');
            at_keys = at_keys && (lead || is_key(w));
            let gap = if words.peek().is_some() { " " } else { "" };
            spans.push(Span::styled(format!("{w}{gap}"), if at_keys && !lead { key } else { dim() }));
        }
    }
    Line::from(spans)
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

    /// The note over rows of `width` cells, `lead` spaces in front.
    pub fn rows(&self, lead: usize, width: usize) -> Vec<Line<'static>> {
        let text = format!("{}{}", " ".repeat(lead), self.text);
        match self.tone {
            Tone::Good => wrap_line(&Line::styled(text, good()), width),
            Tone::Warn => needs_look_rows(text, width),
        }
    }

    /// The note on one row of `width` cells; its end (where to, what happened) stays.
    pub fn one_row(&self, width: usize) -> Line<'static> {
        match self.tone {
            Tone::Good => {
                Line::styled(format!(" {}", crate::util::fit_line(&self.text, width.saturating_sub(1))), good())
            }
            Tone::Warn => needs_look(format!(" {}", crate::util::fit_line(&self.text, width.saturating_sub(3)))),
        }
    }
}

pub fn good() -> Style {
    look::ink(Role::Good)
}

/// A `w`×`h` rectangle in the middle of `area` (clipped to it).
pub fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

/// A thin progress line `w` cells wide, in the accent up to `pct` percent.
pub fn bar(pct: i64, w: usize) -> [Span<'static>; 2] {
    let n = ((pct.clamp(0, 100) as usize) * w) / 100;
    // Without colour the part still to do is left thinner.
    [Span::styled("━".repeat(n), accent()), Span::styled("─".repeat(w - n), look::ink(Role::Line))]
}

/// A row `w` cells wide with the progress line and what it stands for after it.
pub fn progress(pct: i64, w: usize, says: &str) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    spans.extend(bar(pct, w.saturating_sub(Span::raw(says).width() + 4)));
    spans.push(Span::raw(format!("  {says}")));
    Line::from(spans)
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
    look::clear(f, r);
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
pub use crate::util::{cut, cut_left};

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
            Line::styled("Enter send it", good()),
            Line::styled("Esc not now", dim()),
        ];
        let mut t = ratatui::Terminal::new(TestBackend::new(80, 30)).unwrap();
        t.draw(|f| popup_frame(f, f.area(), "Confirm", lines.clone(), 60)).unwrap();
        let shown: String = t.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert!(shown.contains("Enter send it") && shown.contains("Esc not now"), "cut off");
        assert_eq!(wrapped_height(&lines, 60), 6 + 6 + 1 + 1 + 1, "two words a row: 3 rows a line");
    }

    #[test]
    fn a_key_is_bold_and_its_word_is_quiet() {
        let l = key_words(" ↑↓ Enter open · v/V check · Ctrl+S save · a module's letter opens it · F1 help");
        assert_eq!(l.to_string(), " ↑↓ Enter open   v/V check   Ctrl+S save   a module's letter opens it   F1 help");
        let bold: Vec<&str> = l
            .spans
            .iter()
            .filter(|s| s.style.add_modifier.contains(Modifier::BOLD))
            .map(|s| s.content.trim())
            .collect();
        assert_eq!(bold, ["↑↓", "Enter", "v/V", "Ctrl+S", "a", "F1"]);
        let led = key_words("Type: i Interview");
        assert!(!led.spans[1].style.add_modifier.contains(Modifier::BOLD), "what the keys are for is quiet");
        assert!(led.spans[2].style.add_modifier.contains(Modifier::BOLD), "the key after it is not");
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
        let lines = vec![Line::raw("x".repeat(100)), Line::raw(""), key_words("  Enter send it")];
        // 98 cells inside a 100-wide box: 100 characters take 2 rows, the empty line 1.
        assert_eq!(wrapped_height(&lines, 100), 4);
        assert_eq!(wrapped_height(&lines, 200), 3);
    }

    #[test]
    fn centered_stays_inside_the_area_and_bar_fills_by_percent() {
        let r = centered(Rect::new(0, 0, 40, 10), 100, 4);
        assert_eq!((r.x, r.width, r.y, r.height), (0, 40, 3, 4));
        assert_eq!(bar(50, 4).map(|s| s.content.into_owned()), ["━━", "──"]);
        assert_eq!(bar(150, 2).map(|s| s.content.into_owned()), ["━━", ""]);
    }
}
