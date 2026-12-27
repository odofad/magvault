//! The look of every screen (PLAN.md D65): eight colours, how many of them a terminal can
//! show, and the marks. No other file names a colour. A screen draws with the roles below
//! through [`super::widgets`]; [`frame`] paints the ground under it and the bar of the
//! selected row over it.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::Frame;

/// What a colour is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The whole screen.
    Ground,
    /// Values and names: what a person came to read.
    Text,
    /// Labels, hints, times, units.
    Quiet,
    /// Borders and empty stars, never words.
    Line,
    /// Where you are: the pane in use, the progress, your own mark.
    Accent,
    /// Done, safe, checked.
    Good,
    /// Needs a look, or still to fill in.
    Look,
    /// Failed or refused.
    Stop,
    /// Under the selected row.
    Bar,
}

/// How much colour a terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// Any colour.
    True,
    /// The 256 colours most terminals have, also through SSH.
    Table,
    /// The terminal's own sixteen: the ground is not painted.
    Sixteen,
    /// None: a double border and a reversed row say what the colours would.
    Plain,
}

/// Terminals that show every colour and say so only in a variable SSH does not carry.
const FULL: [&str; 5] = ["foot", "alacritty", "xterm-kitty", "wezterm", "xterm-ghostty"];

/// The depth a terminal says it has. `NO_COLOR` (any value) is a person's wish and wins.
fn depth_of(env: impl Fn(&str) -> Option<String>) -> Depth {
    let has = |name: &str| env(name).filter(|v| !v.is_empty());
    let term = has("TERM").unwrap_or_default();
    if has("NO_COLOR").is_some() || term.is_empty() || term == "dumb" || term.starts_with("vt") {
        return Depth::Plain;
    }
    if has("COLORTERM").is_some_and(|c| c == "truecolor" || c == "24bit")
        || term.ends_with("-direct")
        || FULL.iter().any(|t| term.starts_with(t))
    {
        return Depth::True;
    }
    if term.contains("256color") {
        return Depth::Table;
    }
    Depth::Sixteen
}

/// This terminal's depth. The tests see every colour.
pub fn depth() -> Depth {
    match cfg!(test) {
        true => Depth::True,
        false => depth_of(|name| std::env::var(name).ok()),
    }
}

/// The colour of a role; `Reset` where the terminal's own stays.
fn colour(role: Role, depth: Depth) -> Color {
    let (rgb, table, sixteen) = match role {
        Role::Ground => ((0x14, 0x17, 0x1c), 234, Color::Reset),
        Role::Text => ((0xd6, 0xda, 0xe0), 253, Color::Reset),
        Role::Quiet => ((0x8b, 0x93, 0xa0), 246, Color::DarkGray),
        Role::Line => ((0x3d, 0x45, 0x51), 239, Color::DarkGray),
        Role::Accent => ((0x6c, 0xb6, 0xc9), 74, Color::Cyan),
        Role::Good => ((0x7f, 0xc4, 0x7f), 114, Color::Green),
        Role::Look => ((0xe5, 0xb4, 0x54), 179, Color::Yellow),
        Role::Stop => ((0xef, 0x6b, 0x73), 203, Color::Red),
        Role::Bar => ((0x22, 0x33, 0x44), 236, Color::Blue),
    };
    match depth {
        Depth::True => Color::Rgb(rgb.0, rgb.1, rgb.2),
        Depth::Table => Color::Indexed(table),
        Depth::Sixteen => sixteen,
        Depth::Plain => Color::Reset,
    }
}

/// Text in a role's colour.
pub fn ink(role: Role) -> Style {
    Style::default().fg(colour(role, depth()))
}

/// The accent as a filled block, for the name in the header.
pub fn block() -> Style {
    match depth() {
        Depth::Plain => Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED),
        d => Style::default()
            .bg(colour(Role::Accent, d))
            .fg(if d == Depth::Sixteen { Color::Black } else { colour(Role::Ground, d) })
            .add_modifier(Modifier::BOLD),
    }
}

/// The ground with the text's colour: what an empty cell has.
fn ground(depth: Depth) -> Style {
    Style::default().bg(colour(Role::Ground, depth)).fg(colour(Role::Text, depth))
}

/// Empty `area` for a popup.
pub fn clear(f: &mut Frame, area: Rect) {
    f.render_widget(ratatui::widgets::Clear, area);
    f.buffer_mut().set_style(area, ground(depth()));
}

/// One screen: the ground, what `draw` puts on it, and the bar under the selected rows.
pub fn frame(f: &mut Frame, draw: impl FnOnce(&mut Frame)) {
    let area = f.area();
    f.buffer_mut().set_style(area, ground(depth()));
    draw(f);
    bars(f.buffer_mut(), depth());
}

/// The mark in front of the selected row.
pub const SELECTED: &str = "▶";
/// Done, safe, checked.
pub const DONE: &str = "✓";
/// Now, or there.
pub const NOW: &str = "●";
/// Not yet, or not there.
pub const NOT_YET: &str = "○";
/// Partly there.
pub const PARTLY: &str = "◐";
/// Needs a look.
pub const LOOK: &str = "!";
/// Failed or refused.
pub const FAILED: &str = "✖";
/// A clip's rating: a star it has, and one it has not.
pub const STAR: char = '★';
pub const NO_STAR: char = '☆';

/// The side of a pane in use: its border in the accent, or double without colour.
fn side_in_use(buf: &Buffer, at: Position, depth: Depth) -> bool {
    buf.cell(at).is_some_and(|c| match depth {
        Depth::Plain => c.symbol() == "║",
        _ => c.symbol() == "│" && c.fg == colour(Role::Accent, depth),
    })
}

/// Which side of its box the border at `at` is, by the corner over it: a popup in front of a
/// pane leaves stubs of the pane's rows, between two borders that are not one box's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

fn side(buf: &Buffer, at: Position) -> Option<Side> {
    let up = (buf.area.top()..at.y).rev().filter_map(|y| buf.cell((at.x, y)));
    match up.map(|c| c.symbol()).find(|s| !matches!(*s, "│" | "║"))? {
        "╭" | "╔" => Some(Side::Left),
        "╮" | "╗" => Some(Side::Right),
        _ => None,
    }
}

/// A row that starts with [`SELECTED`] in the pane in use gets the bar from side to side.
/// Read from the finished screen, so no list can forget it.
fn bars(buf: &mut Buffer, depth: Depth) {
    let area = buf.area;
    for y in area.top()..area.bottom() {
        let sides: Vec<u16> =
            (area.left()..area.right()).filter(|x| side_in_use(buf, Position::new(*x, y), depth)).collect();
        for (left, right) in sides.iter().zip(sides.iter().skip(1)) {
            let ends = [*left, *right].map(|x| side(buf, Position::new(x, y)));
            if ends != [Some(Side::Left), Some(Side::Right)] {
                continue;
            }
            let first = (left + 1..*right).filter_map(|x| buf.cell((x, y))).find(|c| c.symbol() != " ");
            if first.is_none_or(|c| c.symbol() != SELECTED) {
                continue;
            }
            for x in left + 1..*right {
                if let Some(c) = buf.cell_mut((x, y)) {
                    bar_cell(c, depth);
                }
            }
        }
    }
}

fn bar_cell(c: &mut ratatui::buffer::Cell, depth: Depth) {
    if depth == Depth::Plain {
        c.modifier.insert(Modifier::REVERSED);
        return;
    }
    // A cell with a ground of its own (the text cursor) keeps it.
    if c.bg == colour(Role::Ground, depth) {
        c.set_bg(colour(Role::Bar, depth));
        // Grey on the terminal's own blue cannot be read.
        if depth == Depth::Sixteen && matches!(c.fg, Color::DarkGray | Color::Reset) {
            c.set_fg(Color::White);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::text::Line;
    use ratatui::widgets::{Block, BorderType, Paragraph};

    #[test]
    fn the_depth_is_what_the_terminal_says_and_no_color_wins() {
        let on = |vars: &'static [(&'static str, &'static str)]| {
            depth_of(|n| vars.iter().find(|(k, _)| *k == n).map(|(_, v)| (*v).to_string()))
        };
        assert_eq!(on(&[("TERM", "xterm-256color"), ("COLORTERM", "truecolor")]), Depth::True);
        assert_eq!(on(&[("TERM", "xterm-256color")]), Depth::Table, "through SSH");
        for own in ["foot", "xterm-kitty", "alacritty"] {
            assert_eq!(depth_of(|n| (n == "TERM").then(|| own.to_string())), Depth::True, "{own} through SSH");
        }
        assert_eq!(on(&[("TERM", "linux")]), Depth::Sixteen, "the bare console");
        assert_eq!(on(&[("TERM", "vt220")]), Depth::Plain, "a serial console");
        assert_eq!(on(&[]), Depth::Plain);
        assert_eq!(on(&[("TERM", "xterm-256color"), ("COLORTERM", "truecolor"), ("NO_COLOR", "1")]), Depth::Plain);
        assert_eq!(on(&[("TERM", "xterm-256color"), ("NO_COLOR", "")]), Depth::Table, "empty is not set");
    }

    /// Two rows in a pane, the second selected, after the bars were drawn.
    fn list(depth: Depth, side: BorderType, border: Role) -> Buffer {
        let area = Rect::new(0, 0, 12, 4);
        let mut buf = Buffer::empty(area);
        buf.set_style(area, ground(depth));
        let block = Block::bordered().border_type(side).border_style(Style::default().fg(colour(border, depth)));
        let rows = vec![Line::raw("   one"), Line::raw(" ▶ two")];
        ratatui::widgets::Widget::render(Paragraph::new(rows).block(block), area, &mut buf);
        bars(&mut buf, depth);
        buf
    }

    #[test]
    fn the_selected_row_of_the_pane_in_use_is_a_bar_from_side_to_side() {
        let bar = colour(Role::Bar, Depth::True);
        let b = list(Depth::True, BorderType::Rounded, Role::Accent);
        assert!((1..11).all(|x| b[(x, 2)].bg == bar), "the whole row");
        assert!((0..12).all(|x| b[(x, 1)].bg != bar) && b[(0, 2)].bg != bar && b[(11, 2)].bg != bar);
        let other = list(Depth::True, BorderType::Rounded, Role::Line);
        assert!((0..12).all(|x| other[(x, 2)].bg != bar), "another pane keeps only its mark");
        let plain = list(Depth::Plain, BorderType::Double, Role::Accent);
        assert!((1..11).all(|x| plain[(x, 2)].modifier.contains(Modifier::REVERSED)));
        assert!(!plain[(1, 1)].modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn a_popup_over_a_selected_row_leaves_no_half_bar() {
        use ratatui::widgets::{Clear, Widget};
        let area = Rect::new(0, 0, 20, 6);
        let mut buf = Buffer::empty(area);
        buf.set_style(area, ground(Depth::True));
        let block = || {
            let accent = Style::default().fg(colour(Role::Accent, Depth::True));
            Block::bordered().border_type(BorderType::Rounded).border_style(accent)
        };
        let rows = vec![Line::raw(""), Line::raw(""), Line::raw("▶ a row behind it")];
        Widget::render(Paragraph::new(rows).block(block()), area, &mut buf);
        let over = Rect::new(5, 1, 10, 4);
        Clear.render(over, &mut buf);
        buf.set_style(over, ground(Depth::True));
        Widget::render(Paragraph::new(vec![Line::raw(""), Line::raw("▶ yes")]).block(block()), over, &mut buf);
        bars(&mut buf, Depth::True);
        let barred: Vec<u16> = (0..20).filter(|x| buf[(*x, 3)].bg == colour(Role::Bar, Depth::True)).collect();
        assert_eq!(barred, (6..14).collect::<Vec<u16>>(), "the popup's own row alone");
    }

    #[test]
    fn sixteen_colours_leave_the_ground_to_the_terminal() {
        assert_eq!(colour(Role::Ground, Depth::Sixteen), Color::Reset);
        assert_eq!(colour(Role::Good, Depth::Sixteen), Color::Green);
        assert_eq!(colour(Role::Good, Depth::Plain), Color::Reset);
    }
}
