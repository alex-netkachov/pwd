//! Storage of vault files by their on-disk (encrypted) names.
//!
//! A store knows nothing about encryption: paths are lists of opaque name
//! segments and contents are opaque bytes. The same trait will be
//! implemented over HTTP for the browser, so the server can stay free of
//! keys.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "pwd.json";

/// Whether `name` can be a vault name: padded Base64Url (`A-Z a-z 0-9 - _`,
/// `=` at the end) of a non-empty multiple of 16 bytes, as encrypted names
/// are. Nothing else is read, written or listed, so the config, `.git`,
/// temporary files, Windows drive prefixes (`C:..`), alternate data streams
/// (`name:stream`) and device names (`CON`) are out of reach.
pub fn is_vault_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return false;
    }
    let padding = bytes.iter().rev().take_while(|&&b| b == b'=').count();
    if padding > 2 {
        return false;
    }
    let body_ok = bytes[..bytes.len() - padding]
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let decoded = bytes.len() / 4 * 3 - padding;
    body_ok && decoded > 0 && decoded.is_multiple_of(16)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreEntry {
    pub name: String,
    pub kind: EntryKind,
}

pub trait Store {
    /// The vault config, or `None` when the vault has none yet.
    fn read_config(&self) -> io::Result<Option<Vec<u8>>>;

    /// Writes the config of a new vault. Fails with `AlreadyExists` when
    /// one is there: an existing config is never replaced.
    fn create_config(&self, bytes: &[u8]) -> io::Result<()>;

    /// Entries of a folder; `[]` is the vault root. Only vault names are
    /// listed: not the config, `.git` or anything else in the folder.
    fn list(&self, folder: &[String]) -> io::Result<Vec<StoreEntry>>;

    fn read(&self, path: &[String]) -> io::Result<Vec<u8>>;

    /// Writes a file atomically, creating its folders: after a crash the
    /// file holds either the old or the new content, never a mix.
    fn write(&self, path: &[String], bytes: &[u8]) -> io::Result<()>;

    fn delete(&self, path: &[String]) -> io::Result<()>;

    /// Moves a file, creating the target's folders. Fails with
    /// `AlreadyExists` instead of replacing an existing target.
    fn rename(&self, from: &[String], to: &[String]) -> io::Result<()>;
}

/// A vault stored as a folder on the local disk.
#[derive(Debug, Clone)]
pub struct FolderStore {
    root: PathBuf,
}

impl FolderStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn resolve(&self, path: &[String]) -> io::Result<PathBuf> {
        let mut full = self.root.clone();
        for segment in path {
            if !is_vault_name(segment) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("invalid path segment {segment:?}"),
                ));
            }
            full.push(segment);
        }
        Ok(full)
    }

    fn resolve_file(&self, path: &[String]) -> io::Result<PathBuf> {
        if path.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the vault root is not a file",
            ));
        }
        self.resolve(path)
    }

    fn config_path(&self) -> PathBuf {
        self.root.join(CONFIG_FILE_NAME)
    }
}

impl Store for FolderStore {
    fn read_config(&self) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.config_path()) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn create_config(&self, bytes: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.config_path())?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn list(&self, folder: &[String]) -> io::Result<Vec<StoreEntry>> {
        let full = self.resolve(folder)?;
        let mut entries = Vec::new();
        for entry in fs::read_dir(full)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            // the config, .git, temporary files: not part of the vault
            if !is_vault_name(&name) {
                continue;
            }
            let file_type = entry.file_type()?;
            let kind = if file_type.is_dir() {
                EntryKind::Folder
            } else if file_type.is_file() {
                EntryKind::File
            } else {
                continue;
            };
            entries.push(StoreEntry { name, kind });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    fn read(&self, path: &[String]) -> io::Result<Vec<u8>> {
        fs::read(self.resolve_file(path)?)
    }

    fn write(&self, path: &[String], bytes: &[u8]) -> io::Result<()> {
        let target = self.resolve_file(path)?;
        let folder = target.parent().expect("a file path has a parent");
        fs::create_dir_all(folder)?;

        // The temporary name starts with '.', which is never valid
        // Base64Url, so a leftover is ignored when the vault is listed.
        let mut random = [0u8; 8];
        getrandom::getrandom(&mut random).map_err(io::Error::other)?;
        let suffix: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let temporary = folder.join(format!(".pwd-tmp-{suffix}"));

        let result = (|| {
            let mut file = File::create(&temporary)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &target)
        })();

        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    fn delete(&self, path: &[String]) -> io::Result<()> {
        fs::remove_file(self.resolve_file(path)?)
    }

    fn rename(&self, from: &[String], to: &[String]) -> io::Result<()> {
        let source = self.resolve_file(from)?;
        let target = self.resolve_file(to)?;
        if !source.is_file() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no such file"));
        }
        if target.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the target already exists",
            ));
        }
        fs::create_dir_all(target.parent().expect("a file path has a parent"))?;
        fs::rename(source, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A vault name for each test letter: Base64Url of 16 bytes.
    fn name(letter: &str) -> String {
        match letter {
            "a" => "AAAAAAAAAAAAAAAAAAAAAA==",
            "b" => "AQAAAAAAAAAAAAAAAAAAAA==",
            "c" => "AgAAAAAAAAAAAAAAAAAAAA==",
            "f" => "AwAAAAAAAAAAAAAAAAAAAA==",
            other => other,
        }
        .to_owned()
    }

    fn p(segments: &[&str]) -> Vec<String> {
        segments.iter().map(|s| name(s)).collect()
    }

    #[test]
    fn writes_reads_lists_and_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderStore::new(dir.path());

        store.write(&p(&["a"]), b"one").unwrap();
        store.write(&p(&["f", "b"]), b"two").unwrap();
        store.write(&p(&["a"]), b"three").unwrap();

        assert_eq!(store.read(&p(&["a"])).unwrap(), b"three");
        assert_eq!(
            store.list(&[]).unwrap(),
            vec![
                StoreEntry {
                    name: name("a"),
                    kind: EntryKind::File
                },
                StoreEntry {
                    name: name("f"),
                    kind: EntryKind::Folder
                },
            ]
        );
        assert_eq!(store.list(&p(&["f"])).unwrap().len(), 1);

        store.delete(&p(&["a"])).unwrap();
        assert_eq!(store.list(&[]).unwrap().len(), 1);

        // no temporary files left behind
        assert_eq!(fs::read_dir(dir.path().join(name("f"))).unwrap().count(), 1);
    }

    #[test]
    fn never_replaces_config() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderStore::new(dir.path());

        assert_eq!(store.read_config().unwrap(), None);
        store.create_config(b"first").unwrap();
        let error = store.create_config(b"second").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(store.read_config().unwrap().unwrap(), b"first");

        // and does not list it
        assert!(store.list(&[]).unwrap().is_empty());
    }

    #[test]
    fn rename_does_not_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderStore::new(dir.path());
        store.write(&p(&["a"]), b"a").unwrap();
        store.write(&p(&["b"]), b"b").unwrap();

        let error = store.rename(&p(&["a"]), &p(&["b"])).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);

        store.rename(&p(&["a"]), &p(&["f", "c"])).unwrap();
        assert_eq!(store.read(&p(&["f", "c"])).unwrap(), b"a");
    }

    #[test]
    fn rejects_escaping_paths() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderStore::new(dir.path());
        let bad_names = [
            &["..", "a"][..],
            &["a/b"],
            &[""],
            &["."],
            &["pwd.json"],
            &[".git", "config"],
            &["C:.."],
            &["D:AAAAAAAAAAAAAAAAAAAAAA=="],
            &["AAAAAAAAAAAAAAAAAAAAAA==:stream"],
            &["CON"],
            &["AAAAAAAAAAAAAAAAAAAAAA== "],
            &["AAAA"],
            &["AAAAAAAAAAAAAAAAAAAAA==="],
        ];
        for bad in bad_names {
            assert_eq!(
                store.write(&p(bad), b"x").unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }

    #[test]
    fn lists_only_vault_names() {
        let dir = tempfile::tempdir().unwrap();
        let store = FolderStore::new(dir.path());
        store.create_config(b"{}").unwrap();
        store.write(&p(&["a"]), b"x").unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join("notes.txt"), b"plain").unwrap();
        fs::write(dir.path().join(".pwd-tmp-00"), b"left").unwrap();
        let names: Vec<String> = store
            .list(&[])
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, [name("a")]);
        assert!(is_vault_name(
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
        ));
        assert!(is_vault_name("-_AAAAAAAAAAAAAAAAAAAA=="));
    }
}
