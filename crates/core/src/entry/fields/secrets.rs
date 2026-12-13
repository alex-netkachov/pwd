//! Which lines of an entry are secret: hidden on screen, never searched,
//! revealed together.

use super::blocks::block_end;
use super::{block_owners, indent_of, is_block_marker, join_like, split_line, MASK};

/// Words that make a property sensitive when its name contains one of them.
const SECRET_WORDS: [&str; 7] = [
    "password",
    "passwd",
    "passphrase",
    "passcode",
    "secret",
    "token",
    "credential",
];

/// Words that make a property sensitive when its name has one of them as a
/// whole word: `pin` but not `shipping`, `key` but not `monkey`.
const SECRET_NAMES: [&str; 6] = ["pin", "pwd", "cvv", "cvc", "key", "otp"];
/// For each line of an entry, the line of the secret that hides it:
///
/// - a property whose name is secret (`is_secret`) owns itself, and hides
///   everything under it: nested properties, list items, continuation
///   lines and the lines of a multi-line value, whatever its `|` or `>`
///   header;
/// - a property whose value is a flow collection mentioning a secret
///   (`creds: {user: a, password: x}`) owns itself;
/// - inside the multi-line value of another property (a note), a line is
///   read as text (see `obscure_text`).
///
/// Masking, search and revealing all go by this.
pub fn secret_owners<S: AsRef<str>>(lines: &[S]) -> Vec<Option<usize>> {
    let owners = block_owners(lines);
    let mut secret = vec![None; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].as_ref();
        if owners[i].is_some() {
            // a note's lines: secrets in them are hidden like in text
            let note: Vec<&str> = (i..lines.len())
                .take_while(|&j| owners[j] == owners[i])
                .map(|j| lines[j].as_ref())
                .collect();
            for (k, owner) in text_secret_owners(&note).into_iter().enumerate() {
                secret[i + k] = owner.map(|o| i + o);
            }
            i += note.len();
            continue;
        }
        if let Some((key, value)) = split_line(line) {
            if is_secret(key) {
                let end = block_end(lines, i).max(i + 1);
                for owner in &mut secret[i..end] {
                    *owner = Some(i);
                }
                i = end;
                continue;
            }
            if value.starts_with(['{', '[']) && is_secret(value) {
                secret[i] = Some(i);
            }
        }
        i += 1;
    }
    secret
}

/// `secret_owners` for text that is not YAML: a line whose part before the
/// first `:` names a secret owns itself and the more indented lines after
/// it.
fn text_secret_owners<S: AsRef<str>>(lines: &[S]) -> Vec<Option<usize>> {
    let mut secret = vec![None; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].as_ref();
        match line.split_once(':') {
            Some((key, _)) if is_secret(key) => {
                let indent = indent_of(line);
                let mut end = i + 1;
                while end < lines.len() {
                    let next = lines[end].as_ref();
                    if !next.trim().is_empty() && indent_of(next) <= indent {
                        break;
                    }
                    end += 1;
                }
                for owner in &mut secret[i..end] {
                    *owner = Some(i);
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    secret
}

/// `line` as shown when `owner` hides it: the value after the first `:` of
/// the secret's own line becomes the mask, other lines become the mask at
/// their indentation. A secret's own line without a value (or with only a
/// `|`/`>` header) shows as it is.
/// In YAML the mask follows `key: `; text keeps its spaces after the `:`.
fn masked(line: &str, own: bool, yaml: bool) -> String {
    if line.trim().is_empty() {
        return line.to_owned();
    }
    if !own {
        return format!("{}{MASK}", &line[..indent_of(line)]);
    }
    match line.split_once(':') {
        Some((key, value)) => {
            let trimmed = value.trim();
            if trimmed.is_empty() || is_block_marker(trimmed) {
                line.to_owned()
            } else {
                let space = if yaml {
                    " "
                } else {
                    &value[..value.len() - value.trim_start().len()]
                };
                format!("{}:{space}{MASK}", if yaml { key.trim_end() } else { key })
            }
        }
        None => format!("{}{MASK}", &line[..indent_of(line)]),
    }
}

/// Hides the secrets of an entry for display, line for line (see
/// `secret_owners`): `api token: abc` becomes `api token: ************`,
/// and each line under a secret becomes the mask.
pub fn obscure(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let owners = secret_owners(&lines);
    let shown: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| match owners[i] {
            Some(owner) => masked(line, owner == i, true),
            None => line.to_string(),
        })
        .collect();
    join_like(&shown, text)
}

/// Hides secrets in text that is not a YAML entry, line for line: on a line
/// whose part before the first `:` names a secret (`is_secret`), all after
/// that `:` becomes the mask, its leading spaces kept, and so does each
/// more indented line after it.
pub fn obscure_text(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let owners = text_secret_owners(&lines);
    let shown: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| match owners[i] {
            Some(owner) => masked(line, owner == i, false),
            None => line.to_string(),
        })
        .collect();
    join_like(&shown, text)
}
/// Whether a property's value is a secret: hidden on screen and never
/// searched.
pub fn is_secret(key: &str) -> bool {
    let key = key.to_lowercase();
    SECRET_WORDS.iter().any(|word| key.contains(word))
        || key
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| SECRET_NAMES.contains(&word))
}

/// What search looks at in an entry, lower-cased: every line except what
/// secrets hide (`secret_owners`); the names of secret properties are kept.
pub fn searchable(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let owners = secret_owners(&lines);
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        match owners[i] {
            None => out.push_str(line.trim()),
            Some(owner) if owner == i => match line.split_once(':') {
                Some((key, _)) => out.push_str(key.trim()),
                None => continue,
            },
            Some(_) => continue,
        }
        out.push('\n');
    }
    out.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obscures_secrets_in_text_that_is_not_yaml() {
        assert_eq!(
            obscure_text(
                "remember the milk\nMy Password: hunter2: x\napi_TOKEN:abc\n\
                 token here, no colon\nnote: password\nsecret:   \n- secret: s\n"
            ),
            "remember the milk\nMy Password: ************\napi_TOKEN:************\n\
             token here, no colon\nnote: password\nsecret:   \n- secret: ************\n"
        );
        assert_eq!(obscure_text("a\r\ntoken: t"), "a\ntoken: ************");
    }

    #[test]
    fn obscures_sensitive_properties() {
        assert_eq!(
            obscure("user: tom\npassword: secret\nOld Password:  x y\n"),
            "user: tom\npassword: ************\nOld Password: ************\n"
        );
        assert_eq!(
            obscure("API token: abc\nclient_secret: 'q'\n  nested Token: t"),
            "API token: ************\nclient_secret: ************\n  ************",
            "what is under a secret is hidden whole"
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
    fn searches_everything_but_secret_values() {
        let text = "User: Tom\npassword: s3cret\nnote: |-\n  Blue door\nold password: |-\n  hunter2\napi token: tk-9\n";
        let found = searchable(text);
        assert!(found.contains("user: tom") && found.contains("blue door"));
        assert!(found.contains("old password") && found.contains("api token"));
        assert!(!found.contains("s3cret") && !found.contains("hunter2"));
        assert!(!found.contains("tk-9"));
    }

    #[test]
    fn hides_everything_under_a_secret() {
        let text = "passwords:\n  - hunter2\nsecrets:\n  aws: AKIA1\npassword:\n  nextline\n\
                    password: abc\n  def\npassword: |2\n    block\n\
                    creds: {user: a, password: flow}\nnote: |-\n  recovery secret: |-\n    deep\n  plain\n\
                    pin: 1234\nshipping: fast\napi key: k\nmonkey: m\nuser: tom\n";
        let shown = obscure(text);
        let searched = searchable(text);
        for leak in [
            "hunter2", "AKIA1", "nextline", "abc", "def", "block", "flow", "deep", "1234",
        ] {
            assert!(!shown.contains(leak), "{leak} shown:\n{shown}");
            assert!(
                !searched.contains(&leak.to_lowercase()),
                "{leak} searchable"
            );
        }
        for kept in [
            "shipping: fast",
            "monkey: m",
            "user: tom",
            "  plain",
            "password: |2",
        ] {
            assert!(shown.contains(kept), "{kept} missing:\n{shown}");
        }
        assert_eq!(shown.lines().count(), text.lines().count(), "line for line");
        assert!(shown.contains("api key: ************"));
        assert!(searched.contains("passwords\n") && searched.contains("api key\n"));

        let text = "recovery secret: |-\n  one\n  two\nafter\n";
        assert_eq!(
            obscure_text(text),
            "recovery secret: |-\n  ************\n  ************\nafter\n"
        );
    }
}
