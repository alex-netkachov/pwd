//! The tree an entry's YAML lines form, for the entry panel: each property
//! (or list item) is a node, and what is indented under it, its multi-line
//! value included, are its children. The lines stay the text's own lines,
//! so editing keeps working on line indices.

use std::collections::HashSet;

use crate::fields;

pub struct Outline {
    /// For each line, one past the last line of its subtree.
    end: Vec<usize>,
    /// For each line, the node it is nested under.
    parent: Vec<Option<usize>>,
    /// For each line, whether it is a node: a property or a list item, not
    /// a line of a multi-line value or an empty line.
    node: Vec<bool>,
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_item(trimmed: &str) -> bool {
    trimmed == "-" || trimmed.starts_with("- ")
}

impl Outline {
    pub fn new<S: AsRef<str>>(lines: &[S]) -> Self {
        let lines: Vec<&str> = lines.iter().map(AsRef::as_ref).collect();
        let owners = fields::block_owners(&lines);
        let node: Vec<bool> = (0..lines.len())
            .map(|i| owners[i].is_none() && !lines[i].trim().is_empty())
            .collect();
        let end: Vec<usize> = (0..lines.len())
            .map(|i| {
                if node[i] {
                    subtree_end(&lines, i)
                } else {
                    i + 1
                }
            })
            .collect();
        let mut parent = vec![None; lines.len()];
        let mut open: Vec<usize> = Vec::new();
        for i in 0..lines.len() {
            while open.last().is_some_and(|&top| end[top] <= i) {
                open.pop();
            }
            parent[i] = open.last().copied();
            if end[i] > i + 1 {
                open.push(i);
            }
        }
        Self { end, parent, node }
    }

    /// Whether the line is a node the selection can be on.
    pub fn is_node(&self, line: usize) -> bool {
        self.node.get(line).copied().unwrap_or(false)
    }

    pub fn has_children(&self, line: usize) -> bool {
        self.is_node(line) && self.end[line] > line + 1
    }

    pub fn parent(&self, line: usize) -> Option<usize> {
        self.parent.get(line).copied().flatten()
    }

    /// The names from the top down to the line's node, which identify it
    /// while lines move.
    pub fn path<S: AsRef<str>>(&self, lines: &[S], line: usize) -> Vec<String> {
        let name = |i: usize| {
            let text = lines[i].as_ref();
            fields::split_line(text)
                .map(|(key, _)| key.trim())
                .unwrap_or(text.trim())
                .to_owned()
        };
        let mut path = vec![name(line)];
        let mut at = line;
        while let Some(up) = self.parent(at) {
            path.push(name(up));
            at = up;
        }
        path.reverse();
        path
    }

    /// The lines shown, without those under collapsed nodes.
    pub fn visible<S: AsRef<str>>(
        &self,
        lines: &[S],
        collapsed: &HashSet<Vec<String>>,
    ) -> Vec<usize> {
        let mut shown = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            shown.push(i);
            if self.has_children(i) && collapsed.contains(&self.path(lines, i)) {
                i = self.end[i];
            } else {
                i += 1;
            }
        }
        shown
    }
}

/// One past the last line nested under the node at `start`: the lines
/// indented deeper, and the `- item` lines that YAML allows at the same
/// indentation under a `key:` without a value.
fn subtree_end(lines: &[&str], start: usize) -> usize {
    let line = lines[start];
    let indent = indent_of(line);
    let opens_list = fields::split_line(line)
        .is_some_and(|(key, value)| value.is_empty() && !is_item(key.trim_start()));
    let mut end = start + 1;
    while end < lines.len() {
        let next = lines[end];
        if !next.trim().is_empty() {
            let at = indent_of(next);
            if at < indent || (at == indent && !(opens_list && is_item(next.trim_start()))) {
                break;
            }
        }
        end += 1;
    }
    // empty lines before the next property are not part of this one
    while end > start + 1 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "user: tom\nserver:\n  host: x\n  ports:\n    - 80\n    - 443\n\
                        tags:\n- a\n- b\nnote: |-\n  one\n\n  two\n\nlast: 1";

    fn lines() -> Vec<&'static str> {
        TEXT.lines().collect()
    }

    #[test]
    fn nests_properties_items_and_multi_line_values() {
        let lines = lines();
        let outline = Outline::new(&lines);
        let parents: Vec<Option<usize>> = (0..lines.len()).map(|i| outline.parent(i)).collect();
        assert_eq!(
            parents,
            [
                None,
                None,
                Some(1),
                Some(1),
                Some(3),
                Some(3),
                None,
                Some(6),
                Some(6),
                None,
                Some(9),
                Some(9),
                Some(9),
                None,
                None
            ]
        );
        let nodes: Vec<usize> = (0..lines.len()).filter(|&i| outline.is_node(i)).collect();
        assert_eq!(
            nodes,
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 14],
            "not the value lines"
        );
        assert!(outline.has_children(9) && !outline.has_children(0));
        assert_eq!(outline.path(&lines, 4), ["server", "ports", "- 80"]);
    }

    #[test]
    fn collapsed_nodes_hide_what_is_under_them() {
        let lines = lines();
        let outline = Outline::new(&lines);
        let mut collapsed = HashSet::new();
        assert_eq!(outline.visible(&lines, &collapsed).len(), lines.len());

        collapsed.insert(vec!["server".to_owned(), "ports".to_owned()]);
        collapsed.insert(vec!["note".to_owned()]);
        assert_eq!(
            outline.visible(&lines, &collapsed),
            [0, 1, 2, 3, 6, 7, 8, 9, 13, 14]
        );
        collapsed.insert(vec!["server".to_owned()]);
        assert_eq!(
            outline.visible(&lines, &collapsed),
            [0, 1, 6, 7, 8, 9, 13, 14]
        );
    }
}
