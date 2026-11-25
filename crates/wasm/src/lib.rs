//! pwd in the browser: the vault format and the entry format compiled to
//! WebAssembly. The page fetches encrypted files from the local server and
//! decrypts them here; the server never sees the password or the key.

use pwd_core::entry::{fields, generator};
use pwd_core::v1::{parse_config, Cipher, InitialisationData, KEY_SIZE};
use pwd_core::{check_password, PasswordCheck};
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

fn error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// The salt the browser's PBKDF2 needs, from the contents of `pwd.json`.
/// The page derives the key with the built-in Web Crypto API, which is
/// much faster than PBKDF2 in WebAssembly.
#[wasm_bindgen(js_name = configSalt)]
pub fn config_salt(config: &[u8]) -> Result<Vec<u8>, JsError> {
    Ok(parse_config(config).map_err(error)?.salt().to_vec())
}

/// The PBKDF2 rounds of the v1 format.
#[wasm_bindgen(js_name = pbkdf2Rounds)]
pub fn pbkdf2_rounds() -> u32 {
    pwd_core::v1::PBKDF2_ROUNDS
}

/// An unlocked vault: encrypts and decrypts names and contents.
#[wasm_bindgen]
pub struct Session {
    cipher: Cipher,
}

#[wasm_bindgen]
impl Session {
    /// Unlocks with a key derived by the page (32 bytes of PBKDF2-SHA256).
    #[wasm_bindgen(js_name = fromKey)]
    pub fn from_key(config: &[u8], key: &[u8]) -> Result<Session, JsError> {
        let data: InitialisationData = parse_config(config).map_err(error)?;
        let key: [u8; KEY_SIZE] = key
            .try_into()
            .map_err(|_| JsError::new("the key must be 32 bytes"))?;
        Ok(Session {
            cipher: Cipher::from_key(Zeroizing::new(key), &data),
        })
    }

    /// Unlocks with the password, deriving the key here (slow).
    #[wasm_bindgen(js_name = fromPassword)]
    pub fn from_password(config: &[u8], password: &str) -> Result<Session, JsError> {
        let data = parse_config(config).map_err(error)?;
        Ok(Session {
            cipher: Cipher::new(password, &data),
        })
    }

    /// `empty`, `correct`, `mixed` or `wrong`, from the root folder's
    /// on-disk names.
    pub fn check(&self, names: Vec<String>) -> String {
        match check_password(&self.cipher, names.iter().map(String::as_str)) {
            PasswordCheck::Empty => "empty",
            PasswordCheck::Correct => "correct",
            PasswordCheck::Mixed { .. } => "mixed",
            PasswordCheck::Wrong => "wrong",
        }
        .to_owned()
    }

    #[wasm_bindgen(js_name = encryptName)]
    pub fn encrypt_name(&self, name: &str) -> String {
        self.cipher.encrypt_name(name)
    }

    /// The plain name, or `undefined` when it does not decrypt.
    #[wasm_bindgen(js_name = decryptName)]
    pub fn decrypt_name(&self, encoded: &str) -> Option<String> {
        self.cipher.decrypt_name(encoded).ok()
    }

    pub fn encrypt(&self, text: &str) -> Vec<u8> {
        self.cipher.encrypt(text.as_bytes())
    }

    pub fn decrypt(&self, bytes: &[u8]) -> Result<String, JsError> {
        let text = self.cipher.decrypt_text(bytes).map_err(error)?;
        Ok(text.as_str().to_owned())
    }

    /// Decrypted bytes, whatever they hold; for exporting binary entries.
    #[wasm_bindgen(js_name = decryptBytes)]
    pub fn decrypt_bytes(&self, bytes: &[u8]) -> Result<Vec<u8>, JsError> {
        Ok(self.cipher.decrypt(bytes).map_err(error)?.to_vec())
    }
}

/// Whether decrypted content is a YAML entry; other text is shown as it
/// is and anything else is binary (the rule of `pwd_core::entry::classify`).
#[wasm_bindgen(js_name = isYaml)]
pub fn is_yaml(bytes: &[u8]) -> bool {
    pwd_core::entry::is_yaml(bytes)
}

/// Why decrypted content is not a YAML entry when it is other text;
/// nothing for a YAML entry or binary content.
#[wasm_bindgen(js_name = notYaml)]
pub fn not_yaml(bytes: &[u8]) -> Option<String> {
    match pwd_core::entry::classify(bytes) {
        pwd_core::entry::Content::Text(e) => Some(e.to_string()),
        _ => None,
    }
}

/// Decrypted content as text, YAML or not (UTF-8, or else Windows-1252);
/// nothing for binary content.
#[wasm_bindgen(js_name = textOf)]
pub fn decode_text(bytes: &[u8]) -> Option<String> {
    pwd_core::entry::text(bytes)
}

// ---- the entry format ------------------------------------------------------

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

/// Joins lines, keeping a final line break when the original had one.
fn join(lines: &[String], like: &str) -> String {
    let mut text = lines.join("\n");
    if like.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Text with the values of sensitive properties (name containing
/// `password`, `secret` or `token`) replaced by the mask.
#[wasm_bindgen]
pub fn obscure(text: &str) -> String {
    fields::obscure(text)
}

/// The mask shown instead of a password.
#[wasm_bindgen]
pub fn mask() -> String {
    fields::MASK.to_owned()
}

#[wasm_bindgen(js_name = isSecret)]
pub fn is_secret(name: &str) -> bool {
    fields::is_secret(name)
}

/// What search looks at: everything but secret values, lower-cased.
#[wasm_bindgen]
pub fn searchable(text: &str) -> String {
    fields::searchable(text)
}

/// `[name, value]` of a `name: value` line, the name with its indentation;
/// `undefined` for other lines.
#[wasm_bindgen(js_name = splitLine)]
pub fn split_line(line: &str) -> Option<Vec<String>> {
    fields::split_line(line).map(|(key, value)| vec![key.to_owned(), value.to_owned()])
}

/// For each line, the index of the property whose multi-line value it
/// belongs to, or -1 when the line is a property itself.
#[wasm_bindgen(js_name = blockOwners)]
pub fn block_owners(text: &str) -> Vec<i32> {
    fields::block_owners(&lines(text))
        .into_iter()
        .map(|owner| owner.map_or(-1, |i| i as i32))
        .collect()
}

#[wasm_bindgen(js_name = propertyValue)]
pub fn property_value(text: &str, line: usize) -> String {
    let lines = lines(text);
    if line >= lines.len() {
        return String::new();
    }
    fields::property_value(&lines, line)
}

/// The text with the property's value replaced; `***` becomes a
/// generated password.
#[wasm_bindgen(js_name = setValue)]
pub fn set_value(text: &str, line: usize, value: &str) -> Option<String> {
    let mut all = lines(text);
    if line >= all.len() {
        return None;
    }
    fields::set_value(&mut all, line, &expand_passwords(value));
    Some(join(&all, text))
}

#[wasm_bindgen(js_name = renameProperty)]
pub fn rename_property(text: &str, line: usize, name: &str) -> Option<String> {
    let mut all = lines(text);
    let renamed = fields::rename_property(all.get(line)?, name)?;
    all[line] = renamed;
    Some(join(&all, text))
}

/// The text with `name:` added at the end.
#[wasm_bindgen(js_name = addProperty)]
pub fn add_property(text: &str, name: &str) -> String {
    let mut updated = text.to_owned();
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(name.trim());
    updated.push_str(":\n");
    updated
}

/// A property moved one line up or down with what is nested under it.
#[wasm_bindgen(getter_with_clone)]
pub struct Moved {
    pub text: String,
    pub line: usize,
}

#[wasm_bindgen(js_name = moveProperty)]
pub fn move_property(text: &str, line: usize, up: bool) -> Option<Moved> {
    let mut all = lines(text);
    if line >= all.len() {
        return None;
    }
    let line = fields::move_block(&mut all, line, up)?;
    Some(Moved {
        text: join(&all, text),
        line,
    })
}

/// A property nested one level deeper or shallower.
#[wasm_bindgen(js_name = nestProperty)]
pub fn nest_property(text: &str, line: usize, deeper: bool) -> Option<String> {
    let mut all = lines(text);
    if line >= all.len() || !fields::nest_block(&mut all, line, deeper) {
        return None;
    }
    Some(join(&all, text))
}

/// Replaces each `***` with a generated password.
#[wasm_bindgen(js_name = expandPasswords)]
pub fn expand_passwords(text: &str) -> String {
    let mut text = text.to_owned();
    while text.contains("***") {
        text = text.replacen("***", &generator::password(), 1);
    }
    text
}

#[wasm_bindgen(js_name = generatePassword)]
pub fn generate_password() -> String {
    generator::password()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_entries_like_the_terminal_app() {
        let text = "user: tom\npassword: secret\n";
        assert_eq!(
            set_value(text, 0, "a\nb").unwrap(),
            "user: |-\n  a\n  b\npassword: secret\n"
        );
        assert_eq!(
            rename_property(text, 0, "login").unwrap(),
            "login: tom\npassword: secret\n"
        );
        let moved = move_property(text, 1, true).unwrap();
        assert_eq!(
            (moved.text.as_str(), moved.line),
            ("password: secret\nuser: tom\n", 0)
        );
        assert_eq!(
            nest_property(text, 1, true).unwrap(),
            "user: tom\n  password: secret\n"
        );
        assert_eq!(add_property("x: 1", "url"), "x: 1\nurl:\n");
        assert_eq!(block_owners("a: |-\n  x\nb: 1"), [-1, 0, -1]);
        assert_eq!(
            set_value(text, 1, "***").unwrap().len(),
            text.len() - 6 + 15
        );
    }
}
