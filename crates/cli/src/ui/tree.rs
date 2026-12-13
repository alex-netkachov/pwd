//! The left panel's list: the folder tree, or the entries matching the
//! filter, with type-ahead.

use std::collections::{BTreeSet, HashMap};

use pwd_vault::{path, EntryKind, Item};
use zeroize::Zeroizing;

use crate::keymap::Command;
use crate::scroll::Scroll;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub path: Vec<String>,
    pub kind: EntryKind,
    pub depth: usize,
    pub label: String,
    pub expanded: bool,
}

/// What the list asks of the rest of the UI.
#[derive(Debug, PartialEq, Eq)]
pub enum TreeAction {
    None,
    /// Focus the filter.
    ToFilter,
    /// Show the selected entry in the right panel.
    Open,
    Delete(Vec<String>),
    /// `/` typed: start a command.
    Command,
}

#[derive(Default)]
pub struct Tree {
    items: Vec<Item>,
    expanded: BTreeSet<Vec<String>>,
    pub selected: usize,
    /// Text typed in the list to jump to an item.
    pub typeahead: String,
    /// Searchable text of each entry (see `fields::searchable`); entries
    /// match the filter by path or by this text.
    index: HashMap<Vec<String>, Zeroizing<String>>,
    /// Which rows are visible.
    pub scroll: Scroll,
}

impl Tree {
    pub fn set_items(&mut self, items: Vec<Item>, filter: &str) {
        self.items = items;
        let count = self.rows(filter).len();
        self.selected = self.selected.min(count.saturating_sub(1));
    }

    /// Forgets every name and text, for locking.
    pub fn clear(&mut self) {
        self.items.clear();
        self.expanded.clear();
        self.index.clear();
        self.selected = 0;
        self.typeahead.clear();
    }

    pub fn set_index(&mut self, index: HashMap<Vec<String>, Zeroizing<String>>) {
        self.index = index;
    }

    pub fn index_entry(&mut self, path: Vec<String>, text: Zeroizing<String>) {
        self.index.insert(path, text);
    }

    /// The folder tree when the filter is empty; otherwise the entries
    /// from all folders whose path or searchable text contains the filter.
    pub fn rows(&self, filter: &str) -> Vec<Row> {
        if !filter.is_empty() {
            let typed = filter.to_lowercase();
            let mut rows: Vec<Row> = self
                .items
                .iter()
                .filter(|i| i.kind == EntryKind::File)
                .filter(|i| !i.path.iter().any(|s| path::is_hidden(s)))
                .filter(|i| {
                    i.path.join("/").to_lowercase().contains(&typed)
                        || self.index.get(&i.path).is_some_and(|t| t.contains(&typed))
                })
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

    /// Expands the folders above `target` and selects it in the tree.
    pub fn reveal(&mut self, target: &[String]) -> bool {
        for depth in 1..target.len() {
            self.expanded.insert(target[..depth].to_vec());
        }
        match self.rows("").iter().position(|r| r.path == target) {
            Some(index) => {
                self.selected = index;
                true
            }
            None => false,
        }
    }

    /// Jumps to the first item starting with the typed text, like file
    /// managers do.
    fn jump(&mut self, filter: &str) {
        let typed = self.typeahead.to_lowercase();
        if let Some(index) = self
            .rows(filter)
            .iter()
            .position(|r| r.label.to_lowercase().starts_with(&typed))
        {
            self.selected = index;
        }
    }

    /// Typing jumps to the item starting with the typed text.
    pub fn type_char(&mut self, c: char, filter: &str) {
        self.typeahead.push(c);
        self.jump(filter);
    }

    pub fn backspace(&mut self, filter: &str) {
        self.typeahead.pop();
        if !self.typeahead.is_empty() {
            self.jump(filter);
        }
    }

    pub fn on_command(&mut self, command: Command, filter: &str) -> TreeAction {
        let rows = self.rows(filter);
        let Some(row) = rows.get(self.selected).cloned() else {
            return TreeAction::ToFilter;
        };

        // while typing, `/` is typed, and Enter and Esc only end the typing
        if !self.typeahead.is_empty() {
            match command {
                Command::OpenPrompt => {
                    self.type_char('/', filter);
                    return TreeAction::None;
                }
                Command::Open | Command::Back => {
                    self.typeahead.clear();
                    return TreeAction::None;
                }
                _ => self.typeahead.clear(),
            }
        }

        match command {
            Command::Up if self.selected == 0 => return TreeAction::ToFilter,
            Command::Up => self.selected -= 1,
            Command::Down if self.selected + 1 < rows.len() => self.selected += 1,
            Command::PageDown => self.selected = self.scroll.page_down(self.selected, rows.len()),
            Command::PageUp => self.selected = self.scroll.page_up(self.selected),
            Command::Expand | Command::Open if row.kind == EntryKind::Folder => {
                if row.expanded && command == Command::Expand {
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
            Command::Open => return TreeAction::Open,
            Command::Collapse if row.kind == EntryKind::Folder && row.expanded => {
                self.expanded.remove(&row.path);
            }
            Command::Collapse if row.depth > 0 => {
                let parent = &row.path[..row.path.len() - 1];
                if let Some(index) = rows.iter().position(|r| r.path == parent) {
                    self.selected = index;
                }
            }
            Command::Back => return TreeAction::ToFilter,
            Command::DeleteEntry if row.kind == EntryKind::File => {
                return TreeAction::Delete(row.path)
            }
            Command::OpenPrompt => return TreeAction::Command,
            _ => {}
        }
        TreeAction::None
    }
}
