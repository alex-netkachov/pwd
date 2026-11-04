//! Telling a wrong password from an empty vault.
//!
//! v1 has no key-check value, so the only evidence is whether the names in
//! the vault decrypt. A wrong key still produces valid padding and UTF-8
//! for roughly one name in a few hundred, so a single success proves
//! little; the decision looks at all names.

use crate::v1::Cipher;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordCheck {
    /// No encrypted names to check against: a new or empty vault.
    Empty,
    /// Every encrypted name decrypts.
    Correct,
    /// Most names decrypt, but some do not. Likely the right password,
    /// with some entries written under another password.
    Mixed { decrypted: usize, failed: usize },
    /// No names, or too few to be chance, decrypt.
    Wrong,
}

impl PasswordCheck {
    /// Whether the vault may be opened with this password.
    pub fn is_usable(self) -> bool {
        !matches!(self, PasswordCheck::Wrong)
    }
}

/// Checks the password against on-disk names, for example the entries of
/// the vault's root folder. Names that are not encrypted names at all
/// (`pwd.json`, `.git`) are ignored.
pub fn check_password<'a>(
    cipher: &Cipher,
    names: impl IntoIterator<Item = &'a str>,
) -> PasswordCheck {
    let (mut decrypted, mut failed) = (0usize, 0usize);

    for name in names {
        let Some(bytes) = crate::base64url::decode(name) else {
            continue;
        };
        if bytes.is_empty() || bytes.len() % 16 != 0 {
            continue;
        }
        match cipher.decrypt_text(&bytes) {
            Ok(_) => decrypted += 1,
            Err(_) => failed += 1,
        }
    }

    match (decrypted, failed) {
        (0, 0) => PasswordCheck::Empty,
        (_, 0) => PasswordCheck::Correct,
        (d, f) if d > f => PasswordCheck::Mixed {
            decrypted: d,
            failed: f,
        },
        _ => PasswordCheck::Wrong,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1::{InitialisationData, KEY_SIZE};
    use zeroize::Zeroizing;

    fn cipher(key: u8) -> Cipher {
        let data = InitialisationData::new([1; 8], [2; 16]);
        Cipher::from_key(Zeroizing::new([key; KEY_SIZE]), &data)
    }

    #[test]
    fn classifies_names() {
        let right = cipher(1);
        let wrong = cipher(2);
        let names: Vec<String> = ["a", "b", "c"]
            .iter()
            .map(|n| right.encrypt_name(n))
            .collect();
        let foreign = wrong.encrypt_name("x");

        let mut all: Vec<&str> = names.iter().map(String::as_str).collect();
        all.extend(["pwd.json", ".git"]);
        let mut with_foreign = all.clone();
        with_foreign.push(&foreign);

        assert_eq!(
            check_password(&right, ["pwd.json", ".git"]),
            PasswordCheck::Empty
        );
        assert_eq!(check_password(&right, all.clone()), PasswordCheck::Correct);
        assert_eq!(
            check_password(&right, with_foreign),
            PasswordCheck::Mixed {
                decrypted: 3,
                failed: 1
            }
        );
        assert_eq!(check_password(&wrong, all), PasswordCheck::Wrong);
    }
}
