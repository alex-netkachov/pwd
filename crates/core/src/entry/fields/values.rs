//! Reading and writing property values and names.

use super::{block_owners, indent_of, is_block_marker, split_line, INDENT};

/// A single-line YAML value as text: quotes removed, `''` inside single
/// quotes read as `'`, and the common escapes inside double quotes.
fn unquote(value: &str) -> String {
    let quoted = |q: char| value.len() >= 2 && value.starts_with(q) && value.ends_with(q);
    if quoted('\'') {
        value[1..value.len() - 1].replace("''", "'")
    } else if quoted('"') {
        value[1..value.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\n", "\n")
            .replace("\\t", "\t")
            .replace("\\\\", "\\")
    } else {
        value.to_owned()
    }
}

/// A single-line value as YAML writes it: plain when that reads back the
/// same, otherwise in single quotes. Values starting with a YAML indicator
/// (`*`, `&`, `!`, `{`, …), as generated passwords may, need quotes.
fn quote(value: &str) -> String {
    let first = value.chars().next().unwrap_or(' ');
    let needs_quotes = "!&*{}[]|>'\"%@`#,?:-".contains(first)
        || value.starts_with(' ')
        || value.ends_with(' ')
        || value.ends_with(':')
        || value.contains(": ")
        || value.contains(" #");
    if needs_quotes {
        format!("'{}'", value.replace('\'', "''"))
    } else {
        value.to_owned()
    }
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
        Some((_, value)) => unquote(value),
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
        Some(key) => lines[index] = format!("{key}: {}", quote(value)),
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
#[cfg(test)]
mod tests {
    use super::*;

    fn owned(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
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
    fn quotes_values_yaml_would_misread() {
        for (value, written) in [
            ("plain value", "k: plain value"),
            ("*Ab3{x}", "k: '*Ab3{x}'"),
            ("&anchor", "k: '&anchor'"),
            ("it's: here", "k: 'it''s: here'"),
            ("ends with #", "k: 'ends with #'"),
            ("a#b", "k: a#b"),
            ("a #comment", "k: 'a #comment'"),
            (" padded", "k: ' padded'"),
        ] {
            let mut lines = owned(&["k: old"]);
            set_value(&mut lines, 0, value);
            assert_eq!(lines[0], written, "{value:?}");
            assert_eq!(property_value(&lines, 0), value, "reads back {value:?}");
            assert!(crate::entry::is_yaml(lines[0].as_bytes()));
        }
        assert_eq!(property_value(&["k: \"a\\\"b\""], 0), "a\"b");
    }

    #[test]
    fn generated_passwords_stay_yaml() {
        for _ in 0..200 {
            let mut lines = owned(&["password: x"]);
            let password = crate::entry::generator::password();
            set_value(&mut lines, 0, &password);
            assert_eq!(property_value(&lines, 0), password);
            assert!(crate::entry::is_yaml(lines[0].as_bytes()), "{}", lines[0]);
        }
    }

    #[test]
    fn renames_properties() {
        assert_eq!(
            rename_property("  user: tom", "login").as_deref(),
            Some("  login: tom")
        );
        assert_eq!(rename_property("free text", "x"), None);
    }
}
