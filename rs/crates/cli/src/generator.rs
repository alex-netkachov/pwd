//! Password generator: 5 lowercase letters, 4 capitals, 4 digits and 2
//! symbols, shuffled. Same shape as the C# generator.

const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!$%&@{}*+";

/// Uniform random number in `0..n` from the OS generator.
fn below(n: usize) -> usize {
    assert!(n > 0 && n <= u32::MAX as usize);
    let n = n as u32;
    // reject the top partial range so every value is equally likely
    let zone = u32::MAX - u32::MAX % n;
    loop {
        let mut bytes = [0u8; 4];
        getrandom::getrandom(&mut bytes).expect("the OS random generator is available");
        let value = u32::from_le_bytes(bytes);
        if value < zone {
            return (value % n) as usize;
        }
    }
}

pub fn password() -> String {
    let mut chars: Vec<u8> = Vec::with_capacity(15);
    for (set, count) in [(LOWER, 5), (UPPER, 4), (DIGITS, 4), (SYMBOLS, 2)] {
        chars.extend((0..count).map(|_| set[below(set.len())]));
    }
    for i in (1..chars.len()).rev() {
        chars.swap(i, below(i + 1));
    }
    String::from_utf8(chars).expect("ASCII")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_right_shape() {
        let p = password();
        assert_eq!(p.len(), 15);
        let count = |set: &[u8]| p.bytes().filter(|b| set.contains(b)).count();
        assert_eq!(count(LOWER), 5);
        assert_eq!(count(UPPER), 4);
        assert_eq!(count(DIGITS), 4);
        assert_eq!(count(SYMBOLS), 2);
        assert_ne!(password(), password());
    }
}
