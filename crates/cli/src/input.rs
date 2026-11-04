//! A single-line text input: the filter, the command prompt, renaming,
//! new property names and the unlock password all use it.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_width::UnicodeWidthStr;
use zeroize::Zeroizing;

/// Byte offset of the character at `col`.
pub fn byte_index(text: &str, col: usize) -> usize {
    text.char_indices().nth(col).map_or(text.len(), |(i, _)| i)
}

/// Screen columns taken by the first `col` characters.
pub fn width_before(text: &str, col: usize) -> usize {
    text[..byte_index(text, col)].width()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Character index of the start of the word before `col`.
fn word_start(text: &str, col: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut i = col;
    while i > 0 && !is_word(chars[i - 1]) {
        i -= 1;
    }
    while i > 0 && is_word(chars[i - 1]) {
        i -= 1;
    }
    i
}

/// Character index of the end of the word after `col`.
fn word_end(text: &str, col: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut i = col;
    while i < chars.len() && !is_word(chars[i]) {
        i += 1;
    }
    while i < chars.len() && is_word(chars[i]) {
        i += 1;
    }
    i
}

/// The text is wiped from memory when the input is dropped.
#[derive(Default)]
pub struct LineInput {
    text: Zeroizing<String>,
    /// Cursor position, in characters.
    cursor: usize,
}

impl LineInput {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts with the text and the cursor at its end.
    pub fn with(text: &str) -> Self {
        Self {
            text: Zeroizing::new(text.to_owned()),
            cursor: text.chars().count(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    /// Cursor position, in characters.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Screen columns before the cursor.
    pub fn cursor_width(&self) -> usize {
        width_before(&self.text, self.cursor)
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    fn remove(&mut self, from: usize, to: usize) {
        let (a, b) = (byte_index(&self.text, from), byte_index(&self.text, to));
        self.text.replace_range(a..b, "");
        self.cursor = from;
    }

    /// Edits or moves the cursor; returns false for keys it does not use
    /// (↑, ↓, Enter, Esc, Tab, …).
    pub fn handle(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let len = self.len();
        match key.code {
            KeyCode::Char('w') if ctrl => {
                self.remove(word_start(&self.text, self.cursor), self.cursor)
            }
            KeyCode::Char('u') if ctrl => self.remove(0, self.cursor),
            KeyCode::Char('k') if ctrl => self.remove(self.cursor, len),
            KeyCode::Char(_) if ctrl => return false,
            KeyCode::Char(c) => {
                let at = byte_index(&self.text, self.cursor);
                self.text.insert(at, c);
                self.cursor += 1;
            }
            KeyCode::Backspace if ctrl => {
                self.remove(word_start(&self.text, self.cursor), self.cursor)
            }
            KeyCode::Backspace if self.cursor > 0 => self.remove(self.cursor - 1, self.cursor),
            KeyCode::Backspace => {}
            KeyCode::Delete if self.cursor < len => self.remove(self.cursor, self.cursor + 1),
            KeyCode::Delete => {}
            KeyCode::Left if ctrl => self.cursor = word_start(&self.text, self.cursor),
            KeyCode::Right if ctrl => self.cursor = word_end(&self.text, self.cursor),
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(len),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = len,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::CONTROL)
    }

    #[test]
    fn edits_at_the_cursor() {
        let mut input = LineInput::with("helo");
        input.handle(key(KeyCode::Left));
        input.handle(key(KeyCode::Char('l')));
        assert_eq!((input.text(), input.cursor()), ("hello", 4));
        input.handle(key(KeyCode::Home));
        input.handle(key(KeyCode::Delete));
        input.handle(key(KeyCode::End));
        input.handle(key(KeyCode::Backspace));
        assert_eq!(input.text(), "ell");
        assert!(!input.handle(key(KeyCode::Enter)));
        assert!(!input.handle(ctrl(KeyCode::Char('q'))));
    }

    #[test]
    fn moves_and_deletes_by_word() {
        let mut input = LineInput::with("open the vault");
        input.handle(ctrl(KeyCode::Left));
        assert_eq!(input.cursor(), 9);
        input.handle(ctrl(KeyCode::Backspace));
        assert_eq!(input.text(), "open vault");
        input.handle(ctrl(KeyCode::Right));
        assert_eq!(input.cursor(), 10);
        input.handle(ctrl(KeyCode::Char('u')));
        assert_eq!(input.text(), "");
    }

    #[test]
    fn measures_wide_characters() {
        let mut input = LineInput::with("密码é");
        assert_eq!(input.cursor_width(), 5);
        input.handle(key(KeyCode::Left));
        input.handle(key(KeyCode::Left));
        assert_eq!(input.cursor_width(), 2);
    }
}
