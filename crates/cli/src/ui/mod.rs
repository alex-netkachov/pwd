//! State and key handling of the text UI. Drawing is in `view.rs`.
//!
//! - A narrow bar on the far left switches the left panel between the file
//!   tree (Ctrl+E) and search (Ctrl+F), like an editor's activity bar.
//! - Typing in the file tree jumps to the item starting with the text.
//! - In the entry, Enter on a property name copies its value; Enter on the
//!   value opens a multi-line editor over the panels; F2 renames.
//! - The prompt at the bottom takes the few commands (`/add`, `/rm`, …),
//!   confirmations and the password when locked.
//!
//! The panels are components (`tree`, `entry`) that turn keys into
//! actions; this module routes keys to them and reads and writes the vault.

mod entry;
mod modal;
mod tree;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use pwd_server::Changes;
use pwd_store::FolderStore;
use pwd_vault::{path, EntryKind, NotYaml, Vault, VaultError};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use zeroize::Zeroizing;

use crate::clipboard::Clipboard;
use crate::editor::{edit_text, Editor};
use crate::input::LineInput;
use crate::lock::IdleLock;
use crate::textarea::TextArea;
use crate::{fields, generator};

use entry::EntryAction;
pub use entry::{Column, EntryPanel};
pub use modal::{Modal, Pending};
use tree::TreeAction;
pub use tree::{Row, Tree};

pub const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(10);

pub const HELP: &str = "\
Ctrl+E shows the files, Ctrl+F searches all folders.
Files: type to jump to an item; → opens a folder or the entry,
← goes back. Del deletes the selected entry.
Search: type, ↓ moves into the matches, ↑ back to the search.
Entry: ↑↓ choose a property. Enter on the name copies the value
for 10 seconds; → then Enter edits the value in an editor where
Ctrl+Enter (or Ctrl+S) saves and Esc cancels; *** generates a
password. F2 renames the property. Shift+↑↓ moves it, Shift+←→
nests it. The last row adds a property. Ctrl+R shows passwords.
Ctrl+L locks, Ctrl+Q quits.

Commands: type / in a list or the entry, then:

/add name       new entry; type it line by line, an empty
                line saves, *** becomes a generated password
/edit [editor]  edit the selected entry ($EDITOR by default)
/rename name    rename or move the selected entry
/rm             delete the selected entry
/export path    write the selected entry, decrypted, to a new file
/web            open the vault in the browser
/lock           lock now
/quit           exit";

/// What the left panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Files,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The list of the current view.
    List,
    /// The search box.
    Search,
    Content,
    /// The command prompt at the bottom.
    Prompt,
}

/// What the main loop must do outside the UI.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Quit,
    /// Leave the full-screen UI, run the editor, call `Ui::edit`, return.
    Edit {
        program: String,
    },
    /// Start the local web server, if not running, and open the browser.
    Web,
}

pub struct Ui {
    vault: Vault<FolderStore>,
    password: Zeroizing<String>,
    clipboard: Box<dyn Clipboard>,
    editor: Box<dyn Editor>,
    default_editor: Option<String>,
    pub(crate) lock: IdleLock,
    pub(crate) view: View,
    pub(crate) files: Tree,
    pub(crate) search: Tree,
    pub(crate) query: LineInput,
    pub(crate) command: LineInput,
    pub(crate) entry: EntryPanel,
    pub(crate) focus: Focus,
    /// Where the command prompt returns to.
    command_return: Focus,
    pub(crate) help: bool,
    pub(crate) status: Option<String>,
    pub(crate) modal: Option<Modal>,
    /// The entry or folder commands act on: the last one selected or
    /// previewed, kept while a command is typed.
    selection: Option<Vec<String>>,
    /// Shared with the web server: goes up when either side writes.
    changes: Arc<Changes>,
    /// The change count this UI has caught up with.
    seen: u64,
}

/// Creates `path` with `bytes`; fails when it exists. On Unix only the
/// user can read it.
fn write_new_file(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// `/name rest` → `(name, rest)`.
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

impl Ui {
    pub fn new(
        vault: Vault<FolderStore>,
        password: Zeroizing<String>,
        clipboard: Box<dyn Clipboard>,
        editor: Box<dyn Editor>,
        default_editor: Option<String>,
        lock_timeout: Duration,
        changes: Arc<Changes>,
    ) -> Self {
        let mut ui = Self {
            vault,
            password,
            clipboard,
            editor,
            default_editor,
            lock: IdleLock::new(lock_timeout),
            view: View::Files,
            files: Tree::default(),
            search: Tree::default(),
            query: LineInput::new(),
            command: LineInput::new(),
            entry: EntryPanel::default(),
            focus: Focus::List,
            command_return: Focus::List,
            help: false,
            status: None,
            modal: None,
            selection: None,
            seen: changes.version(),
            changes,
        };
        ui.reload();
        ui
    }

    fn reload(&mut self) {
        match self.vault.list(&[], true) {
            Ok(listing) => {
                if listing.undecryptable > 0 {
                    self.status = Some(format!(
                        "{} entries do not decrypt with this password and are hidden.",
                        listing.undecryptable
                    ));
                }
                // search also looks inside entries, except at secret values
                let index: HashMap<Vec<String>, Zeroizing<String>> = listing
                    .items
                    .iter()
                    .filter(|i| i.kind == EntryKind::File)
                    .filter_map(|i| {
                        let text = self.vault.read(&i.path).ok()?;
                        Some((i.path.clone(), Zeroizing::new(fields::searchable(&text))))
                    })
                    .collect();
                self.search.set_index(index);
                let query = self.query.text().to_owned();
                self.search.set_items(listing.items.clone(), &query);
                self.files.set_items(listing.items, "");
            }
            Err(e) => self.status = Some(format!("Cannot list the vault: {e}")),
        }
    }

    pub fn is_locked(&self) -> bool {
        self.lock.is_locked()
    }

    // ---- the left panel ------------------------------------------------

    pub fn tree(&self) -> &Tree {
        match self.view {
            View::Files => &self.files,
            View::Search => &self.search,
        }
    }

    fn tree_mut(&mut self) -> &mut Tree {
        match self.view {
            View::Files => &mut self.files,
            View::Search => &mut self.search,
        }
    }

    /// The rows of the current view: the folder tree, or the matches of
    /// the search (none while it is empty).
    pub fn rows(&self) -> Vec<Row> {
        match self.view {
            View::Files => self.files.rows(""),
            View::Search if self.query.is_empty() => Vec::new(),
            View::Search => self.search.rows(self.query.text()),
        }
    }

    /// Whether the list shows a selection; while typing a search, the
    /// first match is previewed.
    pub fn shows_selection(&self) -> bool {
        !self.rows().is_empty()
    }

    pub fn selected_row(&self) -> Option<Row> {
        self.rows().into_iter().nth(self.tree().selected)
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

    /// Shows `target` in the file tree and selects it.
    fn select_path(&mut self, target: &[String]) {
        self.view = View::Files;
        self.reload();
        if self.files.reveal(target) {
            self.focus = Focus::List;
            self.selection = Some(target.to_vec());
        }
    }

    fn show_files(&mut self) {
        self.view = View::Files;
        self.focus = Focus::List;
    }

    fn show_search(&mut self) {
        self.view = View::Search;
        self.focus = Focus::Search;
    }

    fn open_content(&mut self) {
        if self.binary_size().is_some() {
            self.status = Some("A binary entry can only be exported: /export path".to_owned());
            return;
        }
        if let Some((_, e)) = self.plain_text() {
            self.status = Some(format!(
                "Not a YAML entry ({e}); it can only be viewed and exported: /export path"
            ));
            return;
        }
        self.focus = Focus::Content;
        self.entry.open();
    }

    /// Writes the selected entry, decrypted, to a new file on disk.
    fn export(&mut self, to: &str) {
        let Some(file) = self.target_file() else {
            self.status = Some("Select an entry first.".to_owned());
            return;
        };
        if to.is_empty() {
            self.status = Some("Usage: /export path".to_owned());
            return;
        }
        let bytes = match self.vault.read_bytes(&file) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.status = Some(format!("Cannot read the entry: {e}"));
                return;
            }
        };
        self.status = Some(match write_new_file(std::path::Path::new(to), &bytes) {
            Ok(()) => format!(
                "Exported {} to {to} ({} bytes, not encrypted).",
                path::display(&file),
                bytes.len()
            ),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                format!("{to} already exists; nothing was written.")
            }
            Err(e) => format!("Cannot export: {e}"),
        });
    }

    // ---- events --------------------------------------------------------

    /// Call regularly: locks the UI when idle for too long, and lists the
    /// vault again after the browser changed it.
    pub fn on_tick(&mut self) {
        if self.lock.poll() {
            self.lock_now();
        }
        let version = self.changes.version();
        if version != self.seen && !self.is_locked() {
            self.seen = version;
            self.reload();
        }
    }

    /// Tells the browser that the vault changed.
    fn changed(&mut self) {
        self.changes.bump();
        self.seen = self.changes.version();
    }

    fn lock_now(&mut self) {
        self.lock.lock();
        self.entry.revealed = false;
        self.help = false;
        self.files.typeahead.clear();
        // no decrypted text stays in memory while locked
        self.search.set_index(HashMap::new());
        self.modal = Some(Modal::Unlock {
            input: LineInput::new(),
        });
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Option<Effect> {
        self.remember_selection();
        let effect = self.handle_key(key);
        self.remember_selection();
        effect
    }

    /// Keeps what commands act on while a command is typed.
    fn remember_selection(&mut self) {
        if self.modal.is_none() && self.focus != Focus::Prompt {
            if let Some(row) = self.selected_row() {
                self.selection = Some(row.path);
            }
        }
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
                KeyCode::Char('l') => {
                    self.lock_now();
                    return None;
                }
                KeyCode::Char('r') => {
                    self.entry.revealed = !self.entry.revealed;
                    return None;
                }
                KeyCode::Char('f') => {
                    self.show_search();
                    return None;
                }
                KeyCode::Char('e') => {
                    self.show_files();
                    return None;
                }
                // other Ctrl keys may edit an input (Ctrl+W, Ctrl+←, …)
                _ => {}
            }
        }
        match self.focus {
            Focus::List => self.on_list_key(key),
            Focus::Search => self.on_search_key(key),
            Focus::Content => self.on_content_key(key),
            Focus::Prompt => self.on_prompt_key(key),
        }
    }

    fn start_command(&mut self) {
        self.command_return = self.focus;
        self.command = LineInput::with("/");
        self.focus = Focus::Prompt;
        self.files.typeahead.clear();
    }

    fn on_search_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match key.code {
            KeyCode::Esc => self.query.clear(),
            KeyCode::Down if !self.rows().is_empty() => {
                self.focus = Focus::List;
                self.search.selected = 0;
            }
            KeyCode::Enter => match self.rows().first() {
                Some(row) if row.kind == EntryKind::File => {
                    self.search.selected = 0;
                    self.open_content();
                }
                _ => {}
            },
            _ => {
                let before = self.query.text().to_owned();
                self.query.handle(key);
                if self.query.text() != before {
                    self.search.selected = 0;
                    self.help = false;
                }
            }
        }
        None
    }

    fn on_list_key(&mut self, key: KeyEvent) -> Option<Effect> {
        // typing in the matches goes back to the search box
        let typing =
            matches!(key.code, KeyCode::Char(c) if c != '/') || key.code == KeyCode::Backspace;
        if self.view == View::Search && typing {
            self.focus = Focus::Search;
            return self.on_search_key(key);
        }

        let filter = match self.view {
            View::Files => String::new(),
            View::Search => self.query.text().to_owned(),
        };
        match self.tree_mut().on_key(key, &filter) {
            TreeAction::None => {}
            TreeAction::ToFilter => {
                if self.view == View::Search {
                    self.focus = Focus::Search;
                }
            }
            TreeAction::Open => self.open_content(),
            TreeAction::Delete(file) => self.ask_delete(file),
            TreeAction::Command => self.start_command(),
        }
        None
    }

    fn on_content_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let (Some(file), Some(text)) = (self.selected_file(), self.text()) else {
            self.focus = Focus::List;
            return None;
        };
        match self.entry.on_key(key, &text) {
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
                });
            }
            EntryAction::Rename { line, old } => {
                self.modal = Some(Modal::RenameProperty {
                    file,
                    line,
                    input: LineInput::with(&old),
                    old,
                });
            }
            EntryAction::AddProperty(first) => {
                self.modal = Some(Modal::NewProperty {
                    file,
                    input: LineInput::with(&first.map(String::from).unwrap_or_default()),
                });
            }
            EntryAction::Save(updated) => self.write(&file, &updated, None),
            EntryAction::Delete => self.ask_delete(file),
            EntryAction::Command => self.start_command(),
            EntryAction::Message(message) => self.status = Some(message.to_owned()),
        }
        None
    }

    fn on_prompt_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match key.code {
            KeyCode::Esc => {
                self.command.clear();
                self.focus = self.command_return;
            }
            KeyCode::Enter => {
                let input = self.command.text().to_owned();
                self.command.clear();
                self.focus = self.command_return;
                return self.run_command(&input);
            }
            _ => {
                self.command.handle(key);
                if self.command.is_empty() {
                    self.focus = self.command_return;
                }
            }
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

    /// Writes an entry and reports the result in the status line.
    fn write(&mut self, file: &[String], text: &str, done: Option<String>) {
        match self.vault.write(file, text) {
            Ok(()) => {
                self.changed();
                let searchable = Zeroizing::new(fields::searchable(text));
                self.search.index_entry(file.to_vec(), searchable);
                if done.is_some() {
                    self.status = done;
                }
            }
            Err(e) => self.status = Some(format!("Cannot save: {e}")),
        }
    }

    fn on_modal_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match self.modal.take()? {
            Modal::Unlock { mut input } => match key.code {
                KeyCode::Enter if input.text() == self.password.as_str() => {
                    self.lock.unlock();
                    self.status = None;
                    self.reload();
                }
                KeyCode::Enter => {
                    self.status = Some("Wrong password.".to_owned());
                    self.modal = Some(Modal::Unlock {
                        input: LineInput::new(),
                    });
                }
                _ => {
                    input.handle(key);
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
                KeyCode::Enter if line.text().trim().is_empty() => {
                    match self.vault.write(&file, &content) {
                        Ok(()) => {
                            self.changed();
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
                    }
                }
                KeyCode::Enter => {
                    content.push_str(&expand_passwords(line.text().trim_end()));
                    content.push('\n');
                    self.modal = Some(Modal::NewFile {
                        path: file,
                        content,
                        line: LineInput::new(),
                    });
                }
                _ => {
                    line.handle(key);
                    self.modal = Some(Modal::NewFile {
                        path: file,
                        content,
                        line,
                    });
                }
            },

            Modal::NewProperty { file, mut input } => match key.code {
                KeyCode::Esc => {}
                KeyCode::Enter => self.add_property(&file, input.text()),
                _ => {
                    input.handle(key);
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
                KeyCode::Enter => self.rename_property(&file, line, input.text()),
                _ => {
                    input.handle(key);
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
        let updated = entry::with_new_property(&text, name);
        self.write(file, &updated, Some(format!("Added {name}.")));
        self.entry.line = updated.lines().count() - 1;
        self.entry.column = Column::Value;
    }

    fn save_value(&mut self, file: &[String], line: usize, value: &str) {
        let Ok(text) = self.vault.read(file) else {
            self.status = Some("Cannot read the entry.".to_owned());
            return;
        };
        match entry::with_value(&text, line, &expand_passwords(value)) {
            Some(updated) if *updated != *text => self.write(file, &updated, Some("Saved.".into())),
            _ => self.status = Some("Not changed.".to_owned()),
        }
    }

    fn rename_property(&mut self, file: &[String], line: usize, name: &str) {
        let name = name.trim();
        if name.is_empty() || name.contains(':') {
            self.status = Some("A property name cannot be empty or contain ':'.".to_owned());
            return;
        }
        let Ok(text) = self.vault.read(file) else {
            self.status = Some("Cannot read the entry.".to_owned());
            return;
        };
        if let Some(updated) = entry::with_name(&text, line, name) {
            self.write(file, &updated, Some(format!("Renamed to {name}.")));
        }
    }

    fn perform(&mut self, action: Pending) {
        match action {
            Pending::Delete(file) => match self.vault.delete(&file) {
                Ok(()) => {
                    self.changed();
                    self.status = Some(format!("{} has been deleted.", path::display(&file)));
                    self.focus = Focus::List;
                    self.reload();
                }
                Err(e) => self.status = Some(format!("Cannot delete: {e}")),
            },
            Pending::Save(file, text) => self.write(&file, &text, Some("Saved.".into())),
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
            "web" => return Some(Effect::Web),
            "add" => self.add(&rest),
            "rm" => match self.target_file() {
                Some(file) => self.ask_delete(file),
                None => self.status = Some("Select an entry first.".to_owned()),
            },
            "rename" => self.rename(&rest),
            "export" => self.export(&rest),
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
                    line: LineInput::new(),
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
                self.changed();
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
mod tests;
