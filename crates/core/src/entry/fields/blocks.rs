//! Nodes as blocks of lines: a property or list item with what is nested
//! under it, and moving them.

use super::{indent_of, INDENT};

/// Whether the line is a `- ` list item.
pub fn is_list_item(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed == "-" || trimmed.starts_with("- ")
}

/// Whether the line is a `name:` with nothing after it, so what follows,
/// deeper or as `- ` items at its own indentation, belongs to it.
fn opens_nested(line: &str) -> bool {
    !is_list_item(line) && line.trim_end().ends_with(':')
}
/// The end of the node at `start`: its value block and what is nested under
/// it, trailing empty lines left out.
pub(super) fn block_end<S: AsRef<str>>(lines: &[S], start: usize) -> usize {
    let head = lines[start].as_ref();
    let indent = indent_of(head);
    let mut end = start + 1;
    for (i, line) in lines.iter().enumerate().skip(start + 1) {
        let line = line.as_ref();
        if line.trim().is_empty() {
            continue;
        }
        let inside = indent_of(line) > indent
            || indent_of(line) == indent && is_list_item(line) && opens_nested(head);
        if !inside {
            break;
        }
        end = i + 1;
    }
    end
}

/// The node before `index` at the same level, under the same parent.
fn previous_sibling<S: AsRef<str>>(lines: &[S], index: usize) -> Option<usize> {
    let line = lines[index].as_ref();
    let indent = indent_of(line);
    for i in (0..index).rev() {
        let other = lines[i].as_ref();
        if other.trim().is_empty() || indent_of(other) > indent {
            continue;
        }
        let sibling = indent_of(other) == indent && is_list_item(other) == is_list_item(line);
        return sibling.then_some(i);
    }
    None
}

/// The node after `index` at the same level, under the same parent.
fn next_sibling<S: AsRef<str>>(lines: &[S], index: usize) -> Option<usize> {
    let line = lines[index].as_ref();
    let next =
        (block_end(lines, index)..lines.len()).find(|&i| !lines[i].as_ref().trim().is_empty())?;
    let other = lines[next].as_ref();
    (indent_of(other) == indent_of(line) && is_list_item(other) == is_list_item(line))
        .then_some(next)
}

/// The node `index` is nested under.
fn parent<S: AsRef<str>>(lines: &[S], index: usize) -> Option<usize> {
    let line = lines[index].as_ref();
    let indent = indent_of(line);
    (0..index).rev().find(|&i| {
        let other = lines[i].as_ref();
        !other.trim().is_empty()
            && (indent_of(other) < indent
                || indent_of(other) == indent && is_list_item(line) && opens_nested(other))
    })
}

/// Shifts the non-empty lines by `by` spaces, deeper or shallower.
fn shift(lines: &mut [String], by: isize) {
    for line in lines.iter_mut().filter(|l| !l.trim().is_empty()) {
        if by >= 0 {
            line.insert_str(0, &" ".repeat(by.unsigned_abs()));
        } else {
            let remove = indent_of(line).min(by.unsigned_abs());
            line.drain(..remove);
        }
    }
}

/// Adds `name:` right after the node at `index` and what it holds, at the
/// same level. Returns the new line's index.
pub fn insert_property_after(lines: &mut Vec<String>, index: usize, name: &str) -> usize {
    let at = block_end(lines, index);
    let indent = " ".repeat(indent_of(&lines[index]));
    lines.insert(at, format!("{indent}{}:", name.trim()));
    at
}

/// Removes the node at `index` with what is nested under it.
pub fn delete_block(lines: &mut Vec<String>, index: usize) {
    let end = block_end(lines, index);
    lines.drain(index..end);
}

/// Moves the node at `index`, with what is nested under it, before its
/// previous sibling or after its next one. Returns its new index, or `None`
/// when it is the first or the last.
pub fn move_block(lines: &mut Vec<String>, index: usize, up: bool) -> Option<usize> {
    let end = block_end(lines, index);
    if up {
        let to = previous_sibling(lines, index)?;
        let block: Vec<String> = lines.drain(index..end).collect();
        lines.splice(to..to, block);
        Some(to)
    } else {
        let next = next_sibling(lines, index)?;
        let next_end = block_end(lines, next);
        let block: Vec<String> = lines.drain(index..end).collect();
        let at = next_end - block.len();
        lines.splice(at..at, block);
        Some(at)
    }
}

/// The column a `- ` item's own properties start at: the text after `- `.
fn item_content(line: &str) -> usize {
    let indent = indent_of(line);
    let after = &line[indent + 1..];
    let spaces = after.len() - after.trim_start().len();
    indent + 1 + if after.trim().is_empty() { 1 } else { spaces }
}

/// The last `- ` item of the list just before the property at `index`, at
/// the level the property is on: `name:` holding `- ` items at its own
/// indentation or deeper, as its previous sibling.
fn item_before<S: AsRef<str>>(lines: &[S], index: usize) -> Option<usize> {
    let line = lines[index].as_ref();
    if is_list_item(line) {
        return None;
    }
    let indent = indent_of(line);
    let (owner, items) = match previous_sibling(lines, index) {
        Some(to) => (to, None),
        // a `- ` item right above: the list is at this indentation
        None => (index, Some(indent)),
    };
    let items = match items {
        Some(items) => items,
        None => {
            let first = (owner + 1..index).find(|&i| !lines[i].as_ref().trim().is_empty())?;
            if !is_list_item(lines[first].as_ref()) {
                return None;
            }
            indent_of(lines[first].as_ref())
        }
    };
    (0..index)
        .rev()
        .take_while(|&i| i > owner || items == indent)
        .find(|&i| {
            let other = lines[i].as_ref();
            !other.trim().is_empty() && indent_of(other) <= items
        })
        .filter(|&i| {
            let other = lines[i].as_ref();
            indent_of(other) == items && is_list_item(other)
        })
}

/// Whether a `- ` item holds properties: `- name: ...`.
fn is_object_item(line: &str) -> bool {
    is_list_item(line) && super::split_line(&line[indent_of(line) + 1..]).is_some()
}

/// Makes the head of `block`, a property, a `- ` item at column `at`, with
/// what is nested under it lined up after the `- `.
fn into_item(block: &mut [String], at: usize) {
    let by = (at + 2) as isize - indent_of(&block[0]) as isize;
    shift(block, by);
    block[0].replace_range(at..at + 1, "-");
}

/// Makes the head of `block`, a `- ` item, a property at column `at`, with
/// what is nested under it moved along.
fn out_of_item(block: &mut [String], at: usize) {
    let dash = indent_of(&block[0]);
    let by = at as isize - item_content(&block[0]) as isize;
    block[0].replace_range(dash..dash + 1, " ");
    shift(block, by);
}

/// Shift+→ nests the node at `index` one step: a property right after a
/// list becomes the list's next `- ` item; a `- name:` item goes into the
/// item before it as a property; anything else becomes the last child of
/// its previous sibling. Shift+← takes the same steps back: a property of a
/// `- ` item becomes an item of its own after it, an item whose list belongs
/// to a `name:` becomes a property after the whole list, anything else the
/// next sibling of its parent. Moves what is nested under it too. Returns
/// its new index, or `None` when it cannot move.
pub fn nest_block(lines: &mut Vec<String>, index: usize, deeper: bool) -> Option<usize> {
    let end = block_end(lines, index);
    let indent = indent_of(&lines[index]);
    if deeper {
        if let Some(item) = item_before(lines, index) {
            let at = indent_of(&lines[item]);
            into_item(&mut lines[index..end], at);
            return Some(index);
        }
        let to = previous_sibling(lines, index)?;
        if is_object_item(&lines[to]) && is_object_item(&lines[index]) {
            let at = item_content(&lines[to]);
            out_of_item(&mut lines[index..end], at);
            return Some(index);
        }
        // a property with a value of its own cannot hold others
        if !is_list_item(&lines[to]) && !opens_nested(&lines[to]) {
            return None;
        }
        let child = (to + 1..index)
            .find(|&i| !lines[i].trim().is_empty())
            .map(|i| indent_of(&lines[i]));
        let target = match child {
            Some(child) if child > indent => child,
            _ => indent + INDENT.len(),
        };
        if child.is_some_and(|c| c == indent) {
            return None; // `name:` holding `- ` items at its own indentation
        }
        shift(&mut lines[index..end], (target - indent) as isize);
        Some(index)
    } else {
        let up = parent(lines, index)?;
        let item = is_list_item(&lines[index]);
        if is_list_item(&lines[up]) != item {
            let mut block: Vec<String> = lines.drain(index..end).collect();
            let at = indent_of(&lines[up]);
            if item {
                // a property after the whole list
                out_of_item(&mut block, at);
            } else {
                // an item of its own after the one it was in
                into_item(&mut block, at);
            }
            let at = block_end(lines, up);
            lines.splice(at..at, block);
            return Some(at);
        }
        if indent_of(&lines[up]) == indent {
            return None;
        }
        let by = indent_of(&lines[up]) as isize - indent as isize;
        let mut block: Vec<String> = lines.drain(index..end).collect();
        shift(&mut block, by);
        let at = block_end(lines, up);
        lines.splice(at..at, block);
        Some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn moves_nodes_past_their_siblings() {
        let mut lines = owned(&["a: 1", "b:", "  c: 2", "  d:", "    x: 1", "  e: 3", "f: 4"]);
        // d moves past c and e with its child, and stops at the ends
        assert_eq!(move_block(&mut lines, 3, true), Some(2));
        assert_eq!(
            lines,
            owned(&["a: 1", "b:", "  d:", "    x: 1", "  c: 2", "  e: 3", "f: 4"])
        );
        assert_eq!(move_block(&mut lines, 2, true), None, "first under b");
        assert_eq!(move_block(&mut lines, 2, false), Some(3));
        assert_eq!(move_block(&mut lines, 3, false), Some(4));
        assert_eq!(
            lines,
            owned(&["a: 1", "b:", "  c: 2", "  e: 3", "  d:", "    x: 1", "f: 4"])
        );
        assert_eq!(move_block(&mut lines, 4, false), None, "last under b");
        // b moves past a and f with all its children
        assert_eq!(move_block(&mut lines, 1, true), Some(0));
        assert_eq!(move_block(&mut lines, 0, false), Some(1));
        assert_eq!(move_block(&mut lines, 1, false), Some(2));
        assert_eq!(
            lines,
            owned(&["a: 1", "f: 4", "b:", "  c: 2", "  e: 3", "  d:", "    x: 1"])
        );
        assert_eq!(move_block(&mut lines, 2, false), None);
        assert_eq!(move_block(&mut lines, 0, true), None);
    }

    #[test]
    fn moves_list_items_and_skips_multi_line_values() {
        let mut lines = owned(&[
            "k:",
            "- a",
            "- b:",
            "  c: 1",
            "note: |",
            "  - not an item",
            "z: 1",
        ]);
        assert_eq!(
            move_block(&mut lines, 1, true),
            None,
            "k is the parent, not a sibling"
        );
        assert_eq!(move_block(&mut lines, 1, false), Some(3));
        assert_eq!(
            lines,
            owned(&[
                "k:",
                "- b:",
                "  c: 1",
                "- a",
                "note: |",
                "  - not an item",
                "z: 1"
            ])
        );
        assert_eq!(move_block(&mut lines, 3, false), None, "the last item");
        assert_eq!(move_block(&mut lines, 0, false), Some(2));
        assert_eq!(
            lines,
            owned(&[
                "note: |",
                "  - not an item",
                "k:",
                "- b:",
                "  c: 1",
                "- a",
                "z: 1"
            ])
        );
    }

    #[test]
    fn nests_nodes_under_their_previous_sibling_and_back() {
        let mut lines = owned(&["a:", "  x: 1", "b:", "  c: 2", "e: 4"]);
        // b becomes the last child of a, with its own child
        assert_eq!(nest_block(&mut lines, 2, true), Some(2));
        assert_eq!(lines, owned(&["a:", "  x: 1", "  b:", "    c: 2", "e: 4"]));
        assert_eq!(
            nest_block(&mut lines, 0, true),
            None,
            "the first has no sibling before"
        );
        assert_eq!(nest_block(&mut lines, 4, true), Some(4));
        assert_eq!(
            lines,
            owned(&["a:", "  x: 1", "  b:", "    c: 2", "  e: 4"])
        );
        // x goes up to the top level after a: b and e stay in a
        assert_eq!(nest_block(&mut lines, 1, false), Some(4));
        assert_eq!(lines, owned(&["a:", "  b:", "    c: 2", "  e: 4", "x: 1"]));
        assert_eq!(
            nest_block(&mut lines, 4, false),
            None,
            "already at the top level"
        );
        // a property with a value cannot hold others
        assert_eq!(nest_block(&mut lines, 3, true), Some(3), "e goes into b");
        assert_eq!(
            lines,
            owned(&["a:", "  b:", "    c: 2", "    e: 4", "x: 1"])
        );
        let mut lines = owned(&["a: 1", "b: 2"]);
        assert_eq!(nest_block(&mut lines, 1, true), None);
    }

    #[test]
    fn nests_properties_into_a_list_in_two_steps_and_back() {
        // `- ` items at the indentation of the name that holds them
        let start = owned(&[
            "accounts:",
            "- account: test",
            "- account: test1",
            "user: test2",
            "password: qqq",
        ]);
        let mut lines = start.clone();
        // first a `- ` item of its own, then a property of the item before
        assert_eq!(nest_block(&mut lines, 3, true), Some(3));
        assert_eq!(lines[3], "- user: test2");
        assert_eq!(nest_block(&mut lines, 3, true), Some(3));
        assert_eq!(lines[3], "  user: test2");
        assert_eq!(nest_block(&mut lines, 3, true), None, "user has a value");
        // and the same steps back
        assert_eq!(nest_block(&mut lines, 3, false), Some(3));
        assert_eq!(lines[3], "- user: test2");
        assert_eq!(nest_block(&mut lines, 3, false), Some(3));
        assert_eq!(lines, start);
        // a property in the middle of an item leaves after it, an item
        // leaves after the whole list
        let mut lines = owned(&["a:", "- x: 1", "  y: 2", "  z: 3", "- w: 4"]);
        assert_eq!(nest_block(&mut lines, 2, false), Some(3));
        assert_eq!(
            lines,
            owned(&["a:", "- x: 1", "  z: 3", "- y: 2", "- w: 4"])
        );
        assert_eq!(nest_block(&mut lines, 3, false), Some(4));
        assert_eq!(lines, owned(&["a:", "- x: 1", "  z: 3", "- w: 4", "y: 2"]));
        // indented items, with what is nested under the property
        let mut lines = owned(&["a:", "  - x: 1", "    y:", "    - z", "b:", "  c: 3"]);
        assert_eq!(nest_block(&mut lines, 4, true), Some(4));
        assert_eq!(
            lines,
            owned(&[
                "a:",
                "  - x: 1",
                "    y:",
                "    - z",
                "  - b:",
                "      c: 3"
            ])
        );
        assert_eq!(nest_block(&mut lines, 4, true), Some(4));
        assert_eq!(
            lines,
            owned(&[
                "a:",
                "  - x: 1",
                "    y:",
                "    - z",
                "    b:",
                "      c: 3"
            ])
        );
        // items that are not `name:` stay a list in a list, as before
        let mut lines = owned(&["- a", "- b"]);
        assert_eq!(nest_block(&mut lines, 1, true), Some(1));
        assert_eq!(lines, owned(&["- a", "  - b"]));
    }

    #[test]
    fn inserts_after_and_deletes_whole_nodes() {
        let mut lines = owned(&["a:", "  x: 1", "  y:", "    z: 2", "b: 3"]);
        assert_eq!(insert_property_after(&mut lines, 2, " url "), 4);
        assert_eq!(insert_property_after(&mut lines, 0, "c"), 5);
        assert_eq!(
            lines,
            owned(&["a:", "  x: 1", "  y:", "    z: 2", "  url:", "c:", "b: 3"])
        );
        delete_block(&mut lines, 0);
        assert_eq!(lines, owned(&["c:", "b: 3"]));
    }
}
