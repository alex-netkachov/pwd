use std::fmt;

use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use sha2::Sha256;
use thiserror::Error;
use zeroize::Zeroizing;

use super::config::{InitialisationData, IV_SIZE};
use crate::base64url;

pub const KEY_SIZE: usize = 32;
pub const PBKDF2_ROUNDS: u32 = 600_000;

type Encryptor = cbc::Encryptor<aes::Aes256>;
type Decryptor = cbc::Decryptor<aes::Aes256>;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DecryptError {
    /// Wrong key, or the data was damaged: CBC has no authentication, so
    /// the only signal is invalid padding.
    #[error("cannot decrypt: wrong password or damaged data")]
    Padding,
    #[error("decrypted data is not valid UTF-8")]
    NotUtf8,
    #[error("name is not valid Base64Url")]
    NotBase64Url,
}

/// Derives the v1 key: PBKDF2-HMAC-SHA256 of the UTF-8 password.
pub fn derive_key(password: &str, data: &InitialisationData) -> Zeroizing<[u8; KEY_SIZE]> {
    let mut key = Zeroizing::new([0u8; KEY_SIZE]);
    pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), data.salt(), PBKDF2_ROUNDS, &mut *key);
    key
}

/// Encrypts and decrypts names and contents of one v1 vault.
///
/// The key is wiped from memory when the cipher is dropped.
pub struct Cipher {
    key: Zeroizing<[u8; KEY_SIZE]>,
    iv: [u8; IV_SIZE],
}

impl Cipher {
    /// Derives the key from the password; this takes a noticeable fraction
    /// of a second by design.
    pub fn new(password: &str, data: &InitialisationData) -> Self {
        Self::from_key(derive_key(password, data), data)
    }

    pub fn from_key(key: Zeroizing<[u8; KEY_SIZE]>, data: &InitialisationData) -> Self {
        Self {
            key,
            iv: *data.iv(),
        }
    }

    /// SHA-256 of `salt` and the key: lets a locked vault check a password
    /// again without keeping the key or the password.
    pub fn fingerprint(&self, salt: &[u8]) -> [u8; 32] {
        use sha2::Digest;
        let mut hash = Sha256::new();
        hash.update(salt);
        hash.update(self.key.as_slice());
        hash.finalize().into()
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        Encryptor::new((&*self.key).into(), (&self.iv).into())
            .encrypt_padded_vec_mut::<Pkcs7>(plaintext)
    }

    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>, DecryptError> {
        Decryptor::new((&*self.key).into(), (&self.iv).into())
            .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
            .map(Zeroizing::new)
            .map_err(|_| DecryptError::Padding)
    }

    /// Decrypts file content to text. Invalid UTF-8 is an error, never
    /// silently replaced.
    pub fn decrypt_text(&self, ciphertext: &[u8]) -> Result<Zeroizing<String>, DecryptError> {
        let mut bytes = self.decrypt(ciphertext)?;
        let text =
            String::from_utf8(std::mem::take(&mut *bytes)).map_err(|_| DecryptError::NotUtf8)?;
        Ok(Zeroizing::new(text))
    }

    /// The on-disk name of one path segment.
    pub fn encrypt_name(&self, name: &str) -> String {
        base64url::encode(&self.encrypt(name.as_bytes()))
    }

    /// The plain name of one on-disk path segment.
    pub fn decrypt_name(&self, encoded: &str) -> Result<String, DecryptError> {
        let bytes = base64url::decode(encoded).ok_or(DecryptError::NotBase64Url)?;
        let name = self.decrypt_text(&bytes)?;
        Ok(name.as_str().to_owned())
    }
}

impl fmt::Debug for Cipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cipher").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cipher() -> Cipher {
        let data = InitialisationData::new([1; 8], [2; 16]);
        Cipher::from_key(Zeroizing::new([3; KEY_SIZE]), &data)
    }

    #[test]
    fn round_trips() {
        let cipher = cipher();
        for text in ["", "a", "0123456789abcdef", "пароль 🔑"] {
            let encrypted = cipher.encrypt(text.as_bytes());
            assert_eq!(encrypted.len() % 16, 0);
            assert_eq!(cipher.decrypt_text(&encrypted).unwrap().as_str(), text);
            assert_eq!(
                cipher.decrypt_name(&cipher.encrypt_name(text)).unwrap(),
                text
            );
        }
    }

    #[test]
    fn is_deterministic() {
        let cipher = cipher();
        assert_eq!(cipher.encrypt(b"same"), cipher.encrypt(b"same"));
    }

    #[test]
    fn rejects_bad_input() {
        let cipher = cipher();
        assert_eq!(cipher.decrypt(&[]).unwrap_err(), DecryptError::Padding);
        assert_eq!(cipher.decrypt(&[0; 15]).unwrap_err(), DecryptError::Padding);
        assert_eq!(
            cipher.decrypt_name("pwd.json").unwrap_err(),
            DecryptError::NotBase64Url
        );
    }

    #[test]
    fn debug_hides_key() {
        assert_eq!(format!("{:?}", cipher()), "Cipher { .. }");
    }
}
