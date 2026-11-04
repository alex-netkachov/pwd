//! State and key handling of the text UI. Drawing is in `view.rs`.
//!
//! - The filter at the top of the left panel narrows the tree as you type.
//! - Typing in the list jumps to the item starting with the typed text.
//! - In the entry, Enter on a property name copies its value; Enter on the
//!   value opens a multi-line editor over the panels; F2 renames.
//! - The prompt at the bottom takes the few commands (`/add`, `/rm`, …),
//!   confirmations and the password when locked.

use std::collections::BTreeSet;
use std::time::Duration;

use pwd_store::FolderStore;
use pwd_vault::{path, EntryKind, Item, Vault};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zeroize::Zeroizing;

use crate::clipboard::Clipboard;
use crate::editor::{edit_text, Editor};
use crate::lock::IdleLock;
use crate::textarea::TextArea;
use crate::{fields, generator};

pub const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(10);

pub const HELP: &str = "\
Filter (top left): type to filter entries from all folders.
↓ moves into the list, ↑ from the first item back to the filter.
List: type to jump to an item; → opens a folder or the entry,
← goes back. Del deletes the selected entry.
Entry: ↑↓ choose a property. Enter on the name copies the value
for 10 seconds; → then Enter edits the value in an editor where
Ctrl+Enter (or Ctrl+S) saves and Esc cancels; *** generates a
password. F2 renames the property. Shift+↑↓ moves it, Shift+←→
nests it. The last row adds a property. Ctrl+R shows passwords.
Ctrl+L locks, Ctrl+Q quits.

Commands: type / in the list (or in an empty filter), then:

/add name       new entry; type it line by line, an empty
                line saves, *** becomes a generated password
/edit [editor]  edit the selected entry ($EDITOR by default)
/rename name    rename or move the selected entry
/rm             delete the selected entry
/lock           lock now
/quit           exit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Filter,
    List,
    Content,
    /// The command prompt at the bottom.
    Prompt,
}

/// Which part of an entry's line is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Name,
    Value,
}

pub enum Modal {
    /// A yes/no question in the prompt line.
    Confirm {
        question: String,
        default: bool,
        action: Pending,
    },
    /// Locked: the prompt takes the password.
    Unlock { input: Zeroizing<String> },
    /// A new entry being typed line by line.
    NewFile {
        path: Vec<String>,
        content: Zeroizing<String>,
        line: Zeroizing<String>,
    },
    /// The name of a new property, typed in the entry's last row.
    NewProperty {
        file: Vec<String>,
        input: Zeroizing<String>,
    },
    /// A property value being edited in the overlay editor.
    EditValue {
        file: Vec<String>,
        line: usize,
        name: String,
        area: TextArea,
    },
    /// A property being renamed in the prompt line.
    RenameProperty {
        file: Vec<String>,
        line: usize,
        old: String,
        input: Zeroizing<String>,
    },
}

pub enum Pending {
    Delete(Vec<String>),
    Save(Vec<String>, Zeroizing<String>),
}

/// What the main loop must do outside the UI.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Quit,
    /// Leave the full-screen UI, run the editor, call `Ui::edit`, return.
    Edit {
        program: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub path: Vec<String>,
    pub kind: EntryKind,
    pub depth: usize,
    pub label: String,
    pub expanded: bool,
}

pub struct Ui {
    vault: Vault<FolderStore>,
    password: Zeroizing<String>,
    clipboard: Box<dyn Clipboard>,
    editor: Box<dyn Editor>,
    default_editor: Option<String>,
    pub(crate) lock: IdleLock,
    items: Vec<Item>,
    expanded: BTreeSet<Vec<String>>,
    pub(crate) filter: String,
    pub(crate) typeahead: String,
    pub(crate) command: String,
    pub(crate) focus: Focus,
    /// Where Esc in the command prompt returns to.
    command_return: Focus,
    pub(crate) selected: usize,
    pub(crate) line: usize,
    pub(crate) column: Column,
    pub(crate) revealed: bool,
    pub(crate) help: bool,
    pub(crate) status: Option<String>,
    pub(crate) modal: Option<Modal>,
    /// The entry or folder commands act on: the last one selected or
    /// previewed, kept while a command is typed.
    selection: Option<Vec<String>>,
}

/// `.name rest` → `(name, rest)`.
fn parse_command(input: &str) -> Option<(String, String)> {
    let rest = input.trim().strip_prefix('/')?;
    let (name, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    (!name.is_empty()).then(|| (name.to_lowercase(), rest.trim().to_owned()))
}

fn expand_passwords(text: &str) -> String {
    let mut text = text.to_owned();
    while text.contains("***") {
        text = text.replacen("***", &generator::password(), 1);
    }
    text
}

fn edit_input(input: &mut Zeroizing<String>, key: KeyEvent) {
    match key.code {
        KeyCode::Char(c) => input.push(c),
        KeyCode::Backspace => {
            input.pop();
        }
        _ => {}
    }
}

impl Ui {
    pub fn new(
        vault: Vault<FolderStore>,
        password: Zeroizing<String>,
        clipboard: Box<dyn Clipboard>,
        editor: Box<dyn Editor>,
        default_editor: Option<String>,
        lock_timeout: Duration,
    ) -> Self {
        let mut ui = Self {
            vault,
            password,
            clipboard,
            editor,
            default_editor,
            lock: IdleLock::new(lock_timeout),
            items: Vec::new(),
            expanded: BTreeSet::new(),
            filter: String::new(),
            typeahead: String::new(),
            command: String::new(),
            focus: Focus::Filter,
            command_return: Focus::Filter,
            selected: 0,
            line: 0,
            column: Column::Name,
            revealed: false,
            help: false,
            status: None,
            modal: None,
            selection: None,
        };
        ui.reload();
        ui
    }

    fn reload(&mut self) {
        match self.vault.list(&[], true) {
            Ok(listing) => {
                self.items = listing.items;
                if listing.undecryptable > 0 {
                    self.status = Some(format!(
                        "{} entries do not decrypt with this password and are hidden.",
                        listing.undecryptable
                    ));
                }
            }
            Err(e) => self.status = Some(format!("Cannot list the vault: {e}")),
        }
        let count = self.rows().len();
        self.selected = self.selected.min(count.saturating_sub(1));
    }

    pub fn is_locked(&self) -> bool {
        self.lock.is_locked()
    }

    pub fn filtering(&self) -> bool {
        !self.filter.is_empty()
    }

    // ---- rows ----------------------------------------------------------

    /// The left panel: the folder tree, or the filtered entries.
    pub fn rows(&self) -> Vec<Row> {
        if self.filtering() {
            let typed = self.filter.to_lowercase();
            let mut rows: Vec<Row> = self
                .items
                .iter()
                .filter(|i| i.kind == EntryKind::File)
                .filter(|i| !i.path.iter().any(|s| path::is_hidden(s)))
                .filter(|i| i.path.join("/").to_lowercase().contains(&typed))
                .map(|i| Row {
                    path: i.path.clone(),
                    kind: i.kind,
                    depth: 0,
                    label: i.path.join("/"),
                    expanded: false,
                })
                .collect();
            rows.sort_by_key(|r| r.label.to_lowercase());
            return rows;
        }

        let mut rows = Vec::new();
        self.tree_rows(&[], &mut rows);
        rows
    }

    fn tree_rows(&self, folder: &[String], rows: &mut Vec<Row>) {
        let mut children: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| i.path.len() == folder.len() + 1 && i.path.starts_with(folder))
            .filter(|i| !path::is_hidden(i.path.last().unwrap()))
            .collect();
        children.sort_by_key(|i| {
            (
                i.kind == EntryKind::File,
                i.path.last().unwrap().to_lowercase(),
            )
        });
        for item in children {
            let expanded = self.expanded.contains(&item.path);
            rows.push(Row {
                path: item.path.clone(),
                kind: item.kind,
                depth: folder.len(),
                label: item.path.last().unwrap().clone(),
                expanded,
            });
            if expanded {
                self.tree_rows(&item.path, rows);
            }
        }
    }

    /// Whether the list shows a selection: always outside the filter, and
    /// in the filter while it previews the first match.
    pub fn shows_selection(&self) -> bool {
        self.focus != Focus::Filter || self.filtering()
    }

    pub fn selected_row(&self) -> Option<Row> {
        self.rows().into_iter().nth(self.selected)
    }

    fn selected_file(&self) -> Option<Vec<String>> {
        self.selected_row()
            .filter(|r| r.kind == EntryKind::File)
            .map(|r| r.path)
    }

    /// The file commands act on.
    fn target_file(&self) -> Option<Vec<String>> {
        let target = self.selection.clone()?;
        matches!(self.vault.kind(&target), Ok(Some(EntryKind::File))).then_some(target)
    }

    /// The selected entry's text.
    pub fn text(&self) -> Option<Zeroizing<String>> {
        self.vault.read(&self.selected_file()?).ok()
    }

    fn select_path(&mut self, target: &[String]) {
        self.filter.clear();
        for depth in 1..target.len() {
            self.expanded.insert(target[..depth].to_vec());
        }
        self.reload();
        if let Some(index) = self.rows().iter().position(|r| r.path == target) {
            self.selected = index;
            self.focus = Focus::List;
            self.selection = Some(target.to_vec());
        }
    }

    // ---- events --------------------------------------------------------

    /// Call regularly; locks the UI when idle for too long.
    pub fn on_tick(&mut self) {
        if self.lock.poll() {
            self.lock_now();
        }
    }

    fn lock_now(&mut self) {
        self.lock.lock();
        self.revealed = false;
        self.help = false;
        self.typeahead.clear();
        self.modal = Some(Modal::Unlock {
            input: Zeroizing::new(String::new()),
        });
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let effect = self.handle_key(key);
        if self.modal.is_none() && self.focus != Focus::Prompt && self.shows_selection() {
            if let Some(row) = self.selected_row() {
                self.selection = Some(row.path);
            }
        }
        effect
    }

    fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        self.lock.touch();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        if ctrl && matches!(key.code, KeyCode::Char('q') | KeyCode::Char('c')) {
            return Some(Effect::Quit);
        }
        if self.modal.is_some() {
            return self.on_modal_key(key);
        }
        self.status = None;
        if ctrl {
            match key.code {
                KeyCode::Char('l') => self.lock_now(),
                KeyCode::Char('r') => self.revealed = !self.revealed,
                _ => {}
            }
            return None;
        }
        match self.focus {
            Focus::Filter => self.on_filter_key(key),
            Focus::List => self.on_list_key(key),
            Focus::Content => self.on_content_key(key),
            Focus::Prompt => self.on_prompt_key(key),
        }
    }

    fn start_command(&mut self) {
        self.command_return = self.focus;
        self.command = "/".to_owned();
        self.focus = Focus::Prompt;
        self.typeahead.clear();
    }

    fn on_filter_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match key.code {
            KeyCode::Char('/') if self.filter.is_empty() => self.start_command(),
            KeyCode::Char(c) => {
                self.filter.push(c);
                self.selected = 0;
                self.help = false;
            }
            KeyCode::Backspace => {
                self.filter.pop();
                self.selected = 0;
            }
            KeyCode::Esc => {
                self.filter.clear();
                self.help = false;
            }
            KeyCode::Down if !self.rows().is_empty() => {
                self.focus = Focus::List;
                self.selected = 0;
            }
            KeyCode::Enter => {
                if let Some(row) = self.rows().first() {
                    self.selected = 0;
                    if row.kind == EntryKind::File {
                        self.open_content();
                    } else {
                        self.focus = Focus::List;
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn open_content(&mut self) {
        self.focus = Focus::Content;
        self.line = 0;
        self.column = Column::Name;
    }

    /// Jumps to the first item starting with the typed text, like file
    /// managers do.
    fn jump_to_typed(&mut self) {
        let typed = self.typeahead.to_lowercase();
        if let Some(index) = self
            .rows()
            .iter()
            .position(|r| r.label.to_lowercase().starts_with(&typed))
        {
            self.selected = index;
        }
    }

    fn on_list_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let rows = self.rows();
        let Some(row) = rows.get(self.selected).cloned() else {
            self.focus = Focus::Filter;
            return None;
        };

        // typing jumps; Enter and Esc only end the typing
        match key.code {
            KeyCode::Char('/') if self.typeahead.is_empty() => {
                self.start_command();
                return None;
            }
            KeyCode::Char(c) => {
                self.typeahead.push(c);
                self.jump_to_typed();
                return None;
            }
            KeyCode::Backspace => {
                self.typeahead.pop();
                if !self.typeahead.is_empty() {
                    self.jump_to_typed();
                }
                return None;
            }
            KeyCode::Enter | KeyCode::Esc if !self.typeahead.is_empty() => {
                self.typeahead.clear();
                return None;
            }
            _ => self.typeahead.clear(),
        }

        match key.code {
            KeyCode::Up if self.selected == 0 => self.focus = Focus::Filter,
            KeyCode::Up => self.selected -= 1,
            KeyCode::Down if self.selected + 1 < rows.len() => self.selected += 1,
            KeyCode::Right | KeyCode::Enter if row.kind == EntryKind::Folder => {
                if row.expanded && key.code == KeyCode::Right {
                    if rows
                        .get(self.selected + 1)
                        .is_some_and(|r| r.depth > row.depth)
                    {
                        self.selected += 1;
                    }
                } else if row.expanded {
                    self.expanded.remove(&row.path);
                } else {
                    self.expanded.insert(row.path);
                }
            }
            KeyCode::Right | KeyCode::Enter => self.open_content(),
            KeyCode::Left if row.kind == EntryKind::Folder && row.expanded => {
                self.expanded.remove(&row.path);
            }
            KeyCode::Left if row.depth > 0 => {
                let parent = &row.path[..row.path.len() - 1];
                if let Some(index) = rows.iter().position(|r| r.path == parent) {
                    self.selected = index;
                }
            }
            KeyCode::Left | KeyCode::Esc => self.focus = Focus::Filter,
            KeyCode::Delete if row.kind == EntryKind::File => self.ask_delete(row.path),
            _ => {}
        }
        None
    }

    fn on_content_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let Some(text) = self.text() else {
            self.focus = Focus::List;
            return None;
        };
        let lines: Vec<&str> = text.lines().collect();

        // the row after the last line adds a property: typing starts its name
        if self.line >= lines.len() {
            self.line = lines.len();
            self.column = Column::Name;
            match key.code {
                KeyCode::Char('/') => self.start_command(),
                KeyCode::Char(c) => self.start_new_property(Some(c)),
                KeyCode::Enter => self.start_new_property(None),
                KeyCode::Up => self.line = self.line.saturating_sub(1),
                KeyCode::Left | KeyCode::Esc => self.focus = Focus::List,
                KeyCode::Delete => {
                    if let Some(file) = self.selected_file() {
                        self.ask_delete(file);
                    }
                }
                _ => {}
            }
            return None;
        }

        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        if shift && self.column == Column::Name {
            if let KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right = key.code {
                self.rearrange(&text, key.code);
                return None;
            }
        }

        // lines of a multi-line value are not properties of their own
        let owners = fields::block_owners(&lines);
        match key.code {
            KeyCode::Up => {
                if let Some(previous) = (0..self.line).rev().find(|&i| owners[i].is_none()) {
                    self.line = previous;
                }
            }
            KeyCode::Down => {
                self.line = (self.line + 1..lines.len())
                    .find(|&i| owners[i].is_none())
                    .unwrap_or(lines.len());
            }
            KeyCode::Right => self.column = Column::Value,
            KeyCode::Left if self.column == Column::Value => self.column = Column::Name,
            KeyCode::Left | KeyCode::Esc => self.focus = Focus::List,
            KeyCode::Enter if self.column == Column::Name => self.copy_value(&lines),
            KeyCode::Enter => {
                if let Some(file) = self.selected_file() {
                    let value = Zeroizing::new(fields::property_value(&lines, self.line));
                    let name = fields::split_line(lines[self.line])
                        .map_or("value", |(key, _)| key.trim())
                        .to_owned();
                    self.modal = Some(Modal::EditValue {
                        file,
                        line: self.line,
                        name,
                        area: TextArea::new(&value),
                    });
                }
            }
            KeyCode::F(2) => match (self.selected_file(), fields::split_line(lines[self.line])) {
                (Some(file), Some((key, _))) => {
                    let old = key.trim().to_owned();
                    self.modal = Some(Modal::RenameProperty {
                        file,
                        line: self.line,
                        input: Zeroizing::new(old.clone()),
                        old,
                    });
                }
                _ => self.status = Some("This line has no name to rename.".to_owned()),
            },
            KeyCode::Delete => {
                if let Some(file) = self.selected_file() {
                    self.ask_delete(file);
                }
            }
            KeyCode::Char('/') => self.start_command(),
            _ => {}
        }
        None
    }

    /// Shift+arrows on a property name: ↑↓ move it with its nested lines,
    /// ←→ change how deeply it is nested.
    fn rearrange(&mut self, text: &str, direction: KeyCode) {
        let Some(file) = self.selected_file() else {
            return;
        };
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
        if !changed {
            return;
        }
        let mut updated = Zeroizing::new(lines.join("\n"));
        if text.ends_with('\n') {
            updated.push('\n');
        }
        if let Err(e) = self.vault.write(&file, &updated) {
            self.status = Some(format!("Cannot save: {e}"));
        }
    }

    fn start_new_property(&mut self, first: Option<char>) {
        if let Some(file) = self.selected_file() {
            self.modal = Some(Modal::NewProperty {
                file,
                input: Zeroizing::new(first.map(String::from).unwrap_or_default()),
            });
        }
    }

    /// Appends `name:` with an empty value and selects that value.
    fn add_property(&mut self, file: &[String], name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if name.contains(':') {
            self.status = Some("A property name cannot contain ':'.".to_owned());
            return;
        }
        let Ok(text) = self.vault.read(file) else {
            self.status = Some("Cannot read the entry.".to_owned());
            return;
        };
        let mut updated = Zeroizing::new(text.to_string());
        if !updated.is_empty() && !updated.ends_with('\n') {
            updated.push('\n');
        }
        updated.push_str(&format!("{name}:\n"));
        match self.vault.write(file, &updated) {
            Ok(()) => {
                self.line = updated.lines().count() - 1;
                self.column = Column::Value;
                self.status = Some(format!("Added {name}."));
            }
            Err(e) => self.status = Some(format!("Cannot save: {e}")),
        }
    }

    fn copy_value(&mut self, lines: &[&str]) {
        let Some(line) = lines.get(self.line) else {
            return;
        };
        let value = Zeroizing::new(fields::property_value(lines, self.line));
        if value.is_empty() {
            return;
        }
        let name = fields::split_line(line).map_or("the line", |(k, _)| k.trim());
        self.status = Some(match self.clipboard.put(&value, CLIPBOARD_TIMEOUT) {
            Ok(()) => format!(
                "Copied {name}; the clipboard is cleared in {} seconds.",
                CLIPBOARD_TIMEOUT.as_secs()
            ),
            Err(e) => e,
        });
    }

    fn on_prompt_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match key.code {
            KeyCode::Char(c) => self.command.push(c),
            KeyCode::Backspace => {
                self.command.pop();
                if self.command.is_empty() {
                    self.focus = self.command_return;
                }
            }
            KeyCode::Esc => {
                self.command.clear();
                self.focus = self.command_return;
            }
            KeyCode::Enter => {
                let input = std::mem::take(&mut self.command);
                self.focus = self.command_return;
                return self.run_command(&input);
            }
            _ => {}
        }
        None
    }

    fn ask_delete(&mut self, file: Vec<String>) {
        self.modal = Some(Modal::Confirm {
            question: format!("Delete {}?", path::display(&file)),
            default: false,
            action: Pending::Delete(file),
        });
    }

    fn on_modal_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match self.modal.take()? {
            Modal::Unlock { mut input } => match key.code {
                KeyCode::Enter if *input == *self.password => {
                    self.lock.unlock();
                    self.status = None;
                }
                KeyCode::Enter => {
                    self.status = Some("Wrong password.".to_owned());
                    self.modal = Some(Modal::Unlock {
                        input: Zeroizing::new(String::new()),
                    });
                }
                _ => {
                    edit_input(&mut input, key);
                    self.modal = Some(Modal::Unlock { input });
                }
            },

            Modal::Confirm {
                question,
                default,
                action,
            } => {
                let answer = match key.code {
                    KeyCode::Char('y' | 'Y') => Some(true),
                    KeyCode::Char('n' | 'N') | KeyCode::Esc => Some(false),
                    KeyCode::Enter => Some(default),
                    _ => None,
                };
                match answer {
                    Some(true) => self.perform(action),
                    Some(false) => self.status = Some("Cancelled.".to_owned()),
                    None => {
                        self.modal = Some(Modal::Confirm {
                            question,
                            default,
                            action,
                        })
                    }
                }
            }

            Modal::NewFile {
                path: file,
                mut content,
                mut line,
            } => match key.code {
                KeyCode::Esc => self.status = Some("Cancelled; nothing was saved.".to_owned()),
                KeyCode::Enter if line.trim().is_empty() => match self.vault.write(&file, &content)
                {
                    Ok(()) => {
                        self.status = Some(format!("Saved {}.", path::display(&file)));
                        self.select_path(&file);
                    }
                    Err(e) => {
                        self.status = Some(format!("Cannot save: {e}"));
                        self.modal = Some(Modal::NewFile {
                            path: file,
                            content,
                            line,
                        });
                    }
                },
                KeyCode::Enter => {
                    content.push_str(&expand_passwords(line.trim_end()));
                    content.push('\n');
                    self.modal = Some(Modal::NewFile {
                        path: file,
                        content,
                        line: Zeroizing::new(String::new()),
                    });
                }
                _ => {
                    edit_input(&mut line, key);
                    self.modal = Some(Modal::NewFile {
                        path: file,
                        content,
                        line,
                    });
                }
            },

            Modal::NewProperty { file, mut input } => match key.code {
                KeyCode::Esc => {}
                KeyCode::Enter => self.add_property(&file, &input),
                _ => {
                    edit_input(&mut input, key);
                    self.modal = Some(Modal::NewProperty { file, input });
                }
            },

            Modal::EditValue {
                file,
                line,
                name,
                mut area,
            } => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                match key.code {
                    KeyCode::Esc => self.status = Some("Not changed.".to_owned()),
                    KeyCode::Enter | KeyCode::Char('s') if ctrl => {
                        let value = Zeroizing::new(area.text());
                        self.save_value(&file, line, &value);
                    }
                    _ => {
                        area.input(key);
                        self.modal = Some(Modal::EditValue {
                            file,
                            line,
                            name,
                            area,
                        });
                    }
                }
            }

            Modal::RenameProperty {
                file,
                line,
                old,
                mut input,
            } => match key.code {
                KeyCode::Esc => self.status = Some("Not renamed.".to_owned()),
                KeyCode::Enter => self.rename_property(&file, line, &input),
                _ => {
                    edit_input(&mut input, key);
                    self.modal = Some(Modal::RenameProperty {
                        file,
                        line,
                        old,
                        input,
                    });
                }
            },
        }
        None
    }

    fn save_value(&mut self, file: &[String], index: usize, value: &str) {
        let Ok(text) = self.vault.read(file) else {
            self.status = Some("Cannot read the entry.".to_owned());
            return;
        };
        let value = expand_passwords(value);
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        if index >= lines.len() {
            return;
        }
        let before = lines.clone();
        fields::set_value(&mut lines, index, &value);
        if lines == before {
            self.status = Some("Not changed.".to_owned());
            return;
        }
        let mut new_text = Zeroizing::new(lines.join("\n"));
        if text.ends_with('\n') {
            new_text.push('\n');
        }
        self.status = Some(match self.vault.write(file, &new_text) {
            Ok(()) => "Saved.".to_owned(),
            Err(e) => format!("Cannot save: {e}"),
        });
    }

    fn rename_property(&mut self, file: &[String], index: usize, name: &str) {
        let name = name.trim();
        if name.is_empty() || name.contains(':') {
            self.status = Some("A property name cannot be empty or contain ':'.".to_owned());
            return;
        }
        let Ok(text) = self.vault.read(file) else {
            self.status = Some("Cannot read the entry.".to_owned());
            return;
        };
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let Some(renamed) = lines
            .get(index)
            .and_then(|line| fields::rename_property(line, name))
        else {
            return;
        };
        lines[index] = renamed;
        let mut new_text = Zeroizing::new(lines.join("\n"));
        if text.ends_with('\n') {
            new_text.push('\n');
        }
        self.status = Some(match self.vault.write(file, &new_text) {
            Ok(()) => format!("Renamed to {name}."),
            Err(e) => format!("Cannot save: {e}"),
        });
    }

    fn perform(&mut self, action: Pending) {
        match action {
            Pending::Delete(file) => match self.vault.delete(&file) {
                Ok(()) => {
                    self.status = Some(format!("{} has been deleted.", path::display(&file)));
                    self.focus = Focus::List;
                    self.reload();
                }
                Err(e) => self.status = Some(format!("Cannot delete: {e}")),
            },
            Pending::Save(file, text) => match self.vault.write(&file, &text) {
                Ok(()) => self.status = Some("Saved.".to_owned()),
                Err(e) => self.status = Some(format!("Cannot save: {e}")),
            },
        }
    }

    // ---- commands ------------------------------------------------------

    fn run_command(&mut self, input: &str) -> Option<Effect> {
        self.help = false;
        let (name, rest) = parse_command(input)?;
        match name.as_str() {
            "quit" | "q" => return Some(Effect::Quit),
            "help" => self.help = true,
            "lock" => self.lock_now(),
            "add" => self.add(&rest),
            "rm" => match self.target_file() {
                Some(file) => self.ask_delete(file),
                None => self.status = Some("Select an entry first.".to_owned()),
            },
            "rename" => self.rename(&rest),
            "edit" => {
                if self.target_file().is_none() {
                    self.status = Some("Select an entry first.".to_owned());
                } else if !rest.is_empty() {
                    return Some(Effect::Edit { program: rest });
                } else if let Some(program) = self.default_editor.clone() {
                    return Some(Effect::Edit { program });
                } else {
                    self.status = Some("Give the editor (/edit vim) or set EDITOR.".to_owned());
                }
            }
            _ => self.status = Some(format!("Unknown command /{name}; see /help")),
        }
        None
    }

    /// The folder new entries go to: the selected folder, or the folder of
    /// the selected entry.
    fn current_folder(&self) -> Vec<String> {
        let Some(target) = self.selection.clone() else {
            return Vec::new();
        };
        match self.vault.kind(&target) {
            Ok(Some(EntryKind::Folder)) => target,
            Ok(Some(EntryKind::File)) => target[..target.len() - 1].to_vec(),
            _ => Vec::new(),
        }
    }

    fn add(&mut self, name: &str) {
        if name.is_empty() {
            self.status = Some("Usage: /add name".to_owned());
            return;
        }
        let target = path::resolve(&self.current_folder(), name);
        match self.vault.kind(&target) {
            Ok(None) if !target.is_empty() => {
                self.modal = Some(Modal::NewFile {
                    path: target,
                    content: Zeroizing::new(String::new()),
                    line: Zeroizing::new(String::new()),
                });
            }
            Ok(_) => self.status = Some(format!("{} already exists.", path::display(&target))),
            Err(e) => self.status = Some(format!("Cannot add: {e}")),
        }
    }

    fn rename(&mut self, name: &str) {
        let Some(file) = self.target_file() else {
            self.status = Some("Select an entry first.".to_owned());
            return;
        };
        if name.is_empty() {
            self.status = Some("Usage: /rename name".to_owned());
            return;
        }
        let mut target = path::resolve(&file[..file.len() - 1], name);
        if let Ok(Some(EntryKind::Folder)) = self.vault.kind(&target) {
            target.push(file.last().unwrap().clone());
        }
        if target.is_empty() || target == file {
            return;
        }
        if !matches!(self.vault.kind(&target), Ok(None)) {
            self.status = Some(format!("{} already exists.", path::display(&target)));
            return;
        }
        match self.vault.rename(&file, &target) {
            Ok(()) => {
                self.status = Some(format!("Renamed to {}.", path::display(&target)));
                self.select_path(&target);
            }
            Err(e) => self.status = Some(format!("Cannot rename: {e}")),
        }
    }

    /// Runs the editor on the selected entry; the main loop calls this with
    /// the full-screen UI suspended.
    pub fn edit(&mut self, program: &str) {
        let Some(file) = self.target_file() else {
            return;
        };
        let Ok(original) = self.vault.read(&file) else {
            self.status = Some("Cannot read the entry.".to_owned());
            return;
        };
        match edit_text(self.editor.as_ref(), program, &original) {
            Ok(updated) if *updated == *original => self.status = Some("No changes.".to_owned()),
            Ok(updated) => {
                self.modal = Some(Modal::Confirm {
                    question: "Save the changes?".to_owned(),
                    default: true,
                    action: Pending::Save(file, updated),
                })
            }
            Err(e) => self.status = Some(format!("Cannot run the editor: {e}")),
        }
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
