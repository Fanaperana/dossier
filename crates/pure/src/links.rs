//! Links in page bodies: `[[file:<id>|label]]` and `[[page:<id>|label]]`.

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Link {
    /// `file` or `page`.
    pub kind: String,
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Page,
}

/// One link found by [`scan`]: its kind, the byte range of its id, and where scanning goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub kind: Kind,
    pub id_start: usize,
    pub id_end: usize,
    pub next: usize,
}

/// The next well-formed link at or after `from`, without allocating. Malformed `[[…]]` are
/// skipped. With extra brackets (`[[[[file:x]]`) the innermost `[[` counts. One linear pass:
/// remember where the last `[[` ended; at each `]]` check what lies between.
pub fn scan(b: &[u8], from: usize) -> Option<Found> {
    let mut i = from;
    let mut open: Option<usize> = None;
    while i + 1 < b.len() {
        if b[i] == b'[' && b[i + 1] == b'[' {
            open = Some(i + 2);
            i += 2;
        } else if b[i] == b']' && b[i + 1] == b']' {
            if let Some(start) = open.take()
                && let Some(f) = link_at(b, start, i)
            {
                return Some(f);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    None
}

/// The link `kind:id|label` between `start` and the `]]` at `close`, if it is well formed.
fn link_at(b: &[u8], start: usize, close: usize) -> Option<Found> {
    let inner = &b[start..close];
    let colon = inner.iter().position(|&c| c == b':')?;
    let kind = match trim(&inner[..colon]) {
        b"file" => Kind::File,
        b"page" => Kind::Page,
        _ => return None,
    };
    let target = &inner[colon + 1..];
    let id_len = target.iter().position(|&c| c == b'|').unwrap_or(target.len());
    let (lead, id) = trim_with_offset(&target[..id_len]);
    if id.is_empty() || id.iter().any(|c| c.is_ascii_whitespace()) {
        return None;
    }
    let id_start = start + colon + 1 + lead;
    Some(Found { kind, id_start, id_end: id_start + id.len(), next: close + 2 })
}

fn trim(b: &[u8]) -> &[u8] {
    trim_with_offset(b).1
}

fn trim_with_offset(b: &[u8]) -> (usize, &[u8]) {
    let start = b.iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(b.len());
    let end = b.iter().rposition(|c| !c.is_ascii_whitespace()).map_or(start, |e| e + 1);
    (start, &b[start..end.max(start)])
}

/// All link targets in a body, in order, without repeats.
pub fn parse(body: &str) -> Vec<Link> {
    let b = body.as_bytes();
    let mut out: Vec<Link> = Vec::new();
    let mut pos = 0;
    while let Some(f) = scan(b, pos) {
        // The id range is bounded by ASCII bytes (`:`, `|`, spaces), so it is a UTF-8 boundary.
        let id = body.get(f.id_start..f.id_end).unwrap_or_default().to_string();
        let kind = match f.kind {
            Kind::File => "file",
            Kind::Page => "page",
        };
        let l = Link { kind: kind.into(), id };
        if !l.id.is_empty() && !out.contains(&l) {
            out.push(l);
        }
        pos = f.next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples() {
        let l = parse("see [[file:abc|My passport]] and [[page:p1]] and [[file:abc]] [[bad]] [[file: ]]");
        assert_eq!(l, vec![Link { kind: "file".into(), id: "abc".into() }, Link { kind: "page".into(), id: "p1".into() }]);
        assert_eq!(parse("[[[[file:x]]").len(), 1);
        assert!(parse("[[file:x").is_empty());
        assert_eq!(parse("[[ file : a-b |t]]"), vec![Link { kind: "file".into(), id: "a-b".into() }]);
        assert_eq!(parse("ไทย [[page:p2|ไทย]]")[0].id, "p2");
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn check(body: &[u8]) -> Option<Found> {
        let f = scan(body, 0)?;
        assert!(f.id_start < f.id_end && f.id_end <= body.len());
        assert!(!body[f.id_start..f.id_end].iter().any(|c| c.is_ascii_whitespace()));
        assert!(body[..f.id_start].contains(&b':'));
        assert!(f.next > f.id_end && f.next <= body.len());
        Some(f)
    }

    /// P4a: for every body of up to 5 bytes over the characters links are made of (all bytes
    /// symbolic), the scanner never panics (no out-of-range slice) and every reported link has
    /// its id inside the body, non-empty, without whitespace, after a `:`, and scanning moves forward.
    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(7)]
    fn p4_links_never_panic() {
        let (buf, len) = crate::any_buf::<5>(&[b""], b"[]:| x");
        let _ = check(&buf[..len]);
        kani::cover!(len == 5 && scan(&buf[..len], 0).is_none(), "a full body without a link is scanned");
    }

    /// P4b: the same guarantees for link-shaped bodies of up to 10 bytes: a symbolic prefix
    /// (`[[file:`, `[[page:`, or extra brackets `[[[[file:`), then
    /// symbolic bytes. Cover checks prove that file and page links are actually found.
    #[kani::proof]
    #[kani::solver(cadical)]
    #[kani::unwind(12)]
    fn p4_links_well_formed() {
        let (buf, len) = crate::any_buf::<10>(&[b"[[file:", b"[[page:", b"[[[[file:"], b"[]:| x");
        if let Some(f) = check(&buf[..len]) {
            kani::cover!(f.kind == Kind::File, "a file link is found");
            kani::cover!(f.kind == Kind::Page, "a page link is found");
        }
    }
}
