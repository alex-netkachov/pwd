//! The rules for what an entry is, used by both the terminal app and the
//! browser.
//!
//! - An entry is YAML: a mapping of properties (see `fields`). Decrypted
//!   content that is not a YAML entry is binary: it can only be exported.
//! - A property whose name contains `password`, `secret` or `token` is
//!   sensitive: masked on screen and never searched.
//! - `***` in a typed value becomes a generated password (`generator`).

pub mod fields;
pub mod generator;

/// Whether decrypted content is a YAML entry, which the apps show and
/// edit, or binary, which they can only export.
///
/// A YAML entry is UTF-8 text without control characters (other than tabs
/// and line breaks) whose lines form a mapping: `key: value` properties,
/// properties nested under others, list items, multi-line `|` and `>`
/// blocks, comments and blank lines. An empty file is an empty entry.
pub fn is_yaml(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
    {
        return false;
    }

    let lines: Vec<&str> = text.lines().collect();
    let owners = fields::block_owners(&lines);
    let mut properties = 0;
    for (i, line) in lines.iter().enumerate() {
        if owners[i].is_some() {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || matches!(trimmed, "---" | "...") {
            continue;
        }
        // YAML does not indent with tabs
        if line.starts_with('\t') {
            return false;
        }
        let indented = line.starts_with(' ');
        let list_item = trimmed == "-" || trimmed.starts_with("- ");
        if is_property(trimmed) {
            properties += 1;
        } else if list_item && properties > 0 {
            // `key:` followed by `- item` lines
        } else if indented && properties > 0 {
            // a value continued on the next line
        } else {
            return false;
        }
    }
    true
}

/// `key: value` or `key:` as YAML writes them: the colon followed by a
/// space or ending the line (so `https://x` is not a property).
fn is_property(line: &str) -> bool {
    let key_end = line
        .find(": ")
        .or_else(|| line.strip_suffix(':').map(str::len));
    key_end.is_some_and(|end| !line[..end].trim().is_empty() && !line.starts_with("- "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_yaml_entries() {
        for text in [
            "",
            "user: tom\npassword: s3cret\n",
            "# a comment\nurl: https://x.com\nnote: |-\n  free text\n  more: text\n",
            "server:\n  host: x\n  ports:\n    - 80\n    - 443\ntags:\n- a\n- b\n",
            "description: a long\n  value continued\n",
            "---\nquoted: 'a: b'\n",
            "\u{feff}bom: yes\n",
        ] {
            assert!(is_yaml(text.as_bytes()), "{text:?}");
        }
    }

    #[test]
    fn treats_everything_else_as_binary() {
        for bytes in [
            &b"\x89PNG\r\n\x1a\n\0\0"[..],
            b"\xff\xfe\x00",
            b"just some text",
            b"user: tom\nfree text line\n",
            b"https://example.com\n",
            b"key: value\n\tindented: with a tab\n",
            b"- a list\n- at the top\n",
            b"a: 1\x07\n",
        ] {
            assert!(!is_yaml(bytes), "{bytes:?}");
        }
    }
}
