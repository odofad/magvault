//! Helpers for the TUI tests, server and client alike: keys, a screen drawn as text, and a
//! row matcher that does not depend on column padding.

use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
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

/// What `draw` puts on a `w` × `h` terminal, one line per row. With `MAGVAULT_TUI_DUMP`
/// set, the screen is also written to `<dir>/<name>-<w>x<h>-<n>.txt` (`n` counts up, so two
/// screens of one test never overwrite each other).
pub fn render(w: u16, h: u16, name: &str, draw: impl FnOnce(&mut Frame)) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(draw).unwrap();
    let buf = t.backend().buffer();
    let mut out = String::new();
    for y in 0..h {
        for x in 0..w {
            out.push_str(buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "));
        }
        out.push('\n');
    }
    if let Ok(dir) = std::env::var("MAGVAULT_TUI_DUMP") {
        let n = DUMPED.fetch_add(1, Ordering::SeqCst);
        let _ = std::fs::create_dir_all(&dir);
        let file = std::path::Path::new(&dir).join(format!("{name}-{w}x{h}-{n}.txt"));
        // A screen dump for a person to look at; a failed write fails no test.
        let _ = std::fs::write(file, &out);
    }
    out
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
