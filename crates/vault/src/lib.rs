//! A vault seen through plain paths: names and contents are encrypted with
//! `pwd-core` and kept in a `pwd-store`.

pub mod path;

use std::io;

use pwd_core::entry::Content;
pub use pwd_core::entry::NotYaml;
use pwd_core::v1::{
    parse_config, write_config, Cipher, ConfigError, DecryptError, InitialisationData,
};
use pwd_core::{check_password, PasswordCheck};
pub use pwd_store::EntryKind;
use pwd_store::Store;
use thiserror::Error;
use zeroize::Zeroizing;

#[derive(Debug, Error)]
pub enum OpenError {
    #[error("this folder has no vault (pwd.json is missing)")]
    NotFound,
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Debug, Error)]
pub enum VaultError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Decrypt(#[from] DecryptError),
    /// The entry is text, but not YAML; it can be viewed and exported.
    #[error("the entry is not YAML: {0}")]
    NotYaml(NotYaml),
    /// The entry decrypts, but is not text; it can only be exported.
    #[error("the entry is a binary file of {0} bytes")]
    Binary(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub path: Vec<String>,
    pub kind: EntryKind,
}

#[derive(Debug, Default)]
pub struct Listing {
    pub items: Vec<Item>,
    /// Names that did not decrypt with this password and were skipped.
    pub undecryptable: usize,
}

pub struct Vault<S> {
    store: S,
    data: InitialisationData,
    /// The key; `None` while locked.
    cipher: Option<Cipher>,
    /// While locked: a salted hash of the key, to check a password again.
    fingerprint: Option<([u8; 16], [u8; 32])>,
}

/// Whether a decrypted name is safe to show: no control characters and no
/// bidirectional overrides.
pub fn is_displayable(name: &str) -> bool {
    !name
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
}

fn locked() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "the vault is locked")
}

/// Compares in time that does not depend on where the bytes differ.
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl<S: Store> Vault<S> {
    pub fn exists(store: &S) -> io::Result<bool> {
        Ok(store.read_config()?.is_some())
    }

    /// Opens an existing vault. The returned check says whether the
    /// password matches; the caller decides what to do with a wrong one.
    pub fn open(store: S, password: &str) -> Result<(Self, PasswordCheck), OpenError> {
        let config = store.read_config()?.ok_or(OpenError::NotFound)?;
        let data = parse_config(&config)?;
        let cipher = Cipher::new(password, &data);
        let names: Vec<String> = store.list(&[])?.into_iter().map(|e| e.name).collect();
        let check = check_password(&cipher, names.iter().map(String::as_str));
        Ok((Self::with(store, data, cipher), check))
    }

    /// Creates a new vault. Confirm the password with the user before
    /// calling this: the config is written immediately and never replaced.
    pub fn create(store: S, password: &str) -> io::Result<Self> {
        let data = InitialisationData::random().map_err(io::Error::other)?;
        store.create_config(&write_config(&data))?;
        let cipher = Cipher::new(password, &data);
        Ok(Self::with(store, data, cipher))
    }

    fn with(store: S, data: InitialisationData, cipher: Cipher) -> Self {
        Self {
            store,
            data,
            cipher: Some(cipher),
            fingerprint: None,
        }
    }

    /// Drops the key; nothing can be read or written until `unlock`.
    pub fn lock(&mut self) -> io::Result<()> {
        let Some(cipher) = self.cipher.take() else {
            return Ok(());
        };
        let mut salt = [0u8; 16];
        getrandom::getrandom(&mut salt).map_err(io::Error::other)?;
        self.fingerprint = Some((salt, cipher.fingerprint(&salt)));
        Ok(())
    }

    pub fn is_locked(&self) -> bool {
        self.cipher.is_none()
    }

    /// Derives the key from `password` again; unlocks when it is the key
    /// the vault was locked with.
    pub fn unlock(&mut self, password: &str) -> bool {
        let Some((salt, fingerprint)) = self.fingerprint else {
            return self.cipher.is_some();
        };
        let cipher = Cipher::new(password, &self.data);
        if !same(&cipher.fingerprint(&salt), &fingerprint) {
            return false;
        }
        self.cipher = Some(cipher);
        self.fingerprint = None;
        true
    }

    fn cipher(&self) -> io::Result<&Cipher> {
        self.cipher.as_ref().ok_or_else(locked)
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    fn encrypt_path(&self, path: &[String]) -> io::Result<Vec<String>> {
        let cipher = self.cipher()?;
        Ok(path.iter().map(|s| cipher.encrypt_name(s)).collect())
    }

    /// Items in a folder, optionally with everything below it. Sorted by
    /// path; names that do not decrypt are skipped and counted.
    pub fn list(&self, folder: &[String], recursive: bool) -> io::Result<Listing> {
        let mut listing = Listing::default();
        self.list_into(folder, &self.encrypt_path(folder)?, recursive, &mut listing)?;
        listing.items.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(listing)
    }

    fn list_into(
        &self,
        folder: &[String],
        encrypted: &[String],
        recursive: bool,
        listing: &mut Listing,
    ) -> io::Result<()> {
        for entry in self.store.list(encrypted)? {
            // a name with control characters could drive the terminal
            // (escape sequences) or disguise itself (bidi overrides)
            let name = match self.cipher()?.decrypt_name(&entry.name) {
                Ok(name) if is_displayable(&name) => name,
                _ => {
                    listing.undecryptable += 1;
                    continue;
                }
            };
            let mut path = folder.to_vec();
            path.push(name);
            if recursive && entry.kind == EntryKind::Folder {
                let mut child = encrypted.to_vec();
                child.push(entry.name);
                self.list_into(&path, &child, true, listing)?;
            }
            listing.items.push(Item {
                path,
                kind: entry.kind,
            });
        }
        Ok(())
    }

    /// Whether the path is a file, a folder, or nothing. The root is a folder.
    pub fn kind(&self, path: &[String]) -> io::Result<Option<EntryKind>> {
        let Some((name, parent)) = path.split_last() else {
            return Ok(Some(EntryKind::Folder));
        };
        let encrypted = self.cipher()?.encrypt_name(name);
        let entries = match self.store.list(&self.encrypt_path(parent)?) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        Ok(entries
            .into_iter()
            .find(|e| e.name == encrypted)
            .map(|e| e.kind))
    }

    /// A YAML entry's text; `VaultError::NotYaml` for other text and
    /// `VaultError::Binary` for anything else.
    pub fn read(&self, path: &[String]) -> Result<Zeroizing<String>, VaultError> {
        let mut bytes = self.read_bytes(path)?;
        match pwd_core::entry::classify(&bytes) {
            Content::Yaml => {}
            Content::Text(e) => return Err(VaultError::NotYaml(e)),
            Content::Binary => return Err(VaultError::Binary(bytes.len())),
        }
        let text = String::from_utf8(std::mem::take(&mut *bytes))
            .map_err(|_| VaultError::Decrypt(DecryptError::NotUtf8))?;
        Ok(Zeroizing::new(text))
    }

    /// An entry's text, YAML or not; `VaultError::Binary` for content that
    /// is not text.
    pub fn read_text(&self, path: &[String]) -> Result<Zeroizing<String>, VaultError> {
        let bytes = self.read_bytes(path)?;
        pwd_core::entry::text(&bytes)
            .map(Zeroizing::new)
            .ok_or(VaultError::Binary(bytes.len()))
    }

    /// An entry's decrypted bytes, whatever they hold; for exporting.
    pub fn read_bytes(&self, path: &[String]) -> Result<Zeroizing<Vec<u8>>, VaultError> {
        let bytes = self.store.read(&self.encrypt_path(path)?)?;
        Ok(self.cipher()?.decrypt(&bytes)?)
    }

    /// Writes an entry's bytes as they are.
    pub fn write_bytes(&self, path: &[String], bytes: &[u8]) -> io::Result<()> {
        self.store
            .write(&self.encrypt_path(path)?, &self.cipher()?.encrypt(bytes))
    }

    pub fn write(&self, path: &[String], text: &str) -> io::Result<()> {
        self.store.write(
            &self.encrypt_path(path)?,
            &self.cipher()?.encrypt(text.as_bytes()),
        )
    }

    pub fn delete(&self, path: &[String]) -> io::Result<()> {
        self.store.delete(&self.encrypt_path(path)?)
    }

    pub fn rename(&self, from: &[String], to: &[String]) -> io::Result<()> {
        self.store
            .rename(&self.encrypt_path(from)?, &self.encrypt_path(to)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pwd_store::FolderStore;
    use std::path::Path;

    fn p(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn creates_writes_and_reopens() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::create(FolderStore::new(dir.path()), "secret").unwrap();
        vault.write(&p(&["site"]), "user: a\n").unwrap();
        vault.write(&p(&["f", "inner"]), "x").unwrap();
        assert_eq!(vault.kind(&p(&["f"])).unwrap(), Some(EntryKind::Folder));
        assert_eq!(
            vault.kind(&p(&["f", "inner"])).unwrap(),
            Some(EntryKind::File)
        );
        assert_eq!(vault.kind(&p(&["nope", "x"])).unwrap(), None);

        assert!(Vault::create(FolderStore::new(dir.path()), "other").is_err());

        let (vault, check) = Vault::open(FolderStore::new(dir.path()), "secret").unwrap();
        assert_eq!(check, PasswordCheck::Correct);
        assert_eq!(vault.read(&p(&["site"])).unwrap().as_str(), "user: a\n");

        let paths: Vec<_> = vault
            .list(&[], true)
            .unwrap()
            .items
            .into_iter()
            .map(|i| path::display(&i.path))
            .collect();
        assert_eq!(paths, ["/f", "/f/inner", "/site"]);

        vault.rename(&p(&["site"]), &p(&["f", "site"])).unwrap();
        vault.delete(&p(&["f", "inner"])).unwrap();
        let listing = vault.list(&p(&["f"]), false).unwrap();
        assert_eq!(listing.items.len(), 1);

        let (_, check) = Vault::open(FolderStore::new(dir.path()), "wrong").unwrap();
        assert_eq!(check, PasswordCheck::Wrong);
    }

    #[test]
    fn opens_vault_written_by_csharp() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/data/v1-vault");
        let (vault, check) = Vault::open(FolderStore::new(root), "pa$$w0rd").unwrap();
        assert_eq!(check, PasswordCheck::Correct);
        assert_eq!(
            vault
                .read(&p(&["folder", "deeper", "ключ"]))
                .unwrap()
                .as_str(),
            "пароль: 密码 🔑\n"
        );
        let listing = vault.list(&[], true).unwrap();
        assert_eq!(listing.undecryptable, 0);
        assert_eq!(
            listing
                .items
                .iter()
                .filter(|i| i.kind == EntryKind::File)
                .count(),
            5
        );
    }

    #[test]
    fn other_entries_are_read_as_text_or_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::create(FolderStore::new(dir.path()), "secret").unwrap();
        let photo: &[u8] = b"\x89PNG\0\x01";
        vault.write_bytes(&p(&["photo"]), photo).unwrap();
        vault.write(&p(&["note"]), "just text").unwrap();
        assert!(matches!(
            vault.read(&p(&["photo"])),
            Err(VaultError::Binary(6))
        ));
        assert!(matches!(
            vault.read(&p(&["note"])),
            Err(VaultError::NotYaml(NotYaml { line: Some(1), .. }))
        ));
        assert_eq!(
            vault.read_text(&p(&["note"])).unwrap().as_str(),
            "just text"
        );
        assert!(matches!(
            vault.read_text(&p(&["photo"])),
            Err(VaultError::Binary(6))
        ));
        assert_eq!(&*vault.read_bytes(&p(&["photo"])).unwrap(), photo);
    }

    #[test]
    fn missing_config_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            Vault::open(FolderStore::new(dir.path()), "x"),
            Err(OpenError::NotFound)
        ));
    }

    #[test]
    fn locking_drops_the_key_until_the_password_is_given_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::create(FolderStore::new(dir.path()), "secret").unwrap();
        vault.write(&p(&["a"]), "x: 1\n").unwrap();
        vault.lock().unwrap();
        assert!(vault.is_locked());
        assert!(vault.read(&p(&["a"])).is_err());
        assert!(vault.write(&p(&["b"]), "y").is_err());
        assert!(!vault.unlock("wrong"));
        assert!(vault.is_locked());
        assert!(vault.unlock("secret"));
        assert_eq!(vault.read(&p(&["a"])).unwrap().as_str(), "x: 1\n");

        // an empty vault still checks the password
        let dir = tempfile::tempdir().unwrap();
        let mut empty = Vault::create(FolderStore::new(dir.path()), "secret").unwrap();
        empty.lock().unwrap();
        assert!(!empty.unlock("typo"));
        assert!(empty.unlock("secret"));
    }

    #[test]
    fn names_that_could_drive_the_terminal_are_not_listed() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::create(FolderStore::new(dir.path()), "secret").unwrap();
        vault.write(&p(&["fine"]), "x: 1\n").unwrap();
        vault
            .write(&p(&["a\u{1b}]0;PWNED\u{7}"]), "x: 1\n")
            .unwrap();
        vault.write(&p(&["evil\u{202E}txt.exe"]), "x: 1\n").unwrap();
        let listing = vault.list(&[], true).unwrap();
        assert_eq!(listing.items.len(), 1);
        assert_eq!(listing.undecryptable, 2);
    }
}
