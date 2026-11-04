//! Base64Url as used for v1 file names.
//!
//! Standard Base64 with `+` replaced by `-` and `/` by `_`. Unlike RFC 4648
//! base64url, the `=` padding is kept, matching the C# implementation.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;

pub fn encode(input: &[u8]) -> String {
    STANDARD
        .encode(input)
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect()
}

/// Decodes a name; `None` when it is not valid padded Base64Url.
pub fn decode(input: &str) -> Option<Vec<u8>> {
    // '+' and '/' cannot occur in an encoded name, so reject them rather
    // than accepting two spellings of the same name.
    if input.contains(['+', '/']) {
        return None;
    }

    let standard: String = input
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();

    STANDARD.decode(standard).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_bytes_that_need_replacement() {
        let input = [0xfb, 0xff, 0xbf];
        let encoded = encode(&input);
        assert_eq!(encoded, "-_-_");
        assert_eq!(decode(&encoded).unwrap(), input);
    }

    #[test]
    fn keeps_padding() {
        assert_eq!(encode(b"a"), "YQ==");
        assert_eq!(decode("YQ==").unwrap(), b"a");
    }

    #[test]
    fn rejects_invalid_input() {
        assert!(decode("pwd.json").is_none());
        assert!(decode("YQ").is_none());
        assert!(decode("+/+/").is_none());
    }
}
