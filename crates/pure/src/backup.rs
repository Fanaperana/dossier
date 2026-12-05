//! Which entries of a backup file may be written to disk on restore.

/// Only the vault's own files: `vault.json`, `index.db`, and `blobs/<2 hex>/<hex>`.
/// Anything else (`..`, absolute paths, backslashes, drive letters, other names) is refused.
pub fn entry_allowed(name: &str) -> bool {
    if name == "vault.json" || name == "index.db" {
        return true;
    }
    // "blobs/" + exactly 2 hex digits + "/" + at least 1 hex digit, nothing else.
    let Some(rest) = name.strip_prefix("blobs/") else { return false };
    let b = rest.as_bytes();
    b.len() >= 4 && b[0].is_ascii_hexdigit() && b[1].is_ascii_hexdigit() && b[2] == b'/' && b[3..].iter().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::entry_allowed;

    #[test]
    fn examples() {
        assert!(entry_allowed("vault.json") && entry_allowed("index.db") && entry_allowed("blobs/ab/ab12"));
        for bad in ["../evil", "blobs/../x", "blobs/ab/../../x", "other.exe", "/vault.json", "blobs\\ab\\cd", "C:/x", "blobs/abc/d", "blobs/ab/", "blobs/ab/xyz"] {
            assert!(!entry_allowed(bad), "{bad}");
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::entry_allowed;

    /// P1: a restored entry can never leave the vault folder. Inputs: a symbolic prefix (none,
    /// `blobs/`, `vault.json`, `index.db`, `../`, `/`, `blobs/..`) followed by symbolic
    /// characters (12 bytes in all) over an alphabet with every path trick (`.`, `/`, `\`, `:`) and hex digits.
    /// If allowed, the name has no `..`, `\` or `:`, does not start with `/`, and is one of the
    /// three shapes. The cover checks prove that allowed blob names are actually reached.
    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(14)]
    fn p1_restore_never_escapes_the_vault() {
        let (buf, len) = crate::any_buf::<12>(&[b"", b"blobs/", b"vault.json", b"index.db", b"../", b"/", b"blobs/.."], b"./\\:a0");
        let name = crate::ascii(&buf[..len]);
        let b = name.as_bytes();
        let ok = entry_allowed(name);
        kani::cover!(ok && b.len() > 6 && &b[..6] == b"blobs/", "a blob path is allowed");
        kani::cover!(!ok && b.len() > 6 && &b[..6] == b"blobs/", "a bad blob path is refused");
        if ok {
            let mut slashes = 0;
            for i in 0..b.len() {
                assert!(b[i] != b'\\' && b[i] != b':');
                assert!(!(b[i] == b'.' && i + 1 < b.len() && b[i + 1] == b'.'));
                if b[i] == b'/' {
                    slashes += 1;
                }
            }
            assert!(b.first() != Some(&b'/'));
            assert!(name == "vault.json" || name == "index.db" || (b.len() > 6 && &b[..6] == b"blobs/" && slashes == 2));
        }
    }
}
