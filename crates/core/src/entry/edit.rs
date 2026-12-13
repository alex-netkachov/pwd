//! Changes to an entry's text as a whole, for the terminal and the browser
//! alike: each splits the text into lines, changes them (see `fields`) and
//! joins them again, keeping a final line break. Every copy is zeroized
//! when dropped.

use zeroize::Zeroizing;

use super::fields::{self, join_like};
use super::generator;

pub type Text = Zeroizing<String>;

fn lines(text: &str) -> Zeroizing<Vec<String>> {
    Zeroizing::new(text.lines().map(str::to_owned).collect())
}

fn join(lines: &[String], like: &str) -> Text {
    Zeroizing::new(join_like(lines, like))
}

/// A value of just `***` becomes a generated password; any other value,
/// even with `***` in it, stays as it is.
pub fn expand_password(value: &str) -> Text {
    Zeroizing::new(if value.trim() == "***" {
        generator::password()
    } else {
        value.to_owned()
    })
}

/// `text` with the value of the property at `line` replaced (`***`
/// generates a password).
pub fn with_value(text: &str, line: usize, value: &str) -> Option<Text> {
    let mut all = lines(text);
    if line >= all.len() {
        return None;
    }
    fields::set_value(&mut all, line, &expand_password(value));
    Some(join(&all, text))
}

/// `text` with the property at `line` renamed.
pub fn with_name(text: &str, line: usize, name: &str) -> Option<Text> {
    let mut all = lines(text);
    let renamed = fields::rename_property(all.get(line)?, name)?;
    all[line] = renamed;
    Some(join(&all, text))
}

/// `text` with an empty property `name:` added at the end, and its line.
pub fn with_new_property(text: &str, name: &str) -> (Text, usize) {
    let mut updated = Zeroizing::new(text.to_owned());
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(name.trim());
    updated.push_str(":\n");
    let line = updated.lines().count() - 1;
    (updated, line)
}

/// `text` with `name:` added after the node at `after` and what it holds,
/// and the new line.
pub fn with_property_after(text: &str, after: usize, name: &str) -> (Text, usize) {
    let mut all = lines(text);
    if all.is_empty() {
        return with_new_property(text, name);
    }
    let after = after.min(all.len() - 1);
    let line = fields::insert_property_after(&mut all, after, name);
    let mut updated = join(&all, text);
    if !updated.ends_with('\n') {
        updated.push('\n');
    }
    (updated, line)
}

/// `text` without the node at `line` and what is nested under it.
pub fn without(text: &str, line: usize) -> Text {
    let mut all = lines(text);
    if line < all.len() {
        fields::delete_block(&mut all, line);
    }
    join(&all, text)
}

/// `text` with the node at `line` moved past its previous or next sibling
/// (`fields::move_block`), and its new line.
pub fn moved(text: &str, line: usize, up: bool) -> Option<(Text, usize)> {
    let mut all = lines(text);
    if line >= all.len() {
        return None;
    }
    let line = fields::move_block(&mut all, line, up)?;
    Some((join(&all, text), line))
}

/// `text` with the node at `line` nested one level deeper or shallower
/// (`fields::nest_block`), and its new line.
pub fn nested(text: &str, line: usize, deeper: bool) -> Option<(Text, usize)> {
    let mut all = lines(text);
    if line >= all.len() {
        return None;
    }
    let line = fields::nest_block(&mut all, line, deeper)?;
    Some((join(&all, text), line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_keep_the_final_line_break() {
        let text = "a: 1\nb: 2\n";
        assert_eq!(*with_value(text, 0, "x").unwrap(), "a: x\nb: 2\n");
        assert_eq!(*with_name(text, 1, "c").unwrap(), "a: 1\nc: 2\n");
        assert_eq!(*without(text, 0), "b: 2\n");
        assert_eq!(*moved(text, 1, true).unwrap().0, "b: 2\na: 1\n");
        assert_eq!(*with_value("a: 1", 0, "x").unwrap(), "a: x");
        assert!(with_value(text, 5, "x").is_none());
    }

    #[test]
    fn adds_properties_at_the_end_or_after_a_node() {
        assert_eq!(with_new_property("", " a "), ("a:\n".to_owned().into(), 0));
        assert_eq!(
            with_new_property("x: 1", "a"),
            ("x: 1\na:\n".to_owned().into(), 1)
        );
        let (text, line) = with_property_after("x:\n  y: 1\nz: 2", 0, "a");
        assert_eq!((text.as_str(), line), ("x:\n  y: 1\na:\nz: 2\n", 2));
    }

    #[test]
    fn only_a_whole_value_of_stars_generates_a_password() {
        assert_eq!(expand_password(" *** ").len(), 15);
        assert_eq!(*expand_password("ab***cd"), "ab***cd");
    }
}
