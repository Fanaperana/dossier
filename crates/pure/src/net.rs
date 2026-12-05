//! The AI may only be reached on this PC.

/// Is this an `http://` URL whose host is exactly `127.0.0.1`, `localhost` or `[::1]`?
pub fn is_loopback(url: &str) -> bool {
    let rest = url.strip_prefix("http://").unwrap_or("");
    let host = rest.split(['/', ':']).next().unwrap_or("");
    matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

#[cfg(test)]
mod tests {
    use super::is_loopback;

    #[test]
    fn examples() {
        assert!(is_loopback("http://127.0.0.1:11434") && is_loopback("http://localhost/") && is_loopback("http://localhost"));
        for bad in ["http://127.0.0.1.evil.com", "https://127.0.0.1", "http://localhost.evil", "http://evil/127.0.0.1", "http://user@127.0.0.1", "127.0.0.1", ""] {
            assert!(!is_loopback(bad), "{bad}");
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::is_loopback;

    /// P8: whatever follows `http://`, an accepted URL's host part ends right after the
    /// loopback name: the next character is `:`, `/` or the end. So "127.0.0.1.evil.com",
    /// "localhost@evil" and the like are refused.
    #[kani::proof]
    #[kani::unwind(24)]
    fn p8_ai_only_on_this_pc() {
        let (buf, len) = crate::any_buf::<20>(&[b"http://localhost", b"http://127.0.0.1"], b".:/@el");
        let url = core::str::from_utf8(&buf[..len]).unwrap();
        let tail = &buf[16..len];
        let ok = is_loopback(url);
        kani::cover!(ok, "a loopback URL is accepted");
        kani::cover!(!ok, "a look-alike URL is refused");
        if ok {
            assert!(tail.is_empty() || tail[0] == b':' || tail[0] == b'/');
        }
    }
}
