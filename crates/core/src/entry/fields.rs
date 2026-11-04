//! Entries are text with YAML-style `key: value` lines. A property can hold
//! nested properties (lines indented under it) or a multi-line value
//! written as a block (`key: |-` followed by indented lines).

pub const MASK: &str = "************";
const INDENT: &str = "  ";

/// Words that make a property sensitive when its name contains one of them.
const SECRET_WORDS: [&str; 3] = ["password", "secret", "token"];

/// Hides the values of sensitive properties for display, line for line:
/// `api token: abc` becomes `api token: ************`, and each line of a
/// sensitive multi-line value becomes the mask. Other lines are unchanged.
pub fn obscure(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let owners = block_owners(&lines);
    let secret = |i: usize| split_line(lines[i]).is_some_and(|(key, _)| is_secret(key));
    let shown: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| match owners[i] {
            Some(owner) if secret(owner) && !line.trim().is_empty() => {
                format!("{}{MASK}", &line[..indent_of(line)])
            }
            Some(_) => line.to_string(),
            None => match split_line(line) {
                Some((key, value))
                    if is_secret(key) && !value.is_empty() && !is_block_marker(value) =>
                {
                    format!("{key}: {MASK}")
                }
                _ => line.to_string(),
            },
        })
        .collect();
    let mut out = shown.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// `(key, value)` of a `key: value` line, the key keeping its indentation;
/// `None` for other lines.
pub fn split_line(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    (!key.trim().is_empty()).then(|| (key.trim_end(), value.trim()))
}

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

/// Whether a property's value is a secret: hidden on screen and never
/// searched.
pub fn is_secret(key: &str) -> bool {
    let key = key.to_lowercase();
    SECRET_WORDS.iter().any(|word| key.contains(word))
}

/// What search looks at in an entry, lower-cased: every line except the
/// values of secret properties (their names are kept).
pub fn searchable(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let owners = block_owners(&lines);
    let secret = |i: usize| split_line(lines[i]).is_some_and(|(key, _)| is_secret(key));
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if owners[i].is_some_and(secret) {
            continue;
        }
        match split_line(line) {
            Some((key, _)) if is_secret(key) => out.push_str(key.trim()),
            _ => out.push_str(line.trim()),
        }
        out.push('\n');
    }
    out.to_lowercase()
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
    fn obscures_sensitive_properties() {
        assert_eq!(
            obscure("user: tom\npassword: secret\nOld Password:  x y\n"),
            "user: tom\npassword: ************\nOld Password: ************\n"
        );
        assert_eq!(
            obscure("API token: abc\nclient_secret: 'q'\n  nested Token: t"),
            "API token: ************\nclient_secret: ************\n  nested Token: ************"
        );
        assert_eq!(
            obscure("recovery secret: |-\n  one\n\n  two\nnote: |-\n  plain\n"),
            "recovery secret: |-\n  ************\n\n  ************\nnote: |-\n  plain\n"
        );
        // empty values and other properties stay as they are
        assert_eq!(obscure("password:\nnext: 1"), "password:\nnext: 1");
        assert_eq!(obscure("note: my password: x"), "note: my password: x");
        assert_eq!(obscure("no secret here"), "no secret here");
    }

    #[test]
    fn knows_sensitive_names() {
        for name in ["password", "Old Password", "secret", "API_TOKEN", "  token"] {
            assert!(is_secret(name), "{name}");
        }
        for name in ["user", "url", "note", "pass"] {
            assert!(!is_secret(name), "{name}");
        }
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
    fn searches_everything_but_secret_values() {
        let text = "User: Tom\npassword: s3cret\nnote: |-\n  Blue door\nold password: |-\n  hunter2\napi token: tk-9\n";
        let found = searchable(text);
        assert!(found.contains("user: tom") && found.contains("blue door"));
        assert!(found.contains("old password") && found.contains("api token"));
        assert!(!found.contains("s3cret") && !found.contains("hunter2"));
        assert!(!found.contains("tk-9"));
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
