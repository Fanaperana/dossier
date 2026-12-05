//! Tag names: one canonical spelling, so "#Proof of Address" and "proof-of-address" are the same tag.

/// Lower case, no leading `#`, words joined by `-`. An empty result means "no tag".
pub fn normalize(t: &str) -> String {
    let s = t.trim().trim_start_matches('#').trim();
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for c in s.chars() {
        if c.is_whitespace() {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push('-');
        }
        gap = false;
        out.extend(c.to_lowercase());
    }
    out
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
    }
}

#[cfg(kani)]
mod proofs {
    use super::normalize;

    /// P5: normalizing a tag twice changes nothing, and a tag never holds whitespace, never
    /// starts with `#` and never has upper-case letters (every ASCII input of up to 5 characters).
    #[kani::proof]
    #[kani::unwind(8)]
    fn p5_tags_canonical() {
        let (buf, len) = crate::any_buf::<5>(&[b""], b"#aB -\t");
        let n = normalize(core::str::from_utf8(&buf[..len]).unwrap());
        assert_eq!(normalize(&n), n);
        assert!(!n.contains(char::is_whitespace));
        assert!(!n.starts_with('#'));
        assert!(!n.bytes().any(|b| b.is_ascii_uppercase()));
    }
}
