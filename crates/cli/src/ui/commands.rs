//! The `/` commands typed in the prompt.

use super::*;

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

/// Whether `target`, a file that does not exist yet, would be inside
/// `folder`. Its folder is compared once resolved (links, `..`, relative
/// paths); a folder that does not exist is not inside (writing fails).
fn inside(target: &std::path::Path, folder: &std::path::Path) -> bool {
    let target = match std::env::current_dir() {
        Ok(current) => current.join(target),
        Err(_) => return true,
    };
    let parent = target.parent().unwrap_or(&target);
    match (parent.canonicalize(), folder.canonicalize()) {
        (Ok(parent), Ok(folder)) => parent.starts_with(folder),
        (Err(_), _) => false,
        (_, Err(_)) => true,
    }
}

/// `/name rest` → `(name, rest)`.
fn parse_command(input: &str) -> Option<(String, String)> {
    let rest = input.trim().strip_prefix('/')?;
    let (name, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    (!name.is_empty()).then(|| (name.to_lowercase(), rest.trim().to_owned()))
}

impl Ui {
    /// Writes the selected entry, decrypted, to a new file on disk.
    fn export(&mut self, to: &str) {
        let Some(file) = self.target_file() else {
            self.say("Select an entry first.");
            return;
        };
        if to.is_empty() {
            self.say("Usage: /export path");
            return;
        }
        if inside(std::path::Path::new(to), self.vault.store().root()) {
            self.status = Some(
                "That is inside the vault folder, which may be synced; export somewhere else."
                    .to_owned(),
            );
            return;
        }
        let bytes = match self.vault.read_bytes(&file) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.say(format!("Cannot read the entry: {e}"));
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

    pub(super) fn run_command(&mut self, input: &str) -> Option<Effect> {
        self.help = false;
        let (name, rest) = parse_command(input)?;
        match name.as_str() {
            "quit" | "q" => return Some(Effect::Quit),
            "help" => {
                self.help = true;
                self.help_scroll = 0;
            }
            "lock" => self.lock_now(),
            "web" => return Some(Effect::Web),
            "add" => self.add(&rest),
            "rm" => match self.target_file() {
                Some(file) => self.ask_delete(file),
                None => self.say("Select an entry first."),
            },
            "rename" => self.rename(&rest),
            "export" => self.export(&rest),
            "edit" => {
                if self.target_file().is_none() {
                    self.say("Select an entry first.");
                } else if !rest.is_empty() {
                    return Some(Effect::Edit { program: rest });
                } else if let Some(program) = self.default_editor.clone() {
                    return Some(Effect::Edit { program });
                } else {
                    self.say("Give the editor (/edit vim) or set EDITOR.");
                }
            }
            _ => self.say(format!("Unknown command /{name}; see /help")),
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
            self.say("Usage: /add name");
            return;
        }
        let target = path::resolve(&self.current_folder(), name);
        match self.vault.kind(&target) {
            // an empty entry, opened at the row that adds its first property
            Ok(None) if !target.is_empty() => match self.vault.write(&target, "") {
                Ok(()) => {
                    self.changed();
                    self.select_path(&target);
                    self.open_content();
                    self.modal = Some(Modal::NewProperty {
                        file: target,
                        input: LineInput::new(),
                        after: None,
                        base: version_of(""),
                    });
                }
                Err(e) => self.say(format!("Cannot add: {e}")),
            },
            Ok(_) => self.say(format!("{} already exists.", path::display(&target))),
            Err(e) => self.say(format!("Cannot add: {e}")),
        }
    }

    /// A new entry left without a property is not kept.
    pub(super) fn drop_if_empty(&mut self, file: &[String]) {
        if self
            .vault
            .read(file)
            .is_ok_and(|text| text.trim().is_empty())
            && self.vault.delete(file).is_ok()
        {
            self.changed();
            self.focus = Focus::List;
            self.reload();
            self.say("Cancelled; nothing was saved.");
        }
    }

    fn rename(&mut self, name: &str) {
        let Some(file) = self.target_file() else {
            self.say("Select an entry first.");
            return;
        };
        if name.is_empty() {
            self.say("Usage: /rename name");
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
            self.say(format!("{} already exists.", path::display(&target)));
            return;
        }
        match self.vault.rename(&file, &target) {
            Ok(()) => {
                self.changed();
                self.say(format!("Renamed to {}.", path::display(&target)));
                self.select_path(&target);
            }
            Err(e) => self.say(format!("Cannot rename: {e}")),
        }
    }

    /// Runs the editor on the selected entry; the main loop calls this with
    /// the full-screen UI suspended.
    pub fn edit(&mut self, program: &str) {
        let Some(file) = self.target_file() else {
            return;
        };
        let Ok(original) = self.vault.read(&file) else {
            self.say("Cannot read the entry.");
            return;
        };
        match edit_text(self.editor.as_ref(), program, &original) {
            Ok(updated) if *updated == *original => self.say("No changes."),
            Ok(updated) => {
                self.modal = Some(Modal::Confirm {
                    question: "Save the changes?".to_owned(),
                    default: true,
                    action: Pending::Save(file, updated, version_of(&original)),
                })
            }
            Err(e) => self.say(format!("Cannot run the editor: {e}")),
        }
    }
}
