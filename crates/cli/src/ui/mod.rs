//! State and key handling of the text UI. Drawing is in `view`.
//!
//! - A narrow bar on the far left switches the left panel between the file
//!   tree (Ctrl+E) and search (Ctrl+F), like an editor's activity bar.
//! - Typing in the file tree jumps to the item starting with the text.
//! - In the entry, Enter on a property name copies its value; Enter on the
//!   value opens a multi-line editor over the panels; F2 renames.
//! - The prompt at the bottom takes the few commands (`/add`, `/rm`, …),
//!   confirmations and the password when locked.
//!
//! The panels are components (`tree`, `entry`, `text_panel`) that turn keys
//! into actions; this module holds the state and routes keys, and the
//! actions are carried out in `list` (the left panel), `content` (the entry),
//! `modal` (prompts, the value editor, the menu) and `commands` (`/add`, …).

mod commands;
mod content;
mod entry;
mod help;
mod list;
mod modal;
mod outline;
mod text_panel;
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
use crate::fields;
use crate::input::LineInput;
use crate::keymap::{self, Command, Context};
use crate::lock::IdleLock;
use crate::textarea::TextArea;

use entry::EntryAction;
pub use entry::{
    parts as entry_parts, reveal_line, rows as entry_rows, EntryPanel, MenuItem, Part,
};
pub use help::{help_rows, HELP};
pub use modal::{Modal, Pending};
pub use outline::Outline;
use text_panel::TextAction;
pub use text_panel::TextPanel;
use tree::TreeAction;
pub use tree::{Row, Tree};

pub const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(10);

/// What the left panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Files,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The activity bar: ↑↓ choose the view.
    Bar,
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
    /// The entry panel for text that is not YAML, while it has the focus.
    pub(crate) text_panel: Option<TextPanel>,
    /// Whether text that is not YAML shows its secrets.
    pub(crate) text_revealed: bool,
    /// The entry the reveals (`entry.revealed`, `text_revealed`) were made
    /// in; they are forgotten when another entry is shown or the focus
    /// leaves it.
    revealed_in: Option<Vec<String>>,
    pub(crate) focus: Focus,
    /// Where the command prompt returns to.
    command_return: Focus,
    pub(crate) help: bool,
    /// The first row of the help shown.
    pub(crate) help_scroll: usize,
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

/// Tells versions of an entry's text apart, to notice a change made
/// meanwhile (by the browser, another pwd, a pull).
pub(crate) fn version_of(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl Ui {
    pub fn new(
        vault: Vault<FolderStore>,
        clipboard: Box<dyn Clipboard>,
        editor: Box<dyn Editor>,
        default_editor: Option<String>,
        lock_timeout: Duration,
        changes: Arc<Changes>,
    ) -> Self {
        let mut ui = Self {
            vault,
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
            text_panel: None,
            text_revealed: false,
            revealed_in: None,
            focus: Focus::List,
            command_return: Focus::List,
            help: false,
            help_scroll: 0,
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
            Err(e) => self.say(format!("Cannot list the vault: {e}")),
        }
    }

    /// Shows `message` in the status line.
    fn say(&mut self, message: impl Into<String>) {
        self.status = Some(message.into());
    }

    pub fn is_locked(&self) -> bool {
        self.lock.is_locked()
    }

    // ---- the left panel ------------------------------------------------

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
            self.forget_other_reveals();
            self.sync_text_panel();
        }
    }

    /// Tells the browser that the vault changed.
    fn changed(&mut self) {
        self.changes.bump();
        self.seen = self.changes.version();
    }

    /// Locks: the key goes, and with it every decrypted name, text and
    /// message; only the unlock prompt is left.
    fn lock_now(&mut self) {
        if let Err(e) = self.vault.lock() {
            self.say(format!("Cannot lock: {e}"));
            return;
        }
        self.lock.lock();
        self.clipboard.clear_now();
        // no decrypted name, text or message stays while locked
        self.files.clear();
        self.search.clear();
        // the search is forgotten too: back to the files after unlocking
        self.query.clear();
        self.view = View::Files;
        self.command.clear();
        self.selection = None;
        self.revealed_in = None;
        self.entry = EntryPanel::default();
        self.text_panel = None;
        self.text_revealed = false;
        self.help = false;
        self.status = None;
        if matches!(self.focus, Focus::Content | Focus::Prompt) {
            self.focus = Focus::List;
        }
        self.modal = Some(Modal::Unlock {
            input: LineInput::new(),
        });
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Option<Effect> {
        self.remember_selection();
        let effect = self.handle_key(key);
        self.remember_selection();
        if matches!(self.focus, Focus::Bar | Focus::List | Focus::Search) {
            self.text_panel = None;
        }
        self.forget_other_reveals();
        effect
    }

    /// Reveals hold for the entry they were made in, while it has the
    /// focus (or a dialog or command over it): never for another entry.
    fn forget_other_reveals(&mut self) {
        let in_entry = self.focus == Focus::Content
            || self.focus == Focus::Prompt && self.command_return == Focus::Content;
        let shown = if in_entry { self.selected_file() } else { None };
        if shown != self.revealed_in {
            let had = !self.entry.revealed.is_empty() || self.text_revealed;
            self.entry.revealed.clear();
            self.text_revealed = false;
            self.revealed_in = shown;
            if had {
                self.sync_text_panel();
            }
        }
    }

    /// Keeps what commands act on while a command is typed.
    fn remember_selection(&mut self) {
        if self.modal.is_none() && self.focus != Focus::Prompt {
            if let Some(row) = self.selected_row() {
                self.selection = Some(row.path);
            }
        }
    }

    /// The focused element, whose key bindings apply; `None` while a
    /// dialog or the prompt takes the keys.
    pub fn context(&self) -> Option<Context> {
        if self.modal.is_some() {
            return None;
        }
        Some(match self.focus {
            Focus::Prompt => return None,
            Focus::Bar => Context::Bar,
            Focus::Search => Context::SearchBox,
            Focus::List if self.view == View::Search => Context::SearchList,
            Focus::List => Context::FileList,
            Focus::Content => match (&self.text_panel, self.text()) {
                (Some(panel), _) => panel.context(),
                (None, Some(text)) => self.entry.context(&text),
                (None, None) => Context::TextView,
            },
        })
    }

    fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        self.lock.touch();
        if self.focus == Focus::Content && self.text_panel.is_none() {
            self.sync_text_panel();
        }
        // the help takes Esc and the scroll keys; other keys close it
        if self.help && self.modal.is_none() && self.focus != Focus::Prompt {
            let last = help_rows().saturating_sub(1);
            match key.code {
                KeyCode::Esc => self.help = false,
                KeyCode::Up => self.help_scroll = self.help_scroll.saturating_sub(1),
                KeyCode::Down => self.help_scroll = (self.help_scroll + 1).min(last),
                KeyCode::PageUp => self.help_scroll = self.help_scroll.saturating_sub(10),
                KeyCode::PageDown => self.help_scroll = (self.help_scroll + 10).min(last),
                _ => {
                    self.help = false;
                    return self.handle_key(key);
                }
            }
            return None;
        }
        let Some(context) = self.context() else {
            // dialogs and the prompt read the keys themselves; quitting
            // still works
            if keymap::command(Context::Global, key) == Some(Command::Quit) {
                return Some(Effect::Quit);
            }
            return if self.modal.is_some() {
                self.on_modal_key(key)
            } else {
                self.on_prompt_key(key)
            };
        };
        self.status = None;
        match keymap::command(context, key) {
            Some(command) => self.run(command),
            None => {
                self.on_typing(key);
                None
            }
        }
    }

    /// Runs a command of the focused element.
    fn run(&mut self, command: Command) -> Option<Effect> {
        match command {
            Command::Quit => return Some(Effect::Quit),
            Command::Lock => self.lock_now(),
            Command::ShowSearch => self.show_search(),
            Command::FocusNext => self.cycle_focus(true),
            Command::FocusPrevious => self.cycle_focus(false),
            _ => match self.focus {
                Focus::Bar => self.on_bar_command(command),
                Focus::List => self.on_list_command(command),
                Focus::Search => self.on_search_command(command),
                Focus::Content => self.on_content_command(command),
                Focus::Prompt => {}
            },
        }
        None
    }

    /// A key no binding takes: text typed into the focused input.
    fn on_typing(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match self.focus {
            Focus::Search => {
                let before = self.query.text().to_owned();
                self.query.handle(key);
                if self.query.text() != before {
                    self.search.selected = 0;
                    self.help = false;
                }
            }
            // typing in the matches goes back to the search box
            Focus::List if self.view == View::Search => {
                if !ctrl && matches!(key.code, KeyCode::Char(_) | KeyCode::Backspace) {
                    self.focus = Focus::Search;
                    self.on_typing(key);
                }
            }
            Focus::List => match key.code {
                KeyCode::Char(c) if !ctrl => self.files.type_char(c, ""),
                KeyCode::Backspace => self.files.backspace(""),
                _ => {}
            },
            Focus::Content => {
                if let Some(panel) = &mut self.text_panel {
                    panel.input(key);
                }
            }
            Focus::Bar | Focus::Prompt => {}
        }
    }

    fn start_command(&mut self) {
        self.command_return = self.focus;
        self.command = LineInput::with("/");
        self.focus = Focus::Prompt;
        self.files.typeahead.clear();
    }

    /// Tab and Shift+Tab move the focus around the panels: the activity
    /// bar, the left panel, then the entry when one can be opened.
    fn cycle_focus(&mut self, forward: bool) {
        self.files.typeahead.clear();
        let entry_opens = self.text().is_some() || self.plain_text().is_some();
        let next = match (self.focus, forward) {
            (Focus::Bar, true) => Focus::List,
            (Focus::List | Focus::Search, true) if entry_opens => Focus::Content,
            (Focus::List | Focus::Search, true) => Focus::Bar,
            (Focus::Content, true) => Focus::Bar,
            (Focus::Bar, false) if entry_opens => Focus::Content,
            (Focus::Bar, false) => Focus::List,
            (Focus::List | Focus::Search, false) => Focus::Bar,
            (Focus::Content, false) => Focus::List,
            (Focus::Prompt, _) => return,
        };
        match next {
            Focus::Content => self.open_content(),
            // the search view starts at the search box while there are no
            // matches to go through
            Focus::List if self.view == View::Search && self.rows().is_empty() => {
                self.focus = Focus::Search;
            }
            Focus::List if self.view == View::Search && forward => self.focus = Focus::Search,
            other => self.focus = other,
        }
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
            Err(e) => self.say(format!("Cannot save: {e}")),
        }
    }

    // ---- commands ------------------------------------------------------
}

#[cfg(test)]
mod tests;
