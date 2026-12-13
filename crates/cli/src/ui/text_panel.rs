//! The right panel for text that is not a YAML entry: the text in a
//! `TextArea`, read-only (the cursor moves, nothing changes) until
//! `EditText` starts editing. While read-only it shows the text with its secrets
//! masked; editing shows the real text.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zeroize::Zeroizing;

use crate::keymap::{Command, Context};
use crate::scroll::Scroll;
use crate::textarea::TextArea;

#[derive(Debug, PartialEq, Eq)]
pub enum TextAction {
    None,
    /// Back to the list.
    Back,
    /// Start editing: the caller puts the real text in with `edit`.
    Edit,
    Save(Zeroizing<String>),
    /// Back to read-only; the text as edited, to save if it changed.
    View(Zeroizing<String>),
    /// Stop editing without saving.
    Cancel,
    Delete,
    Command,
}

pub struct TextPanel {
    /// The entry shown.
    pub file: Vec<String>,
    pub area: TextArea,
    pub editing: bool,
    /// Whether the entry's lines end with `\r\n`; edited with `\n`, saved
    /// with `\r\n` again.
    pub crlf: bool,
    /// Which lines are visible.
    pub scroll: Scroll,
    /// While editing: the version (`version_of`) of the text edited.
    pub base: u64,
}

impl TextPanel {
    /// Read-only, the cursor at the start of `shown`.
    pub fn new(file: Vec<String>, shown: &str) -> Self {
        let mut area = TextArea::new(shown);
        area.set_cursor(0, 0);
        Self {
            file,
            area,
            editing: false,
            crlf: false,
            scroll: Scroll::default(),
            base: 0,
        }
    }

    /// Shows `text` instead, read-only, keeping the cursor.
    pub fn show(&mut self, text: &str) {
        self.replace(text);
        self.editing = false;
    }

    /// Starts editing `text`, the real text, keeping the cursor.
    pub fn edit(&mut self, text: &str) {
        self.base = super::version_of(text);
        self.crlf = text.contains("\r\n");
        self.replace(&Zeroizing::new(text.replace("\r\n", "\n")));
        self.editing = true;
    }

    fn replace(&mut self, text: &str) {
        let (row, col) = self.area.cursor();
        // the old area zeroizes its lines when dropped
        self.area = TextArea::new(text);
        self.area.set_cursor(row, col);
    }

    /// The focused element, for the key bindings.
    pub fn context(&self) -> Context {
        if self.editing {
            Context::TextEdit
        } else {
            Context::TextView
        }
    }

    /// The text being edited, with the entry's line endings.
    pub fn text(&self) -> Zeroizing<String> {
        let text = Zeroizing::new(self.area.text());
        if self.crlf {
            Zeroizing::new(text.replace('\n', "\r\n"))
        } else {
            text
        }
    }

    pub fn on_command(&mut self, command: Command) -> TextAction {
        let cursor = |code| KeyEvent::new(code, KeyModifiers::NONE);
        match command {
            Command::PageDown => self.area.move_rows(self.scroll.page(), true),
            Command::PageUp => self.area.move_rows(self.scroll.page(), false),
            Command::Up => self.area.input(cursor(KeyCode::Up)),
            Command::Down => self.area.input(cursor(KeyCode::Down)),
            Command::Left => self.area.input(cursor(KeyCode::Left)),
            Command::Right => self.area.input(cursor(KeyCode::Right)),
            Command::LineStart => self.area.input(cursor(KeyCode::Home)),
            Command::LineEnd => self.area.input(cursor(KeyCode::End)),
            Command::EditText => return TextAction::Edit,
            Command::ViewText => return TextAction::View(self.text()),
            Command::SaveText => return TextAction::Save(self.text()),
            Command::CancelEdit => return TextAction::Cancel,
            Command::Back => return TextAction::Back,
            Command::DeleteEntry => return TextAction::Delete,
            Command::OpenPrompt => return TextAction::Command,
            _ => {}
        }
        TextAction::None
    }

    /// A key no binding takes: typed into the text while editing.
    pub fn input(&mut self, key: KeyEvent) {
        if self.editing && !key.modifiers.contains(KeyModifiers::CONTROL) {
            self.area.input(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn is_read_only_until_edited() {
        let mut panel = TextPanel::new(vec!["notes".into()], "ab\ncd");
        for code in [KeyCode::Char('x'), KeyCode::Enter, KeyCode::Backspace] {
            panel.input(key(code));
        }
        panel.on_command(Command::Down);
        panel.on_command(Command::LineEnd);
        assert_eq!(
            (panel.area.text(), panel.area.cursor()),
            ("ab\ncd".into(), (1, 2))
        );
        assert_eq!(panel.context(), Context::TextView);

        assert_eq!(panel.on_command(Command::EditText), TextAction::Edit);
        panel.edit("ab\r\ncd");
        assert_eq!(panel.context(), Context::TextEdit);
        panel.input(key(KeyCode::Char('!')));
        assert_eq!(
            panel.on_command(Command::SaveText),
            TextAction::Save(Zeroizing::new("ab\r\ncd!".into())),
            "the line endings are kept"
        );
        assert_eq!(panel.on_command(Command::CancelEdit), TextAction::Cancel);
    }
}
