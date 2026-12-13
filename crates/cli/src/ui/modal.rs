//! Interactions that take over the keyboard until they finish: questions
//! and inputs in the prompt line, the new-property row, the value editor
//! and the menu of a property.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zeroize::Zeroizing;

use super::entry::{MenuItem, Part};
use super::{version_of, Effect, Focus, Ui};
use crate::edit;
use crate::input::LineInput;
use crate::textarea::TextArea;
use pwd_vault::path;

pub enum Modal {
    /// A yes/no question in the prompt line.
    Confirm {
        question: String,
        default: bool,
        action: Pending,
    },
    /// Locked: the prompt takes the password.
    Unlock { input: LineInput },
    /// The name of a new property: typed in the entry's last row, or in the
    /// prompt when it goes after a property (its line and name).
    NewProperty {
        file: Vec<String>,
        input: LineInput,
        after: Option<(usize, String)>,
        /// The entry's version (`version_of`) when this started.
        base: u64,
    },
    /// The actions of the selected property, beside it.
    Menu {
        items: Vec<MenuItem>,
        selected: usize,
    },
    /// A property value in the editor over the panels.
    EditValue {
        file: Vec<String>,
        line: usize,
        name: String,
        area: TextArea,
        base: u64,
    },
    /// A property being renamed in the prompt line.
    RenameProperty {
        file: Vec<String>,
        line: usize,
        old: String,
        input: LineInput,
        base: u64,
    },
}

/// What a confirmed question does.
pub enum Pending {
    Delete(Vec<String>),
    /// Write the entry's new text, made from the version `base`.
    Save(Vec<String>, Zeroizing<String>, u64),
    /// Write the entry with a property deleted, then select the line.
    DeleteProperty {
        file: Vec<String>,
        text: Zeroizing<String>,
        name: String,
        select: usize,
        base: u64,
    },
}

impl Ui {
    pub(super) fn on_modal_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if self.keep_modal(key) {
            return None;
        }
        // the key finishes the modal
        match self.modal.take()? {
            Modal::Unlock { input } if key.code == KeyCode::Enter => {
                if self.vault.unlock(input.text()) {
                    self.lock.unlock();
                    self.status = None;
                    self.reload();
                } else {
                    self.say("Wrong password.");
                    self.modal = Some(Modal::Unlock {
                        input: LineInput::new(),
                    });
                }
            }
            Modal::Confirm {
                default, action, ..
            } => match key.code {
                KeyCode::Char('y' | 'Y') => self.perform(action),
                KeyCode::Enter if default => self.perform(action),
                _ => self.say("Cancelled."),
            },
            Modal::NewProperty {
                file,
                input,
                after,
                base,
            } => {
                if key.code == KeyCode::Esc || input.text().trim().is_empty() {
                    self.drop_if_empty(&file);
                } else if self.still_at(&file, base) {
                    self.add_property(&file, input.text(), after.map(|(line, _)| line));
                }
            }
            Modal::Menu { items, selected } => {
                if let Some(item) = items.get(selected).filter(|_| key.code == KeyCode::Enter) {
                    self.on_content_command(item.command);
                }
            }
            Modal::EditValue { .. } if key.code == KeyCode::Esc => self.say("Not changed."),
            Modal::EditValue {
                file, line, area, ..
            } => {
                let value = Zeroizing::new(area.text());
                self.save_value(&file, line, &value);
            }
            Modal::RenameProperty { .. } if key.code == KeyCode::Esc => self.say("Not renamed."),
            Modal::RenameProperty {
                file,
                line,
                input,
                base,
                ..
            } => {
                if self.still_at(&file, base) {
                    self.rename_property(&file, line, input.text());
                }
            }
            // Esc does not cancel unlocking
            modal => self.modal = Some(modal),
        }
        None
    }

    /// Handles the keys that leave the modal open (typing, moving in the
    /// menu, keys a question ignores); false for a key that finishes it.
    fn keep_modal(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let finish = matches!(key.code, KeyCode::Enter | KeyCode::Esc);
        match &mut self.modal {
            Some(
                Modal::Unlock { input }
                | Modal::NewProperty { input, .. }
                | Modal::RenameProperty { input, .. },
            ) if !finish => {
                input.handle(key);
            }
            Some(Modal::EditValue {
                file, area, base, ..
            }) => {
                let save = ctrl && matches!(key.code, KeyCode::Enter | KeyCode::Char('s'));
                if save {
                    // changed meanwhile: what was typed stays, to copy out
                    let (file, base) = (file.clone(), *base);
                    return !self.still_at(&file, base);
                }
                if key.code == KeyCode::Esc {
                    return false;
                }
                area.input(key);
            }
            Some(Modal::Menu { items, selected }) if !finish => match key.code {
                KeyCode::Up => *selected = selected.saturating_sub(1),
                KeyCode::Down => *selected = (*selected + 1).min(items.len().saturating_sub(1)),
                _ => {}
            },
            Some(Modal::Confirm { .. }) => {
                return !matches!(
                    key.code,
                    KeyCode::Char('y' | 'Y' | 'n' | 'N') | KeyCode::Enter | KeyCode::Esc
                )
            }
            _ => return false,
        }
        true
    }

    /// Appends `name:` with an empty value and selects that value.
    fn add_property(&mut self, file: &[String], name: &str, after: Option<usize>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if name.contains(':') {
            self.say("A property name cannot contain ':'.");
            return;
        }
        let Ok(text) = self.vault.read(file) else {
            self.say("Cannot read the entry.");
            return;
        };
        let (updated, line) = match after {
            Some(after) => edit::with_property_after(&text, after, name),
            None => edit::with_new_property(&text, name),
        };
        self.write(file, &updated, Some(format!("Added {name}.")));
        // the new property's value opens for editing straight away
        self.entry.line = line;
        self.modal = Some(Modal::EditValue {
            file: file.to_vec(),
            line,
            name: name.to_owned(),
            area: TextArea::new(""),
            base: version_of(&updated),
        });
    }

    fn save_value(&mut self, file: &[String], line: usize, value: &str) {
        let Ok(text) = self.vault.read(file) else {
            self.say("Cannot read the entry.");
            return;
        };
        match edit::with_value(&text, line, value) {
            Some(updated) if *updated != *text => self.write(file, &updated, Some("Saved.".into())),
            _ => self.say("Not changed."),
        }
    }

    fn rename_property(&mut self, file: &[String], line: usize, name: &str) {
        let name = name.trim();
        if name.is_empty() || name.contains(':') {
            self.say("A property name cannot be empty or contain ':'.");
            return;
        }
        let Ok(text) = self.vault.read(file) else {
            self.say("Cannot read the entry.");
            return;
        };
        if let Some(updated) = edit::with_name(&text, line, name) {
            self.write(file, &updated, Some(format!("Renamed to {name}.")));
        }
    }

    fn perform(&mut self, action: Pending) {
        match action {
            Pending::Delete(file) => match self.vault.delete(&file) {
                Ok(()) => {
                    self.changed();
                    self.say(format!("{} has been deleted.", path::display(&file)));
                    self.focus = Focus::List;
                    self.reload();
                }
                Err(e) => self.say(format!("Cannot delete: {e}")),
            },
            Pending::Save(file, text, base) => {
                if self.still_at(&file, base) {
                    self.save_text(&file, &text);
                }
            }
            Pending::DeleteProperty {
                file,
                text,
                name,
                select,
                base,
            } => {
                if !self.still_at(&file, base) {
                    return;
                }
                self.write(&file, &text, Some(format!("Deleted {name}.")));
                self.entry.line = select;
                self.entry.part = Part::Name;
            }
        }
    }
}
