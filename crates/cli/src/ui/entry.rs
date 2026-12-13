//! The right panel for a YAML entry: its properties as a tree that can be
//! collapsed, read-only until an explicit command. Keys are turned into
//! actions here; the caller reads and writes the vault.
//!
//! It runs the commands of `keymap` for its contexts: `context` says
//! which one the selected row is (a value, a secret value, a property that
//! holds others, the row that adds).
//!
//! The selected row has parts, chosen with ← →: its name, its value, then
//! the actions shown at its right as icons: + add, … more. Ctrl+C copies.

use std::collections::HashSet;

use zeroize::Zeroizing;

use super::outline::Outline;
use crate::keymap::{Command, Context};
use crate::scroll::Scroll;
use crate::{edit, fields};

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
    /// Start typing a new property's name, for the end of the entry.
    AddProperty,
    /// Start typing a new property's name, for after the node at `line`.
    AddPropertyAfter {
        line: usize,
        name: String,
    },
    /// Show the actions of the selected row.
    Menu(Vec<MenuItem>),
    /// The entry without the property `name`, to save once confirmed.
    DeleteProperty {
        name: String,
        text: Zeroizing<String>,
        /// The line to select after: the property before it.
        select: usize,
    },
    /// The entry's new text after moving or nesting a property.
    Save(Zeroizing<String>),
    Delete,
    Command,
    Message(&'static str),
}

/// A part of the selected row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Name,
    Value,
    Add,
    More,
}

impl Part {
    /// The icon an action shows at the right of the row: one character.
    pub fn label(self) -> &'static str {
        match self {
            Part::Name | Part::Value => "",
            Part::Add => "+",
            Part::More => "…",
        }
    }
}

/// An action in the menu `…` opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: &'static str,
    /// The keys that do the same outside the menu.
    pub keys: &'static str,
    pub command: Command,
}

/// The parts of the row of `line`: the name if it has one, the value
/// unless it holds other properties, then the actions.
pub fn parts(lines: &[&str], outline: &Outline, line: usize) -> Vec<Part> {
    let Some(text) = lines.get(line) else {
        return Vec::new();
    };
    let item = fields::is_list_item(text);
    let named = fields::split_line(text).is_some();
    let nested = outline.has_children(line) && !is_block(lines, line);
    let mut parts = Vec::new();
    if named {
        parts.push(Part::Name);
    }
    if !nested {
        parts.push(Part::Value);
    }
    if !item {
        parts.push(Part::Add);
    }
    parts.push(Part::More);
    parts
}

#[derive(Default)]
pub struct EntryPanel {
    /// The selected line; one past the last line is the row that adds a
    /// property.
    pub line: usize,
    /// The paths (`Outline::path`) of the secret values shown.
    pub revealed: HashSet<Vec<String>>,
    /// Which rows are visible.
    pub scroll: Scroll,
    /// The paths (`Outline::path`) of the closed nodes.
    pub collapsed: HashSet<Vec<String>>,
    /// The part of the row chosen last; a row without it shows its first.
    pub part: Part,
}

/// The rows the panel shows: the visible lines, then the row that adds a
/// property (`lines.len()`).
pub fn rows(lines: &[&str], outline: &Outline, collapsed: &HashSet<Vec<String>>) -> Vec<usize> {
    let mut rows = outline.visible(lines, collapsed);
    rows.push(lines.len());
    rows
}

impl EntryPanel {
    pub fn open(&mut self) {
        self.line = 0;
        self.part = Part::Name;
        self.collapsed.clear();
        self.revealed.clear();
    }

    /// The focused element the selected row is, for the key bindings.
    pub fn context(&self, text: &str) -> Context {
        let lines: Vec<&str> = text.lines().collect();
        let outline = Outline::new(&lines);
        let line = self.selected(&lines, &outline);
        if line >= lines.len() {
            Context::NewProperty
        } else if outline.has_children(line) && !is_block(&lines, line) {
            Context::Nested
        } else if reveal_target(&lines, line).is_some() {
            Context::SecretValue
        } else {
            Context::Value
        }
    }

    /// The part of the selected row; `None` on the row that adds.
    pub fn selected_part(&self, text: &str) -> Option<Part> {
        let lines: Vec<&str> = text.lines().collect();
        let outline = Outline::new(&lines);
        let parts = parts(&lines, &outline, self.selected(&lines, &outline));
        self.current(&parts)
    }

    fn current(&self, parts: &[Part]) -> Option<Part> {
        if parts.contains(&self.part) {
            Some(self.part)
        } else {
            parts.first().copied()
        }
    }

    /// The actions `…` offers for the selected row.
    pub fn menu(&self, text: &str) -> Vec<MenuItem> {
        let lines: Vec<&str> = text.lines().collect();
        let outline = Outline::new(&lines);
        let line = self.selected(&lines, &outline);
        if line >= lines.len() {
            return Vec::new();
        }
        let item = |label, keys, command| MenuItem {
            label,
            keys,
            command,
        };
        let mut items = vec![
            item("Move up", "Shift+↑", Command::MovePropertyUp),
            item("Move down", "Shift+↓", Command::MovePropertyDown),
            item("Move into the one above", "Shift+→", Command::NestDeeper),
            item("Move out of the parent", "Shift+←", Command::NestShallower),
        ];
        if fields::split_line(lines[line]).is_some() {
            items.push(item("Rename", "F2", Command::RenameProperty));
        }
        if self.context(text) == Context::SecretValue {
            let shown = reveal_target(&lines, line)
                .is_some_and(|target| self.revealed.contains(&outline.path(&lines, target)));
            let label = if shown { "Hide" } else { "Show" };
            items.push(item(label, "Ctrl+R", Command::RevealSecretValue));
        }
        items.push(item("Delete", "", Command::DeleteProperty));
        items
    }

    /// The selected line; a line hidden by a closed node selects the node.
    fn selected(&self, lines: &[&str], outline: &Outline) -> usize {
        let rows = rows(lines, outline, &self.collapsed);
        let selectable = |line: usize| line >= lines.len() || outline.is_node(line);
        let mut at = rows.iter().rposition(|&r| r <= self.line).unwrap_or(0);
        while at > 0 && !selectable(rows[at]) {
            at -= 1;
        }
        rows[at]
    }

    pub fn on_command(&mut self, command: Command, text: &str) -> EntryAction {
        let lines: Vec<&str> = text.lines().collect();
        let outline = Outline::new(&lines);
        let rows = rows(&lines, &outline, &self.collapsed);
        let selectable = |line: usize| line >= lines.len() || outline.is_node(line);
        self.line = self.selected(&lines, &outline);
        let at = rows.iter().position(|&r| r == self.line).unwrap_or(0);
        let on_new = self.line >= lines.len();

        let next = |from: usize, down: bool| {
            let mut i = from;
            loop {
                match down {
                    true if i + 1 < rows.len() => i += 1,
                    false if i > 0 => i -= 1,
                    _ => return from,
                }
                if selectable(rows[i]) {
                    return i;
                }
            }
        };
        let path = || outline.path(&lines, self.line);
        let closed = || self.collapsed.contains(&path());
        let value = || Zeroizing::new(fields::property_value(&lines, self.line));
        match command {
            Command::Up => self.line = rows[next(at, false)],
            Command::Down => self.line = rows[next(at, true)],
            Command::PageDown => {
                let target = self.scroll.page_down(at, rows.len());
                let landed = if selectable(rows[target]) {
                    target
                } else {
                    next(target, true)
                };
                self.line = rows[landed];
            }
            Command::PageUp => {
                let target = self.scroll.page_up(at);
                let landed = if selectable(rows[target]) {
                    target
                } else {
                    next(target, false)
                };
                self.line = rows[landed];
            }
            Command::NextPart | Command::PreviousPart if !on_new => {
                let parts = parts(&lines, &outline, self.line);
                let part = self.current(&parts).unwrap_or_default();
                let i = parts.iter().position(|&p| p == part).unwrap_or(0);
                if command == Command::NextPart {
                    if let Some(&next) = parts.get(i + 1) {
                        self.part = next;
                    }
                } else if i > 0 {
                    self.part = parts[i - 1];
                } else if outline.has_children(self.line) && !closed() {
                    // ← on the first part closes the node, then goes up
                    self.collapsed.insert(path());
                } else if let Some(up) = outline.parent(self.line) {
                    self.line = up;
                }
            }
            Command::Activate if on_new => return EntryAction::AddProperty,
            Command::Activate => {
                let parts = parts(&lines, &outline, self.line);
                let next = match self.current(&parts) {
                    Some(Part::Name) if outline.has_children(self.line) => {
                        let path = path();
                        if !self.collapsed.remove(&path) {
                            self.collapsed.insert(path);
                        }
                        return EntryAction::None;
                    }
                    Some(Part::Name) => Command::RenameProperty,
                    Some(Part::Value) => Command::EditValue,
                    Some(Part::Add) => Command::AddPropertyAfter,
                    Some(Part::More) | None => Command::ShowActions,
                };
                return self.on_command(next, text);
            }
            Command::AddPropertyAfter if !on_new => {
                return EntryAction::AddPropertyAfter {
                    line: self.line,
                    name: self.name(&lines).unwrap_or_else(|| "it".to_owned()),
                }
            }
            Command::ShowActions if !on_new => return EntryAction::Menu(self.menu(text)),
            Command::DeleteProperty if !on_new => {
                // the row before it stays where it is
                let before = next(at, false);
                return EntryAction::DeleteProperty {
                    name: self.name(&lines).unwrap_or_else(|| "the line".to_owned()),
                    text: edit::without(text, self.line),
                    select: if before < at { rows[before] } else { 0 },
                };
            }
            Command::CopyValue if !on_new => {
                return EntryAction::Copy {
                    name: self.name(&lines).unwrap_or_else(|| "the line".to_owned()),
                    value: value(),
                }
            }
            Command::EditValue | Command::EditSecretValue
                if !on_new && outline.has_children(self.line) && !is_block(&lines, self.line) =>
            {
                return EntryAction::Message("This property holds others: edit those.")
            }
            Command::EditValue | Command::EditSecretValue if !on_new => {
                return EntryAction::Edit {
                    line: self.line,
                    name: self.name(&lines).unwrap_or_else(|| "value".to_owned()),
                    value: value(),
                }
            }
            Command::RevealSecretValue if !on_new => {
                if let Some(target) = reveal_target(&lines, self.line) {
                    let path = outline.path(&lines, target);
                    if !self.revealed.remove(&path) {
                        self.revealed.insert(path);
                    }
                }
            }
            Command::AddProperty => return EntryAction::AddProperty,
            Command::RenameProperty if !on_new => {
                return match self.name(&lines) {
                    Some(old) => EntryAction::Rename {
                        line: self.line,
                        old,
                    },
                    None => EntryAction::Message("This line has no name to rename."),
                }
            }
            Command::MovePropertyUp
            | Command::MovePropertyDown
            | Command::NestDeeper
            | Command::NestShallower
                if !on_new =>
            {
                return self.rearrange(text, command)
            }
            Command::Back => return EntryAction::Back,
            Command::DeleteEntry => return EntryAction::Delete,
            Command::OpenPrompt => return EntryAction::Command,
            _ => {}
        }
        EntryAction::None
    }

    fn name(&self, lines: &[&str]) -> Option<String> {
        fields::split_line(lines.get(self.line)?).map(|(key, _)| key.trim().to_owned())
    }

    /// Shift+↑↓ move the property with what is nested under it; Shift+←→
    /// change how deeply it is nested.
    fn rearrange(&mut self, text: &str, command: Command) -> EntryAction {
        let moved = match command {
            Command::MovePropertyUp | Command::MovePropertyDown => {
                edit::moved(text, self.line, command == Command::MovePropertyUp)
            }
            _ => edit::nested(text, self.line, command == Command::NestDeeper),
        };
        if let Some((updated, line)) = moved {
            self.line = line;
            EntryAction::Save(updated)
        } else {
            EntryAction::Message("It cannot move that way.")
        }
    }
}

/// The row whose reveal shows `line`, when a secret hides it
/// (`fields::secret_owners`): the note it is in, or the secret itself.
pub fn reveal_line(lines: &[&str], line: usize) -> Option<usize> {
    let secret = fields::secret_owners(lines)[line]?;
    Some(fields::block_owners(lines)[line].unwrap_or(secret))
}

/// The row Ctrl+R on `line` reveals: the secret it is in, or `line` when
/// it is a note with secrets in it.
fn reveal_target(lines: &[&str], line: usize) -> Option<usize> {
    if let Some(target) = reveal_line(lines, line) {
        return Some(target);
    }
    let secret = fields::secret_owners(lines);
    let blocks = fields::block_owners(lines);
    (line + 1..lines.len())
        .take_while(|&j| blocks[j] == Some(line))
        .any(|j| secret[j].is_some())
        .then_some(line)
}

/// Whether the property at `line` holds a multi-line value.
fn is_block(lines: &[&str], line: usize) -> bool {
    fields::block_owners(lines).get(line + 1) == Some(&Some(line))
}
