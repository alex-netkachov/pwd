//! A small multi-line text editor: the value overlay, and the entry panel
//! for text that is not YAML. Its lines are zeroized when it is dropped.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use zeroize::Zeroize;

use crate::input::{byte_index, width_before};

pub struct TextArea {
    lines: Vec<String>,
    row: usize,
    /// Cursor column, in characters.
    col: usize,
}

fn char_len(line: &str) -> usize {
    line.chars().count()
}

impl TextArea {
    /// Starts with the cursor at the end of the text.
    pub fn new(text: &str) -> Self {
        let lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        let row = lines.len() - 1;
        let col = char_len(&lines[row]);
        Self { lines, row, col }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// `(row, column)` of the cursor, the column in characters.
    pub fn cursor(&self) -> (usize, usize) {
        (self.row, self.col)
    }

    /// Screen columns before the cursor on its line.
    pub fn cursor_width(&self) -> usize {
        width_before(&self.lines[self.row], self.col)
    }

    /// Puts the cursor at `(row, column)`, kept inside the text.
    pub fn set_cursor(&mut self, row: usize, col: usize) {
        self.row = row.min(self.lines.len() - 1);
        self.col = col.min(char_len(&self.lines[self.row]));
    }

    /// Moves the cursor `rows` lines down (or up), keeping its column where
    /// the line is long enough.
    pub fn move_rows(&mut self, rows: usize, down: bool) {
        let row = if down {
            self.row + rows
        } else {
            self.row.saturating_sub(rows)
        };
        self.set_cursor(row, self.col);
    }

    pub fn input(&mut self, key: KeyEvent) {
        let len = char_len(&self.lines[self.row]);
        match key.code {
            KeyCode::Char(c) => {
                let at = byte_index(&self.lines[self.row], self.col);
                self.lines[self.row].insert(at, c);
                self.col += 1;
            }
            KeyCode::Enter => {
                let at = byte_index(&self.lines[self.row], self.col);
                let rest = self.lines[self.row].split_off(at);
                self.lines.insert(self.row + 1, rest);
                self.row += 1;
                self.col = 0;
            }
            KeyCode::Backspace if self.col > 0 => {
                let at = byte_index(&self.lines[self.row], self.col - 1);
                self.lines[self.row].remove(at);
                self.col -= 1;
            }
            KeyCode::Backspace if self.row > 0 => {
                let line = self.lines.remove(self.row);
                self.row -= 1;
                self.col = char_len(&self.lines[self.row]);
                self.lines[self.row].push_str(&line);
            }
            KeyCode::Delete if self.col < len => {
                let at = byte_index(&self.lines[self.row], self.col);
                self.lines[self.row].remove(at);
            }
            KeyCode::Delete if self.row + 1 < self.lines.len() => {
                let next = self.lines.remove(self.row + 1);
                self.lines[self.row].push_str(&next);
            }
            KeyCode::Left if self.col > 0 => self.col -= 1,
            KeyCode::Left if self.row > 0 => {
                self.row -= 1;
                self.col = char_len(&self.lines[self.row]);
            }
            KeyCode::Right if self.col < len => self.col += 1,
            KeyCode::Right if self.row + 1 < self.lines.len() => {
                self.row += 1;
                self.col = 0;
            }
            KeyCode::Up if self.row > 0 => {
                self.row -= 1;
                self.col = self.col.min(char_len(&self.lines[self.row]));
            }
            KeyCode::Down if self.row + 1 < self.lines.len() => {
                self.row += 1;
                self.col = self.col.min(char_len(&self.lines[self.row]));
            }
            KeyCode::Home => self.col = 0,
            KeyCode::End => self.col = len,
            _ => {}
        }
    }
}

impl Drop for TextArea {
    fn drop(&mut self) {
        for line in &mut self.lines {
            line.zeroize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

    fn keys(area: &mut TextArea, codes: &[KeyCode]) {
        for code in codes {
            area.input(KeyEvent::new(*code, KeyModifiers::NONE));
        }
    }

    #[test]
    fn edits_across_lines() {
        let mut area = TextArea::new("ab");
        keys(
            &mut area,
            &[
                KeyCode::Left,
                KeyCode::Enter,
                KeyCode::Char('é'),
                KeyCode::End,
            ],
        );
        assert_eq!(area.text(), "a\néb");
        assert_eq!(area.cursor(), (1, 2));

        keys(&mut area, &[KeyCode::Home, KeyCode::Backspace]);
        assert_eq!(area.text(), "aéb");
        assert_eq!(area.cursor(), (0, 1));

        keys(&mut area, &[KeyCode::Delete, KeyCode::Up, KeyCode::Down]);
        assert_eq!(area.text(), "ab");
        assert_eq!(area.lines().len(), 1);
    }
}
