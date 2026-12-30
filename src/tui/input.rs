//! A one-line text input (rulebook §20: one set of widgets for both TUIs): the text, a
//! cursor that moves with the arrows, Home and End, and the bordered box PLAN.md asks for
//! ("drawn as a real text field: border, cursor, placeholder when empty").

use super::look::{self, Role};
use super::widgets::{accent, dim};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

/// The cursor mark drawn in a field being typed into.
pub const CURSOR: &str = "▏";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInput {
    text: String,
    /// Characters before the cursor.
    cursor: usize,
    /// The most characters the field takes.
    max: usize,
}

impl TextInput {
    /// A field holding `text`, the cursor at its end.
    pub fn new(text: &str, max: usize) -> TextInput {
        TextInput { text: text.to_string(), cursor: text.chars().count(), max }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replace the text; the cursor goes to its end.
    pub fn set(&mut self, text: &str) {
        self.text = text.to_string();
        self.cursor = text.chars().count();
    }

    fn byte_at(&self, chars: usize) -> usize {
        self.text.char_indices().nth(chars).map_or(self.text.len(), |(i, _)| i)
    }

    /// Edit with a key: a character, Backspace, Delete, ←/→, Home, End. False when the key
    /// is not one of these (the caller handles it). A character past `max` is dropped.
    pub fn key(&mut self, k: &KeyEvent) -> bool {
        let len = self.text.chars().count();
        match k.code {
            KeyCode::Char(c) if !k.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {
                if len < self.max && !c.is_control() {
                    let at = self.byte_at(self.cursor);
                    self.text.insert(at, c);
                    self.cursor += 1;
                }
            }
            KeyCode::Backspace if self.cursor > 0 => {
                let at = self.byte_at(self.cursor - 1);
                self.text.remove(at);
                self.cursor -= 1;
            }
            KeyCode::Delete if self.cursor < len => {
                let at = self.byte_at(self.cursor);
                self.text.remove(at);
            }
            KeyCode::Backspace | KeyCode::Delete => {}
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(len),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = len,
            _ => return false,
        }
        true
    }

    /// The text with the cursor mark, cut to `width` characters around the cursor,
    /// with `…` at an end that is cut off.
    pub fn with_cursor(&self, width: usize) -> String {
        let chars: Vec<char> = self.text.chars().collect();
        let room = width.saturating_sub(1).max(1);
        let start = self.cursor.saturating_sub(room);
        let end = (start + room).min(chars.len());
        let mut before = chars[start..self.cursor].to_vec();
        let mut after = chars[self.cursor..end.max(self.cursor)].to_vec();
        if let (true, Some(c)) = (start > 0, before.first_mut()) {
            *c = '…';
        }
        if let (true, Some(c)) = (end < chars.len(), after.last_mut()) {
            *c = '…';
        }
        let (before, after): (String, String) = (before.into_iter().collect(), after.into_iter().collect());
        format!("{before}{CURSOR}{after}")
    }
}

/// What a key did to a typed confirmation (a zmag's name, `yes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    /// Esc: cancelled.
    Cancel,
    /// Enter, and the text is the word asked for.
    Match,
    /// Enter, and it is not.
    Wrong,
    /// Anything else: the text was edited (or the key ignored); keep asking.
    Edited,
}

/// A key on a typed confirmation that asks for `word`.
pub fn typed_key(text: &mut TextInput, k: &KeyEvent, word: &str) -> Typed {
    match k.code {
        KeyCode::Esc => Typed::Cancel,
        KeyCode::Enter if text.text().trim() == word => Typed::Match,
        KeyCode::Enter => Typed::Wrong,
        _ => {
            text.key(k);
            Typed::Edited
        }
    }
}

/// The three lines of a bordered text box `width` cells wide: the field's text (or the
/// placeholder, dimmed, when it is empty), cut to fit with `…`.
pub fn text_box(content: &str, placeholder: &str, width: usize, focused: Focus) -> [Line<'static>; 3] {
    let inner = width.saturating_sub(4);
    let border = if focused == Focus::On { accent().add_modifier(Modifier::BOLD) } else { look::ink(Role::Line) };
    let (shown, style) = if content.is_empty() { (placeholder, dim()) } else { (content, Style::default()) };
    let shown = crate::util::cut(shown, inner);
    let pad = inner.saturating_sub(shown.chars().count());
    [
        Line::styled(format!("╭{}╮", "─".repeat(width.saturating_sub(2))), border),
        Line::from(vec![
            Span::styled("│ ", border),
            Span::styled(shown, style),
            Span::raw(" ".repeat(pad)),
            Span::styled(" │", border),
        ]),
        Line::styled(format!("╰{}╯", "─".repeat(width.saturating_sub(2))), border),
    ]
}

/// Whether a field is the one the operator is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    On,
    Off,
}

/// The item `by` steps from `at` in `list`, round the ends: Tab and Shift+Tab over a
/// screen's panes. An `at` not in the list counts as the first.
pub fn cycle_in<T: Copy + PartialEq>(list: &[T], at: T, by: i32) -> T {
    let i = list.iter().position(|x| *x == at).unwrap_or(0) as i32;
    list[(i + by).rem_euclid(list.len() as i32) as usize]
}

/// A choice that must be made (a frame rate that is set or asked for): the next or previous of `list`
/// (`by` +1 or -1); from none, the first or the last.
pub fn step_some<T: Copy + PartialEq>(list: &[T], cur: Option<T>, by: i32) -> Option<T> {
    match cur.and_then(|c| list.iter().position(|x| *x == c)) {
        None if by >= 0 => list.first().copied(),
        None => list.last().copied(),
        Some(i) => Some(list[(i as i32 + by).rem_euclid(list.len() as i32) as usize]),
    }
}

/// A choice that may stay unset (resolution, GOP): `list` with "none" before its first
/// item, stepped by `by` (+1 or -1).
pub fn step_or_none<T: Copy + PartialEq>(list: &[T], cur: Option<T>, by: i32) -> Option<T> {
    let n = list.len() as i32 + 1;
    let i = cur.and_then(|c| list.iter().position(|x| *x == c)).map_or(0, |p| p as i32 + 1);
    match (i + by).rem_euclid(n) {
        0 => None,
        j => Some(list[j as usize - 1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_confirmation_matches_only_the_word_asked_for() {
        let k = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
        let mut t = TextInput::new("", 40);
        for c in "ye".chars() {
            assert_eq!(typed_key(&mut t, &k(KeyCode::Char(c)), "yes"), Typed::Edited);
        }
        assert_eq!(typed_key(&mut t, &k(KeyCode::Enter), "yes"), Typed::Wrong);
        typed_key(&mut t, &k(KeyCode::Char('s')), "yes");
        assert_eq!(typed_key(&mut t, &k(KeyCode::Enter), "yes"), Typed::Match);
        assert_eq!(typed_key(&mut t, &k(KeyCode::Esc), "yes"), Typed::Cancel);
    }

    #[test]
    fn a_choice_steps_round_and_an_optional_one_passes_through_none() {
        let l = [24, 25, 30];
        assert_eq!((step_some(&l, None, 1), step_some(&l, None, -1)), (Some(24), Some(30)));
        assert_eq!((step_some(&l, Some(30), 1), step_some(&l, Some(24), -1)), (Some(24), Some(30)));
        assert_eq!((step_or_none(&l, None, 1), step_or_none(&l, None, -1)), (Some(24), Some(30)));
        assert_eq!((step_or_none(&l, Some(30), 1), step_or_none(&l, Some(24), -1)), (None, None));
        assert_eq!(crate::cardinfo::fps_choices(), "24, 25, 30, 50 or 60");
    }

    fn press(t: &mut TextInput, keys: &[KeyCode]) {
        for k in keys {
            t.key(&KeyEvent::new(*k, KeyModifiers::NONE));
        }
    }

    #[test]
    fn typing_moves_the_cursor_and_edits_where_it_is() {
        let mut t = TextInput::new("sun", 10);
        assert_eq!(t.with_cursor(20), "sun▏");
        press(&mut t, &[KeyCode::Char('s'), KeyCode::Home, KeyCode::Char('>'), KeyCode::Right, KeyCode::Delete]);
        assert_eq!(t.text(), ">sns");
        assert_eq!(t.with_cursor(20), ">s▏ns");
        press(&mut t, &[KeyCode::End, KeyCode::Backspace, KeyCode::Backspace, KeyCode::Left, KeyCode::Left]);
        assert_eq!((t.text(), t.with_cursor(20).as_str()), (">s", "▏>s"));
        // Nothing left of the start; Backspace there and Delete at the end do nothing.
        press(&mut t, &[KeyCode::Left, KeyCode::Backspace, KeyCode::End, KeyCode::Delete]);
        assert_eq!(t.text(), ">s");
        assert!(!t.key(&KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)), "not a text key");
        assert!(!t.key(&KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL)), "Ctrl+Z is the caller's");
        assert_eq!(t.text(), ">s");
    }

    #[test]
    fn the_field_takes_at_most_its_length_and_letters_beyond_ascii() {
        let mut t = TextInput::new("", 3);
        press(&mut t, &[KeyCode::Char('é'), KeyCode::Char('ø'), KeyCode::Char('ß'), KeyCode::Char('x')]);
        assert_eq!(t.text(), "éøß");
        press(&mut t, &[KeyCode::Left, KeyCode::Backspace]);
        assert_eq!(t.text(), "éß");
        t.set("abc");
        assert_eq!(t.with_cursor(10), "abc▏");
    }

    #[test]
    fn a_long_text_shows_the_part_around_the_cursor() {
        let mut t = TextInput::new("abcdefghij", 40);
        assert_eq!(t.with_cursor(5), "…hij▏");
        press(&mut t, &[KeyCode::Home]);
        assert_eq!(t.with_cursor(5), "▏abc…");
    }

    #[test]
    fn the_box_shows_the_text_or_the_placeholder_and_fits_its_width() {
        let [top, mid, bottom] = text_box("", "what is happening", 12, Focus::Off);
        assert_eq!(top.to_string(), "╭──────────╮");
        assert_eq!(mid.to_string(), "│ what is… │");
        assert_eq!(bottom.to_string(), "╰──────────╯");
        assert_eq!(text_box("Sun", "x", 12, Focus::On)[1].to_string(), "│ Sun      │");
    }

    #[test]
    fn panes_cycle_round_both_ends() {
        let panes = ['a', 'b', 'c'];
        assert_eq!(cycle_in(&panes, 'a', 1), 'b');
        assert_eq!(cycle_in(&panes, 'c', 1), 'a');
        assert_eq!(cycle_in(&panes, 'a', -1), 'c');
        assert_eq!(cycle_in(&panes, 'x', 1), 'b', "not in the list: from the first");
    }
}
