//! The keys and commands `/help` lists, as a table of sections.

/// The help: sections of keys and what they do, shown as a table.
pub const HELP: &[(&str, &[(&str, &str)])] = &[
    (
        "Help",
        &[
            ("Esc", "close the help"),
            ("↑ ↓ PgUp PgDn", "scroll the help"),
        ],
    ),
    (
        "Everywhere",
        &[
            (
                "Tab Shift+Tab",
                "move between the bar, the list and the entry",
            ),
            ("Ctrl+F", "search all folders"),
            ("/", "type a command (see Commands)"),
            ("Ctrl+L", "lock"),
            ("Ctrl+Q", "quit; Ctrl+C too, outside an entry"),
        ],
    ),
    (
        "Bar",
        &[("↑ ↓", "files, search"), ("Enter", "go to the list")],
    ),
    (
        "Files",
        &[
            ("typing", "jump to the item starting with it"),
            ("→ ←", "open, close a folder; ← goes to its parent"),
            ("Enter", "open the entry"),
            ("PgUp PgDn", "move a page"),
            ("Del", "delete the entry"),
        ],
    ),
    (
        "Search",
        &[
            ("typing", "names and values that are not secret"),
            ("↓ ↑", "into the matches, back to the box"),
            ("Enter", "open the entry"),
        ],
    ),
    (
        "YAML entry",
        &[
            ("↑ ↓ PgUp PgDn", "choose a property"),
            ("→ ←", "its name, its value, + add, … more"),
            ("Enter", "run it: rename, edit, add after, menu"),
            ("Enter on a name", "open, close what it holds"),
            ("← on a name", "close it, or go to its parent"),
            ("Ctrl+C", "copy the value for 10 seconds"),
            ("Ctrl+E", "edit the value; on the last row, add"),
            ("Ctrl+R", "show, hide a secret"),
            ("F2", "rename"),
            ("Shift+↑ ↓", "move past the sibling before, after"),
            ("Shift+→", "into the sibling above"),
            ("Shift+←", "out of the parent"),
            ("Esc", "back to the list"),
        ],
    ),
    (
        "Value editor",
        &[
            ("Ctrl+Enter", "save"),
            ("Ctrl+S", "save"),
            ("Esc", "cancel"),
            ("***", "as the whole value: a generated password"),
        ],
    ),
    (
        "Text entry",
        &[
            ("arrows Home End", "move"),
            ("Ctrl+E", "edit; while editing, back to reading"),
            ("Ctrl+S", "save"),
            ("Esc", "cancel editing; back to the list"),
            ("Ctrl+R", "show, hide secrets"),
        ],
    ),
    (
        "Commands",
        &[
            ("/add name", "new entry: type its first property"),
            ("/edit [editor]", "edit the entry ($EDITOR by default)"),
            ("/rename name", "rename or move the entry"),
            ("/rm", "delete the entry"),
            ("/export path", "write the entry, decrypted, to a file"),
            ("/web", "open the vault in the browser"),
            ("/lock", "lock now"),
            ("/quit", "exit pwd"),
            ("/help", "this help"),
        ],
    ),
];

/// How many rows the help table has: a title, the rows and a gap for each
/// section.
pub fn help_rows() -> usize {
    HELP.iter().map(|(_, rows)| rows.len() + 2).sum()
}
