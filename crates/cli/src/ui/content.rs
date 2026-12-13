//! The right panel: the open entry, as a YAML tree or as text, and the
//! writes its commands end in.

use super::*;

impl Ui {
    /// The selected entry's text; `None` for a binary entry.
    pub fn text(&self) -> Option<Zeroizing<String>> {
        self.vault.read(&self.selected_file()?).ok()
    }

    /// The selected entry's text and why it is not YAML, when it is text
    /// but not a YAML entry; it is shown as it is.
    pub fn plain_text(&self) -> Option<(Zeroizing<String>, NotYaml)> {
        let file = self.selected_file()?;
        match self.vault.read(&file) {
            Err(VaultError::NotYaml(e)) => Some((self.vault.read_text(&file).ok()?, e)),
            _ => None,
        }
    }

    /// The size of the selected entry when it is binary (not text), which
    /// can only be exported.
    pub fn binary_size(&self) -> Option<usize> {
        match self.vault.read(&self.selected_file()?) {
            Err(VaultError::Binary(size)) => Some(size),
            _ => None,
        }
    }

    pub(super) fn open_content(&mut self) {
        if self.binary_size().is_some() {
            self.say("A binary entry can only be exported: /export path");
            return;
        }
        self.focus = Focus::Content;
        self.entry.open();
        self.text_panel = None;
        self.sync_text_panel();
    }

    /// Keeps the text panel in step: there while text that is not YAML has
    /// the focus, showing it masked unless revealed. Never while editing.
    pub(super) fn sync_text_panel(&mut self) {
        if self.text_panel.as_ref().is_some_and(|p| p.editing) {
            return;
        }
        let shown = match (self.focus, self.selected_file(), self.plain_text()) {
            (Focus::Content, Some(file), Some((text, _))) => {
                let shown = if self.text_revealed {
                    Zeroizing::new(text.replace("\r\n", "\n"))
                } else {
                    Zeroizing::new(fields::obscure_text(&text))
                };
                Some((file, shown))
            }
            _ => None,
        };
        match (shown, &mut self.text_panel) {
            (Some((file, shown)), Some(panel)) if panel.file == file => panel.show(&shown),
            (Some((file, shown)), _) => self.text_panel = Some(TextPanel::new(file, &shown)),
            (None, _) => self.text_panel = None,
        }
    }

    pub(super) fn on_content_command(&mut self, command: Command) {
        if self.text_panel.is_some() {
            return self.on_text_command(command);
        }
        let (Some(file), Some(text)) = (self.selected_file(), self.text()) else {
            self.focus = Focus::List;
            return;
        };
        let base = version_of(&text);
        match self.entry.on_command(command, &text) {
            EntryAction::None => {}
            EntryAction::Back => self.focus = Focus::List,
            EntryAction::Copy { name, value } => {
                if !value.is_empty() {
                    self.status = Some(match self.clipboard.put(&value, CLIPBOARD_TIMEOUT) {
                        Ok(()) => format!(
                            "Copied {name}; the clipboard is cleared in {} seconds.",
                            CLIPBOARD_TIMEOUT.as_secs()
                        ),
                        Err(e) => e,
                    });
                }
            }
            EntryAction::Edit { line, name, value } => {
                self.modal = Some(Modal::EditValue {
                    file,
                    line,
                    name,
                    area: TextArea::new(&value),
                    base,
                });
            }
            EntryAction::Rename { line, old } => {
                self.modal = Some(Modal::RenameProperty {
                    file,
                    line,
                    input: LineInput::with(&old),
                    old,
                    base,
                });
            }
            EntryAction::AddProperty => {
                self.modal = Some(Modal::NewProperty {
                    file,
                    input: LineInput::new(),
                    after: None,
                    base,
                });
            }
            EntryAction::AddPropertyAfter { line, name } => {
                self.modal = Some(Modal::NewProperty {
                    file,
                    input: LineInput::new(),
                    after: Some((line, name)),
                    base,
                });
            }
            EntryAction::Menu(items) => self.modal = Some(Modal::Menu { items, selected: 0 }),
            EntryAction::DeleteProperty { name, text, select } => {
                self.modal = Some(Modal::Confirm {
                    question: format!("Delete {name} and what it holds?"),
                    default: false,
                    action: Pending::DeleteProperty {
                        file,
                        text,
                        name,
                        select,
                        base,
                    },
                });
            }
            EntryAction::Save(updated) => self.write(&file, &updated, None),
            EntryAction::Delete => self.ask_delete(file),
            EntryAction::Command => self.start_command(),
            EntryAction::Message(message) => self.say(message.to_owned()),
        }
    }

    /// Text that is not YAML: read-only until `EditText`.
    fn on_text_command(&mut self, command: Command) {
        if command == Command::RevealTextSecrets {
            self.text_revealed = !self.text_revealed;
            self.sync_text_panel();
            return;
        }
        let Some(panel) = self.text_panel.as_mut() else {
            return;
        };
        let file = panel.file.clone();
        let action = panel.on_command(command);
        let stop_editing = |ui: &mut Self| {
            if let Some(panel) = &mut ui.text_panel {
                panel.editing = false;
            }
        };
        match action {
            TextAction::None => {}
            TextAction::Back => self.focus = Focus::List,
            TextAction::Edit => match self.vault.read_text(&file) {
                Ok(text) => {
                    if let Some(panel) = &mut self.text_panel {
                        panel.edit(&text);
                    }
                    self.say("Editing: Ctrl+S saves, Esc cancels.");
                }
                Err(e) => self.say(format!("Cannot read the entry: {e}")),
            },
            TextAction::Save(text) => {
                // a change made meanwhile keeps the editor open
                let base = self.text_panel.as_ref().map_or(0, |p| p.base);
                if self.still_at(&file, base) {
                    stop_editing(self);
                    self.save_text(&file, &text);
                }
            }
            TextAction::View(edited) => {
                let base = self.text_panel.as_ref().map_or(0, |p| p.base);
                stop_editing(self);
                let unchanged = self
                    .vault
                    .read_text(&file)
                    .is_ok_and(|saved| *saved == *edited);
                self.sync_text_panel();
                if !unchanged {
                    self.modal = Some(Modal::Confirm {
                        question: "Save the changes?".to_owned(),
                        default: true,
                        action: Pending::Save(file, edited, base),
                    });
                }
            }
            TextAction::Cancel => {
                stop_editing(self);
                self.say("Not changed.");
                self.sync_text_panel();
            }
            TextAction::Delete => self.ask_delete(file),
            TextAction::Command => self.start_command(),
        }
    }

    /// Whether the entry is still at `base`: an edit made from an older
    /// version would overwrite the change, or land on the wrong line.
    pub(super) fn still_at(&mut self, file: &[String], base: u64) -> bool {
        let current = self.vault.read_text(file).map(|text| version_of(&text));
        if current.is_ok_and(|v| v == base) {
            return true;
        }
        self.status = Some(
            "The entry changed meanwhile (in the browser?); nothing was saved. Open it again."
                .to_owned(),
        );
        false
    }

    /// Writes text that was not YAML; text that became YAML shows as a tree.
    pub(super) fn save_text(&mut self, file: &[String], text: &str) {
        self.write(file, text, Some("Saved.".into()));
        if self.text().is_some() {
            self.text_panel = None;
            self.entry.open();
        } else {
            self.sync_text_panel();
        }
    }
}
