//! Tag names: one canonical spelling, so "#Proof of Address" and "proof-of-address" are the same tag.

/// Lower case, no leading `#` (however many, mixed with spaces), words joined by `-`.
/// An empty result means "no tag".
pub fn normalize(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    normalize_with(t, |c| out.push(c));
    out
}

/// The allocation-free core of [`normalize`]: emits the normalized characters one by one.
pub fn normalize_with(t: &str, mut emit: impl FnMut(char)) {
    let mut started = false;
    let mut gap = false;
    for c in t.chars() {
        if c.is_whitespace() {
            gap = true;
            continue;
        }
        if !started && c == '#' {
            // Leading `#` and spaces in any mix ("# #tax") are not part of the tag.
            continue;
        }
        if gap && started {
            emit('-');
        }
        gap = false;
        started = true;
        if c.is_ascii() {
            emit(c.to_ascii_lowercase());
        } else {
            c.to_lowercase().for_each(&mut emit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn examples() {
        assert_eq!(normalize("#Proof of Address"), "proof-of-address");
        assert_eq!(normalize("  ##tax  "), "tax");
        assert_eq!(normalize("ภาษี 2567"), "ภาษี-2567");
        assert_eq!(normalize("# "), "");
        assert_eq!(normalize("# #tax"), "tax");
        assert_eq!(normalize(" ## # Tax  Form "), "tax-form");
        assert_eq!(normalize("c#  sharp"), "c#-sharp");
    }
}

#[cfg(kani)]
mod proofs {
    use super::normalize_with;

    /// Normalizes ASCII text into a fixed buffer (no heap): the bytes and their count.
    fn norm<const N: usize>(input: &[u8]) -> ([u8; N], usize) {
        let mut out = [0u8; N];
        let mut n = 0;
        normalize_with(crate::ascii(input), |c| {
            out[n] = c as u8;
            n += 1;
        });
        (out, n)
    }

    /// P5: normalizing a tag twice changes nothing, and a tag never holds whitespace, never
    /// starts with `#` and never has upper-case letters (every ASCII input of up to 5 characters
    /// over `#`, letters of both cases, space, tab and `-`).
    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(7)]
    fn p5_tags_canonical() {
        let (buf, len) = crate::any_buf::<5>(&[b""], b"#aB -\t");
        let (n, nl) = norm::<5>(&buf[..len]);
        let (again, al) = norm::<5>(&n[..nl]);
        assert_eq!(&again[..al], &n[..nl]);
        assert!(nl == 0 || n[0] != b'#');
        for &c in &n[..nl] {
            assert!(c != b' ' && c != b'\t' && !c.is_ascii_uppercase());
        }
        kani::cover!(nl > 0 && len > nl, "a messy tag is cleaned");
    }
}
