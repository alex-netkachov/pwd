# R16 Editing in the terminal

A YAML entry is a read-only tree of its properties. → ← move along the
selected row: its name, its value, then action icons at its right: + add
(a property after it, at its level) and … more (a menu: move, rename,
show or hide, delete after confirming, which then selects the name of the
property before). Enter runs the selected part:
renames on the name, edits on the value; on the name of a property holding
others, nested properties, list items and multi-line values, it opens and
closes it, and ← there closes it or goes to the parent. Ctrl+C copies the
selected value, Ctrl+E edits it, and Ctrl+R shows or hides a secret value; F2
renames, and Ctrl+E on the last row adds a property and opens its value.
Shift+↑ and Shift+↓ move a property or list item, with what it holds, past its
previous or next sibling, not past the first or the last; Shift+→ makes it the
last child of its previous sibling, unless that has a value of its own;
Shift+← puts it right after its parent. Typing and Enter change nothing.

Text that is not YAML is shown read-only in a text area whose cursor moves;
Ctrl+E edits the real text, Ctrl+S saves it with its line endings, Esc cancels,
and Ctrl+E goes back to reading, asking first to save changes.

## Implementation

- [T12 Editing in the terminal][T12]
- [T22 Tree and text panels][T22]

[T12]: <tests/T12 Editing in the terminal.md>
[T22]: <tests/T22 Tree and text panels.md>

## Status

- Result: PASS
- Updated: 2026-12-13T02:42:41.735Z
