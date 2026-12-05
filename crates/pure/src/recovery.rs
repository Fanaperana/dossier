//! The recovery key: 20 random bytes shown as Crockford base32 in groups of 4.

pub const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Length of the Crockford base32 encoding of `n` bytes.
pub const fn encoded_len(n: usize) -> usize {
    (n * 8).div_ceil(5)
}

/// Crockford base32 (no padding), most significant bits first, written into `out` (which must
/// hold `encoded_len(bytes.len())` bytes). Returns the length. Allocation-free core of [`base32`].
pub fn base32_into(bytes: &[u8], out: &mut [u8]) -> usize {
    let mut n = 0;
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for &b in bytes {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out[n] = CROCKFORD[((buffer >> bits) & 31) as usize];
            n += 1;
        }
        // Keep only the bits not yet written, so the buffer never overflows.
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        out[n] = CROCKFORD[((buffer << (5 - bits)) & 31) as usize];
        n += 1;
    }
    n
}

/// Crockford base32 (no padding), most significant bits first.
pub fn base32(bytes: &[u8]) -> String {
    let mut out = vec![0u8; encoded_len(bytes.len())];
    let n = base32_into(bytes, &mut out);
    out.truncate(n);
    out.into_iter().map(char::from).collect()
}

/// One typed character, made comparable: `None` for separators and anything not a letter or
/// digit, upper case otherwise, and the look-alikes O, I, L read as 0, 1, 1.
pub fn normalize_char(c: char) -> Option<u8> {
    if !c.is_ascii_alphanumeric() {
        return None;
    }
    Some(match c.to_ascii_uppercase() {
        'O' => b'0',
        'I' | 'L' => b'1',
        c => c as u8,
    })
}

/// What a person typed, made comparable: separators and spaces dropped, upper case, and the
/// look-alike letters O, I, L read as 0, 1, 1.
pub fn normalize(input: &str) -> String {
    input.chars().filter_map(normalize_char).map(char::from).collect()
}

/// The key as shown: groups of 4 joined by `-`.
pub fn group(encoded: &str) -> String {
    encoded.as_bytes().chunks(4).map(|c| c.iter().map(|&b| b as char).collect::<String>()).collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        assert_eq!(base32(&[0xFF]), "ZW");
        assert_eq!(base32(&[0, 0, 0, 0, 0]), "00000000");
        let key = group(&base32(&[7u8; 20]));
        assert_eq!(key.len(), 39);
        assert_eq!(normalize(&key.to_lowercase().replace('-', " ")), key.replace('-', ""));
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// P2a: the encoding has the right length and only alphabet letters, for every input of
    /// up to 4 bytes (every value of every byte).
    #[kani::proof]
    #[kani::unwind(8)]
    #[kani::solver(cadical)]
    fn p2_base32_shape() {
        let n: usize = kani::any();
        kani::assume(n <= 4);
        let bytes: [u8; 4] = kani::any();
        let mut out = [0u8; 7];
        let len = base32_into(&bytes[..n], &mut out);
        assert_eq!(len, encoded_len(n));
        // Crockford letters: digits and upper case without I, L, O, U.
        for &c in &out[..len] {
            assert!(c.is_ascii_digit() || (c.is_ascii_uppercase() && c != b'I' && c != b'L' && c != b'O' && c != b'U'));
        }
    }

    /// P2b: every encoded key survives the ways a person retypes it: each letter in lower case
    /// or upper case, and a space or dash after any letter, normalizes back to the same key
    /// (every 2-byte key, every choice of case and separators).
    #[kani::proof]
    #[kani::unwind(10)]
    #[kani::solver(cadical)]
    fn p2_typed_key_normalizes_back() {
        let bytes: [u8; 2] = kani::any();
        let mut enc = [0u8; 4];
        let n = base32_into(&bytes, &mut enc);
        assert_eq!(n, 4);
        let mut back = [0u8; 4];
        let mut m = 0;
        for &e in &enc {
            let lower: bool = kani::any();
            let c = if lower { e.to_ascii_lowercase() } else { e };
            if let Some(x) = normalize_char(c as char) {
                back[m] = x;
                m += 1;
            }
            // A separator typed after the letter is dropped.
            let sep: u8 = kani::any();
            kani::assume(sep == b' ' || sep == b'-' || sep == b'.');
            assert_eq!(normalize_char(sep as char), None);
        }
        assert_eq!(m, 4);
        assert_eq!(back, enc);
    }

    /// P2c: normalizing is idempotent and only yields 0-9 and A-Z without O, I, L, for every
    /// Unicode character (`normalize` maps characters one by one, so this covers every string).
    #[kani::proof]
    #[kani::solver(cadical)]
    fn p2_normalize_idempotent() {
        let c: char = kani::any();
        if let Some(x) = normalize_char(c) {
            assert_eq!(normalize_char(x as char), Some(x));
            assert!(x.is_ascii_digit() || (x.is_ascii_uppercase() && x != b'O' && x != b'I' && x != b'L'));
        }
    }
}
