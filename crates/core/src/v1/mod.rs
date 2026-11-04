//! The v1 vault format, compatible byte for byte with the C# implementation.
//!
//! - `pwd.json` holds 24 bytes of initialisation data: an 8-byte salt and a
//!   16-byte IV, shared by every file in the vault.
//! - The key is PBKDF2-HMAC-SHA256 of the UTF-8 password, 600,000 rounds,
//!   32 bytes.
//! - Names and contents are AES-256-CBC with PKCS7 padding, all with that IV.
//! - Each path segment is the Base64Url of its encrypted name; file content
//!   is the raw ciphertext.

mod cipher;
mod config;

pub use cipher::{derive_key, Cipher, DecryptError, KEY_SIZE, PBKDF2_ROUNDS};
pub use config::{
    parse_config, write_config, ConfigError, InitialisationData, CONFIG_FILE_NAME, IV_SIZE,
    SALT_SIZE,
};
