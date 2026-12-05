//! The recovery key: 20 random bytes shown as Crockford base32 in groups of 4.

pub const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Crockford base32 (no padding), most significant bits first.
pub fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for &b in bytes {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(CROCKFORD[((buffer >> bits) & 31) as usize] as char);
        }
        // Keep only the bits not yet written, so the buffer never overflows.
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(CROCKFORD[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// What a person typed, made comparable: separators and spaces dropped, upper case, and the
/// look-alike letters O, I, L read as 0, 1, 1.
pub fn normalize(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect()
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
    fn p2_base32_shape() {
        let n: usize = kani::any();
        kani::assume(n <= 4);
        let bytes: [u8; 4] = kani::any();
        let out = base32(&bytes[..n]);
        assert_eq!(out.len(), (n * 8).div_ceil(5));
        assert!(out.bytes().all(|c| CROCKFORD.contains(&c)));
    }

    /// P2b: every encoded key survives the ways a person retypes it: lower case, and spaces
    /// instead of dashes, normalize back to the same key.
    #[kani::proof]
    #[kani::unwind(10)]
    fn p2_typed_key_normalizes_back() {
        let bytes: [u8; 2] = kani::any();
        let enc = base32(&bytes);
        let typed: String = group(&enc).to_ascii_lowercase().replace('-', " ");
        assert_eq!(normalize(&typed), enc);
    }

    /// P2c: normalizing is idempotent and only yields 0-9 and A-Z without O, I, L.
    #[kani::proof]
    #[kani::unwind(8)]
    fn p2_normalize_idempotent() {
        let (buf, len) = crate::any_buf::<5>(&[b""], b"aoIl0-Z ");
        let n = normalize(core::str::from_utf8(&buf[..len]).unwrap());
        assert_eq!(normalize(&n), n);
        assert!(n.bytes().all(|c| c.is_ascii_digit() || (c.is_ascii_uppercase() && c != b'O' && c != b'I' && c != b'L')));
    }
}
