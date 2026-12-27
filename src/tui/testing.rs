//! Helpers for the TUI tests, server and client alike: keys, a screen drawn as text, and a
//! row matcher that does not depend on column padding.

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Color, Modifier};
use ratatui::{Frame, Terminal};
use std::sync::atomic::{AtomicUsize, Ordering};

pub fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}

pub fn ch(c: char) -> KeyEvent {
    key(KeyCode::Char(c))
}

pub fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}

static DUMPED: AtomicUsize = AtomicUsize::new(0);

/// What `draw` puts on a `w` × `h` terminal, one line per row. At the sizes Magvault is made
/// for, the screen's `geometry` must be sound: every screen test checks it this way. With `MAGVAULT_TUI_DUMP`
/// set, the screen is also written to `<dir>/<name>-<w>x<h>-<n>.txt` (`n` counts up, so two
/// screens of one test never overwrite each other), and with its colours as `.ansi`.
pub fn render(w: u16, h: u16, name: &str, draw: impl FnOnce(&mut Frame)) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| crate::tui::look::frame(f, draw)).unwrap();
    let buf = t.backend().buffer();
    let mut out = String::new();
    for y in 0..h {
        for x in 0..w {
            out.push_str(buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "));
        }
        out.push('\n');
    }
    if w >= 120 && h >= 36 {
        let wrong = geometry(&out);
        assert!(wrong.is_empty(), "{name} at {w}x{h}: {}\n{out}", wrong.join("; "));
        let amber = words_in_look(buf);
        assert!(amber.is_empty(), "{name} at {w}x{h}: words in the colour for marks: {amber:?}\n{out}");
    }
    if let Ok(dir) = std::env::var("MAGVAULT_TUI_DUMP") {
        let n = DUMPED.fetch_add(1, Ordering::SeqCst);
        let _ = std::fs::create_dir_all(&dir);
        let file = std::path::Path::new(&dir).join(format!("{name}-{w}x{h}-{n}.txt"));
        // A screen dump for a person to look at; a failed write fails no test.
        let _ = std::fs::write(&file, &out);
        // The same in its colours, for `cat` in a terminal; as above.
        let _ = std::fs::write(file.with_extension("ansi"), coloured(buf));
    }
    out
}

/// Letters and digits in the colour that says "needs a look": it is for the mark alone
/// (PLAN.md D65, rule 9), or none of the lines that need a look stands out.
fn words_in_look(buf: &Buffer) -> Vec<String> {
    let look = crate::tui::widgets::look_mark().fg;
    let rows = buf.content.chunks(usize::from(buf.area.width));
    let word = |c: &&ratatui::buffer::Cell| Some(c.fg) == look && c.symbol().chars().any(char::is_alphanumeric);
    let found = rows.map(|row| row.iter().filter(word).map(|c| c.symbol()).collect::<String>());
    found.filter(|s| !s.is_empty()).collect()
}

/// A drawn screen with its colours as a terminal's own codes.
fn coloured(buf: &Buffer) -> String {
    let code = |c: Color, ground: u8| match c {
        Color::Rgb(r, g, b) => format!(";{};2;{r};{g};{b}", 38 + ground),
        Color::Indexed(n) => format!(";{};5;{n}", 38 + ground),
        _ => String::new(),
    };
    let mut out = String::new();
    for row in buf.content.chunks(buf.area.width as usize) {
        for c in row {
            let bold = if c.modifier.contains(Modifier::BOLD) { ";1" } else { "" };
            out += &format!("\x1b[0{bold}{}{}m{}", code(c.fg, 0), code(c.bg, 10), c.symbol());
        }
        out += "\x1b[0m\n";
    }
    out
}

/// A box of a drawn screen by its corners' columns and rows: left, top, right, bottom.
type Corners = (usize, usize, usize, usize);

/// What is wrong with a drawn screen's lines (PLAN.md D65): a border that is not closed or
/// has something written over its sides, and a last line too long for its row. A pane may
/// be hidden in part by a popup, which must be whole itself.
pub fn geometry(screen: &str) -> Vec<String> {
    let grid: Vec<Vec<char>> = screen.lines().map(|l| l.chars().collect()).collect();
    let at = |x: usize, y: usize| grid.get(y).and_then(|r| r.get(x)).copied().unwrap_or(' ');
    let corners = |set: &str| -> Vec<(usize, usize)> {
        let cells = |y: usize| (0..grid[y].len()).map(move |x| (x, y));
        (0..grid.len()).flat_map(cells).filter(|&(x, y)| set.contains(at(x, y))).collect()
    };
    let hidden = |x: usize, y: usize, over: &[Corners]| {
        over.iter().any(|&(l, t, r, b)| (l..=r).contains(&x) && (t..=b).contains(&y))
    };
    // The box from a top left corner, its sides whole where `over` does not hide them.
    let closed = |x: usize, y: usize, over: &[Corners]| -> Option<Corners> {
        let is = |x: usize, y: usize, set: &str| set.contains(at(x, y)) || hidden(x, y, over);
        let rights = (x + 1..grid[y].len()).filter(|&r| is(r, y, "╮╗"));
        rights.flat_map(|r| (y + 1..grid.len()).map(move |b| (x, y, r, b))).find(|&(l, t, r, b)| {
            is(l, b, "╰╚") && is(r, b, "╯╝") && (t + 1..b).all(|y| is(l, y, "│║├╟") && is(r, y, "│║┤╢"))
        })
    };
    let tops = corners("╭╔");
    let whole: Vec<Corners> = tops.iter().filter_map(|&(x, y)| closed(x, y, &[])).collect();
    let mut wrong = Vec::new();
    for &(x, y) in &tops {
        let me = |b: &&Corners| (b.0, b.1) != (x, y);
        let over: Vec<Corners> = whole.iter().filter(me).copied().collect();
        if !whole.iter().any(|b| (b.0, b.1) == (x, y)) && closed(x, y, &over).is_none() {
            wrong.push(format!("the border from column {x}, row {y} is not closed"));
        }
    }
    // A line that fills its row to the last column was too long for it.
    let cut = |l: &&str| l.contains("F1 all keys") && !l.ends_with(' ');
    wrong.extend(screen.lines().filter(cut).map(|l| format!("cut: {l}")));
    wrong
}

#[test]
fn a_broken_border_and_a_cut_last_line_are_found() {
    let sound = "╭─ a ───╮╭─ b ─╮\n│  ╭──────╮    │\n│  │ pop  │    │\n│  ╰──────╯    │\n╰───────╯╰─────╯\n F1 all keys   Esc back \n";
    assert_eq!(geometry(sound), Vec::<String>::new());
    let over = sound.replace("│ pop  │    │", "│ pop  │  long");
    assert_eq!(geometry(&over), ["the border from column 9, row 0 is not closed"]);
    assert_eq!(geometry(&sound.replace("back ", "ba")), ["cut:  F1 all keys   Esc ba"]);
}

/// One row of `screen` holds `want`'s words in order: a run of two or more spaces in
/// `want` stands for any spacing, so a column-width change does not break the check. Text
/// without such a run is found as it is, as `contains` would.
pub fn row_has(screen: &str, want: &str) -> bool {
    if want.contains('\n') {
        return screen.contains(want);
    }
    let parts: Vec<&str> = want.split("  ").map(str::trim).filter(|p| !p.is_empty()).collect();
    screen.lines().any(|line| {
        let mut rest = line;
        parts.iter().all(|p| match rest.find(p) {
            Some(i) => {
                rest = &rest[i + p.len()..];
                true
            }
            None => false,
        })
    })
}

#[test]
fn a_row_matches_its_words_in_order_whatever_the_spacing() {
    let s = "Server       running\nHealth ok\n";
    assert!(row_has(s, "Server       running") && row_has(s, "Server  running") && row_has(s, "Health ok"));
    assert!(!row_has(s, "running  Server"), "order counts");
    assert!(!row_has(s, "Server  ok"), "one row, not two");
}

/// The words of `keys_line` that `docs/action-letters.md` does not give to their letter, as
/// `x word`. A key without a word (`r ·`) is one the narrow line only names.
pub fn unlisted_letters(keys_line: &str) -> Vec<String> {
    let table = include_str!("../../docs/action-letters.md");
    let listed = |letter: char, said: &str| {
        let row = table.lines().find(|l| l.starts_with(&format!("| `{letter}` |"))).unwrap_or_default();
        row.trim_end_matches('|')
            .rsplit('|')
            .next()
            .unwrap_or_default()
            .split(" · ")
            .any(|w| said.starts_with(w.trim()))
    };
    let mut out = Vec::new();
    for part in keys_line.split('·').flat_map(|p| p.split("   ")) {
        // `v/V check` and `x / X eject`: every letter before the word means it.
        let of = |w: &str| w.split('/').all(|l| l.is_empty() || (l.len() == 1 && l.chars().all(char::is_alphabetic)));
        let words: Vec<&str> = part.split_whitespace().collect();
        let n = words.iter().take_while(|w| of(w)).count();
        let said = words[n..].join(" ");
        if n == 0 || said.is_empty() {
            continue;
        }
        let letters = words[..n].iter().flat_map(|w| w.chars()).filter(|c| c.is_alphabetic());
        out.extend(letters.filter(|c| !listed(c.to_ascii_lowercase(), &said)).map(|c| format!("{c} {said}")));
    }
    out
}

#[test]
fn a_letter_with_a_word_that_is_not_its_own_is_named() {
    assert_eq!(unlisted_letters(" Tab pane · v/V check · x / X eject   r   x eject · F1"), Vec::<String>::new());
    assert_eq!(unlisted_letters(" d destroy · x eject"), ["d destroy"]);
}
