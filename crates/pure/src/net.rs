//! The AI may only be reached on this PC.

const HOSTS: [&[u8]; 3] = [b"127.0.0.1", b"localhost", b"[::1]"];

/// Is this an `http://` URL whose host is exactly `127.0.0.1`, `localhost` or `[::1]`, followed by
/// a port (`:`), a path (`/`) or the end? Byte checks only, so `[::1]` (which holds colons) works.
pub fn is_loopback(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let b = rest.as_bytes();
    HOSTS.iter().any(|h| b.starts_with(h) && matches!(b.get(h.len()), None | Some(b':' | b'/')))
}

#[cfg(test)]
mod tests {
    use super::is_loopback;

    #[test]
    fn examples() {
        for good in ["http://127.0.0.1:11434", "http://localhost/", "http://localhost", "http://[::1]:11434", "http://[::1]/api"] {
            assert!(is_loopback(good), "{good}");
        }
        for bad in [
            "http://127.0.0.1.evil.com",
            "https://127.0.0.1",
            "http://localhost.evil",
            "http://evil/127.0.0.1",
            "http://user@127.0.0.1",
            "http://127.0.0.1@evil.com/",
            "http://[::1].evil.com:11434",
            "http://[::1]evil",
            "127.0.0.1",
            "",
        ] {
            assert!(!is_loopback(bad), "{bad}");
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::{is_loopback, HOSTS};

    /// P8: an accepted URL is `http://` + exactly one of the three loopback hosts, followed by
    /// `:`, `/` or the end. So "127.0.0.1.evil.com", "[::1].evil" and "localhost@evil" are refused.
    /// Inputs: a symbolic prefix (each host, and look-alikes), then symbolic characters (20 bytes in all).
    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(24)]
    fn p8_ai_only_on_this_pc() {
        let (buf, len) = crate::any_buf::<20>(&[b"http://localhost", b"http://127.0.0.1", b"http://[::1]", b"http://[::", b"https://"], b".:/@e]");
        let url = crate::ascii(&buf[..len]);
        let ok = is_loopback(url);
        kani::cover!(ok && buf[7] == b'[', "an IPv6 loopback URL is accepted");
        kani::cover!(ok && buf[7] == b'l', "a localhost URL is accepted");
        kani::cover!(!ok && len > 12, "a look-alike URL is refused");
        if ok {
            let b = &buf[..len];
            assert!(b.len() >= 7 && &b[..7] == b"http://");
            let r = &b[7..];
            let mut matched = false;
            for h in HOSTS {
                if r.len() >= h.len() && &r[..h.len()] == h && (r.len() == h.len() || r[h.len()] == b':' || r[h.len()] == b'/') {
                    matched = true;
                }
            }
            assert!(matched);
        }
    }
}
