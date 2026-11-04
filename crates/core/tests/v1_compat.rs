//! Byte-for-byte compatibility with the C# implementation.
//!
//! `tests/data` was produced from the C# implementation by a small C#
//! generator, which is in the git history with the C# code (commit
//! 1798425, `rs/testdata/generator`). The C# app has since been removed;
//! these files are the fixed reference for the v1 format.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use pwd_core::v1::{parse_config, write_config, Cipher, InitialisationData, CONFIG_FILE_NAME};
use pwd_core::{check_password, PasswordCheck};
use serde_json::Value;

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data")
}

fn vectors() -> Value {
    let text = fs::read_to_string(data_dir().join("v1-vectors.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} missing"))
}

#[test]
fn config_matches_csharp() {
    let vectors = vectors();
    let config = &vectors["config"];
    let bytes = STANDARD
        .decode(str_of(config, "initialisationData"))
        .unwrap();
    let data = InitialisationData::from_bytes(&bytes).unwrap();

    let written = write_config(&data);
    assert_eq!(String::from_utf8(written).unwrap(), str_of(config, "text"));
    assert_eq!(
        parse_config(str_of(config, "text").as_bytes()).unwrap(),
        data
    );
}

#[test]
fn ciphertexts_match_csharp() {
    let vectors = vectors();
    for case in vectors["cases"].as_array().unwrap() {
        let password = str_of(case, "password");
        let bytes = STANDARD.decode(str_of(case, "initialisationData")).unwrap();
        let data = InitialisationData::from_bytes(&bytes).unwrap();
        let cipher = Cipher::new(password, &data);

        for content in case["contents"].as_array().unwrap() {
            let plaintext = str_of(content, "plaintext");
            let expected = STANDARD.decode(str_of(content, "ciphertext")).unwrap();
            assert_eq!(
                cipher.encrypt(plaintext.as_bytes()),
                expected,
                "content {plaintext:?} with password {password:?}"
            );
            assert_eq!(cipher.decrypt_text(&expected).unwrap().as_str(), plaintext);
        }

        for name in case["names"].as_array().unwrap() {
            let plain = str_of(name, "name");
            let encoded = str_of(name, "encoded");
            assert_eq!(cipher.encrypt_name(plain), encoded, "name {plain:?}");
            assert_eq!(cipher.decrypt_name(encoded).unwrap(), plain);
        }
    }
}

/// Decrypts a vault folder into `/path → content`, the way a store will.
fn read_vault(
    cipher: &Cipher,
    root: &Path,
    folder: &Path,
    prefix: &str,
    out: &mut BTreeMap<String, String>,
) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let on_disk = entry.file_name().into_string().unwrap();
        if folder == root && on_disk == CONFIG_FILE_NAME {
            continue;
        }
        let name = cipher.decrypt_name(&on_disk).unwrap();
        let path = format!("{prefix}/{name}");
        if entry.file_type().unwrap().is_dir() {
            read_vault(cipher, root, &entry.path(), &path, out);
        } else {
            let content = cipher
                .decrypt_text(&fs::read(entry.path()).unwrap())
                .unwrap();
            out.insert(path, content.as_str().to_owned());
        }
    }
}

#[test]
fn reads_vault_written_by_csharp() {
    let vectors = vectors();
    let vault = &vectors["vault"];
    let root = data_dir().join("v1-vault");

    let data = parse_config(&fs::read(root.join(CONFIG_FILE_NAME)).unwrap()).unwrap();
    let cipher = Cipher::new(str_of(vault, "password"), &data);

    let mut actual = BTreeMap::new();
    read_vault(&cipher, &root, &root, "", &mut actual);

    let expected: BTreeMap<String, String> = vault["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                str_of(e, "path").to_owned(),
                str_of(e, "content").to_owned(),
            )
        })
        .collect();
    assert_eq!(actual, expected);

    // Every on-disk path is what Rust would write for the same plain path.
    for path in expected.keys() {
        let on_disk: PathBuf = path
            .trim_start_matches('/')
            .split('/')
            .map(|segment| cipher.encrypt_name(segment))
            .collect();
        assert!(
            root.join(on_disk).is_file(),
            "{path} not found under its encrypted name"
        );
    }

    let names: Vec<String> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    let names = names.iter().map(String::as_str);
    assert_eq!(
        check_password(&cipher, names.clone()),
        PasswordCheck::Correct
    );

    let wrong = Cipher::new("not the password", &data);
    assert_eq!(check_password(&wrong, names), PasswordCheck::Wrong);
}
