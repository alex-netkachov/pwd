//! The commands of the text UI and the keys bound to them, for each focused
//! element (a context). The UI asks `command` for the command of a key in
//! the focused context; a key a context does not bind is looked up in its
//! parent, so `secret-value` inherits from `yaml-editor`, which inherits
//! from `panels`, then `global`. Keys no context binds are typing, for the
//! inputs that take text.
//!
//! ```text
//! yaml-editor      ← → parts (name, value, + add, … more), enter runs one
//!   value          ctrl+e edit-value
//!   secret-value   ctrl+e edit-secret-value, ctrl+r reveal-secret-value
//! text-view        ctrl+e edit-text
//! text-edit        ctrl+e view-text
//! ```

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// A focused element, or a group of them that share keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    /// Keys that work everywhere outside dialogs.
    Global,
    /// Keys that move between the panels.
    Panels,
    /// The activity bar on the left.
    Bar,
    /// What the file tree and the matches of a search share.
    List,
    FileList,
    SearchList,
    SearchBox,
    /// What every row of a YAML entry shares.
    YamlEditor,
    /// A property with a value of its own.
    Value,
    /// A property whose value is a secret (`password`, `secret`, `token`).
    SecretValue,
    /// A property that holds nested properties or list items.
    Nested,
    /// The last row, which adds a property.
    NewProperty,
    /// Text that is not YAML, read-only.
    TextView,
    /// Text that is not YAML, being edited.
    TextEdit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Quit,
    Lock,
    ShowSearch,
    FocusNext,
    FocusPrevious,
    /// Start typing a `/` command at the prompt.
    OpenPrompt,
    // the activity bar
    SelectFiles,
    SelectSearch,
    EnterView,
    // lists and the entry
    Up,
    Down,
    PageUp,
    PageDown,
    /// Open a folder or node, or go to its first child.
    Expand,
    /// Close a folder or node, or go to its parent.
    Collapse,
    Open,
    /// Leave the element: to the search box, or from the entry to the list.
    Back,
    DeleteEntry,
    // the search box
    ClearSearch,
    ToMatches,
    // a YAML entry: each row has parts, the name, the value and the actions
    NextPart,
    PreviousPart,
    /// Runs the selected part: rename, edit, copy, add, the menu; on the
    /// name of a node, opens or closes it.
    Activate,
    CopyValue,
    EditValue,
    EditSecretValue,
    RevealSecretValue,
    RenameProperty,
    MovePropertyUp,
    MovePropertyDown,
    NestDeeper,
    NestShallower,
    AddProperty,
    /// Adds a property after the selected one, at its level.
    AddPropertyAfter,
    ShowActions,
    DeleteProperty,
    // text that is not YAML
    Left,
    Right,
    LineStart,
    LineEnd,
    EditText,
    RevealTextSecrets,
    ViewText,
    SaveText,
    CancelEdit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

const fn key(code: KeyCode) -> Key {
    Key {
        code,
        modifiers: KeyModifiers::NONE,
    }
}

const fn ch(c: char) -> Key {
    key(KeyCode::Char(c))
}

const fn ctrl(c: char) -> Key {
    Key {
        code: KeyCode::Char(c),
        modifiers: KeyModifiers::CONTROL,
    }
}

const fn ctrl_key(code: KeyCode) -> Key {
    Key {
        code,
        modifiers: KeyModifiers::CONTROL,
    }
}

const fn shift(code: KeyCode) -> Key {
    Key {
        code,
        modifiers: KeyModifiers::SHIFT,
    }
}

pub struct Bindings {
    pub context: Context,
    /// Where keys this context does not bind are looked up next.
    pub parent: Option<Context>,
    pub keys: &'static [(Key, Command)],
}

use Command as C;
use KeyCode as K;

pub const KEYMAP: &[Bindings] = &[
    Bindings {
        context: Context::Global,
        parent: None,
        keys: &[
            (ctrl('q'), C::Quit),
            (ctrl('c'), C::Quit),
            (ctrl('l'), C::Lock),
        ],
    },
    Bindings {
        context: Context::Panels,
        parent: Some(Context::Global),
        keys: &[
            (ctrl('f'), C::ShowSearch),
            (key(K::Tab), C::FocusNext),
            (key(K::BackTab), C::FocusPrevious),
        ],
    },
    Bindings {
        context: Context::Bar,
        parent: Some(Context::Panels),
        keys: &[
            (key(K::Up), C::SelectFiles),
            (key(K::Down), C::SelectSearch),
            (key(K::Enter), C::EnterView),
            (ch('/'), C::OpenPrompt),
        ],
    },
    Bindings {
        context: Context::List,
        parent: Some(Context::Panels),
        keys: &[
            (key(K::Up), C::Up),
            (key(K::Down), C::Down),
            (key(K::PageUp), C::PageUp),
            (key(K::PageDown), C::PageDown),
            (key(K::Right), C::Expand),
            (key(K::Left), C::Collapse),
            (key(K::Enter), C::Open),
            (key(K::Esc), C::Back),
            (key(K::Delete), C::DeleteEntry),
            (ch('/'), C::OpenPrompt),
        ],
    },
    Bindings {
        context: Context::FileList,
        parent: Some(Context::List),
        keys: &[],
    },
    Bindings {
        context: Context::SearchList,
        parent: Some(Context::List),
        keys: &[],
    },
    Bindings {
        context: Context::SearchBox,
        parent: Some(Context::Panels),
        keys: &[
            (key(K::Esc), C::ClearSearch),
            (key(K::Down), C::ToMatches),
            (key(K::Enter), C::Open),
        ],
    },
    Bindings {
        context: Context::YamlEditor,
        parent: Some(Context::Panels),
        keys: &[
            (key(K::Up), C::Up),
            (key(K::Down), C::Down),
            (key(K::PageUp), C::PageUp),
            (key(K::PageDown), C::PageDown),
            (key(K::Right), C::NextPart),
            (key(K::Left), C::PreviousPart),
            (key(K::Enter), C::Activate),
            (key(K::Esc), C::Back),
            (key(K::Delete), C::DeleteEntry),
            (ch('/'), C::OpenPrompt),
            (ctrl('c'), C::CopyValue),
            (key(K::F(2)), C::RenameProperty),
            (shift(K::Up), C::MovePropertyUp),
            (shift(K::Down), C::MovePropertyDown),
            (shift(K::Right), C::NestDeeper),
            (shift(K::Left), C::NestShallower),
        ],
    },
    Bindings {
        context: Context::Value,
        parent: Some(Context::YamlEditor),
        keys: &[(ctrl('e'), C::EditValue)],
    },
    Bindings {
        context: Context::SecretValue,
        parent: Some(Context::YamlEditor),
        keys: &[
            (ctrl('e'), C::EditSecretValue),
            (ctrl('r'), C::RevealSecretValue),
        ],
    },
    Bindings {
        context: Context::Nested,
        parent: Some(Context::YamlEditor),
        keys: &[],
    },
    Bindings {
        context: Context::NewProperty,
        parent: Some(Context::YamlEditor),
        keys: &[(ctrl('e'), C::AddProperty), (key(K::Enter), C::AddProperty)],
    },
    Bindings {
        context: Context::TextView,
        parent: Some(Context::Panels),
        keys: &[
            (key(K::Up), C::Up),
            (key(K::Down), C::Down),
            (key(K::Left), C::Left),
            (key(K::Right), C::Right),
            (key(K::Home), C::LineStart),
            (key(K::End), C::LineEnd),
            (key(K::PageUp), C::PageUp),
            (key(K::PageDown), C::PageDown),
            (key(K::Esc), C::Back),
            (key(K::Delete), C::DeleteEntry),
            (ch('/'), C::OpenPrompt),
            (ctrl('e'), C::EditText),
            (ctrl('r'), C::RevealTextSecrets),
        ],
    },
    // no Tab here, so unsaved text is never left behind
    Bindings {
        context: Context::TextEdit,
        parent: Some(Context::Global),
        keys: &[
            (ctrl('e'), C::ViewText),
            (ctrl('s'), C::SaveText),
            (ctrl_key(K::Enter), C::SaveText),
            (key(K::Esc), C::CancelEdit),
            (key(K::PageUp), C::PageUp),
            (key(K::PageDown), C::PageDown),
        ],
    },
];

fn bindings(context: Context) -> &'static Bindings {
    KEYMAP
        .iter()
        .find(|b| b.context == context)
        .expect("every context has bindings")
}

/// The key as bindings write it: Shift is part of a typed character (and
/// of Shift+Tab), not a modifier of its own.
fn normalize(key: KeyEvent) -> Key {
    let mut modifiers = key.modifiers;
    if matches!(key.code, KeyCode::Char(_) | KeyCode::BackTab) {
        modifiers.remove(KeyModifiers::SHIFT);
    }
    Key {
        code: key.code,
        modifiers,
    }
}

/// The command `key` runs in `context`, looked up from the context up
/// through its parents; `None` when nothing binds it.
pub fn command(context: Context, key: KeyEvent) -> Option<Command> {
    let key = normalize(key);
    let mut at = Some(context);
    while let Some(context) = at {
        let bindings = bindings(context);
        if let Some((_, command)) = bindings.keys.iter().find(|(k, _)| *k == key) {
            return Some(*command);
        }
        at = bindings.parent;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn every_context_has_bindings_once() {
        for b in KEYMAP {
            assert_eq!(
                KEYMAP.iter().filter(|o| o.context == b.context).count(),
                1,
                "{:?}",
                b.context
            );
            for (i, (key, _)) in b.keys.iter().enumerate() {
                assert!(
                    !b.keys[..i].iter().any(|(k, _)| k == key),
                    "{:?} binds {key:?} twice",
                    b.context
                );
            }
        }
    }

    #[test]
    fn keys_are_looked_up_from_the_focused_element_up() {
        let ctrl_e = press(KeyCode::Char('e'), KeyModifiers::CONTROL);
        let ctrl_r = press(KeyCode::Char('r'), KeyModifiers::CONTROL);
        let ctrl_c = press(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(command(Context::Value, ctrl_e), Some(Command::EditValue));
        assert_eq!(
            command(Context::SecretValue, ctrl_e),
            Some(Command::EditSecretValue)
        );
        assert_eq!(
            command(Context::SecretValue, ctrl_r),
            Some(Command::RevealSecretValue)
        );
        assert_eq!(command(Context::Value, ctrl_r), None);
        assert_eq!(command(Context::Nested, ctrl_e), None);
        assert_eq!(command(Context::TextView, ctrl_e), Some(Command::EditText));
        assert_eq!(command(Context::TextEdit, ctrl_e), Some(Command::ViewText));
        assert_eq!(
            command(Context::FileList, ctrl_e),
            None,
            "Ctrl+E is not files"
        );

        // inherited: Ctrl+C copies in the entry and quits elsewhere
        assert_eq!(
            command(Context::SecretValue, ctrl_c),
            Some(Command::CopyValue)
        );
        assert_eq!(command(Context::FileList, ctrl_c), Some(Command::Quit));

        // Tab moves the focus, except while text is edited
        let tab = press(KeyCode::Tab, KeyModifiers::NONE);
        let back_tab = press(KeyCode::BackTab, KeyModifiers::SHIFT);
        assert_eq!(command(Context::Value, tab), Some(Command::FocusNext));
        assert_eq!(
            command(Context::Bar, back_tab),
            Some(Command::FocusPrevious)
        );
        assert_eq!(command(Context::TextEdit, tab), None);

        // typing is not a command
        let x = press(KeyCode::Char('X'), KeyModifiers::SHIFT);
        assert_eq!(command(Context::SearchBox, x), None);
        let slash = press(KeyCode::Char('/'), KeyModifiers::SHIFT);
        assert_eq!(command(Context::FileList, slash), Some(Command::OpenPrompt));
    }
}
