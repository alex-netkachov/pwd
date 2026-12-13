//! The left panel: the file tree or the search, and the bar that switches
//! between them.

use super::*;

impl Ui {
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

    pub(super) fn selected_file(&self) -> Option<Vec<String>> {
        self.selected_row()
            .filter(|r| r.kind == EntryKind::File)
            .map(|r| r.path)
    }

    /// The file commands act on.
    pub(super) fn target_file(&self) -> Option<Vec<String>> {
        let target = self.selection.clone()?;
        matches!(self.vault.kind(&target), Ok(Some(EntryKind::File))).then_some(target)
    }

    /// Shows `target` in the file tree and selects it.
    pub(super) fn select_path(&mut self, target: &[String]) {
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

    pub(super) fn show_search(&mut self) {
        self.view = View::Search;
        self.focus = Focus::Search;
    }

    /// The activity bar lists the views.
    pub(super) fn on_bar_command(&mut self, command: Command) {
        match command {
            Command::SelectFiles => self.view = View::Files,
            Command::SelectSearch => self.view = View::Search,
            Command::EnterView => match self.view {
                View::Files => self.show_files(),
                View::Search => self.show_search(),
            },
            Command::OpenPrompt => self.start_command(),
            _ => {}
        }
    }

    pub(super) fn on_search_command(&mut self, command: Command) {
        match command {
            Command::ClearSearch => self.query.clear(),
            Command::ToMatches if !self.rows().is_empty() => {
                self.focus = Focus::List;
                self.search.selected = 0;
            }
            Command::Open => match self.rows().first() {
                Some(row) if row.kind == EntryKind::File => {
                    self.search.selected = 0;
                    self.open_content();
                }
                _ => {}
            },
            _ => {}
        }
    }

    pub(super) fn on_list_command(&mut self, command: Command) {
        let filter = match self.view {
            View::Files => String::new(),
            View::Search => self.query.text().to_owned(),
        };
        match self.tree_mut().on_command(command, &filter) {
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
    }
}
