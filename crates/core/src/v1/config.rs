use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::Value;
use thiserror::Error;

pub const CONFIG_FILE_NAME: &str = "pwd.json";
pub const SALT_SIZE: usize = 8;
pub const IV_SIZE: usize = 16;
const DATA_SIZE: usize = SALT_SIZE + IV_SIZE;

/// The salt and IV stored in `pwd.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitialisationData {
    salt: [u8; SALT_SIZE],
    iv: [u8; IV_SIZE],
}

impl InitialisationData {
    pub fn new(salt: [u8; SALT_SIZE], iv: [u8; IV_SIZE]) -> Self {
        Self { salt, iv }
    }

    /// Fresh random data for a new vault.
    pub fn random() -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; DATA_SIZE];
        getrandom::getrandom(&mut bytes)?;
        Ok(Self::from_bytes(&bytes).expect("length is correct"))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ConfigError> {
        if bytes.len() != DATA_SIZE {
            return Err(ConfigError::InvalidLength(bytes.len()));
        }
        let mut salt = [0u8; SALT_SIZE];
        let mut iv = [0u8; IV_SIZE];
        salt.copy_from_slice(&bytes[..SALT_SIZE]);
        iv.copy_from_slice(&bytes[SALT_SIZE..]);
        Ok(Self { salt, iv })
    }

    pub fn to_bytes(&self) -> [u8; DATA_SIZE] {
        let mut bytes = [0u8; DATA_SIZE];
        bytes[..SALT_SIZE].copy_from_slice(&self.salt);
        bytes[SALT_SIZE..].copy_from_slice(&self.iv);
        bytes
    }

    pub fn salt(&self) -> &[u8; SALT_SIZE] {
        &self.salt
    }

    pub fn iv(&self) -> &[u8; IV_SIZE] {
        &self.iv
    }
}

/// Why `pwd.json` could not be used.
///
/// The C# implementation treated an unreadable config as missing and
/// replaced it with fresh random data, which made the vault unreadable.
/// Every problem is reported here instead, and callers must never
/// overwrite an existing config because of one.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("pwd.json is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("pwd.json has no {0} property")]
    MissingProperty(&'static str),
    #[error("pwd.json property {0} has the wrong type")]
    WrongType(&'static str),
    #[error("pwd.json initialisation data is not valid Base64")]
    InvalidBase64,
    #[error("pwd.json initialisation data is {0} bytes, expected 24")]
    InvalidLength(usize),
}

/// Reads the initialisation data from the contents of `pwd.json`.
pub fn parse_config(json: &[u8]) -> Result<InitialisationData, ConfigError> {
    let root: Value = serde_json::from_slice(json)?;

    let cipher = root
        .as_object()
        .ok_or(ConfigError::WrongType("(root)"))?
        .get("Cipher")
        .ok_or(ConfigError::MissingProperty("Cipher"))?;

    let data = cipher
        .as_object()
        .ok_or(ConfigError::WrongType("Cipher"))?
        .get("InitialisationData")
        .ok_or(ConfigError::MissingProperty("Cipher.InitialisationData"))?
        .as_str()
        .ok_or(ConfigError::WrongType("Cipher.InitialisationData"))?;

    let bytes = STANDARD
        .decode(data)
        .map_err(|_| ConfigError::InvalidBase64)?;

    InitialisationData::from_bytes(&bytes)
}

/// The contents of a new `pwd.json`, exactly as the C# implementation
/// writes it.
pub fn write_config(data: &InitialisationData) -> Vec<u8> {
    format!(
        "{{\"Cipher\":{{\"InitialisationData\":\"{}\"}}}}",
        STANDARD.encode(data.to_bytes())
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let data = InitialisationData::random().unwrap();
        assert_eq!(parse_config(&write_config(&data)).unwrap(), data);
    }

    #[test]
    fn accepts_extra_properties() {
        let json = br#"{"Other":1,"Cipher":{"InitialisationData":"AAECAwQFBgcICQoLDA0ODxAREhMUFRYX","X":2}}"#;
        let data = parse_config(json).unwrap();
        assert_eq!(data.salt(), &[0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn reports_each_problem() {
        assert!(matches!(parse_config(b"{"), Err(ConfigError::Json(_))));
        assert!(matches!(
            parse_config(b"{}"),
            Err(ConfigError::MissingProperty("Cipher"))
        ));
        assert!(matches!(
            parse_config(br#"{"Cipher":{}}"#),
            Err(ConfigError::MissingProperty(_))
        ));
        assert!(matches!(
            parse_config(br#"{"Cipher":{"InitialisationData":5}}"#),
            Err(ConfigError::WrongType(_))
        ));
        assert!(matches!(
            parse_config(br#"{"Cipher":{"InitialisationData":"!!"}}"#),
            Err(ConfigError::InvalidBase64)
        ));
        assert!(matches!(
            parse_config(br#"{"Cipher":{"InitialisationData":"AAAA"}}"#),
            Err(ConfigError::InvalidLength(3))
        ));
    }
}
