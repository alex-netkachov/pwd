//! The rules for what an entry is, used by both the terminal app and the
//! browser.
//!
//! - An entry is YAML: a mapping of properties (see `fields`). Decrypted
//!   content that is other text is shown as it is, with the reason it is
//!   not YAML; anything else is binary: it can only be exported.
//! - A property whose name contains `password`, `secret` or `token` is
//!   sensitive: masked on screen and never searched.
//! - `***` in a typed value becomes a generated password (`generator`).

pub mod edit;
pub mod fields;
pub mod generator;

use std::borrow::Cow;
use std::fmt;

/// What decrypted content is, which decides what the apps do with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A YAML entry, shown and edited property by property.
    Yaml,
    /// Text that is not a YAML entry: shown as it is, with the reason.
    Text(NotYaml),
    /// Anything else; it can only be exported.
    Binary,
}

/// Why text is not a YAML entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotYaml {
    /// The first line that is wrong, counted from 1.
    pub line: Option<usize>,
    pub reason: &'static str,
}

impl fmt::Display for NotYaml {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.reason),
            None => f.write_str(self.reason),
        }
    }
}

/// Tells a YAML entry from other text and from binary content.
///
/// Text is UTF-8 or ANSI (Windows-1252) without control characters other
/// than tabs and line breaks. A YAML entry is UTF-8 text whose lines form a
/// mapping: `key: value` properties, properties nested under others, list
/// items, multi-line `|` and `>` blocks, comments and blank lines. An empty
/// file is an empty entry.
pub fn classify(bytes: &[u8]) -> Content {
    match decode(bytes) {
        None => Content::Binary,
        Some(Cow::Owned(_)) => Content::Text(NotYaml {
            line: None,
            reason: "the text is not UTF-8 (it is shown as ANSI, Windows-1252)",
        }),
        Some(Cow::Borrowed(text)) => match check_yaml(text) {
            Ok(()) => Content::Yaml,
            Err(e) => Content::Text(e),
        },
    }
}

/// Whether decrypted content is a YAML entry, which the apps show and
/// edit property by property (see `classify`).
pub fn is_yaml(bytes: &[u8]) -> bool {
    classify(bytes) == Content::Yaml
}

/// Decrypted content as text, YAML or not; `None` for binary content.
pub fn text(bytes: &[u8]) -> Option<String> {
    decode(bytes).map(Cow::into_owned)
}

/// UTF-8 without its byte order mark, or else Windows-1252; `None` when
/// the result has control characters other than tabs and line breaks.
fn decode(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(text.strip_prefix('\u{feff}').unwrap_or(text)),
        Err(_) => Cow::Owned(bytes.iter().map(|&b| windows_1252(b)).collect()),
    };
    let control = text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'));
    (!control).then_some(text)
}

/// A Windows-1252 byte as a character. The five bytes the code page leaves
/// out become C1 control characters, so content with them is binary.
fn windows_1252(byte: u8) -> char {
    const HIGH: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
        0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013,
        0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    match byte {
        0x80..=0x9F => {
            char::from_u32(u32::from(HIGH[usize::from(byte - 0x80)])).unwrap_or('\u{80}')
        }
        _ => char::from(byte),
    }
}

/// Whether text is a YAML entry, and if not, the first line that is wrong.
fn check_yaml(text: &str) -> Result<(), NotYaml> {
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
        let wrong = |reason| {
            Err(NotYaml {
                line: Some(i + 1),
                reason,
            })
        };
        // YAML does not indent with tabs
        if line.starts_with('\t') {
            return wrong("it is indented with a tab; YAML indents with spaces");
        }
        let indented = line.starts_with(' ');
        let list_item = trimmed == "-" || trimmed.starts_with("- ");
        if is_property(trimmed) {
            properties += 1;
        } else if list_item && properties > 0 {
            // `key:` followed by `- item` lines
        } else if indented && properties > 0 {
            // a value continued on the next line
        } else if list_item {
            return wrong(
                "a list item comes before any property; an entry is `name: value` properties",
            );
        } else if indented {
            return wrong("an indented line comes before any property");
        } else if trimmed.contains(':') {
            return wrong(
                "it is not a `name: value` property: the `:` after a name needs a space after it",
            );
        } else {
            return wrong("it is not a `name: value` property: there is no `:` after a name");
        }
    }
    Ok(())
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
    fn explains_why_text_is_not_yaml() {
        for (bytes, line, reason) in [
            (&b"just some text"[..], Some(1), "there is no `:`"),
            (b"user: tom\nfree text line\n", Some(2), "there is no `:`"),
            (b"https://example.com\n", Some(1), "needs a space"),
            (b"key: value\n\tindented: with a tab\n", Some(2), "tab"),
            (b"- a list\n- at the top\n", Some(1), "list item"),
            (b"  indented text\n", Some(1), "indented line"),
            (b"name: caf\xe9\n", None, "not UTF-8"),
        ] {
            let Content::Text(e) = classify(bytes) else {
                panic!("{bytes:?} is not text");
            };
            assert_eq!(e.line, line, "{bytes:?}");
            assert!(e.reason.contains(reason), "{bytes:?}: {e}");
        }
        assert_eq!(
            text(b"caf\xe9 \x80 \x93").unwrap(),
            "caf\u{e9} \u{20ac} \u{201c}"
        );
        assert_eq!(text(b"\xef\xbb\xbfa\r\n\tb").unwrap(), "a\r\n\tb");
    }

    #[test]
    fn treats_control_characters_as_binary() {
        for bytes in [
            &b"\x89PNG\r\n\x1a\n\0\0"[..],
            b"\xff\xfe\x00",
            b"a: 1\x07\n",
            b"a: 1\x7f\n",
            b"undefined in windows-1252: \x81",
            "C1 control: \u{85}".as_bytes(),
        ] {
            assert_eq!(classify(bytes), Content::Binary, "{bytes:?}");
            assert_eq!(text(bytes), None, "{bytes:?}");
        }
    }
}
