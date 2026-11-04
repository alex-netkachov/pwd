//! Entries are text with YAML-style `key: value` lines. A property can hold
//! nested properties (lines indented under it) or a multi-line value
//! written as a block (`key: |-` followed by indented lines).

use std::sync::OnceLock;

use regex::Regex;

pub const MASK: &str = "************";
const INDENT: &str = "  ";

/// Hides password values for display.
pub fn obscure(text: &str) -> String {
    static PASSWORD: OnceLock<Regex> = OnceLock::new();
    let re = PASSWORD.get_or_init(|| Regex::new(r"password:[ \t]*[^\s]+").unwrap());
    re.replace_all(text, format!("password: {MASK}"))
        .into_owned()
}

/// `(key, value)` of a `key: value` line, the key keeping its indentation;
/// `None` for other lines.
pub fn split_line(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    (!key.trim().is_empty()).then(|| (key.trim_end(), value.trim()))
}

fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote) {
            return &value[1..value.len() - 1];
        }
    }
    value
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_block_marker(value: &str) -> bool {
    matches!(value, "|" | "|-" | "|+" | ">" | ">-" | ">+")
}

/// For each line, the line whose multi-line value it belongs to, if any.
/// Lines that belong to a value are not properties of their own.
pub fn block_owners<S: AsRef<str>>(lines: &[S]) -> Vec<Option<usize>> {
    let mut owners = vec![None; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].as_ref();
        if let Some((_, value)) = split_line(line) {
            if is_block_marker(value) {
                let indent = indent_of(line);
                let mut j = i + 1;
                while j < lines.len() {
                    let next = lines[j].as_ref();
                    if !next.trim().is_empty() && indent_of(next) <= indent {
                        break;
                    }
                    owners[j] = Some(i);
                    j += 1;
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    owners
}

/// The value of the property at `index`: a single-line value without
/// quotes, the lines of a multi-line value, or the whole line when it is
/// not `key: value`.
pub fn property_value<S: AsRef<str>>(lines: &[S], index: usize) -> String {
    let line = lines[index].as_ref();
    match split_line(line) {
        Some((_, value)) if is_block_marker(value) => {
            let owners = block_owners(lines);
            let content: Vec<&str> = (index + 1..lines.len())
                .take_while(|&j| owners[j] == Some(index))
                .map(|j| lines[j].as_ref())
                .collect();
            let strip = content
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| indent_of(l))
                .min()
                .unwrap_or(0);
            let mut text: Vec<&str> = content
                .iter()
                .map(|l| l.get(strip..).unwrap_or(""))
                .collect();
            while text.last().is_some_and(|l| l.is_empty()) {
                text.pop();
            }
            text.join("\n")
        }
        Some((_, value)) => unquote(value).to_owned(),
        None => line.trim().to_owned(),
    }
}

/// Sets the value of the property at `index`. A value with line breaks is
/// written as a `|-` block under the property.
pub fn set_value(lines: &mut Vec<String>, index: usize, value: &str) {
    let owned = block_owners(lines)
        .iter()
        .skip(index + 1)
        .take_while(|owner| **owner == Some(index))
        .count();
    lines.drain(index + 1..index + 1 + owned);

    let indent = indent_of(&lines[index]);
    let key = split_line(&lines[index]).map(|(key, _)| key.to_owned());
    match key {
        Some(key) if value.contains('\n') => {
            lines[index] = format!("{key}: |-");
            let pad = " ".repeat(indent + INDENT.len());
            let content: Vec<String> = value
                .split('\n')
                .map(|l| {
                    if l.is_empty() {
                        String::new()
                    } else {
                        format!("{pad}{l}")
                    }
                })
                .collect();
            lines.splice(index + 1..index + 1, content);
        }
        Some(key) if value.is_empty() => lines[index] = format!("{key}:"),
        Some(key) => lines[index] = format!("{key}: {value}"),
        None => {
            let pad = " ".repeat(indent);
            let content: Vec<String> = value.split('\n').map(|l| format!("{pad}{l}")).collect();
            lines.splice(index..=index, content);
        }
    }
}

/// The property line with a new name, keeping indentation and value.
pub fn rename_property(line: &str, name: &str) -> Option<String> {
    split_line(line)?;
    let (_, rest) = line.split_once(':')?;
    Some(format!(
        "{}{}:{rest}",
        " ".repeat(indent_of(line)),
        name.trim()
    ))
}

/// The lines `start..end` of the property at `start`: its value block and
/// the properties nested under it.
fn block_end<S: AsRef<str>>(lines: &[S], start: usize) -> usize {
    let indent = indent_of(lines[start].as_ref());
    lines[start + 1..]
        .iter()
        .position(|l| {
            let l = l.as_ref();
            !l.trim().is_empty() && indent_of(l) <= indent
        })
        .map_or(lines.len(), |offset| start + 1 + offset)
}

/// Moves the property at `index`, with what is nested under it, past the
/// neighbouring line. Returns its new index, or `None` when it cannot move.
pub fn move_block(lines: &mut Vec<String>, index: usize, up: bool) -> Option<usize> {
    let end = block_end(lines, index);
    if up {
        if index == 0 {
            return None;
        }
        let line = lines.remove(index - 1);
        lines.insert(end - 1, line);
        Some(index - 1)
    } else {
        if end >= lines.len() {
            return None;
        }
        let line = lines.remove(end);
        lines.insert(index, line);
        Some(index + 1)
    }
}

/// Nests the property at `index`, with what is nested under it, one level
/// deeper or shallower. Returns false when it cannot change.
pub fn nest_block(lines: &mut [String], index: usize, deeper: bool) -> bool {
    let end = block_end(lines, index);
    if !deeper && indent_of(&lines[index]) < INDENT.len() {
        return false;
    }
    for line in &mut lines[index..end] {
        if line.is_empty() {
            continue;
        }
        if deeper {
            line.insert_str(0, INDENT);
        } else {
            let remove = indent_of(line).min(INDENT.len());
            line.drain(..remove);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }

    #[test]
    fn obscures_passwords() {
        assert_eq!(
            obscure("user: tom\npassword: secret\nold password:  x y\n"),
            "user: tom\npassword: ************\nold password: ************ y\n"
        );
        assert_eq!(obscure("password:\nnext: 1"), "password:\nnext: 1");
    }

    #[test]
    fn reads_values() {
        let lines = [
            "url: 'https://x.com'",
            "  free text  ",
            "note: |-",
            "  one",
            "",
            "    two",
            "k: v",
        ];
        assert_eq!(property_value(&lines, 0), "https://x.com");
        assert_eq!(property_value(&lines, 1), "free text");
        assert_eq!(property_value(&lines, 2), "one\n\n  two");
        assert_eq!(
            block_owners(&lines),
            [None, None, None, Some(2), Some(2), Some(2), None]
        );
    }

    #[test]
    fn writes_single_and_multi_line_values() {
        let mut lines = owned(&["a: 1", "  note: x", "b: 2"]);
        set_value(&mut lines, 1, "one\ntwo");
        assert_eq!(
            lines,
            owned(&["a: 1", "  note: |-", "    one", "    two", "b: 2"])
        );
        assert_eq!(property_value(&lines, 1), "one\ntwo");

        set_value(&mut lines, 1, "single");
        assert_eq!(lines, owned(&["a: 1", "  note: single", "b: 2"]));
        set_value(&mut lines, 1, "");
        assert_eq!(lines, owned(&["a: 1", "  note:", "b: 2"]));
    }

    #[test]
    fn renames_properties() {
        assert_eq!(
            rename_property("  user: tom", "login").as_deref(),
            Some("  login: tom")
        );
        assert_eq!(rename_property("free text", "x"), None);
    }

    #[test]
    fn moves_properties_with_their_nested_lines() {
        let mut lines = owned(&["a: 1", "b:", "  c: 2", "  d: 3", "e: 4"]);
        assert_eq!(move_block(&mut lines, 1, true), Some(0));
        assert_eq!(lines, owned(&["b:", "  c: 2", "  d: 3", "a: 1", "e: 4"]));
        assert_eq!(move_block(&mut lines, 0, true), None);
        assert_eq!(move_block(&mut lines, 0, false), Some(1));
        assert_eq!(lines, owned(&["a: 1", "b:", "  c: 2", "  d: 3", "e: 4"]));
        assert_eq!(move_block(&mut lines, 4, false), None);
    }

    #[test]
    fn nests_properties_with_their_nested_lines() {
        let mut lines = owned(&["a: 1", "b:", "  c: 2", "e: 4"]);
        assert!(nest_block(&mut lines, 1, true));
        assert_eq!(lines, owned(&["a: 1", "  b:", "    c: 2", "e: 4"]));
        assert!(nest_block(&mut lines, 1, false));
        assert!(
            !nest_block(&mut lines, 1, false),
            "already at the top level"
        );
        assert_eq!(lines, owned(&["a: 1", "b:", "  c: 2", "e: 4"]));
    }
}
