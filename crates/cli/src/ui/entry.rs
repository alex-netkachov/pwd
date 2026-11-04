//! The right panel: the selected entry's properties. Keys are turned into
//! actions here; the caller reads and writes the vault.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zeroize::Zeroizing;

use crate::fields;

/// Which part of a property is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Name,
    Value,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EntryAction {
    None,
    /// Back to the list.
    Back,
    Copy {
        name: String,
        value: Zeroizing<String>,
    },
    /// Open the value editor.
    Edit {
        line: usize,
        name: String,
        value: Zeroizing<String>,
    },
    Rename {
        line: usize,
        old: String,
    },
    /// Start typing a new property's name, maybe with its first character.
    AddProperty(Option<char>),
    /// The entry's new text after moving or nesting a property.
    Save(Zeroizing<String>),
    Delete,
    Command,
    Message(&'static str),
}

pub struct EntryPanel {
    /// The selected line; one past the last line is the row that adds a
    /// property.
    pub line: usize,
    pub column: Column,
    pub revealed: bool,
}

impl Default for EntryPanel {
    fn default() -> Self {
        Self {
            line: 0,
            column: Column::Name,
            revealed: false,
        }
    }
}

fn join(lines: &[String], like: &str) -> Zeroizing<String> {
    let mut text = Zeroizing::new(lines.join("\n"));
    if like.ends_with('\n') {
        text.push('\n');
    }
    text
}

impl EntryPanel {
    pub fn open(&mut self) {
        self.line = 0;
        self.column = Column::Name;
    }

    /// Whether the row that adds a property is selected.
    pub fn on_new_row(&self, text: &str) -> bool {
        self.line >= text.lines().count()
    }

    pub fn on_key(&mut self, key: KeyEvent, text: &str) -> EntryAction {
        let lines: Vec<&str> = text.lines().collect();

        if self.line >= lines.len() {
            self.line = lines.len();
            self.column = Column::Name;
            return match key.code {
                KeyCode::Char('/') => EntryAction::Command,
                KeyCode::Char(c) => EntryAction::AddProperty(Some(c)),
                KeyCode::Enter => EntryAction::AddProperty(None),
                KeyCode::Up => {
                    self.move_up(&lines);
                    EntryAction::None
                }
                KeyCode::Left | KeyCode::Esc => EntryAction::Back,
                KeyCode::Delete => EntryAction::Delete,
                _ => EntryAction::None,
            };
        }

        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        if shift && self.column == Column::Name {
            if let KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right = key.code {
                return self.rearrange(text, key.code);
            }
        }

        let name = || fields::split_line(lines[self.line]).map(|(key, _)| key.trim().to_owned());
        match key.code {
            KeyCode::Up => self.move_up(&lines),
            KeyCode::Down => {
                // lines of a multi-line value are not properties of their own
                let owners = fields::block_owners(&lines);
                self.line = (self.line + 1..lines.len())
                    .find(|&i| owners[i].is_none())
                    .unwrap_or(lines.len());
            }
            KeyCode::Right => self.column = Column::Value,
            KeyCode::Left if self.column == Column::Value => self.column = Column::Name,
            KeyCode::Left | KeyCode::Esc => return EntryAction::Back,
            KeyCode::Enter if self.column == Column::Name => {
                return EntryAction::Copy {
                    name: name().unwrap_or_else(|| "the line".to_owned()),
                    value: Zeroizing::new(fields::property_value(&lines, self.line)),
                }
            }
            KeyCode::Enter => {
                return EntryAction::Edit {
                    line: self.line,
                    name: name().unwrap_or_else(|| "value".to_owned()),
                    value: Zeroizing::new(fields::property_value(&lines, self.line)),
                }
            }
            KeyCode::F(2) => {
                return match name() {
                    Some(old) => EntryAction::Rename {
                        line: self.line,
                        old,
                    },
                    None => EntryAction::Message("This line has no name to rename."),
                }
            }
            KeyCode::Delete => return EntryAction::Delete,
            KeyCode::Char('/') => return EntryAction::Command,
            _ => {}
        }
        EntryAction::None
    }

    fn move_up(&mut self, lines: &[&str]) {
        let owners = fields::block_owners(lines);
        if let Some(previous) = (0..self.line.min(lines.len()))
            .rev()
            .find(|&i| owners[i].is_none())
        {
            self.line = previous;
        }
    }

    /// Shift+↑↓ move the property with what is nested under it; Shift+←→
    /// change how deeply it is nested.
    fn rearrange(&mut self, text: &str, direction: KeyCode) -> EntryAction {
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let changed = match direction {
            KeyCode::Up | KeyCode::Down => {
                match fields::move_block(&mut lines, self.line, direction == KeyCode::Up) {
                    Some(line) => {
                        self.line = line;
                        true
                    }
                    None => false,
                }
            }
            _ => fields::nest_block(&mut lines, self.line, direction == KeyCode::Right),
        };
        if changed {
            EntryAction::Save(join(&lines, text))
        } else {
            EntryAction::None
        }
    }
}

/// `text` with the value of the property at `line` replaced.
pub fn with_value(text: &str, line: usize, value: &str) -> Option<Zeroizing<String>> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if line >= lines.len() {
        return None;
    }
    fields::set_value(&mut lines, line, value);
    Some(join(&lines, text))
}

/// `text` with the property at `line` renamed.
pub fn with_name(text: &str, line: usize, name: &str) -> Option<Zeroizing<String>> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let renamed = fields::rename_property(lines.get(line)?, name)?;
    lines[line] = renamed;
    Some(join(&lines, text))
}

/// `text` with an empty property `name:` added at the end.
pub fn with_new_property(text: &str, name: &str) -> Zeroizing<String> {
    let mut updated = Zeroizing::new(text.to_owned());
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(name);
    updated.push_str(":\n");
    updated
}
