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

fn find(b: &[u8], from: usize, pat: [u8; 2]) -> Option<usize> {
    let mut i = from;
    while i + 1 < b.len() {
        if b[i] == pat[0] && b[i + 1] == pat[1] {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// The next well-formed link at or after `from`, without allocating. Malformed `[[…]]` are
/// skipped. With extra brackets (`[[[[file:x]]`) the innermost `[[` counts.
pub fn scan(b: &[u8], from: usize) -> Option<Found> {
    let mut pos = from;
    loop {
        let open = find(b, pos, *b"[[")?;
        let close = find(b, open + 2, *b"]]")?;
        // Innermost "[[" before this "]]".
        let mut start = open + 2;
        while let Some(o) = find(b, start, *b"[[") {
            if o + 2 > close {
                break;
            }
            start = o + 2;
        }
        let inner = &b[start..close];
        if let Some(colon) = inner.iter().position(|&c| c == b':') {
            let kind = match trim(&inner[..colon]) {
                b"file" => Some(Kind::File),
                b"page" => Some(Kind::Page),
                _ => None,
            };
            let target = &inner[colon + 1..];
            let id_len = target.iter().position(|&c| c == b'|').unwrap_or(target.len());
            let (lead, id) = trim_with_offset(&target[..id_len]);
            if let Some(kind) = kind
                && !id.is_empty()
                && !id.iter().any(|c| c.is_ascii_whitespace())
            {
                let id_start = start + colon + 1 + lead;
                return Some(Found { kind, id_start, id_end: id_start + id.len(), next: close + 2 });
            }
        }
        pos = close + 2;
    }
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

    /// P4: for every body of up to 10 bytes over the characters links are made of, the scanner
    /// never panics (no out-of-range slice), and every link it reports has its id inside the
    /// body, non-empty, without whitespace, after a `:`, with scanning moving forward.
    /// Cover checks prove that file and page links are actually found.
    #[kani::proof]
    #[kani::unwind(12)]
    fn p4_links_well_formed() {
        const ALPHA: &[u8] = b"[]:|f ilepag";
        let mut b = [0u8; 10];
        for x in b.iter_mut() {
            let k: usize = kani::any();
            kani::assume(k < ALPHA.len());
            *x = ALPHA[k];
        }
        let len: usize = kani::any();
        kani::assume(len <= b.len());
        let body = &b[..len];
        if let Some(f) = scan(body, 0) {
            assert!(f.id_start < f.id_end && f.id_end <= body.len());
            assert!(!body[f.id_start..f.id_end].iter().any(|c| c.is_ascii_whitespace()));
            assert!(body[..f.id_start].contains(&b':'));
            assert!(f.next > f.id_end && f.next <= body.len());
            kani::cover!(f.kind == Kind::File, "a file link is found");
            kani::cover!(f.kind == Kind::Page, "a page link is found");
        }
    }
}
