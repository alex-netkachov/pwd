//! Entries are text with YAML-style `key: value` lines. A property can hold
//! nested properties (lines indented under it) or a multi-line value
//! written as a block (`key: |-` followed by indented lines).

mod blocks;
mod secrets;
mod values;

pub use blocks::{delete_block, insert_property_after, is_list_item, move_block, nest_block};
pub use secrets::{is_secret, obscure, obscure_text, searchable, secret_owners};
pub use values::{property_value, rename_property, set_value};

pub const MASK: &str = "************";
const INDENT: &str = "  ";

/// `(key, value)` of a `key: value` line, the key keeping its indentation;
/// `None` for other lines.
pub fn split_line(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    (!key.trim().is_empty()).then(|| (key.trim_end(), value.trim()))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A multi-line value's header: `|` or `>`, then up to two of a chomping
/// indicator (`-`, `+`) and an indentation indicator (`1`-`9`), then
/// perhaps a comment.
fn is_block_marker(value: &str) -> bool {
    let value = value.split(" #").next().unwrap_or("").trim_end();
    let mut chars = value.chars();
    matches!(chars.next(), Some('|' | '>'))
        && value.len() <= 3
        && chars.all(|c| matches!(c, '-' | '+' | '1'..='9'))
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

/// Joins lines, keeping a final line break when `like` has one.
pub(crate) fn join_like(lines: &[String], like: &str) -> String {
    let mut out = lines.join("\n");
    if like.ends_with('\n') {
        out.push('\n');
    }
    out
}
